#![allow(non_upper_case_globals)]

use super::*;

mod reducer;
pub(crate) use reducer::DribbleReducer;

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/auto_parry/dribble/inline_fracture_tests.rs"]
mod fracture_tests;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DribbleSupportMode {
    Disabled,
    #[default]
    Shadow,
    HeuristicOnly,
    ValidatedBinding,
}

impl DribbleSupportMode {
    pub(crate) fn as_str(self) -> &'static str {

        match self {

            Self::Disabled => "disabled",
            Self::Shadow => "shadow",
            Self::HeuristicOnly => "heuristic_only",
            Self::ValidatedBinding => "validated_binding",

        }

    }
}

impl From<DribbleMode> for DribbleSupportMode {
    fn from(value: DribbleMode) -> Self {

        match value {

            DribbleMode::Disabled => Self::Disabled,
            DribbleMode::Shadow => Self::Shadow,
            DribbleMode::HeuristicOnly => Self::HeuristicOnly,
            DribbleMode::ValidatedBinding => Self::ValidatedBinding,

        }

    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AbilityTakeoverPolicy {
    #[default]
    Unknown,
    Passthrough,
    Adaptive,
    SelfDeflect,
    BallControl,
}

impl AbilityTakeoverPolicy {
    pub(crate) fn from_name(name: Option<&str>) -> Self {

        let Some(name) = name else {
            return Self::Unknown;
        };
        let normalized = normalize_ability_name(name);

        match normalized.as_str() {

            "ragingdeflection" | "ragingdeflect" | "calmingdeflection" | "rapture" | "ninjadash" | "telekinesis"
            | "aerodynamicslash" | "flashcounter" | "dragonspirit" | "bunnyleap" | "slashofduality" | "fracture" => Self::SelfDeflect,
            "dribble" | "infinity" | "forcefield" | "singularity" | "slashesoffury" => {
                Self::BallControl
            }
            "" => Self::Unknown,
            "dash" | "invisibility" | "superjump" | "platform" | "quadjump" | "luck" | "thunderdash" | "shadowstep"
            | "freeze" | "windcloak" | "blink" | "reaper" | "martyrdom" | "scopophobia" | "misfortune" | "swap"
            | "pull" | "goldenball" | "phasebypass" | "phantom" | "force" | "waypoint" | "deathslash" | "titan"
            | "qicharge" | "pulse" | "chieftainstotem" | "absoluteconfidence" | "guardianangel" | "tact" | "bounty"
            | "hellhook" => Self::Passthrough,
            _ => Self::Adaptive,

        }

    }

    fn as_str(self) -> &'static str {

        match self {

            Self::Unknown => "unknown",
            Self::Passthrough => "passthrough",
            Self::Adaptive => "adaptive",
            Self::SelfDeflect => "self_deflect",
            Self::BallControl => "ball_control",

        }

    }

    fn watches(self) -> bool {

        matches!(self, Self::Adaptive | Self::SelfDeflect | Self::BallControl)

    }
}

const ability_press_buffer: Duration = Duration::from_millis(350);

#[derive(Clone, Debug)]
struct BufferedAbilityPress {
    observed_at: Instant,
    ability_name: String,
}

#[derive(Debug, Default)]
pub(crate) struct AbilityPressLatch {
    key_down: bool,
    pending: Option<BufferedAbilityPress>,
}

impl AbilityPressLatch {
    pub(crate) fn observe(&mut self, input_allowed: bool, key_down: bool, ability_name: Option<&str>, now: Instant) {

        if !input_allowed {

            self.reset();
            return;

        }

        self.expire(now);
        let pressed = key_down && !self.key_down;
        self.key_down = key_down;
        if !pressed || !AbilityTakeoverPolicy::from_name(ability_name).watches() {
            return;
        }

        let Some(ability_name) = ability_name else {
            return;
        };
        self.pending = Some(BufferedAbilityPress {
            observed_at: now,
            ability_name: normalize_ability_name(ability_name),
        });

    }

    pub(crate) fn take(&mut self, ability_name: Option<&str>, now: Instant) -> bool {

        self.expire(now);
        let expected = ability_name.map(normalize_ability_name);
        if !self.pending.as_ref().is_some_and(|pending| Some(&pending.ability_name) == expected.as_ref()) {
            return false;
        }

        self.pending.take();
        true

    }

    pub(crate) fn reset(&mut self) {

        *self = Self::default();

    }

