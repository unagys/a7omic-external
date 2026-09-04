use super::*;

impl ActionRuntime {
    pub(super) fn offered(
        &self,
        settings: &ViolenceDistrictSettings,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        sample: &Observation,
        now: Instant,
        now_ms: u64,
    ) -> Option<(Offer, Target)> {
        self.offered_for(settings, local, roster, world, sample, now, now_ms, None)
    }

    pub(super) fn offered_for(
        &self,
        settings: &ViolenceDistrictSettings,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        sample: &Observation,
        now: Instant,
        now_ms: u64,
        progress: Option<Action>,
    ) -> Option<(Offer, Target)> {
        if !sample.reliable
            || !sample.fresh(now)
            || sample.player != local.key
            || sample.character != local.character_address
        {
            return None;
        }
        sample
            .offers
            .iter()
            .filter(|offer| progress.is_none_or(|progress| offer.action.continues(Some(progress))))
            .filter_map(|offer| {
                let target = self
                    .offer_target(*offer, settings, local, roster, world, now, now_ms)
                    .ok()?;
                Some((*offer, target))
            })
            .min_by_key(|(offer, _)| (offer.action.priority(), offer.prompt))
    }

    pub(super) fn offer_target(
        &self,
        offer: Offer,
        settings: &ViolenceDistrictSettings,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        now: Instant,
        now_ms: u64,
    ) -> Result<Target, &'static str> {
        if !offer.action.enabled(settings) {
            return Err("Action is disabled");
        }
        offer.action.check_offer_local(offer, local, now_ms)?;
        offer.action.check_binding(settings, offer)?;
        if !self.ready(offer, now) {
            return Err(
                if self.uncertain.get(&offer.action).is_some_and(|attempt| {
                    attempt.offer.prompt == offer.prompt
                        && attempt.offer.generation == offer.generation
                }) {
                    "Input outcome unknown; waiting for a new prompt or binding"
                } else {
                    "Input already submitted; waiting for the retry interval"
                },
            );
        }
        let target = offer
            .action
            .offered_candidate(offer, local, roster, world, settings, now_ms)?;
        if let Target::World(key) = target
            && self.traversals.contains_key(&key)
        {
            return Err("Traversal is already latched; waiting for exit or retry");
        }
        Ok(target)
    }

    pub(super) fn report_idle(
        &mut self,
        settings: &ViolenceDistrictSettings,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        view: Option<&(GameFrameSource, Instant)>,
        now: Instant,
        now_ms: u64,
    ) {
        let reasons = collect(
            self,
            settings,
            local,
            roster,
            world,
            view,
            self.observed.as_ref(),
            now,
            now_ms,
        );
        self.reasons.update(self.note, reasons);
        self.show_reasons = true;
    }

    pub(super) fn lunge_ready(&self, settings: &ViolenceDistrictSettings, now: Instant) -> bool {
        self.last_lunge
            .max(self.uncertain.get(&Action::Lunge).map(|attempt| attempt.at))
            .is_none_or(|last| {
                now.saturating_duration_since(last)
                    >= Duration::from_millis(u64::from(settings.combat.attack_interval_ms))
            })
    }
}

const __ROWS: [(Action, &str); 13] = [
    (Action::SelfRescue, "Self Unhook"),
    (Action::Wiggle, "Wiggle"),
    (Action::Pallet, "Pallet"),
    (Action::Slide, "Pallet Slide"),
    (Action::Vault, "Vault"),
    (Action::Rescue, "Unhook"),
    (Action::Hook, "Hook"),
    (Action::Carry, "Carry"),
    (Action::SelfHeal, "Self Heal"),
    (Action::Heal, "Teammate Heal"),
    (Action::Gate, "Exit Gate"),
    (Action::Repair, "Generator"),
    (Action::Lunge, "Lunge"),
];

#[derive(Default)]
pub(super) struct Reasons {
    phase: &'static str,
    values: [Option<&'static str>; 13],
    text: String,
}

impl Reasons {
    pub(super) fn update(&mut self, phase: &'static str, values: [Option<&'static str>; 13]) {
        if self.phase == phase && self.values == values {
            return;
        }
        self.phase = phase;
        self.values = values;
        self.text.clear();
        if !phase.is_empty() {
            self.text.push_str(phase);
        }
        for ((_, name), reason) in __ROWS.iter().zip(values) {
            let Some(reason) = reason else {
                continue;
            };
            if !self.text.is_empty() {
                self.text.push_str(" | ");
            }
            self.text.push_str(name);
            self.text.push_str(": ");
            self.text.push_str(reason);
        }
    }

    pub(super) fn text(&self) -> &str {
        &self.text
    }
}

pub(super) fn collect(
    runtime: &ActionRuntime,
    settings: &ViolenceDistrictSettings,
    local: &PlayerSnapshot,
    roster: &PlayerRosterSnapshot,
    world: Option<&WorldSnapshot>,
    view: Option<&(GameFrameSource, Instant)>,
    sample: Option<&Observation>,
    now: Instant,
    now_ms: u64,
) -> [Option<&'static str>; 13] {
    std::array::from_fn(|index| {
        let action = __ROWS[index].0;
        if !action.enabled(settings) {
            return None;
        }
        if action == Action::Lunge {
            if let Err(reason) = action.check_local(local, now_ms) {
                return Some(reason);
            }
            let offer = Offer {
                action,
                prompt: local.character_address,
                generation: now_ms,
                key: None,
                mode: None,
                source: true,
            };
            if let Err(reason) = action.check_binding(settings, offer) {
                return Some(reason);
            }
            return Some(if !runtime.lunge_ready(settings, now) {
                "Waiting for the configured attack interval"
            } else if lunge_target(local, roster, view, settings, now, now_ms).is_none() {
                "Current lunge target is unavailable or ineligible"
            } else {
                "Candidate ready; no input has been submitted"
            });
        }
        let Some(sample) = sample else {
            return Some("Current action prompts are unavailable or stale");
        };
        if sample.player != local.key || sample.character != local.character_address {
            return Some("Action prompts belong to another player or character");
        }
        if !sample.fresh(now) {
            return Some("Current action prompts are unavailable or stale");
        }
        if !sample.reliable {
            return Some("Action UI snapshot is unreliable");
        }
        if sample.skill_check_visible {
            return Some("Skill check owns the current input");
        }
        if sample.progress_visible && sample.progress.is_some() {
            return Some("A game action already owns the current input");
        }
        let mut rejected = None;
        for offer in sample.offers.iter().filter(|offer| offer.action == action) {
            match runtime.offer_target(*offer, settings, local, roster, world, now, now_ms) {
                Ok(_) => return Some("Candidate ready; no input has been submitted"),
                Err(reason) => {
                    rejected.get_or_insert(reason);
                }
            }
        }
        if rejected.is_some() {
            return rejected;
        }
        if let Err(reason) = action.check_local(local, now_ms) {
            return Some(reason);
        }
        if sample
            .issues
            .iter()
            .any(|issue| matches!(issue, Issue::Prompt { action: failed, .. } if *failed == action))
        {
            return Some("Action prompt could not be read");
        }
        if sample
            .issues
            .iter()
            .any(|issue| matches!(issue, Issue::Mapping(_) | Issue::PromptRoot(_)))
        {
            return Some("Action prompt discovery is incomplete");
        }
        Some(if action == Action::SelfHeal {
            "No visible self-heal or recovery prompt"
        } else {
            "No visible action prompt"
        })
    })
}
