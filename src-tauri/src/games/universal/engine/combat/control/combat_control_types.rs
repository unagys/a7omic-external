use super::*;

#[derive(Clone, Copy)]
pub(crate) struct CameraAccess<'a> {
    pub(crate) process: &'a TargetProcess,
    pub(crate) address: usize,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct UniversalActivity {
    pub freecam: bool,
    pub anti_afk: bool,
    pub auto_clicker: bool,
    pub session_input_blocked: bool,
    pub aimbot: bool,
    pub aimbot_prediction: bool,
    pub aimbot_shake: bool,
    pub silent_aim: bool,
    pub silent_aim_prediction: bool,
    pub triggerbot: bool,
    pub triggerbot_prediction: bool,
}

impl UniversalActivity {
    pub(crate) fn busy(self) -> bool {
        self.combat_busy() || self.auto_clicker || self.freecam
    }

    pub(crate) fn combat_busy(self) -> bool {
        self.aimbot || self.silent_aim || self.triggerbot
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct ViewportSampleDto {
    pub generation: u64,
    pub age_ms: u64,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub anchor: Vec2,
    pub cursor: Option<Vec2>,
    pub anchor_mode: ViewportAnchorMode,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct WorldSnapshotDto {
    pub generation: u64,
    pub sampled_at_ms: u64,
    pub age_ms: u64,
    pub player_count: usize,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct ControlIntentDto {
    pub generation: u64,
    pub channel: String,
    pub viewport_generation: u64,
    pub world_generation: u64,
    pub age_ms: u64,
    pub dropped: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CombatShadowReason {
    #[default]
    BothIdle,
    Match,
    LegacyOnly,
    V2Only,
    TargetMismatch,
    PartMismatch,
    V2Dropped,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct CombatShadowDiffDto {
    pub frame_id: u64,
    pub aimbot: CombatShadowReason,
    pub trigger: CombatShadowReason,
    pub silent: CombatShadowReason,
    pub v2_drop_reason: Option<CombatDropReason>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct UniversalStateDto {
    pub active: bool,
    pub session_tools: SessionToolsStateDto,
    pub freecam: FreecamStateDto,
    pub input_allowed: bool,
    pub input_block_reason: Option<String>,
    pub wallcheck_supported: bool,
    pub visibility_capability: VisibilityCapability,
    pub visibility_generation: u64,
    pub visibility_age_ms: Option<u64>,
    pub viewport_generation: u64,
    pub viewport_age_ms: Option<u64>,
    pub viewport_anchor_mode: ViewportAnchorMode,
    pub viewport_sample: Option<ViewportSampleDto>,
    pub world_snapshot: WorldSnapshotDto,
    pub control_intent: Option<ControlIntentDto>,
    pub combat_v2_mode: UniversalCombatRuntimeMode,
    pub combat_v2_capabilities: CombatCapabilitiesDto,
    pub combat_v2_drop_reason: Option<CombatDropReason>,
    pub combat_v2_telemetry: Option<TargetingTelemetryDto>,
    pub combat_v2_dispatch: Option<DispatchReceipt>,
    pub combat_v2_shadow: Option<CombatShadowDiffDto>,
    pub aimbot_active: bool,
    pub aimbot_status: String,
    pub aimbot_target: Option<String>,
    pub aimbot_target_bone: Option<UniversalAimPart>,
    pub aimbot_screen_distance: Option<f32>,
    pub aimbot_prediction_point: Option<Vec2>,
    pub aimbot_input_result: Option<String>,
    pub silent_aim_active: bool,
    pub silent_aim_status: String,
    pub silent_aim_target: Option<String>,
    pub silent_aim_redirect_point: Option<Vec3>,
    pub silent_aim_transaction_phase: String,
    pub silent_aim_input_replayed: bool,
    pub silent_aim_part_redirected: bool,
    pub silent_aim_restored: bool,
    pub silent_aim_restore_error: Option<String>,
    pub triggerbot_active: bool,
    pub triggerbot_status: String,
    pub triggerbot_target: Option<String>,
    pub triggerbot_prediction_point: Option<Vec2>,
    pub triggerbot_pending_ms: Option<u64>,
    pub triggerbot_roll: Option<u8>,
    pub triggerbot_input_result: Option<String>,
    pub esp_status: String,
    pub esp_players: usize,
    pub exact_scene_ready: bool,
    pub exact_players: usize,
    pub exact_parts: usize,
    pub exact_mesh_parts: usize,
    pub exact_block_parts: usize,
    pub exact_assets_pending: usize,
    pub exact_assets_loaded: usize,
    pub exact_assets_failed: usize,
    pub exact_parts_mapped: usize,
    pub exact_scan_status: String,
    pub exact_asset_error: String,
    pub updated_at_ms: u64,
}

pub struct UniversalEngine {
    pub(crate) input: WindowsInput,
    pub(crate) session_tools: SessionTools,
    pub(crate) visibility: VisibilityCache,
    pub(crate) viewport: ViewportTracker,
    pub(crate) last_viewport: Option<ViewportSample>,
    pub(crate) resolver: VelocityResolver,
    pub(crate) targeting_v2: TargetingEngine,
    pub(crate) dispatcher_v2: CombatDispatcher,
    pub(crate) combat_frame_v2: Option<CombatFrame>,
    pub(crate) render_players: Option<(u64, std::sync::Arc<[PlayerData]>)>,
    pub(in crate::games::universal::engine) exact_scene: ExactSceneCache,
    pub(in crate::games::universal::engine) world_depth: Option<crate::games::universal::engine::__world_depth::WorldDepth>,
    pub(in crate::games::universal::engine) aim_lock: Option<AimTargetLock>,
    pub(in crate::games::universal::engine) target_challenge: Option<TargetChallenge>,
    pub(in crate::games::universal::engine) air_state: AirState,
    pub(crate) silent_target: Option<PlayerKey>,
    pub(crate) silent_transaction: Option<SilentTransaction>,
    pub(crate) silent_restore_blocked: bool,
    pub(crate) reacquire_blocked: bool,
    pub(crate) trigger_target: Option<usize>,
    pub(crate) trigger_started: Option<Instant>,
    pub(crate) trigger_fired: Option<usize>,
    pub(crate) last_click: Option<Instant>,
    pub(crate) aimbot_backoff_until: Option<Instant>,
    pub(crate) trigger_backoff_until: Option<Instant>,
    pub(crate) click_sequence: u64,
    pub(crate) part_sequence: u64,
    pub(crate) v2_activation_epoch: u64,
    pub(crate) v2_was_active: bool,
    pub(crate) mouse_remainder: Vec2,
    pub(crate) last_aim_update: Option<Instant>,
    pub(crate) shake_offset: Vec2,
    pub(crate) observed_at_ms: u64,
    pub(crate) started: Instant,
    pub(crate) state: UniversalStateDto,
}

impl Default for UniversalEngine {
    fn default() -> Self {
        Self {
            input: WindowsInput::default(),
            session_tools: SessionTools::default(),
            visibility: VisibilityCache::default(),
            viewport: ViewportTracker::default(),
            last_viewport: None,
            resolver: VelocityResolver::default(),
            targeting_v2: TargetingEngine::default(),
            dispatcher_v2: CombatDispatcher::default(),
            combat_frame_v2: None,
            render_players: None,
            exact_scene: ExactSceneCache::default(),
            world_depth: None,
            aim_lock: None,
            target_challenge: None,
            air_state: AirState::default(),
            silent_target: None,
            silent_transaction: None,
            silent_restore_blocked: false,
            reacquire_blocked: false,
            trigger_target: None,
            trigger_started: None,
            trigger_fired: None,
            last_click: None,
            aimbot_backoff_until: None,
            trigger_backoff_until: None,
            click_sequence: 0,
            part_sequence: 0,
            v2_activation_epoch: 0,
            v2_was_active: false,
            mouse_remainder: Vec2::default(),
            last_aim_update: None,
            shake_offset: Vec2::default(),
            observed_at_ms: 0,
            started: Instant::now(),
            state: UniversalStateDto::default(),
        }
    }
}
