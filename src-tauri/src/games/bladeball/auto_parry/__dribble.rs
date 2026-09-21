use super::*;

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
            "ragingdeflection" | "ragingdeflect" | "calmingdeflection" | "rapture"
            | "ninjadash" | "telekinesis" | "aerodynamicslash" | "flashcounter"
            | "dragonspirit" | "bunnyleap" | "slashofduality" | "fracture" => Self::SelfDeflect,
            "dribble" | "infinity" | "forcefield" | "singularity" | "slashesoffury" => {
                Self::BallControl
            }
            "" => Self::Unknown,
            "dash" | "invisibility" | "superjump" | "platform" | "quadjump" | "luck"
            | "thunderdash" | "shadowstep" | "freeze" | "windcloak" | "blink" | "reaper"
            | "martyrdom" | "scopophobia" | "misfortune" | "swap" | "pull" | "goldenball"
            | "phasebypass" | "phantom" | "force" | "waypoint" | "deathslash" | "titan"
            | "qicharge" | "pulse" | "chieftainstotem" | "absoluteconfidence" | "guardianangel"
            | "tact" | "bounty" | "hellhook" => Self::Passthrough,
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

const __ABILITY_PRESS_BUFFER: Duration = Duration::from_millis(350);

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
    pub(crate) fn observe(
        &mut self,
        input_allowed: bool,
        key_down: bool,
        ability_name: Option<&str>,
        now: Instant,
    ) {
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
        if !self
            .pending
            .as_ref()
            .is_some_and(|pending| Some(&pending.ability_name) == expected.as_ref())
        {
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
            now.checked_duration_since(pending.observed_at)
                .is_none_or(|elapsed| elapsed > __ABILITY_PRESS_BUFFER)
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
        telemetry.dribble_active = self.hold_parry
            && self
                .ability_name
                .as_deref()
                .is_some_and(|name| name.eq_ignore_ascii_case("dribble"));
        telemetry.dribble_actor_association =
            if self.ability_evidence != DribbleAbilityEvidence::Unknown {
                "local_ability".to_string()
            } else {
                "unknown".to_string()
            };
    }
}

#[derive(Clone, Copy, Debug)]
struct StoredObservation {
    observed_at: Instant,
    ball_position: Vec3,
    local_position: Vec3,
    target_hash: Option<u64>,
}

#[derive(Debug, Default)]
pub(crate) struct DribbleReducer {
    scope: Option<DribbleScope>,
    last: Option<StoredObservation>,
    phase: DribbleMotionPhase,
    observed_sequence: u64,
    observation_revision: u64,
    trigger_phase: DribbleTriggerPhase,
    trigger_started_at: Option<Instant>,
    trigger_outbound_seen: bool,
    ability_key_down: bool,
    ability_active: bool,
    ability_state_known: bool,
    ability_name: Option<String>,
    ability_key: Option<String>,
    ability_policy: AbilityTakeoverPolicy,
    support_mode: DribbleSupportMode,
}

