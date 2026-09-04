use std::time::{Duration, Instant};

use crate::games::game_runtime::GameModifierHost;
use crate::services::players::{PlayerKey, PlayerLifeState};
use crate::settings::ViolenceDistrictWorldSettings;

use super::__action_status::Failure;
use super::__action_types::Action;
use super::__generator_skill_check::{
    GeneratorSkillCheckDecision, GeneratorSkillCheckEngine, GeneratorSkillCheckFrame,
    GeneratorSkillCheckStatus,
};
use super::__generator_skill_check_observer::{
    GeneratorSkillCheckObservation, GeneratorSkillCheckObserver,
};

const __KEY: u16 = 0x20;
const __KEY_HOLD_MS: u16 = 30;
const __SAMPLE_MAX_AGE: Duration = Duration::from_millis(50);

#[derive(Default)]
pub(crate) struct GeneratorSkillCheckRuntime {
    engine: GeneratorSkillCheckEngine,
    observer: Option<GeneratorSkillCheckObserver>,
    identity: Option<(PlayerKey, usize)>,
    last_observed: Option<Instant>,
    last_read_span_us: u64,
    note: Option<&'static str>,
}

impl GeneratorSkillCheckRuntime {
    pub(super) fn update(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: ViolenceDistrictWorldSettings,
        in_generator_range: bool,
        action_context: Option<Action>,
        auto_wiggle: bool,
        input_allowed: bool,
        now: Instant,
    ) -> Result<(), Failure> {
        let enabled = settings.auto_generator
            || settings.auto_skill_check
            || settings.auto_heal_skill_check
            || auto_wiggle;
        if !enabled {
            self.reset();
            return Ok(());
        }
        if !input_allowed {
            self.engine.pause();
            self.note = Some("Paused: game input is not focused or another action owns it");
            return Ok(());
        }
        self.note
            .get_or_insert("Waiting for the current survivor and skill-check prompt");
        let Some(local) = host.local_snapshot() else {
            self.engine.pause();
            self.note = Some("Waiting for the current survivor and skill-check prompt");
            return Ok(());
        };
        let identity = (local.key, local.character_address);
        if self.identity != Some(identity) {
            self.engine.reset();
            self.last_observed = None;
            self.identity = Some(identity);
            self.note = Some("Waiting for the current survivor and skill-check prompt");
        }
        let now_ms = crate::shared::time::unix_ms();
        let observed_context = action_context;
        let action_context = observed_context.or_else(|| state_context(local.life_state));
        let state_action = state_action(action_context, local.life_state);
        if let Err(reason) = check_context(observed_context, state_action, &local, now_ms) {
            self.engine.pause();
            self.note = Some(reason);
            return Ok(());
        }
        if self
            .observer
            .as_ref()
            .is_some_and(GeneratorSkillCheckObserver::stopped)
        {
            self.observer = None;
            self.last_observed = None;
            self.engine.reset();
        }
        if self.observer.is_none() {
            self.observer = Some(
                host.clone_reader()
                    .and_then(GeneratorSkillCheckObserver::spawn)
                    .map_err(|error| {
                        self.engine.pause();
                        Failure::Observation(error.into())
                    })?,
            );
        }
        let observation = self
            .observer
            .as_ref()
            .and_then(|observer| observer.refresh(local.key, local.character_address));
        // the control tick can predate a completed worker sample.
        let Some((observation, sample_age_us)) =
            self.accept_sample(observation, Instant::now().max(now))
        else {
            return Ok(());
        };
        let local_is_survivor = check_context(
            observed_context,
            state_action,
            &local,
            crate::shared::time::unix_ms(),
        )
        .is_ok();
        let context_allowed =
            context_allowed(settings, in_generator_range, action_context, auto_wiggle);
        let decision = self.engine.update(GeneratorSkillCheckFrame {
            active: observation.active,
            enabled,
            generation: observation.generation,
            goal_degrees: observation.goal_degrees,
            in_generator_range: context_allowed,
            input_allowed,
            line_degrees: observation.line_degrees,
            local_is_survivor,
            mapped: observation.mapped,
            perfect_skill_check: settings.perfect_skill_check,
            sample_age_us,
            sample_us: observation.sample_us,
            skill_check_delay_ms: settings.skill_check_delay_ms,
        });
        self.note = Some(self.check_note(observation, local_is_survivor, context_allowed));
        if decision == GeneratorSkillCheckDecision::Fire {
            match host.press_key(__KEY, __KEY_HOLD_MS) {
                Ok(true) => {
                    self.engine.commit(observation.generation);
                    self.note = Some("Space submitted; the skill-check result is unconfirmed");
                }
                Ok(false) => {
                    self.engine.cancel();
                    self.note =
                        Some("Input rejected or Space is already held; this check is cancelled");
                }
                Err(error) => {
                    self.engine.cancel();
                    self.note = Some("Input submission failed; this skill check is cancelled");
                    return Err(Failure::Input(error));
                }
            }
        }
        Ok(())
    }

