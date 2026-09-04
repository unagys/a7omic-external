use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::games::game_runtime::{GameFrameSource, GameModifierHost, GameNotificationRequest};
use crate::services::players::{PlayerKey, PlayerRosterSnapshot, PlayerSnapshot};
use crate::services::world::{WorldEntityKey, WorldEntityKind, WorldSnapshot};
use crate::settings::{
    ViolenceDistrictBinding, ViolenceDistrictInputMode as Mode, ViolenceDistrictSettings,
};
use crate::shared::shared_math::Vec3;

use super::__action_feedback::Feedback;
use super::__action_observer::{__MAX_AGE, ActionObserver, Issue, Observation};
use super::__action_status::Failure;
pub(super) use super::__action_types::any_action;
use super::__action_types::{Action, Offer, Target, check_action, fresh, prompt_actions};
use super::__gate_power::Power;

const __ACK_TIMEOUT: Duration = Duration::from_secs(2);

#[path = "__action_maintain.rs"]
mod __action_maintain;
#[path = "__action_reasons.rs"]
mod __action_reasons;
#[path = "__action_source.rs"]
mod __action_source;
#[path = "__action_update.rs"]
mod __action_update;
use __action_maintain::lunge_target;
use __action_source::add_source_offers;

#[derive(Clone, Copy, Eq, PartialEq)]
struct Token {
    prompt: usize,
    generation: u64,
    target: Target,
}

struct Active {
    offer: Offer,
    token: Token,
    binding: ViolenceDistrictBinding,
    hold: Option<u64>,
    started: Instant,
    last_press: Instant,
    acknowledged: bool,
    check_released: bool,
    feedback: Feedback,
}

struct Traversal {
    offer: Offer,
    point: Vec3,
    retry_at: Option<Instant>,
}

struct Uncertain {
    offer: Offer,
    binding: ViolenceDistrictBinding,
    at: Instant,
}

#[derive(Default)]
pub(super) struct ActionRuntime {
    note: &'static str,
    reasons: __action_reasons::Reasons,
    show_reasons: bool,
    last_result: Option<&'static str>,
    observer: Option<ActionObserver>,
    observed: Option<Observation>,
    read_issues: Arc<[Issue]>,
    read_error: Option<Arc<str>>,
    identity: Option<(PlayerKey, usize)>,
    active: Option<Active>,
    outcome_until: Option<Instant>,
    consumed: HashMap<Action, (Token, Instant)>,
    uncertain: HashMap<Action, Uncertain>,
    traversals: HashMap<WorldEntityKey, Traversal>,
    gate_keys: Arc<[WorldEntityKey]>,
    world_sequence: u64,
    power: Power,
    last_lunge: Option<Instant>,
}

impl ActionRuntime {
    pub(super) fn update(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &ViolenceDistrictSettings,
        world: Option<&WorldSnapshot>,
        view: Option<&(GameFrameSource, Instant)>,
        input_allowed: bool,
        now: Instant,
    ) -> Result<(), Failure> {
        let mut observation_error = None;
        let result = self.update_actions(
            host,
            settings,
            world,
            view,
            input_allowed,
            now,
            &mut observation_error,
        );
        match (result, observation_error) {
            (Err(error), Some(observation)) => Err(Failure::Input(format!(
                "Observer unavailable: {observation}; input failed: {error}"
            ))),
            (Err(error), None) => Err(Failure::Input(error)),
            (Ok(()), Some(error)) => Err(Failure::Observation(error)),
            (Ok(()), None) => Ok(()),
        }
    }

    fn update_issues(
        &mut self,
        sample: Option<&Observation>,
        settings: &ViolenceDistrictSettings,
        read_prompts: bool,
    ) -> Option<Arc<str>> {
        use std::fmt::Write;

        let issues = sample.map_or(&[][..], |sample| sample.issues.as_ref());
        let relevant = issues.iter().filter(|issue| match issue {
            Issue::Prompt { action, .. } => action.enabled(settings),
            Issue::GatePower(_) => {
                settings.alerts.exit_gates_powered || Action::Gate.enabled(settings)
            }
            _ => read_prompts,
        });
        if !self.read_issues.iter().eq(relevant.clone()) {
            self.read_issues = relevant.copied().collect::<Vec<_>>().into();
            self.read_error = if self.read_issues.is_empty() {
                None
            } else {
                let mut note = String::new();
                for issue in self.read_issues.iter() {
                    if !note.is_empty() {
                        note.push_str("; ");
                    }
                    let _ = write!(note, "{issue}");
                }
                Some(note.into())
            };
        }
        self.read_error.clone()
    }

    fn start_offered(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &ViolenceDistrictSettings,
        offer: Offer,
        target: Target,
        feedback: Feedback,
        world: Option<&WorldSnapshot>,
        now: Instant,
    ) -> Result<(), String> {
        if self.start(host, settings, offer, target, feedback, now)?
            && matches!(offer.action, Action::Slide | Action::Vault)
            && let Target::World(key) = target
            && let Some(entity) =
                world.and_then(|world| world.entities.iter().find(|entity| entity.key == key))
        {
            self.traversals.insert(
                key,
                Traversal {
                    offer,
                    point: entity.position,
                    retry_at: self.active.as_ref().map(Active::expires_at),
                },
            );
        }
        Ok(())
    }