impl DribbleReducer {
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn update(
        &mut self,
        observation: DribbleObservation<'_>,
        config: DribbleConfig,
    ) -> DribbleAssessment {
        self.observed_sequence = self.observed_sequence.wrapping_add(1).max(1);
        let previous_scope = self.scope;
        let scope_changed = previous_scope != Some(observation.scope);
        let character_changed =
            previous_scope.is_none_or(|scope| scope.local_model != observation.scope.local_model);
        let mode_changed = self.support_mode != config.support_mode;
        if character_changed || mode_changed {
            self.scope = Some(observation.scope);
            self.last = None;
            self.phase = DribbleMotionPhase::Unknown;
            self.observation_revision = 0;
            self.clear_trigger();
            self.ability_key_down = false;
            self.ability_active = false;
            self.ability_state_known = false;
            self.support_mode = config.support_mode;
        } else if scope_changed {
            self.scope = Some(observation.scope);
            self.last = None;
            self.phase = DribbleMotionPhase::Unknown;
            self.observation_revision = 0;
        }

        let ability_name = observation
            .ability_name
            .map(str::trim)
            .filter(|value| !value.is_empty());
        if self.ability_name.as_deref() != ability_name {
            self.clear_trigger();
            self.ability_name = ability_name.map(str::to_string);
            self.ability_key = ability_name.map(normalize_ability_name);
            self.ability_policy = AbilityTakeoverPolicy::from_name(ability_name);
        }

        if self.trigger_phase == DribbleTriggerPhase::ReturnReady {
            self.clear_trigger();
        }
        let key_pressed = observation.ability_key_down && !self.ability_key_down;
        let ability_started = self.ability_state_known
            && observation.ability_state_known
            && observation.ability_active
            && !self.ability_active;
        let ability_ready_again = self.ability_state_known
            && observation.ability_state_known
            && !observation.ability_active
            && self.ability_active;
        self.ability_key_down = observation.ability_key_down;
        self.ability_active = observation.ability_active;
        self.ability_state_known = observation.ability_state_known;

        if config.support_mode == DribbleSupportMode::Disabled {
            self.scope = Some(observation.scope);
            self.last = None;
            self.phase = DribbleMotionPhase::Unknown;
            self.clear_trigger();
            return self.assessment(
                observation.scope.ball_generation,
                config.support_mode,
                DribbleRecommendation::NoOpinion,
                "disabled",
                None,
                None,
                None,
                observation.partial_read,
                observation.discontinuity,
            );
        }

        let watches = self.ability_policy.watches();
        let hold_limit = match self.ability_policy {
            AbilityTakeoverPolicy::Adaptive => config.ball_control_hold_limit,
            AbilityTakeoverPolicy::SelfDeflect => config.self_deflect_hold_limit,
            AbilityTakeoverPolicy::BallControl => config.ball_control_hold_limit,
            _ => Duration::ZERO,
        };
        if self.trigger_phase == DribbleTriggerPhase::Holding
            && self.trigger_started_at.is_some_and(|started| {
                observation
                    .observed_at
                    .checked_duration_since(started)
                    .is_some_and(|elapsed| elapsed > hold_limit)
            })
        {
            self.clear_trigger();
        }
        if self.trigger_phase == DribbleTriggerPhase::Observing
            && self.trigger_started_at.is_some_and(|started| {
                observation
                    .observed_at
                    .checked_duration_since(started)
                    .is_none_or(|elapsed| elapsed > config.adaptive_confirmation_window)
            })
        {
            self.clear_trigger();
        }

        if config.support_mode != DribbleSupportMode::HeuristicOnly
            || !observation.input_allowed
            || !watches
            || !observation.ability_state_known
            || ability_ready_again
            || (self.trigger_phase != DribbleTriggerPhase::Idle
                && !observation.local_target
                && !self.keeps_target_handoff())
        {
            self.clear_trigger();
        } else if ability_started && (observation.local_target || self.keeps_target_handoff()) {
            if self.ability_policy == AbilityTakeoverPolicy::Adaptive {
                self.observe_trigger(observation.observed_at);
            } else {
                self.confirm_trigger(observation.observed_at);
                self.trigger_outbound_seen = !observation.local_target;
            }
        } else if key_pressed
            && observation.ability_ready
            && (observation.local_target || self.keeps_target_handoff())
        {
            self.trigger_started_at = Some(observation.observed_at);
            self.trigger_outbound_seen = !observation.local_target;
            self.trigger_phase = if self.ability_policy == AbilityTakeoverPolicy::Adaptive {
                DribbleTriggerPhase::Observing
            } else if observation.ability_active || self.confirms_on_ready_press() {
                DribbleTriggerPhase::Holding
            } else {
                DribbleTriggerPhase::Pending
            };
        } else if self.trigger_phase == DribbleTriggerPhase::Pending {
            if observation.ability_active {
                self.confirm_trigger(observation.observed_at);
            } else if self.trigger_started_at.is_some_and(|started| {
                observation
                    .observed_at
                    .checked_duration_since(started)
                    .is_some_and(|elapsed| elapsed > config.trigger_confirmation_window)
            }) {
                self.clear_trigger();
            }
        }

        let target_hash = observation
            .target
            .filter(|value| !value.is_empty())
            .map(target_hash);
        let stored = StoredObservation {
            observed_at: observation.observed_at,
            ball_position: observation.ball_position,
            local_position: observation.local_position,
            target_hash,
        };
        let invalid = !observation.snapshot_consistent
            || observation.partial_read
            || observation.discontinuity
            || !finite_vec(observation.ball_position)
            || !finite_vec(observation.local_position)
            || observation
                .measured_velocity
                .is_some_and(|value| !finite_vec(value));
        if invalid {
            self.phase = DribbleMotionPhase::Unknown;
            self.last = None;
            self.observation_revision = self.observation_revision.wrapping_add(1).max(1);
            return self.assessment(
                observation.scope.ball_generation,
                config.support_mode,
                DribbleRecommendation::InvalidateStalePrediction,
                "partial_or_discontinuous",
                None,
                None,
                None,
                observation.partial_read,
                observation.discontinuity,
            );
        }

        let Some(previous) = self.last.replace(stored) else {
            self.observation_revision = self.observation_revision.wrapping_add(1).max(1);
            return self.assessment(
                observation.scope.ball_generation,
                config.support_mode,
                DribbleRecommendation::NoOpinion,
                "first_observation",
                None,
                None,
                None,
                false,
                false,
            );
        };
        let Some(elapsed) = observation
            .observed_at
            .checked_duration_since(previous.observed_at)
        else {
            self.phase = DribbleMotionPhase::Unknown;
            self.last = Some(previous);
            return self.assessment(
                observation.scope.ball_generation,
                config.support_mode,
                DribbleRecommendation::InvalidateStalePrediction,
                "clock_reversed",
                None,
                None,
                None,
                false,
                true,
            );
        };
        if elapsed.is_zero() || elapsed > config.maximum_gap {
            self.phase = DribbleMotionPhase::Unknown;
            self.observation_revision = self.observation_revision.wrapping_add(1).max(1);
            return self.assessment(
                observation.scope.ball_generation,
                config.support_mode,
                DribbleRecommendation::InvalidateStalePrediction,
                "sampling_gap",
                None,
                None,
                None,
                false,
                true,
            );
        }

        let ball_delta = vec_sub(observation.ball_position, previous.ball_position);
        let local_delta = vec_sub(observation.local_position, previous.local_position);
        let relative_delta = vec_sub(ball_delta, local_delta);
        let target_changed = previous.target_hash != target_hash;
        let seconds = elapsed.as_secs_f32();
        let position_velocity = vec_scale(ball_delta, 1.0 / seconds);
        let local_velocity = vec_scale(local_delta, 1.0 / seconds);
        let relative_velocity = vec_scale(relative_delta, 1.0 / seconds);
        let relative = vec_sub(observation.ball_position, observation.local_position);
        let previous_relative = vec_sub(previous.ball_position, previous.local_position);
        let position_speed = vec_length(position_velocity);
        let measured_speed = observation
            .measured_velocity
            .map(vec_length)
            .unwrap_or(position_speed);
        let adaptive_capture = self.trigger_phase == DribbleTriggerPhase::Observing
            && self.ability_policy == AbilityTakeoverPolicy::Adaptive
            && observation.ability_active
            && observation.local_target
            && vec_length(relative) <= config.adaptive_capture_distance
            && measured_speed <= config.adaptive_capture_speed
            && position_speed <= config.adaptive_capture_speed;
        if adaptive_capture {
            self.confirm_trigger(observation.observed_at);
        }
        if vec_length(ball_delta) < config.minimum_displacement
            && vec_length(relative_delta) < config.minimum_displacement
            && !target_changed
        {
            self.last = Some(previous);
            return self.assessment(
                observation.scope.ball_generation,
                config.support_mode,
                DribbleRecommendation::NoOpinion,
                "repeated_sample",
                None,
                None,
                None,
                false,
                false,
            );
        }

        self.observation_revision = self.observation_revision.wrapping_add(1).max(1);
        let distance_delta = vec_length(relative) - vec_length(previous_relative);
        let closing_speed = radial_closing(relative, relative_velocity);
        let previous_phase = self.phase;
        self.phase = if distance_delta > config.minimum_displacement {
            DribbleMotionPhase::OutboundCandidate
        } else if distance_delta < -config.minimum_displacement
            && previous_phase == DribbleMotionPhase::OutboundCandidate
        {
            DribbleMotionPhase::ReturningCandidate
        } else if observation.local_target
            && distance_delta < -config.minimum_displacement
            && closing_speed >= config.minimum_closing_speed
        {
            DribbleMotionPhase::LocalThreatCandidate
        } else {
            DribbleMotionPhase::Ordinary
        };
        if self.trigger_phase == DribbleTriggerPhase::Observing
            && self.ability_policy == AbilityTakeoverPolicy::Adaptive
            && observation.ability_active
            && (self.phase == DribbleMotionPhase::OutboundCandidate
                || (target_changed && !observation.local_target))
        {
            self.confirm_trigger(observation.observed_at);
            self.trigger_outbound_seen = true;
        }
        if self.trigger_phase == DribbleTriggerPhase::Holding {
            if self.phase == DribbleMotionPhase::OutboundCandidate {
                self.trigger_outbound_seen = true;
            } else if self.releases_on_return()
                && observation.local_target
                && self.trigger_outbound_seen
                && matches!(
                    self.phase,
                    DribbleMotionPhase::ReturningCandidate
                        | DribbleMotionPhase::LocalThreatCandidate
                )
            {
                self.trigger_phase = DribbleTriggerPhase::ReturnReady;
            } else if self.ability_policy == AbilityTakeoverPolicy::SelfDeflect
                && ((self.phase == DribbleMotionPhase::ReturningCandidate
                    && self.trigger_outbound_seen)
                    || self.phase == DribbleMotionPhase::LocalThreatCandidate)
            {
                self.trigger_phase = DribbleTriggerPhase::ReturnReady;
            }
        }
        let (recommendation, reason_code) = if target_changed {
            (
                DribbleRecommendation::InvalidateStalePrediction,
                "target_changed",
            )
        } else if self.phase == DribbleMotionPhase::ReturningCandidate {
            (
                DribbleRecommendation::ReevaluateNow,
                "relative_return_observed",
            )
        } else if self.phase == DribbleMotionPhase::LocalThreatCandidate {
            (
                DribbleRecommendation::ReevaluateNow,
                "local_threat_observed",
            )
        } else {
            (DribbleRecommendation::NoOpinion, "motion_observed")
        };
        self.assessment(
            observation.scope.ball_generation,
            config.support_mode,
            recommendation,
            reason_code,
            Some(position_velocity),
            Some(local_velocity),
            Some(elapsed.as_secs_f32() * 1_000.0),
            false,
            false,
        )
    }

