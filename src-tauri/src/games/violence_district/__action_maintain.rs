use super::*;

impl Active {
    pub(super) fn expires_at(&self) -> Instant {
        self.started
            + __ACK_TIMEOUT
            + if self.binding.mode == Mode::Timed {
                Duration::from_millis(u64::from(self.binding.hold_ms))
            } else {
                Duration::ZERO
            }
    }
}

impl ActionRuntime {
    pub(super) fn ready(&self, offer: Offer, now: Instant) -> bool {
        if self.uncertain.get(&offer.action).is_some_and(|attempt| {
            attempt.offer.prompt == offer.prompt && attempt.offer.generation == offer.generation
        }) {
            return false;
        }
        self.consumed
            .get(&offer.action)
            .is_none_or(|(previous, started)| {
                previous.prompt != offer.prompt
                    || previous.generation != offer.generation
                    || now.saturating_duration_since(*started) >= __ACK_TIMEOUT
            })
    }

    pub(super) fn maintain(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &ViolenceDistrictSettings,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        view: Option<&(GameFrameSource, Instant)>,
        sample: Option<&Observation>,
        now: Instant,
        now_ms: u64,
    ) -> Result<(), String> {
        if self.outcome_until.is_some() {
            return self.poll_outcome(host, settings, local, roster, world, sample, now, now_ms);
        }
        let active = self.active.as_mut().unwrap();
        if active.offer.action != Action::Lunge && sample.is_none() {
            self.note = "Cancelled: current action prompt data became unreadable or stale";
            return self.cancel(host);
        }
        let action = active.offer.action;
        let progressing = action.continues(sample.and_then(|sample| sample.progress));
        let exact_offer = sample.is_some_and(|sample| {
            sample.offers.iter().any(|offer| {
                offer.action == action
                    && offer.prompt == active.offer.prompt
                    && offer.generation == active.offer.generation
            })
        });
        let replaced = sample.is_some_and(|sample| {
            sample.offers.iter().any(|offer| offer.action == action) && !exact_offer && !progressing
        });
        let binding_matches = action.check_binding(settings, active.offer) == Ok(active.binding)
            && sample.is_none_or(|sample| {
                sample
                    .offers
                    .iter()
                    .filter(|offer| {
                        offer.action == action
                            && offer.prompt == active.offer.prompt
                            && offer.generation == active.offer.generation
                    })
                    .all(|offer| action.check_binding(settings, *offer) == Ok(active.binding))
            });
        if !action.enabled(settings)
            || action
                .check_offer_outcome(active.offer, local, now_ms)
                .is_err()
            || !binding_matches
            || replaced
        {
            self.note = "Cancelled: the action, prompt generation, binding, or current player state changed";
            return self.cancel(host);
        }
        let check_visible = sample.is_some_and(|sample| sample.skill_check_visible);
        if (active.offer.action == Action::Lunge
            && sample.is_some_and(|sample| sample.progress_visible))
            || (check_visible && !check_action(active.offer.action))
        {
            self.note = "Action released: another game action or skill check owns the input";
            return self.cancel(host);
        }
        let checking = check_visible
            && check_action(active.offer.action)
            && sample.is_some_and(|sample| sample.progress.is_none() || progressing);
        if checking {
            active.check_released = true;
        }
        let resume_gap = active.check_released
            && !check_visible
            && sample.is_some_and(|sample| sample.progress.is_none() && !sample.progress_visible);
        let ended = active.acknowledged && !progressing && !checking && !resume_gap;
        active.acknowledged |= progressing || checking;
        if progressing
            && let Target::World(key) = active.token.target
            && let Some(traversal) = self.traversals.get_mut(&key)
        {
            traversal.retry_at = None;
        }
        self.note = if progressing {
            "The game reports the current action in progress"
        } else if active.hold.is_some() {
            "Holding the current action input; waiting for game acknowledgment"
        } else {
            "Input submitted; waiting for the game transition"
        };
        if let Some(result) =
            active
                .feedback
                .observe(action, active.token.target, local, roster, world, now_ms)
        {
            self.cancel(host)?;
            self.note = result;
            self.last_result = Some(result);
            return Ok(());
        }
        if ended {
            if active.feedback.can_observe(action)
                && action.enabled(settings)
                && action
                    .check_offer_local(active.offer, local, now_ms)
                    .is_ok()
                && action.resolve_binding(settings, active.offer) == active.binding
            {
                return self.wait_outcome(host, now);
            }
            self.cancel(host)?;
            self.note = "The game action ended; completion was not confirmed";
            self.last_result = Some(self.note);
            return Ok(());
        }
        if !active.acknowledged && now >= active.expires_at() {
            let offer = active.offer;
            let target = active.token.target;
            self.cancel(host)?;
            if matches!(action, Action::Slide | Action::Vault)
                && let Target::World(key) = target
            {
                self.traversals.remove(&key);
            }
            self.record_unknown(settings, offer, now);
            return Ok(());
        }
        let target = if action == Action::Lunge {
            lunge_target(local, roster, view, settings, now, now_ms)
        } else {
            action.target(
                local,
                roster,
                world,
                settings,
                now_ms,
                Some(active.token.target),
            )
        };
        let offer_gone = action != Action::Lunge && !exact_offer && !progressing && !checking;
        if active.feedback.can_observe(action)
            && offer_gone
            && action.enabled(settings)
            && action
                .check_offer_local(active.offer, local, now_ms)
                .is_ok()
            && binding_matches
        {
            return self.wait_outcome(host, now);
        }
        if !action.enabled(settings)
            || action
                .check_offer_local(active.offer, local, now_ms)
                .is_err()
            || !binding_matches
            || target != Some(active.token.target)
            || offer_gone
        {
            self.note = "Cancelled: the offered action, target, binding, or player state changed";
            return self.cancel(host);
        }
        let preempting = if !check_visible {
            sample
                .and_then(|sample| {
                    self.offered(settings, local, roster, world, sample, now, now_ms)
                })
                .filter(|(offer, target)| {
                    offer.action.priority() < action.priority()
                        && !matches!(target, Target::Prompt(_, _))
                })
        } else {
            None
        };
        if preempting.is_some() {
            let active = self.active.as_mut().unwrap();
            if let Some(hold) = active.hold {
                host.end_hold(hold)?;
                active.hold = None;
            }
            active.check_released = false;
            let previous = self.active.take();
            self.note = "Current action released; waiting for the higher-priority action input";
            let now = Instant::now().max(now);
            let now_ms = crate::shared::time::unix_ms();
            let result = if let Some((offer, target)) = sample
                .and_then(|sample| {
                    self.offered(settings, local, roster, world, sample, now, now_ms)
                })
                .filter(|(offer, target)| {
                    offer.action.priority() < action.priority()
                        && !matches!(target, Target::Prompt(_, _))
                }) {
                let feedback = Feedback::capture(target, local, roster, world, now_ms);
                self.start_offered(host, settings, offer, target, feedback, world, now)
            } else {
                Ok(())
            };
            // retain the observed action, not its released hold, until replacement is accepted.
            if self.active.is_none() {
                self.active = previous;
            }
            return result;
        }
        let active = self.active.as_mut().unwrap();
        if check_visible && active.binding.key == 0x20 {
            if let Some(hold) = active.hold {
                host.end_hold(hold)?;
                active.hold = None;
                active.check_released = true;
            }
            self.note = "Space released for the current skill check";
            return Ok(());
        }
        if active.check_released && !check_visible {
            active.check_released = false;
            if !progressing {
                active.acknowledged = false;
                if active.binding.mode != Mode::Timed {
                    active.started = now;
                }
            }
            if active.hold.is_none()
                && (active.binding.mode == Mode::Hold
                    || (active.binding.mode == Mode::Timed
                        && now.saturating_duration_since(active.started)
                            < Duration::from_millis(u64::from(active.binding.hold_ms))))
            {
                match host.begin_hold(active.binding.key) {
                    Ok(Some(hold)) => {
                        let submitted_at = Instant::now().max(now);
                        active.hold = Some(hold);
                        active.acknowledged = progressing;
                        // a timed hold keeps its original deadline across the skill check.
                        if active.binding.mode == Mode::Hold {
                            active.started = submitted_at;
                        }
                        self.consumed.insert(action, (active.token, submitted_at));
                    }
                    Ok(None) => return self.cancel(host),
                    Err(error) => {
                        let offer = active.offer;
                        self.record_unknown(settings, offer, now);
                        return Err(error);
                    }
                }
            }
        }
        let active = self.active.as_mut().unwrap();
        if active.binding.mode == Mode::Press
            && let Some((interval_ms, window_ms)) = action.repeat_press()
            && now.saturating_duration_since(active.started) < Duration::from_millis(window_ms)
            && now.saturating_duration_since(active.last_press)
                >= Duration::from_millis(interval_ms)
        {
            match host.press_key(active.binding.key, action.press_ms()) {
                Ok(true) => {
                    active.last_press = Instant::now().max(now);
                    self.note = "Repeating the current action input while the offer remains valid";
                }
                Ok(false) => {}
                Err(error) => {
                    let offer = active.offer;
                    self.record_unknown(settings, offer, now);
                    return Err(error);
                }
            }
        }
        if let Some(hold) = active.hold {
            if active.binding.mode == Mode::Timed
                && now.saturating_duration_since(active.started)
                    >= Duration::from_millis(u64::from(active.binding.hold_ms))
            {
                host.end_hold(hold)?;
                self.active.as_mut().unwrap().hold = None;
                if action == Action::Lunge {
                    self.active = None;
                }
            } else if !host.renew_hold(hold)? {
                self.cancel(host)?;
            }
        } else if action == Action::Lunge {
            self.active = None;
        }
        Ok(())
    }

