use serde::Serialize;

use crate::settings::BladeBallAutoCurveMode;

use super::anti_phantom_capture::AntiPhantomRecord;
use super::capture_error::error_code;
use super::combat_types::{CombatReceipt, CombatStatus};
use super::input_state::{InputLifecycleReceipt, InputPhase};
use super::reader::{BallGeneration, BallSnapshot, BallSource};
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
    normal_children: Option<Vec<usize>>,
    normal_local_balls: Vec<usize>,
    spam_ball: Option<ReaderBallRecord>,
    trigger_ball: Option<ReaderBallRecord>,
    nearest_character: Option<usize>,
    nearest_root: Option<usize>,
    nearest_position_bits: Option<[u32; 3]>,
    nearest_pulsed: Option<bool>,
    nearest_error_present: bool,
    nearest_error_code: Option<&'static str>,
    singularity_active: Option<bool>,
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
                .map(|ball| ReaderBallRecord::new(ball, &generation.local_player))
                .collect(),
            normal_children: generation.normal_children.clone(),
            normal_local_balls: generation.normal_local_balls.clone(),
            spam_ball: generation
                .spam_ball
                .as_ref()
                .map(|ball| ReaderBallRecord::new(ball, &generation.local_player)),
            trigger_ball: generation
                .trigger_ball
                .as_ref()
                .map(|ball| ReaderBallRecord::new(ball, &generation.local_player)),
            nearest_character: generation.nearest.map(|nearest| nearest.character),
            nearest_root: generation.nearest.map(|nearest| nearest.root),
            nearest_position_bits: generation.nearest.map(|nearest| vec_bits(nearest.position)),
            nearest_pulsed: generation.nearest.map(|nearest| nearest.pulsed),
            nearest_error_present: generation.nearest_error.is_some(),
            nearest_error_code: error_code(generation.nearest_error.as_deref()),
            singularity_active: generation.singularity_active,
            player_position_bits: vec_bits(generation.player_position),
            ping_ms_bits: generation.ping_ms.to_bits(),
            cooldown_active: generation.cooldown_active,
        }
    }
}

#[derive(Serialize)]
struct ReaderBallRecord {
    ball: usize,
    source: BallSource,
    container: usize,
    real_ball: bool,
    local_target: bool,
    position_bits: [u32; 3],
    velocity_bits: [u32; 3],
}

impl ReaderBallRecord {
    fn new(ball: &BallSnapshot, local_player: &str) -> Self {
        Self {
            ball: ball.ball,
            source: ball.source,
            container: ball.container,
            real_ball: ball.real_ball,
            local_target: ball.target == local_player,
            position_bits: vec_bits(ball.ball_position),
            velocity_bits: vec_bits(ball.ball_velocity),
        }
    }
}

#[derive(Serialize)]
pub(super) struct DecisionRecord {
    sequence: u64,
    target_pid: Option<u32>,
    published_at_unix_ms: u64,
    status: AutoParryDecisionStatus,
    enabled: bool,
    activation_active: bool,
    foreground: bool,
    candidate_count: usize,
    ball: Option<usize>,
    ball_source: Option<BallSource>,
    ball_container: Option<usize>,
    real_ball: Option<bool>,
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
    curve_restored: bool,
    curve_error_present: bool,
    curve_error_code: Option<&'static str>,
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
    error_code: Option<&'static str>,
    anti_phantom: AntiPhantomRecord,
    auto_spam: CombatRecord,
    manual_spam: CombatRecord,
    triggerbot: CombatRecord,
    ability_triggerbot: CombatRecord,
    input_lifecycle: InputRecord,
    manual_input_lifecycle: InputRecord,
    anti_phantom_input_lifecycle: InputRecord,
}

