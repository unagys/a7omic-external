use super::*;

impl ActionRuntime {
    pub(super) fn update_actions(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &ViolenceDistrictSettings,
        world: Option<&WorldSnapshot>,
        view: Option<&(GameFrameSource, Instant)>,
        input_allowed: bool,
        now: Instant,
        observation_error: &mut Option<Arc<str>>,
    ) -> Result<(), String> {
        self.show_reasons = false;
        let read_prompts = prompt_actions(settings)
            || settings.world.auto_heal_skill_check
            || settings.world.auto_skill_check
            || settings.alerts.exit_gates_powered;
        if !read_prompts && !settings.combat.lunge_assist {
            return self.reset(host);
        }
        self.consumed.retain(|action, _| action.enabled(settings));
        self.uncertain.retain(|action, attempt| {
            action.enabled(settings) && action.binding(settings) == attempt.binding
        });
        self.note = "Waiting for the current player";
        let Some(local) = host.local_snapshot() else {
            self.power.clear();
            return self.cancel(host);
        };
        let identity = (local.key, local.character_address);
        if self.identity != Some(identity) {
            self.reset(host)?;
            self.identity = Some(identity);
        }
        let now_ms = crate::shared::time::unix_ms();
        if fresh(local.updated_at_ms, now_ms)
            && let Some(position) = local.position
        {
            self.traversals.retain(|key, traversal| {
                traversal.offer.action.enabled(settings)
                    && position.distance(traversal.point)
                        <= traversal.offer.action.range(settings) + 1.0
                    && world
                        .filter(|world| world.fresh(now_ms))
                        .is_none_or(|world| world.entities.iter().any(|entity| entity.key == *key))
            });
        }
        self.note = self
            .last_result
            .unwrap_or("Waiting for an enabled action prompt");
        if self.observer.as_ref().is_some_and(ActionObserver::stopped) {
            self.observer = None;
            self.observed = None;
            self.power.clear();
        }
        if read_prompts && self.observer.is_none() {
            match host.clone_reader().and_then(ActionObserver::spawn) {
                Ok(observer) => self.observer = Some(observer),
                Err(error) => {
                    self.observed = None;
                    self.power.clear();
                    *observation_error = Some(error.into());
                }
            }
        }
        if !read_prompts {
            self.observer = None;
            self.observed = None;
        }
        if world.map_or(0, |world| world.sequence) != self.world_sequence {
            self.world_sequence = world.map_or(0, |world| world.sequence);
            self.gate_keys = world
                .map(|world| {
                    world
                        .entities
                        .iter()
                        .filter(|entity| entity.kind == WorldEntityKind::ExitGate)
                        .take(32)
                        .map(|entity| entity.key)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
                .into();
        }
        if let Some(sample) = self.observer.as_ref().and_then(|observer| {
            observer.refresh(
                local.key,
                local.character_address,
                Arc::clone(&self.gate_keys),
            )
        }) {
            self.observed = Some(sample);
        }
        let sampled_at = Instant::now();
        let sample = self.observed.clone().filter(|sample| {
            sample.player == local.key
                && sample.character == local.character_address
                && sample.fresh(sampled_at)
        });
        let power_sample = sample.as_ref().filter(|_| {
            settings.alerts.exit_gates_powered && world.is_some_and(|world| world.fresh(now_ms))
        });
        self.power.update(
            power_sample.map(|sample| sample.gates.as_ref()),
            &self.gate_keys,
            self.world_sequence,
            power_sample.map_or(0, |sample| sample.observed_at_ms),
        );
        let roster = host.player_roster();
        let now = Instant::now().max(now);
        let now_ms = crate::shared::time::unix_ms();
        let sample = sample
            .or_else(|| {
                prompt_actions(settings).then(|| Observation {
                    player: local.key,
                    character: local.character_address,
                    offers: Arc::from([]),
                    issues: Arc::from([]),
                    progress: None,
                    progress_visible: false,
                    skill_check_visible: false,
                    reliable: false,
                    observed_at: now,
                    observed_at_ms: now_ms,
                    read_span: Duration::ZERO,
                    gates: Arc::from([]),
                })
            })
            .map(|mut sample| {
                add_source_offers(&mut sample, settings, &local, &roster, world, now_ms);
                sample
            });
        if let Some(sample) = sample.as_ref() {
            self.observed = Some(sample.clone());
            self.uncertain.retain(|_, attempt| {
                !attempt.offer.source
                    || sample.offers.iter().any(|offer| {
                        offer.action == attempt.offer.action
                            && offer.prompt == attempt.offer.prompt
                            && offer.generation == attempt.offer.generation
                    })
            });
        }
        if let Some(error) = self.update_issues(
            sample.as_ref().filter(|sample| sample.fresh(now)),
            settings,
            read_prompts,
        ) {
            *observation_error = Some(error);
        }
        if !input_allowed {
            return self.pause(host);
        }
        let sample = sample.filter(|sample| {
            (sample.reliable || self.outcome_until.is_some()) && sample.fresh(now)
        });
        if let Some(sample) = sample.as_ref().filter(|sample| sample.reliable) {
            self.retry_traversals(sample, now);
        }
        if self.active.is_some() {
            let was_waiting = self.outcome_until.is_some();
            self.maintain(
                host,
                settings,
                &local,
                &roster,
                world,
                view,
                sample.as_ref(),
                now,
                now_ms,
            )?;
            if self.active.is_some() || !was_waiting {
                return Ok(());
            }
        }
        if sample
            .as_ref()
            .is_some_and(|sample| sample.skill_check_visible)
        {
            self.note =
                "Skill check owns the current input; interaction attempts wait for it to finish";
            return Ok(());
        }
        let progress = sample
            .as_ref()
            .filter(|sample| sample.progress_visible)
            .and_then(|sample| sample.progress);
        let offered = sample.as_ref().and_then(|sample| match progress {
            Some(progress) => self.offered_for(
                settings,
                &local,
                &roster,
                world,
                sample,
                now,
                now_ms,
                Some(progress),
            ),
            None => self.offered(settings, &local, &roster, world, sample, now, now_ms),
        });
        if sample
            .as_ref()
            .is_some_and(|sample| sample.progress_visible)
            && offered.is_none()
        {
            self.note =
                "A game action is already in progress; no matching enabled automation can own it";
            return Ok(());
        }
        if let Some((offer, target)) = offered {
            let feedback = Feedback::capture(target, &local, &roster, world, now_ms);
            self.start_offered(host, settings, offer, target, feedback, world, now)?;
        } else if settings.combat.lunge_assist
            && self.lunge_ready(settings, now)
            && let Some(target) = lunge_target(&local, &roster, view, settings, now, now_ms)
        {
            let offer = Offer {
                action: Action::Lunge,
                prompt: local.character_address,
                generation: now_ms,
                key: None,
                mode: None,
                source: true,
            };
            let feedback = Feedback::capture(target, &local, &roster, world, now_ms);
            self.start(host, settings, offer, target, feedback, now)?;
        } else {
            if sample.is_none() && read_prompts {
                self.note =
                    "Waiting for readable current action prompts; lunge uses its own target data";
            }
            self.report_idle(settings, &local, &roster, world, view, now, now_ms);
        }
        Ok(())
    }
}