    fn wait_outcome(
        &mut self,
        host: &mut dyn GameModifierHost,
        now: Instant,
    ) -> Result<(), String> {
        let active = self.active.as_mut().unwrap();
        if let Some(hold) = active.hold {
            host.end_hold(hold)?;
        }
        active.hold = None;
        active.check_released = false;
        self.outcome_until = Some(if active.acknowledged {
            now + __ACK_TIMEOUT
        } else {
            active.expires_at()
        });
        self.note = "Action input released; waiting for a delayed game state update";
        Ok(())
    }

    fn poll_outcome(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &ViolenceDistrictSettings,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        sample: Option<&Observation>,
        now: Instant,
        now_ms: u64,
    ) -> Result<(), String> {
        let active = self.active.as_ref().unwrap();
        let offer = active.offer;
        let target = active.token.target;
        // input is released; delayed feedback depends on target state, not unrelated UI reads.
        let Some(sample) = sample.filter(|sample| {
            sample.fresh(now)
                && sample.player == local.key
                && sample.character == local.character_address
        }) else {
            self.note =
                "Cancelled: delayed outcome data became unreadable, stale, or changed identity";
            return self.cancel(host);
        };
        if !offer.action.enabled(settings)
            || offer
                .action
                .check_offer_outcome(offer, local, now_ms)
                .is_err()
            || offer.action.check_binding(settings, offer) != Ok(active.binding)
            || sample.offers.iter().any(|next| {
                next.action == offer.action
                    && (next.prompt != offer.prompt
                        || next.generation != offer.generation
                        || offer.action.check_binding(settings, *next) != Ok(active.binding))
            })
        {
            self.note =
                "Cancelled: the action, binding, player snapshot, or prompt generation changed";
            return self.cancel(host);
        }
        if now >= self.outcome_until.unwrap() {
            self.cancel(host)?;
            self.note = "Unknown outcome: no delayed game state update before the action timeout";
            self.last_result = Some(self.note);
            return Ok(());
        }
        if let Some(result) = self.active.as_mut().unwrap().feedback.observe(
            offer.action,
            target,
            local,
            roster,
            world,
            now_ms,
        ) {
            self.cancel(host)?;
            self.note = result;
            self.last_result = Some(result);
            return Ok(());
        }
        if offer
            .action
            .check_offer_local(offer, local, now_ms)
            .is_err()
            || (sample.reliable
                && sample.offers.iter().any(|next| {
                    next.action.priority() < offer.action.priority()
                        && self
                            .offer_target(*next, settings, local, roster, world, now, now_ms)
                            .is_ok()
                }))
        {
            self.note = "Outcome wait ended: player state changed or another action is available";
            return self.cancel(host);
        }
        self.note = "Action input released; waiting for a delayed game state update";
        Ok(())
    }
}

pub(super) fn lunge_target(
    local: &PlayerSnapshot,
    roster: &PlayerRosterSnapshot,
    view: Option<&(GameFrameSource, Instant)>,
    settings: &ViolenceDistrictSettings,
    now: Instant,
    now_ms: u64,
) -> Option<Target> {
    Action::Lunge.check_local(local, now_ms).ok()?;
    let (view, observed_at) = view?;
    if Instant::now()
        .max(now)
        .checked_duration_since(*observed_at)
        .is_none_or(|age| age > __MAX_AGE)
        || view.local_player.as_deref().is_none_or(|player| {
            player.key != local.key || player.character_address != local.character_address
        })
    {
        return None;
    }
    let mut combat = settings.combat;
    combat.attack_range = combat.lunge_distance;
    let target = super::super::__attack::select(local, roster, view, combat, now_ms)?;
    (target.distance > settings.combat.attack_range).then_some(Target::Player(
        target.player.key,
        target.player.character_address,
    ))
}