    fn start(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &ViolenceDistrictSettings,
        offer: Offer,
        target: Target,
        mut feedback: Feedback,
        now: Instant,
    ) -> Result<bool, String> {
        self.show_reasons = false;
        let token = Token {
            prompt: offer.prompt,
            generation: offer.generation,
            target,
        };
        if !self.ready(offer, now) {
            self.note = if self.uncertain.get(&offer.action).is_some_and(|attempt| {
                attempt.offer.prompt == offer.prompt && attempt.offer.generation == offer.generation
            }) {
                "Input outcome is unknown; waiting for a new prompt or binding"
            } else {
                "Input was submitted; waiting before another offered attempt"
            };
            return Ok(false);
        }
        let binding = match offer.action.check_binding(settings, offer) {
            Ok(binding) => binding,
            Err(reason) => {
                self.note = reason;
                return Ok(false);
            }
        };
        let input = match binding.mode {
            Mode::Press => host
                .press_key(binding.key, offer.action.press_ms())
                .map(|sent| (sent, None)),
            Mode::Hold | Mode::Timed => host
                .begin_hold(binding.key)
                .map(|hold| (hold.is_some(), hold)),
            Mode::Prompt => return Ok(false),
        };
        let (sent, hold) = match input {
            Ok(input) => input,
            Err(error) => {
                self.record_unknown(settings, offer, now);
                return Err(error);
            }
        };
        if !sent {
            self.note = "Input was not submitted; waiting for the key or input channel";
            return Ok(false);
        }
        let submitted_at = Instant::now().max(now);
        self.uncertain.remove(&offer.action);
        self.consumed.insert(offer.action, (token, submitted_at));
        if offer.action == Action::Lunge {
            self.last_lunge = Some(submitted_at);
        }
        feedback.submitted(crate::shared::time::unix_ms());
        self.outcome_until = None;
        self.active = Some(Active {
            offer,
            token,
            binding,
            hold,
            started: submitted_at,
            last_press: submitted_at,
            acknowledged: false,
            check_released: false,
            feedback,
        });
        self.last_result = None;
        self.note = "Input submitted; game outcome is not confirmed";
        Ok(true)
    }

    fn record_unknown(&mut self, settings: &ViolenceDistrictSettings, offer: Offer, now: Instant) {
        self.uncertain.insert(
            offer.action,
            Uncertain {
                offer,
                binding: offer.action.binding(settings),
                at: Instant::now().max(now),
            },
        );
        self.note = if offer.action == Action::Lunge {
            "Input outcome is unknown; waiting for recovery and the next attack interval"
        } else {
            "Input outcome is unknown; waiting for a new prompt or binding"
        };
        self.last_result = Some(self.note);
    }

    fn retry_traversals(&mut self, sample: &Observation, now: Instant) {
        self.traversals.retain(|_, traversal| {
            traversal.retry_at.is_none_or(|at| now < at)
                || !sample.offers.contains(&traversal.offer)
        });
    }

    pub(super) fn pause(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {
        self.show_reasons = false;
        self.note = "Paused: game input is not focused or is disabled";
        self.cancel(host)
    }

    pub(super) fn cancel(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {
        if let Some(hold) = self.active.as_ref().and_then(|active| active.hold) {
            host.end_hold(hold)?;
        }
        self.active = None;
        self.outcome_until = None;
        Ok(())
    }

    pub(super) fn reset(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {
        self.cancel(host)?;
        *self = Self::default();
        Ok(())
    }

    pub(super) fn busy(&self) -> bool {
        self.active.is_some() && self.outcome_until.is_none()
    }

    pub(super) fn note(&self) -> &str {
        if self.show_reasons && !self.reasons.text().is_empty() {
            return self.reasons.text();
        }
        if self.note.is_empty() {
            "World actions disabled"
        } else {
            self.note
        }
    }

    pub(super) fn context(&self, now: Instant) -> Option<Action> {
        let sample = self
            .observed
            .as_ref()
            .filter(|sample| sample.reliable && sample.fresh(now))?;
        let active = self
            .active
            .as_ref()
            .filter(|_| self.outcome_until.is_none())
            .map(|active| active.offer.action);
        if active.is_some_and(|action| action.continues(sample.progress)) {
            return active;
        }
        sample.progress.or(active)
    }

    pub(super) fn qte_allowed(&self) -> bool {
        self.outcome_until.is_some()
            || self.active.as_ref().is_none_or(|active| {
                (active.hold.is_none() || active.binding.key != 0x20)
                    && check_action(active.offer.action)
            })
    }

    pub(super) fn take_notice(&mut self) -> Option<GameNotificationRequest> {
        self.power.take_notice()
    }
}

#[cfg(test)]
#[path = "__actions_tests.rs"]
mod tests;
