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
    pub block_cooldown_component: Option<f32>,
    #[serde(default)]
    pub ability_cooldown_component: Option<f32>,
    pub cooldown_rescue_available: bool,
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
    pub conservative_tti_ms: Option<f32>,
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
    pub curve_turn_rate: Option<f32>,
    #[serde(default)]
    pub curve_sample_age_ms: Option<f32>,
    pub predicted_miss: Option<f32>,
    pub stable_speed: Option<f32>,
    pub closing_speed: Option<f32>,
    pub trigger_distance: Option<f32>,
    pub hard_trigger_distance: Option<f32>,
    pub observation_age_ms: Option<f32>,
    pub replication_interval_ms: Option<f32>,
    pub lag_ball_compensated: bool,
    pub motion_confidence: Option<f32>,
    pub required_lead_ms: Option<f32>,
    #[serde(default)]
    pub responsive_lead_ms: Option<f32>,
    #[serde(default)]
    pub closest_player_distance: Option<f32>,
    #[serde(default)]
    pub send_deadline_ms: Option<f32>,
    pub preferred_lead_ms: Option<f32>,
    pub context_cushion_ms: Option<f32>,
    pub timing_pressure: Option<f32>,
    pub preferred_extra_distance: Option<f32>,
    pub stationary_fallback: bool,
    pub timing_reason: String,
    pub geometry_mode: String,
    pub pass_phase: String,
    pub humanizer_offset_studs: Option<f32>,
    pub action_sequence: Option<u64>,
    pub swept_contact: bool,
    pub pass_generation: u64,
    #[serde(default)]
    pub pass_min_distance: Option<f32>,
    #[serde(default)]
    pub outbound_peak_distance: Option<f32>,
    #[serde(default)]
    pub outbound_motion_seen: bool,
    #[serde(default)]
    pub timings: DecisionTimings,
    pub would_fire: bool,
    pub decision: String,
    pub ping_ms: Option<f32>,
    pub accuracy_roll: Option<u8>,
    pub accuracy_chance: Option<u8>,
    pub last_input_result: Option<String>,
    #[serde(default)]
    pub input_receipt: Option<InputReceipt>,
    #[serde(default)]
    pub input_key: Option<u16>,
    pub auto_curve_active: bool,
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

impl Default for BallTelemetryDto {
    fn default() -> Self {
        Self {
            ball_id: None,
            ball_name: None,
            target: None,
            from: None,
            origin_rearmed: false,
            cooldown_rearmed: false,
            return_confirmed: false,
            predictive_return: false,
            target_state: "unknown".to_string(),
            local_player: None,
            real_ball: false,
            local_target: false,
            local_alive: false,
            snapshot_consistent: false,
            slashes_fury_active: false,
            slashes_fury_triggered: false,
            slashes_fury_counter: None,
            clash_ready: false,
            block_cooldown_known: false,
            block_cooldown_active: false,
            block_cooldown_component: None,
            ability_cooldown_component: None,
            cooldown_rescue_available: false,
            cooldown_rescue_key: None,
            cooldown_rescue_sent: false,
            position: None,
            ball_radius: None,
            relative_position: None,
            observed_ball_velocity: None,
            player_velocity: None,
            velocity: None,
            reported_velocity_valid: false,
            speed: None,
            command_velocity: None,
            command_speed: None,
            command_velocity_valid: false,
            derived_speed: None,
            reported_velocity_trusted: false,
            distance: None,
            time_to_impact_ms: None,
            conservative_tti_ms: None,
            approach_dot: None,
            curve_score: None,
            curve_dot: None,
            curve_detected: false,
            curve_rejected: false,
            curve_override: false,
            curve_turn_rate: None,
            curve_sample_age_ms: None,
            predicted_miss: None,
            stable_speed: None,
            closing_speed: None,
            trigger_distance: None,
            hard_trigger_distance: None,
            observation_age_ms: None,
            replication_interval_ms: None,
            lag_ball_compensated: false,
            motion_confidence: None,
            required_lead_ms: None,
            responsive_lead_ms: None,
            closest_player_distance: None,
            send_deadline_ms: None,
            preferred_lead_ms: None,
            context_cushion_ms: None,
            timing_pressure: None,
            preferred_extra_distance: None,
            stationary_fallback: false,
            timing_reason: "none".to_string(),
            geometry_mode: "none".to_string(),
            pass_phase: PassPhase::Searching.as_str().to_string(),
            humanizer_offset_studs: None,
            action_sequence: None,
            swept_contact: false,
            pass_generation: 0,
            pass_min_distance: None,
            outbound_peak_distance: None,
            outbound_motion_seen: false,
            timings: DecisionTimings::default(),
            would_fire: false,
            decision: "no_ball".to_string(),
            ping_ms: None,
            accuracy_roll: None,
            accuracy_chance: None,
            last_input_result: None,
            input_receipt: None,
            input_key: None,
            auto_curve_active: false,
            curve_multiplier: None,
            input_ack_state: InputAckState::Idle.as_str().to_string(),
            input_ack_reason: "none".to_string(),
            input_ack_latency_ms: None,
            input_retry_count: 0,
            singularity_active: false,
            ability_takeover_active: false,
            ability_takeover_name: None,
            ability_takeover_policy: "unknown".to_string(),
            ability_takeover_reason: "inactive".to_string(),
            dribble_active: false,
            dribble_observed_sequence: 0,
            dribble_observation_revision: 0,
            dribble_ball_generation: 0,
            dribble_support_mode: "disabled".to_string(),
            dribble_ability_evidence: "unknown".to_string(),
            dribble_motion_phase: "unknown".to_string(),
            dribble_actor_association: "unknown".to_string(),
            dribble_recommendation: "no_opinion".to_string(),
            dribble_reason: "no_observation".to_string(),
            dribble_position_velocity: None,
            dribble_local_velocity: None,
            dribble_sampling_interval_ms: None,
            dribble_partial_read: false,
            dribble_gap: false,
            dribble_rearmed: false,
            bounty_active: false,
            aerodynamic_slash_active: false,
            telekinesis_active: false,
            freeze_active: false,
            martyrdom_active: false,
            phantom_active: false,
            pulse_active: false,
            updated_at_ms: unix_ms(),
        }
    }
}
