#![allow(non_upper_case_globals)]

pub(super) const input_retry_backoff: Duration = Duration::from_millis(100);
pub(super) const rate_window: Duration = Duration::from_secs(1);
pub(super) const manual_cps_refresh: Duration = Duration::from_millis(500);
#[cfg(test)]
pub(super) const contact_rescue_delay: Duration = Duration::from_millis(14);
#[cfg(test)]
pub(super) const contact_rescue_window: Duration = Duration::from_millis(48);
#[cfg(test)]
pub(super) const source_parry_window: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CombatOwner {
    #[default]
    None,
    AssistAbility,
    ManualSpam,
    AutoSpam,
    AbilityTriggerbot,
    Triggerbot,
    KillPreParry,
    AutoParry,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct CombatActivity {
    #[serde(default)]
    pub assist: bool,
    pub auto_parry: bool,
    pub triggerbot: bool,
    pub ability_triggerbot: bool,
    pub auto_spam: bool,
    pub manual_spam: bool,
    pub humanizer: bool,
    pub auto_curve: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AutoParryGuards {
    pub singularity_check: bool,
    pub cooldown_protection: bool,
    pub randomized_curve_multiplier: bool,
    pub dribble_detection: bool,
    pub bounty_detection: bool,
    pub aerodynamic_slash_detection: bool,
    pub telekinesis_detection: bool,
    pub freeze_detection: bool,
    pub martyrdom_detection: bool,
    pub anti_phantom: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TriggerbotGuards {
    pub singularity_detection: bool,
    pub dribble_detection: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AutoSpamGuards {
    pub singularity_check: bool,
    pub dribble_detection: bool,
    pub pulse_detection: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CombatGuards {
    pub auto_parry: AutoParryGuards,
    pub triggerbot: TriggerbotGuards,
    pub ability_triggerbot: TriggerbotGuards,
    pub auto_spam: AutoSpamGuards,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct CombatStateDto {
    #[serde(default)]
    pub assist: crate::games::bladeball::assist::AssistState,
    #[serde(default)]
    pub rally_session_epoch: u64,
    #[serde(default)]
    pub rally_round_epoch: Option<u64>,
    #[serde(default)]
    pub rally_ball_lifecycle: u64,
    #[serde(default)]
    pub rally_character_epoch: u64,
    #[serde(default)]
    pub rally_observation_revision: u64,
    #[serde(default)]
    pub rally_observation_quality: String,
    #[serde(default)]
    pub rally_exchange_id: u64,
    #[serde(default)]
    pub rally_motion_epoch: u64,
    #[serde(default)]
    pub rally_threat_id: Option<u64>,
    #[serde(default)]
    pub rally_reason: String,
    #[serde(default)]
    pub multi_ball_status: String,
    #[serde(default)]
    pub primary_action_id: Option<u64>,
    #[serde(default)]
    pub primary_ledger_owner: Option<CombatOwner>,
    #[serde(default)]
    pub primary_ledger_state: String,
    #[serde(default)]
    pub primary_ledger_reason: String,
    #[serde(default)]
    pub policy_epoch: u64,
    #[serde(default)]
    pub cursor_target: Option<crate::games::bladeball::target::CursorTarget>,
    #[serde(default)]
    pub cursor_target_distance: Option<f32>,
    #[serde(default)]
    pub cursor_clash_reason: String,
    #[serde(default)]
    pub cursor_clash_stage: String,
    #[serde(default)]
    pub cursor_pair: Option<String>,
    #[serde(default)]
    pub cursor_turn_generation: Option<u64>,
    #[serde(default)]
    pub cursor_preparry_sent: bool,
    #[serde(default)]
    pub cursor_return_deadline_ms: Option<f32>,
    #[serde(default)]
    pub cursor_next_input_ms: Option<f32>,
    #[serde(default)]
    pub cursor_last_input_ms: Option<f32>,
    #[serde(default)]
    pub cursor_deadline_advanced: bool,
    #[serde(default)]
    pub observed_ball_target: Option<String>,
    #[serde(default)]
    pub cursor_snapshot_age_ms: Option<u64>,
    #[serde(default)]
    pub input: crate::services::input::InputDiagnostics,
    pub owner: CombatOwner,
    #[serde(default)]
    pub owner_before_revalidation: CombatOwner,
    pub activity: CombatActivity,
    pub detector_state: String,
    pub triggerbot_armed: bool,
    pub ability_triggerbot_armed: bool,
    pub auto_spam_armed: bool,
    pub auto_parry_armed: bool,
    #[serde(default)]
    pub auto_spam_candidate: bool,
    #[serde(default)]
    pub auto_spam_slot_armed: bool,
    #[serde(default)]
    pub auto_spam_next_slot_ms: Option<f32>,
    #[serde(default)]
    pub auto_parry_candidate: bool,
    #[serde(default)]
    pub kill_pre_parry_armed: bool,
    #[serde(default)]
    pub kill_pre_parry_reason: String,
    #[serde(default)]
    pub kill_pre_parry_victim: Option<String>,
    #[serde(default)]
    pub preparry_reason: String,
    #[serde(default)]
    pub preparry_target: Option<String>,
    #[serde(default)]
    pub preparry_contact_ms: Option<f32>,
    #[serde(default)]
    pub preparry_return_ms: Option<f32>,
    #[serde(default)]
    pub preparry_submitted: bool,
    pub triggerbot_pending_ms: Option<u64>,
    pub ability_triggerbot_pending_ms: Option<u64>,
    pub auto_spam_ball_window: Option<f32>,
    pub auto_spam_target_window: Option<f32>,
    pub combat_logic_mode: CombatLogicMode,
    pub source_targeted_ball_counter: i32,
    pub source_auto_spam_reason: String,
    #[serde(default)]
    pub source_auto_spam_physical_return: bool,
    #[serde(default)]
    pub source_auto_spam_preparry: bool,
    #[serde(default)]
    pub source_auto_spam_close_spam: bool,
    #[serde(default)]
    pub source_auto_spam_clash_ready: bool,
    pub source_auto_spam_dynamic_distance: Option<f32>,
    pub source_auto_spam_ping_scale: Option<f32>,
    pub closest_player_distance: Option<f32>,
    pub active_special_signal: Option<String>,
    #[serde(rename = "manual_spam_actual_kps", alias = "manual_spam_actual_rps")]
    pub manual_spam_actual_rps: f32,
    #[serde(rename = "auto_spam_actual_kps", alias = "auto_spam_actual_rps")]
    pub auto_spam_actual_rps: f32,
    pub manual_spam_dropped_pulses: u64,
    pub auto_spam_dropped_pulses: u64,
    pub last_action_source: Option<CombatOwner>,
    pub last_input_result: Option<String>,
    pub updated_at_ms: u64,
}

impl Default for CombatStateDto {
    fn default() -> Self {

        Self {
            assist: Default::default(),
            rally_session_epoch: 0,
            rally_round_epoch: None,
            rally_ball_lifecycle: 0,
            rally_character_epoch: 0,
            rally_observation_revision: 0,
            rally_observation_quality: "missing".to_string(),
            rally_exchange_id: 0,
            rally_motion_epoch: 0,
            rally_threat_id: None,
            rally_reason: "inactive".to_string(),
            multi_ball_status: "single_ball_adapter".to_string(),
            primary_action_id: None,
            primary_ledger_owner: None,
            primary_ledger_state: "available".to_string(),
            primary_ledger_reason: "none".to_string(),
            policy_epoch: 0,
            cursor_target: None,
            cursor_target_distance: None,
            cursor_clash_reason: "inactive".to_string(),
            cursor_clash_stage: "inactive".to_string(),
            cursor_pair: None,
            cursor_turn_generation: None,
            cursor_preparry_sent: false,
            cursor_return_deadline_ms: None,
            cursor_next_input_ms: None,
            cursor_last_input_ms: None,
            cursor_deadline_advanced: false,
            observed_ball_target: None,
            cursor_snapshot_age_ms: None,
            input: Default::default(),
            owner: CombatOwner::None,
            owner_before_revalidation: CombatOwner::None,
            activity: CombatActivity::default(),
            detector_state: "idle".to_string(),
            triggerbot_armed: false,
            ability_triggerbot_armed: false,
            auto_spam_armed: false,
            auto_parry_armed: false,
            auto_spam_candidate: false,
            auto_spam_slot_armed: false,
            auto_spam_next_slot_ms: None,
            auto_parry_candidate: false,
            kill_pre_parry_armed: false,
            kill_pre_parry_reason: "inactive".to_string(),
            kill_pre_parry_victim: None,
            preparry_reason: "disabled".to_string(),
            preparry_target: None,
            preparry_contact_ms: None,
            preparry_return_ms: None,
            preparry_submitted: false,
            triggerbot_pending_ms: None,
            ability_triggerbot_pending_ms: None,
            auto_spam_ball_window: None,
            auto_spam_target_window: None,
            combat_logic_mode: CombatLogicMode::Modern,
            source_targeted_ball_counter: 0,
            source_auto_spam_reason: "inactive".to_string(),
            source_auto_spam_physical_return: false,
            source_auto_spam_preparry: false,
            source_auto_spam_close_spam: false,
            source_auto_spam_clash_ready: false,
            source_auto_spam_dynamic_distance: None,
            source_auto_spam_ping_scale: None,
            closest_player_distance: None,
            active_special_signal: None,
            manual_spam_actual_rps: 0.0,
            auto_spam_actual_rps: 0.0,
            manual_spam_dropped_pulses: 0,
            auto_spam_dropped_pulses: 0,
            last_action_source: None,
            last_input_result: None,
            updated_at_ms: unix_ms(),
        }

    }
}

#[derive(Clone, Debug)]
pub struct CombatUpdate {
    pub ball: BallTelemetryDto,
    pub combat: CombatStateDto,
    pub(crate) anti_phantom_teleport: bool,
}

#[derive(Default)]
pub(super) struct TriggerLatch {
    pub(super) active: bool,
    pub(super) gate_open: bool,
    pub(super) ball_id: Option<String>,
    pub(super) fired: bool,
    pub(super) armed: bool,
    pub(super) pending_at: Option<Instant>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct TriggerResult {
    pub(super) fire: bool,
    pub(super) armed: bool,
    pub(super) pending_ms: Option<u64>,
}
use super::*;