impl From<&AutoParryDecisionReceipt> for DecisionRecord {
    fn from(receipt: &AutoParryDecisionReceipt) -> Self {
        Self {
            sequence: receipt.sequence,
            target_pid: receipt.target_pid,
            published_at_unix_ms: receipt.published_at_unix_ms,
            status: receipt.status,
            enabled: receipt.enabled,
            activation_active: receipt.activation_active,
            foreground: receipt.foreground,
            candidate_count: receipt.candidate_count,
            ball: receipt.ball,
            ball_source: receipt.ball_source,
            ball_container: receipt.ball_container,
            real_ball: receipt.real_ball,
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
            curve_restored: receipt.curve_restored,
            curve_error_present: receipt.curve_error.is_some(),
            curve_error_code: error_code(receipt.curve_error.as_deref()),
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
            error_code: error_code(receipt.error.as_deref()),
            anti_phantom: AntiPhantomRecord::from(&receipt.anti_phantom),
            auto_spam: CombatRecord::from(&receipt.auto_spam),
            manual_spam: CombatRecord::from(&receipt.manual_spam),
            triggerbot: CombatRecord::from(&receipt.triggerbot),
            ability_triggerbot: CombatRecord::from(&receipt.ability_triggerbot),
            input_lifecycle: InputRecord::from(&receipt.input_lifecycle),
            manual_input_lifecycle: InputRecord::from(&receipt.manual_input_lifecycle),
            anti_phantom_input_lifecycle: InputRecord::from(&receipt.anti_phantom.input_lifecycle),
        }
    }
}

#[derive(Serialize)]
struct CombatRecord {
    sequence: u64,
    target_pid: Option<u32>,
    published_at_unix_ms: u64,
    status: CombatStatus,
    enabled: bool,
    activation_active: bool,
    ball: Option<usize>,
    source: Option<BallSource>,
    container: Option<usize>,
    local_target: bool,
    nearest_character: Option<usize>,
    nearest_root: Option<usize>,
    pulsed: Option<bool>,
    singularity_active: Option<bool>,
    ball_distance_bits: Option<u32>,
    nearest_distance_bits: Option<u32>,
    speed_bits: Option<u32>,
    approach_dot_bits: Option<u32>,
    dynamic_distance_bits: Option<u32>,
    counter: Option<i32>,
    counter_after: Option<i32>,
    delay_ms: Option<u32>,
    target_cps_bits: Option<u32>,
    period_us: Option<u64>,
    input_kind: Option<&'static str>,
    input_submitted: bool,
    error_present: bool,
    error_code: Option<&'static str>,
}

impl From<&CombatReceipt> for CombatRecord {
    fn from(receipt: &CombatReceipt) -> Self {
        Self {
            sequence: receipt.sequence,
            target_pid: receipt.target_pid,
            published_at_unix_ms: receipt.published_at_unix_ms,
            status: receipt.status,
            enabled: receipt.enabled,
            activation_active: receipt.activation_active,
            ball: receipt.ball,
            source: receipt.source,
            container: receipt.container,
            local_target: receipt.local_target,
            nearest_character: receipt.nearest_character,
            nearest_root: receipt.nearest_root,
            pulsed: receipt.pulsed,
            singularity_active: receipt.singularity_active,
            ball_distance_bits: receipt.ball_distance.map(f32::to_bits),
            nearest_distance_bits: receipt.nearest_distance.map(f32::to_bits),
            speed_bits: receipt.speed.map(f32::to_bits),
            approach_dot_bits: receipt.approach_dot.map(f32::to_bits),
            dynamic_distance_bits: receipt.dynamic_distance.map(f32::to_bits),
            counter: receipt.counter,
            counter_after: receipt.counter_after,
            delay_ms: receipt.delay_ms,
            target_cps_bits: receipt.target_cps.map(f32::to_bits),
            period_us: receipt.period_us,
            input_kind: receipt.input_kind,
            input_submitted: receipt.input_submitted,
            error_present: receipt.error.is_some(),
            error_code: error_code(receipt.error.as_deref()),
        }
    }
}

#[derive(Serialize)]
struct InputRecord {
    owner: u64,
    sequence: u64,
    phase: InputPhase,
    error_present: bool,
    error_code: Option<&'static str>,
}

impl From<&InputLifecycleReceipt> for InputRecord {
    fn from(receipt: &InputLifecycleReceipt) -> Self {
        Self {
            owner: receipt.owner,
            sequence: receipt.sequence,
            phase: receipt.phase,
            error_present: receipt.error.is_some(),
            error_code: error_code(receipt.error.as_deref()),
        }
    }
}

fn vec_bits(value: crate::shared::shared_math::Vec3) -> [u32; 3] {
    [value.x.to_bits(), value.y.to_bits(), value.z.to_bits()]
}