    fn expire(&mut self, now: Instant) {

        if self.pending.as_ref().is_some_and(|pending| {
            now.checked_duration_since(pending.observed_at).is_none_or(|elapsed| elapsed > ability_press_buffer)
        }) {
            self.pending = None;
        }

    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DribbleAbilityEvidence {
    #[default]
    Unknown,
    Suspected,
    Confirmed,
}

impl DribbleAbilityEvidence {
    fn as_str(self) -> &'static str {

        match self {

            Self::Unknown => "unknown",
            Self::Suspected => "suspected",
            Self::Confirmed => "confirmed",

        }

    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DribbleMotionPhase {
    #[default]
    Unknown,
    Ordinary,
    OutboundCandidate,
    ReturningCandidate,
    LocalThreatCandidate,
}

impl DribbleMotionPhase {
    fn as_str(self) -> &'static str {

        match self {

            Self::Unknown => "unknown",
            Self::Ordinary => "ordinary",
            Self::OutboundCandidate => "outbound_candidate",
            Self::ReturningCandidate => "returning_candidate",
            Self::LocalThreatCandidate => "local_threat_candidate",

        }

    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DribbleRecommendation {
    #[default]
    NoOpinion,
    InvalidateStalePrediction,
    ReevaluateNow,
    DeferCurrentCandidate,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DribbleTriggerPhase {
    #[default]
    Idle,
    Observing,
    Pending,
    Holding,
    ReturnReady,
}

impl DribbleRecommendation {
    fn as_str(self) -> &'static str {

        match self {

            Self::NoOpinion => "no_opinion",
            Self::InvalidateStalePrediction => "invalidate_stale_prediction",
            Self::ReevaluateNow => "reevaluate_now",
            Self::DeferCurrentCandidate => "defer_current_candidate",

        }

    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DribbleScope {
    pub(crate) local_model: usize,
    pub(crate) ball_address: usize,
    pub(crate) ball_generation: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DribbleObservation<'a> {
    pub(crate) scope: DribbleScope,
    pub(crate) observed_at: Instant,
    pub(crate) ball_position: Vec3,
    pub(crate) measured_velocity: Option<Vec3>,
    pub(crate) local_position: Vec3,
    pub(crate) target: Option<&'a str>,
    pub(crate) local_target: bool,
    pub(crate) snapshot_consistent: bool,
    pub(crate) partial_read: bool,
    pub(crate) discontinuity: bool,
    pub(crate) input_allowed: bool,
    pub(crate) ability_key_down: bool,
    pub(crate) ability_state_known: bool,
    pub(crate) ability_ready: bool,
    pub(crate) ability_active: bool,
    pub(crate) ability_name: Option<&'a str>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DribbleConfig {
    pub(crate) support_mode: DribbleSupportMode,
    pub(crate) minimum_displacement: f32,
    pub(crate) minimum_closing_speed: f32,
    pub(crate) maximum_gap: Duration,
    pub(crate) trigger_confirmation_window: Duration,
    pub(crate) adaptive_confirmation_window: Duration,
    pub(crate) adaptive_capture_distance: f32,
    pub(crate) adaptive_capture_speed: f32,
    pub(crate) self_deflect_hold_limit: Duration,
    pub(crate) ball_control_hold_limit: Duration,
}

impl Default for DribbleConfig {
    fn default() -> Self {

        Self {
            support_mode: DribbleSupportMode::Shadow,
            minimum_displacement: 0.05,
            minimum_closing_speed: 5.0,
            maximum_gap: Duration::from_millis(120),
            trigger_confirmation_window: Duration::from_millis(180),
            adaptive_confirmation_window: Duration::from_millis(800),
            adaptive_capture_distance: 18.0,
            adaptive_capture_speed: 4.0,
            self_deflect_hold_limit: Duration::from_secs(3),
            ball_control_hold_limit: Duration::from_secs(10),
        }

    }
}

#[derive(Clone, Debug)]
pub(crate) struct DribbleAssessment {
    pub(crate) observed_sequence: u64,
    pub(crate) observation_revision: u64,
    pub(crate) ball_generation: u64,
    pub(crate) support_mode: DribbleSupportMode,
    pub(crate) ability_evidence: DribbleAbilityEvidence,
    pub(crate) motion_phase: DribbleMotionPhase,
    pub(crate) recommendation: DribbleRecommendation,
    pub(crate) reason_code: &'static str,
    pub(crate) position_velocity: Option<Vec3>,
    pub(crate) local_velocity: Option<Vec3>,
    pub(crate) sampling_interval_ms: Option<f32>,
    pub(crate) partial_read: bool,
    pub(crate) gap: bool,
    pub(crate) hold_parry: bool,
    pub(crate) return_ready: bool,
    pub(crate) ability_name: Option<String>,
    pub(crate) ability_policy: AbilityTakeoverPolicy,
}

impl DribbleAssessment {
    pub(crate) fn apply(&self, telemetry: &mut BallTelemetryDto) {

        telemetry.ability_takeover_active = self.hold_parry;
        telemetry.ability_takeover_name = self.ability_name.clone();
        telemetry.ability_takeover_policy = self.ability_policy.as_str().to_string();
        telemetry.ability_takeover_reason = self.reason_code.to_string();
        telemetry.dribble_observed_sequence = self.observed_sequence;
        telemetry.dribble_observation_revision = self.observation_revision;
        telemetry.dribble_ball_generation = self.ball_generation;
        telemetry.dribble_support_mode = self.support_mode.as_str().to_string();
        telemetry.dribble_ability_evidence = self.ability_evidence.as_str().to_string();
        telemetry.dribble_motion_phase = self.motion_phase.as_str().to_string();
        telemetry.dribble_actor_association = "unknown".to_string();
        telemetry.dribble_recommendation = self.recommendation.as_str().to_string();
        telemetry.dribble_reason = self.reason_code.to_string();
        telemetry.dribble_position_velocity = self.position_velocity;
        telemetry.dribble_local_velocity = self.local_velocity;
        telemetry.dribble_sampling_interval_ms = self.sampling_interval_ms;
        telemetry.dribble_partial_read = self.partial_read;
        telemetry.dribble_gap = self.gap;
        telemetry.dribble_active =
            self.hold_parry && self.ability_name.as_deref().is_some_and(|name| name.eq_ignore_ascii_case("dribble"));
        telemetry.dribble_actor_association = if self.ability_evidence != DribbleAbilityEvidence::Unknown {
            "local_ability".to_string()
        } else {
            "unknown".to_string()
        };

    }
}

fn normalize_ability_name(name: &str) -> String {

    name.chars().filter(|value| value.is_ascii_alphanumeric()).flat_map(char::to_lowercase).collect()

}