    fn confirm_trigger(&mut self, observed_at: Instant) {
        self.trigger_phase = DribbleTriggerPhase::Holding;
        self.trigger_started_at = Some(observed_at);
        self.trigger_outbound_seen = false;
    }

    fn observe_trigger(&mut self, observed_at: Instant) {
        if self.trigger_phase == DribbleTriggerPhase::Idle {
            self.trigger_started_at = Some(observed_at);
        }
        self.trigger_phase = DribbleTriggerPhase::Observing;
    }

    fn clear_trigger(&mut self) {
        self.trigger_phase = DribbleTriggerPhase::Idle;
        self.trigger_started_at = None;
        self.trigger_outbound_seen = false;
    }

    fn confirms_on_ready_press(&self) -> bool {
        matches!(
            self.ability_key.as_deref(),
            Some("dribble" | "infinity" | "forcefield" | "singularity")
        )
    }

    fn keeps_target_handoff(&self) -> bool {
        self.ability_policy == AbilityTakeoverPolicy::Adaptive
            || matches!(
                self.ability_key.as_deref(),
                Some("dribble" | "infinity" | "forcefield" | "singularity" | "slashesoffury")
            )
    }

    fn releases_on_return(&self) -> bool {
        self.ability_policy == AbilityTakeoverPolicy::Adaptive
            || matches!(
                self.ability_key.as_deref(),
                Some("dribble" | "slashesoffury")
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn assessment(
        &self,
        ball_generation: u64,
        support_mode: DribbleSupportMode,
        recommendation: DribbleRecommendation,
        reason_code: &'static str,
        position_velocity: Option<Vec3>,
        local_velocity: Option<Vec3>,
        sampling_interval_ms: Option<f32>,
        partial_read: bool,
        gap: bool,
    ) -> DribbleAssessment {
        let (ability_evidence, recommendation, reason_code) = match self.trigger_phase {
            DribbleTriggerPhase::Observing => (
                DribbleAbilityEvidence::Suspected,
                DribbleRecommendation::NoOpinion,
                "ability_effect_pending",
            ),
            DribbleTriggerPhase::Pending => (
                DribbleAbilityEvidence::Suspected,
                DribbleRecommendation::DeferCurrentCandidate,
                "ability_trigger_pending",
            ),
            DribbleTriggerPhase::Holding => (
                DribbleAbilityEvidence::Suspected,
                DribbleRecommendation::DeferCurrentCandidate,
                if self.trigger_outbound_seen {
                    "ability_outbound_observed"
                } else {
                    "ability_trigger_confirmed"
                },
            ),
            DribbleTriggerPhase::ReturnReady => (
                DribbleAbilityEvidence::Suspected,
                DribbleRecommendation::ReevaluateNow,
                "ability_return_observed",
            ),
            DribbleTriggerPhase::Idle => {
                (DribbleAbilityEvidence::Unknown, recommendation, reason_code)
            }
        };
        DribbleAssessment {
            observed_sequence: self.observed_sequence,
            observation_revision: self.observation_revision,
            ball_generation,
            support_mode,
            ability_evidence,
            motion_phase: self.phase,
            recommendation,
            reason_code,
            position_velocity,
            local_velocity,
            sampling_interval_ms,
            partial_read,
            gap,
            hold_parry: matches!(
                self.trigger_phase,
                DribbleTriggerPhase::Pending | DribbleTriggerPhase::Holding
            ),
            return_ready: self.trigger_phase == DribbleTriggerPhase::ReturnReady,
            ability_name: self.ability_name.clone(),
            ability_policy: self.ability_policy,
        }
    }
}

fn normalize_ability_name(name: &str) -> String {
    name.chars()
        .filter(|value| value.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn target_hash(value: &str) -> u64 {
    value
        .as_bytes()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
        })
}

fn finite_vec(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

fn vec_sub(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }
}

fn vec_scale(value: Vec3, scale: f32) -> Vec3 {
    Vec3 {
        x: value.x * scale,
        y: value.y * scale,
        z: value.z * scale,
    }
}

fn vec_length(value: Vec3) -> f32 {
    (value.x * value.x + value.y * value.y + value.z * value.z).sqrt()
}

fn radial_closing(relative: Vec3, velocity: Vec3) -> f32 {
    let distance = vec_length(relative);
    if !distance.is_finite() || distance <= f32::EPSILON {
        return 0.0;
    }
    -(relative.x * velocity.x + relative.y * velocity.y + relative.z * velocity.z) / distance
}
