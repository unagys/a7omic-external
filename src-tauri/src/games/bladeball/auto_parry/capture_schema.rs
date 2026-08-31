use serde::Serialize;

use crate::settings::BladeBallAutoCurveMode;

use super::reader_types::BallGeneration;
use super::{AutoParryDecisionReceipt, AutoParryDecisionStatus};

#[derive(Serialize)]
pub(super) struct CaptureRecord {
    capture_sequence: u64,
    captured_at_unix_ms: u64,
    reader: Option<ReaderRecord>,
    decision: DecisionRecord,
}

impl CaptureRecord {
    pub(super) fn new(
        capture_sequence: u64,
        generation: Option<&BallGeneration>,
        receipt: &AutoParryDecisionReceipt,
    ) -> Self {
        Self {
            capture_sequence,
            captured_at_unix_ms: crate::shared::time::unix_ms(),
            reader: generation.map(ReaderRecord::from),
            decision: DecisionRecord::from(receipt),
        }
    }
}

#[derive(Serialize)]
struct ReaderRecord {
    balls: Vec<ReaderBallRecord>,
    player_position_bits: [u32; 3],
    ping_ms_bits: u32,
    cooldown_active: Option<bool>,
}

impl From<&BallGeneration> for ReaderRecord {
    fn from(generation: &BallGeneration) -> Self {
        Self {
            balls: generation
                .balls
                .iter()
                .map(|ball| ReaderBallRecord {
                    ball: ball.ball,
                    source: ball.source.as_str(),
                    real_ball: ball.real_ball,
                    pulsed: ball.pulsed,
                    local_target: ball.target == generation.local_player,
                    position_bits: vec_bits(ball.ball_position),
                    velocity_bits: vec_bits(ball.ball_velocity),
                })
                .collect(),
            player_position_bits: vec_bits(generation.player_position),
            ping_ms_bits: generation.ping_ms.to_bits(),
            cooldown_active: generation.cooldown_active,
        }
    }
}

#[derive(Serialize)]
struct ReaderBallRecord {
    ball: usize,
    source: &'static str,
    real_ball: bool,
    pulsed: Option<bool>,
    local_target: bool,
    position_bits: [u32; 3],
    velocity_bits: [u32; 3],
}

#[derive(Serialize)]
struct DecisionRecord {
    sequence: u64,
    status: AutoParryDecisionStatus,
    enabled: bool,
    activation_active: bool,
    foreground: bool,
    candidate_count: usize,
    ball: Option<usize>,
    real_ball: Option<bool>,
    pulsed: Option<bool>,
    local_target: bool,
    singularity_check_active: bool,
    singularity_active: Option<bool>,
    ability_cache_ready: bool,
    tornado_present: bool,
    aerodynamic_detection_active: bool,
    aerodynamic_active: Option<bool>,
    aerodynamic_protected: bool,
    cooldown_protection_active: bool,
    cooldown_active: Option<bool>,
    dot_protection: bool,
    stationary_ball_protection: bool,
    stationary_ball_bypass: bool,
    randomized_curve_multiplier: bool,
    auto_curve_active: bool,
    effective_curve_mode: Option<BladeBallAutoCurveMode>,
    curve_x: Option<i32>,
    curve_y: Option<i32>,
    curve_moved: bool,
    curve_wait_ns: Option<u64>,
    curve_inverse_inserted: bool,
    curve_error_present: bool,
    speed_bits: Option<u32>,
    distance_bits: Option<u32>,
    approach_dot_bits: Option<u32>,
    curve_multiplier_bits: Option<u32>,
    trigger_distance_bits: Option<u32>,
    curve_rejected: bool,
    valid_decision: bool,
    input_kind: Option<String>,
    input_dispatched: bool,
    error_present: bool,
}

impl From<&AutoParryDecisionReceipt> for DecisionRecord {
    fn from(receipt: &AutoParryDecisionReceipt) -> Self {
        Self {
            sequence: receipt.sequence,
            status: receipt.status,
            enabled: receipt.enabled,
            activation_active: receipt.activation_active,
            foreground: receipt.foreground,
            candidate_count: receipt.candidate_count,
            ball: receipt.ball,
            real_ball: receipt.real_ball,
            pulsed: receipt.pulsed,
            local_target: receipt.local_target,
            singularity_check_active: receipt.singularity_check_active,
            singularity_active: receipt.singularity_active,
            ability_cache_ready: receipt.ability_cache_ready,
            tornado_present: receipt.tornado_present,
            aerodynamic_detection_active: receipt.aerodynamic_detection_active,
            aerodynamic_active: receipt.aerodynamic_active,
            aerodynamic_protected: receipt.aerodynamic_protected,
            cooldown_protection_active: receipt.cooldown_protection_active,
            cooldown_active: receipt.cooldown_active,
            dot_protection: receipt.dot_protection,
            stationary_ball_protection: receipt.stationary_ball_protection,
            stationary_ball_bypass: receipt.stationary_ball_bypass,
            randomized_curve_multiplier: receipt.randomized_curve_multiplier,
            auto_curve_active: receipt.auto_curve_active,
            effective_curve_mode: receipt.effective_curve_mode,
            curve_x: receipt.curve_x,
            curve_y: receipt.curve_y,
            curve_moved: receipt.curve_moved,
            curve_wait_ns: receipt.curve_wait_ns,
            curve_inverse_inserted: receipt.curve_inverse_inserted,
            curve_error_present: receipt.curve_error.is_some(),
            speed_bits: receipt.speed.map(f32::to_bits),
            distance_bits: receipt.distance.map(f32::to_bits),
            approach_dot_bits: receipt.approach_dot.map(f32::to_bits),
            curve_multiplier_bits: receipt.curve_multiplier.map(f32::to_bits),
            trigger_distance_bits: receipt.trigger_distance.map(f32::to_bits),
            curve_rejected: receipt.curve_rejected,
            valid_decision: receipt.valid_decision,
            input_kind: receipt.input_kind.clone(),
            input_dispatched: receipt.input_dispatched,
            error_present: receipt.error.is_some(),
        }
    }
}

fn vec_bits(value: crate::shared::shared_math::Vec3) -> [u32; 3] {
    [value.x.to_bits(), value.y.to_bits(), value.z.to_bits()]
}
