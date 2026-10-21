use super::*;

mod update;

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

    pub(crate) fn consume_return(&mut self) {

        if self.trigger_phase == DribbleTriggerPhase::ReturnReady {
            self.clear_trigger();
        }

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
                Some("dribble" | "infinity" | "forcefield" | "singularity" | "slashesoffury" | "fracture")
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

    Vec3 { x: value.x * scale, y: value.y * scale, z: value.z * scale }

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
