use super::*;

mod decision;
mod prediction;
mod window;

#[cfg(test)]
use decision::confirmed_curve_deadline;
#[cfg(test)]
use prediction::curved_contact_time;

pub(super) struct EstimateTickContext<'a> {
    pub(super) telemetry: BallTelemetryDto,
    pub(super) ball: &'a BallState,
    pub(super) player: &'a PlayerState,
    pub(super) estimate: MotionEstimate,
    pub(super) command_relative: Vec3,
    pub(super) command_projected: bool,
    pub(super) current_distance: f32,
    pub(super) source_distance_multiplier: f32,
    pub(super) settings: &'a AutoParrySettings,
    pub(super) activity: FeatureActivity,
    pub(super) now: Instant,
    pub(super) ping_ms: Option<f32>,
    pub(super) game_fps: Option<f32>,
    pub(super) contact_ready: bool,
    pub(super) source_curve: CurveResult,
    pub(super) source_ready: bool,
    pub(super) source_inbound: bool,
    pub(super) source_trigger_distance: f32,
    pub(super) contact_radius: f32,
    pub(super) command_speed: f32,
}

struct ContactPrediction {
    time_to_impact: Option<f32>,
    inside: bool,
    hard_distance: f32,
}

struct EstimatePrediction {
    relative_command_velocity: Option<Vec3>,
    command_closing: f32,
    lag_ball_compensated: bool,
    target_speed: Option<f32>,
    lead_speed: f32,
    responsive_bonus: f32,
    required_lead: f32,
    command_required_lead: f32,
    geometry: CollisionGeometry,
    prediction: ContactPrediction,
    targeted_tti: Option<f32>,
    measured_return_tti: Option<f32>,
    command_tti: Option<f32>,
    curved_contact_tti: Option<f32>,
    conservative_tti: Option<f32>,
    clash_distance: f32,
    command_contact: bool,
    contact: bool,
    effective_closing: f32,
    predictive_return: bool,
}

struct EstimateTiming {
    acknowledged_reentry: bool,
    released_fury: bool,
    imminent_command_return: bool,
    hard_ready: bool,
    sparse_hard_inbound: bool,
    inbound_ready: bool,
    command_speed: f32,
    timing: timing::TimingEnvelope,
    parry_deadline: f32,
}

impl AutoParryEngine {
    pub(super) fn tick_estimate(&mut self, mut context: EstimateTickContext<'_>) -> Result<BallTelemetryDto, String> {

        let mut predicted = self.predict_estimate(&mut context);
        let EstimateTickContext {
            mut telemetry,
            ball,
            player,
            estimate,
            command_relative,
            command_projected,
            current_distance,
            source_distance_multiplier,
            settings,
            activity,
            now,
            ping_ms,
            game_fps,
            contact_ready,
            source_curve,
            source_ready,
            source_inbound,
            source_trigger_distance,
            contact_radius,
            command_speed,
        } = context;
        let EstimatePrediction {
            relative_command_velocity,
            conservative_tti,
            clash_distance,
            contact,
            effective_closing,
            predictive_return,
            ..
        } = predicted;

        let effective_local_target = telemetry.local_target || predictive_return;
        self.recover_unaccepted_pass(
            activity.external2_mode,
            !activity.external2_mode || (telemetry.snapshot_consistent && activity.input_allowed),
            effective_local_target,
            current_distance,
            effective_closing,
            contact || contact_ready,
            conservative_tti,
            now,
        );
        if effective_local_target {
            self.ensure_generation(settings, activity.humanizer);
        }
        telemetry.pass_phase = self.pass_phase.as_str().to_string();
        telemetry.target_state = if predictive_return {
            "predicted_return".to_string()
        } else {
            effective_target_state(telemetry.local_target, self.pass_phase)
        };
        if !contact {
            self.contact_armed = true;
        }
        if suppress_spawn_contact_with_tuning(
            self.contact_armed,
            contact,
            estimate.relative_speed.max(relative_command_velocity.map(length).unwrap_or_default()),
            &self.tuning,
        ) && !predictive_return
            && !contact_ready
            && !source_ready
        {

            telemetry.decision = "spawn_contact".to_string();
            return Ok(telemetry);

        }

        telemetry.clash_ready = self.clash_ready(now, current_distance, clash_distance);
        if !activity.auto_parry && !activity.assist {

            telemetry.decision = "disabled".to_string();
            return Ok(telemetry);

        }
        if !effective_local_target {

            telemetry.decision = "target_other".to_string();
            return Ok(telemetry);

        }

        let mut context = EstimateTickContext {
            telemetry,
            ball,
            player,
            estimate,
            command_relative,
            command_projected,
            current_distance,
            source_distance_multiplier,
            settings,
            activity,
            now,
            ping_ms,
            game_fps,
            contact_ready,
            source_curve,
            source_ready,
            source_inbound,
            source_trigger_distance,
            contact_radius,
            command_speed,
        };
        let selected = self.estimate_window(&mut context, &mut predicted);
        self.decide_estimate(context, predicted, selected, effective_local_target)

    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/bladeball/auto_parry/engine/tick_estimate/inline_tests.rs"]
mod tests;
