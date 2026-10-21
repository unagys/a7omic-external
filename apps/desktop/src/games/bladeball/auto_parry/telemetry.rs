use super::*;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct DecisionTimings {
    pub cooldown_read_us: u64,
    pub player_read_us: u64,
    pub ball_read_us: u64,
    #[serde(default)]
    pub slashes_fury_counter_read_us: u64,
    pub decision_us: u64,
    pub revalidation_us: u64,
    pub dispatch_us: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BallTelemetryDto {
    pub ball_id: Option<String>,
    pub ball_name: Option<String>,
    #[serde(default)]
    pub active_ball_count: u16,
    pub target: Option<String>,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub origin_rearmed: bool,
    #[serde(default)]
    pub cooldown_rearmed: bool,
    #[serde(default)]
    pub return_confirmed: bool,
    #[serde(default)]
    pub predictive_return: bool,
    pub target_state: String,
    pub local_player: Option<String>,
    pub real_ball: bool,
    pub local_target: bool,
    pub local_alive: bool,
    pub snapshot_consistent: bool,

    #[serde(default)]
    pub slashes_fury_active: bool,
    #[serde(default)]
    pub slashes_fury_triggered: bool,
    #[serde(default)]
    pub slashes_fury_counter: Option<u8>,
    pub clash_ready: bool,

    pub block_cooldown_known: bool,
    pub block_cooldown_active: bool,
    #[serde(default)]
    pub block_input_active: Option<bool>,
    #[serde(default)]
    pub block_input_age_ms: Option<f32>,
    #[serde(default)]
    pub block_cooldown_component: Option<f32>,
    #[serde(default)]
    pub block_cooldown_progress_age_ms: Option<f32>,
    #[serde(default)]
    pub block_cooldown_remaining_ms: Option<f32>,
    #[serde(default)]
    pub ability_cooldown_component: Option<f32>,
    #[serde(default)]
    pub fracture_charge_count: Option<u8>,
    pub cooldown_rescue_available: bool,
    #[serde(default)]
    pub cooldown_rescue_deferred: bool,
    #[serde(default)]
    pub cooldown_rescue_retry: bool,
    #[serde(default)]
    pub cooldown_rescue_key: Option<u16>,
    pub cooldown_rescue_sent: bool,

    pub position: Option<Vec3>,
    #[serde(default)]
    pub ball_radius: Option<f32>,
    #[serde(default)]
    pub relative_position: Option<Vec3>,
    #[serde(default)]
    pub observed_ball_velocity: Option<Vec3>,
    #[serde(default)]
    pub player_velocity: Option<Vec3>,
    #[serde(default)]
    pub player_collider_size: Option<Vec3>,
    #[serde(default)]
    pub player_collider_rotation: Option<Mat3>,
    #[serde(default)]
    pub player_collision_radius: Option<f32>,
    pub velocity: Option<Vec3>,
    pub reported_velocity_valid: bool,
    pub speed: Option<f32>,
    pub command_velocity: Option<Vec3>,
    pub command_speed: Option<f32>,
    pub command_velocity_valid: bool,
    pub derived_speed: Option<f32>,
    pub reported_velocity_trusted: bool,
    pub distance: Option<f32>,

    pub time_to_impact_ms: Option<f32>,
    #[serde(default)]
    pub source_age_compensation_ms: Option<f32>,
    pub conservative_tti_ms: Option<f32>,
    #[serde(default)]
    pub physical_tti_ms: Option<f32>,
    #[serde(default)]
    pub stopped_player_tti_ms: Option<f32>,
    pub approach_dot: Option<f32>,

    pub curve_score: Option<f32>,
    #[serde(default)]
    pub curve_dot: Option<f32>,
    #[serde(default)]
    pub curve_detected: bool,
    #[serde(default)]
    pub curve_rejected: bool,
    #[serde(default)]
    pub curve_override: bool,
    #[serde(default)]
    pub curve_override_reason: Option<String>,
    #[serde(default)]
    pub curve_turn_rate: Option<f32>,
    #[serde(default)]
    pub curve_sample_age_ms: Option<f32>,
    pub predicted_miss: Option<f32>,
    pub stable_speed: Option<f32>,
    pub closing_speed: Option<f32>,
    pub trigger_distance: Option<f32>,
    pub hard_trigger_distance: Option<f32>,

    #[serde(default)]
    pub source_ready: Option<bool>,
    #[serde(default)]
    pub deadline_ready: Option<bool>,
    #[serde(default)]
    pub timing_candidate: Option<bool>,
    #[serde(default)]
    pub physical_turn_hold: Option<bool>,
    #[serde(default)]
    pub curve_hold: Option<bool>,
    pub observation_age_ms: Option<f32>,
    #[serde(default)]
    pub ball_displacement_age_ms: Option<f32>,
    pub replication_interval_ms: Option<f32>,
    pub lag_ball_compensated: bool,
    pub motion_confidence: Option<f32>,

    pub required_lead_ms: Option<f32>,
    #[serde(default)]
    pub lead_raw_ms: Option<f32>,
    #[serde(default)]
    pub command_lead_raw_ms: Option<f32>,
    #[serde(default)]
    pub lead_floor_ms: Option<f32>,
    #[serde(default)]
    pub lead_floor_active: Option<bool>,
    #[serde(default)]
    pub responsive_lead_ms: Option<f32>,
    #[serde(default)]
    pub closest_player_distance: Option<f32>,
    #[serde(default)]
    pub send_deadline_ms: Option<f32>,
    #[serde(default)]
    pub hard_deadline_ms: Option<f32>,
    #[serde(default)]
    pub deadline_remaining_ms: Option<f32>,
    #[serde(default)]
    pub deadline_forced: bool,
    #[serde(default)]
    pub deadline_retry: bool,
    pub preferred_lead_ms: Option<f32>,
    pub context_cushion_ms: Option<f32>,
    #[serde(default)]
    pub humanizer_requested_ms: Option<f32>,
    #[serde(default)]
    pub humanizer_feasible_ms: Option<f32>,
    #[serde(default)]
    pub humanizer_clamp_reason: Option<String>,

    pub timing_pressure: Option<f32>,
    pub preferred_extra_distance: Option<f32>,
    pub stationary_fallback: bool,
    pub timing_reason: String,
    pub geometry_mode: String,
    pub pass_phase: String,
    pub humanizer_offset_studs: Option<f32>,
    #[serde(default)]
    pub humanizer_effective_offset_studs: Option<f32>,
    #[serde(default)]
    pub sampled_accuracy_multiplier: Option<f32>,
    pub action_sequence: Option<u64>,

    pub swept_contact: bool,
    #[serde(default)]
    pub current_contact: bool,
    pub pass_generation: u64,
    #[serde(default)]
    pub pass_min_distance: Option<f32>,
    #[serde(default)]
    pub outbound_peak_distance: Option<f32>,
    #[serde(default)]
    pub outbound_motion_seen: bool,
    #[serde(default)]
    pub opponent_collider_size: Option<Vec3>,
    #[serde(default)]
    pub opponent_collider_age_ms: Option<f32>,

    #[serde(default)]
    pub timings: DecisionTimings,
    pub would_fire: bool,
    pub decision: String,

    pub ping_ms: Option<f32>,
    #[serde(default)]
    pub ping_jumping: bool,
    #[serde(default)]
    pub ping_jump_delta_ms: Option<f32>,
    #[serde(default)]
    pub game_fps: Option<f32>,
    #[serde(default)]
    pub game_fps_age_ms: Option<f32>,
    #[serde(default)]
    pub presentation_fps: Option<f32>,
    #[serde(default)]
    pub presentation_fps_age_ms: Option<f32>,
    #[serde(default = "legacy_lead_frame_source")]
    pub lead_frame_source: String,

    pub accuracy_roll: Option<u8>,
    pub accuracy_chance: Option<u8>,
    pub last_input_result: Option<String>,
    #[serde(default)]
    pub input_receipt: Option<InputReceipt>,
    #[serde(default)]
    pub input_key: Option<u16>,

    pub auto_curve_active: bool,
    #[serde(default)]
    pub auto_curve_configured: bool,
    #[serde(default)]
    pub auto_curve_hotkey_mode: bool,
    #[serde(default)]
    pub auto_curve_binding_mode: Option<String>,
    #[serde(default)]
    pub auto_curve_result: Option<String>,
    #[serde(default)]
    pub auto_curve_delta: Option<[i32; 2]>,
    #[serde(default)]
    pub auto_curve_restore_result: Option<String>,
    pub curve_multiplier: Option<f32>,

    pub input_ack_state: String,
    #[serde(default)]
    pub input_ack_reason: String,
    #[serde(default)]
    pub input_ack_latency_ms: Option<f32>,
    pub input_retry_count: u8,
    pub singularity_active: bool,

    #[serde(default)]
    pub ability_takeover_active: bool,
    #[serde(default)]
    pub ability_takeover_name: Option<String>,
    #[serde(default)]
    pub ability_takeover_policy: String,
    #[serde(default)]
    pub ability_takeover_reason: String,

    pub dribble_active: bool,
    #[serde(default)]
    pub dribble_observed_sequence: u64,
    #[serde(default)]
    pub dribble_observation_revision: u64,
    #[serde(default)]
    pub dribble_ball_generation: u64,
    #[serde(default)]
    pub dribble_support_mode: String,
    #[serde(default)]
    pub dribble_ability_evidence: String,
    #[serde(default)]
    pub dribble_motion_phase: String,
    #[serde(default)]
    pub dribble_actor_association: String,
    #[serde(default)]
    pub dribble_recommendation: String,
    #[serde(default)]
    pub dribble_reason: String,
    #[serde(default)]
    pub dribble_position_velocity: Option<Vec3>,
    #[serde(default)]
    pub dribble_local_velocity: Option<Vec3>,
    #[serde(default)]
    pub dribble_sampling_interval_ms: Option<f32>,
    #[serde(default)]
    pub dribble_partial_read: bool,
    #[serde(default)]
    pub dribble_gap: bool,
    #[serde(default)]
    pub dribble_rearmed: bool,

    pub bounty_active: bool,
    pub aerodynamic_slash_active: bool,
    pub telekinesis_active: bool,
    pub freeze_active: bool,
    pub martyrdom_active: bool,
    pub phantom_active: bool,
    pub pulse_active: bool,

    pub updated_at_ms: u64,
}

fn legacy_lead_frame_source() -> String {

    "unknown".to_string()

}

#[path = "telemetry/default.rs"]
mod defaults;