    fn accept_sample(
        &mut self,
        observation: Option<GeneratorSkillCheckObservation>,
        now: Instant,
    ) -> Option<(GeneratorSkillCheckObservation, u64)> {
        let Some(observation) = observation else {
            if self
                .last_observed
                .is_none_or(|last| sample_age(last, now, self.last_read_span_us).is_none())
            {
                self.engine.pause();
                self.note = Some("Waiting for a fresh skill-check sample");
            }
            return None;
        };
        if self
            .last_observed
            .is_some_and(|last| sample_age(last, now, self.last_read_span_us).is_none())
        {
            self.engine.pause();
            self.note = Some("Waiting for a fresh skill-check sample");
        }
        let age = observation
            .observed_at
            .and_then(|at| sample_age(at, now, observation.read_span_us));
        let Some(age) = age else {
            self.engine.pause();
            self.note = Some("Waiting for a fresh skill-check sample");
            return None;
        };
        self.last_observed = observation.observed_at;
        self.last_read_span_us = observation.read_span_us;
        Some((observation, age))
    }

    pub(crate) fn reset(&mut self) {
        self.engine.reset();
        self.observer = None;
        self.identity = None;
        self.last_observed = None;
        self.last_read_span_us = 0;
        self.note = None;
    }

    pub(super) fn note(&self) -> Option<&'static str> {
        self.note
    }

    fn check_note(
        &self,
        observation: GeneratorSkillCheckObservation,
        local_is_survivor: bool,
        context_allowed: bool,
    ) -> &'static str {
        if !local_is_survivor {
            return "Waiting for the current survivor state";
        }
        if !observation.active {
            return "Waiting for a visible skill check";
        }
        if !observation.mapped {
            return "Waiting for readable skill-check geometry";
        }
        match self.engine.status(observation.generation) {
            Some(GeneratorSkillCheckStatus::Submitted) => {
                "Space submitted; the skill-check result is unconfirmed"
            }
            Some(GeneratorSkillCheckStatus::Cancelled) => {
                "This skill check was cancelled; waiting for the next check"
            }
            None if !context_allowed => "Waiting for an enabled action context and range",
            None => "Tracking the candidate skill-check window",
        }
    }
}

fn sample_age(observed_at: Instant, now: Instant, read_span_us: u64) -> Option<u64> {
    let age = now
        .checked_duration_since(observed_at)?
        .checked_add(Duration::from_micros(read_span_us))?;
    (age <= __SAMPLE_MAX_AGE).then(|| age.as_micros() as u64)
}

fn prompt_allowed(settings: ViolenceDistrictWorldSettings, in_generator_range: bool) -> bool {
    settings.auto_skill_check || (settings.auto_generator && in_generator_range)
}

fn state_action(context: Option<Action>, life_state: PlayerLifeState) -> Action {
    match context {
        Some(Action::Heal) if life_state == PlayerLifeState::Downed => Action::SelfHeal,
        Some(Action::Heal) => Action::Heal,
        Some(Action::SelfHeal) => Action::SelfHeal,
        Some(Action::SelfRescue) => Action::SelfRescue,
        Some(Action::Wiggle) => Action::Wiggle,
        _ => Action::Repair,
    }
}

fn state_context(life_state: PlayerLifeState) -> Option<Action> {
    match life_state {
        PlayerLifeState::Downed => Some(Action::SelfHeal),
        PlayerLifeState::Hooked => Some(Action::SelfRescue),
        PlayerLifeState::Carried => Some(Action::Wiggle),
        _ => None,
    }
}

fn check_context(
    observed_context: Option<Action>,
    state_action: Action,
    local: &crate::services::players::PlayerSnapshot,
    now_ms: u64,
) -> Result<(), &'static str> {
    match observed_context {
        Some(action) => action.check_prompt(local, now_ms),
        None => state_action.check_local(local, now_ms),
    }
}

fn context_allowed(
    settings: ViolenceDistrictWorldSettings,
    in_generator_range: bool,
    context: Option<Action>,
    auto_wiggle: bool,
) -> bool {
    if settings.auto_skill_check {
        return true;
    }
    match context {
        Some(Action::Repair) => settings.auto_generator,
        Some(Action::Heal | Action::SelfHeal) => settings.auto_heal_skill_check,
        Some(Action::Wiggle) => auto_wiggle,
        None => prompt_allowed(settings, in_generator_range),
        _ => false,
    }
}

#[cfg(test)]
#[path = "__generator_skill_check_runtime_tests.rs"]
mod tests;
