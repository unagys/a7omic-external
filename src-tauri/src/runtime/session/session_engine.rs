use super::*;
use std::time::Instant;

const __fps_max_counter_step: u32 = 4_000;
const __fps_min_window: std::time::Duration = std::time::Duration::from_millis(400);
const __local_position_max_age_ms: u64 = 1_000;

#[path = "engine/frame_rate.rs"]
mod frame_rate;
pub(super) use frame_rate::FrameRateTracker;

pub(crate) struct EngineSession {
    pub(crate) process_session: ProcessSession,
    pub(crate) attached_at_ms: u64,
    pub(crate) attached_at: Instant,
    pub(crate) services: ServiceHub,
    pub(crate) local_preview: Option<PlayerData>,
    pub(crate) local_position: Vec3,
    pub(crate) local_position_updated_at_ms: u64,
    pub(crate) local_root_address: usize,
    pub(crate) local_team: usize,
    pub(crate) render_fps: Option<f32>,
    pub(crate) roblox_fps: Option<f32>,
    pub(crate) input_captured: bool,
    pub(crate) input_capture_reason: Option<String>,
    input_capture: super::input_capture::Capture,
    fps_tracker: FrameRateTracker,
    pub(crate) ping_ms: Option<f32>,
    pub(crate) ping_sampled_at: Option<std::time::Instant>,
    player_mods: PlayerModsEngine,
    fastflags: FastFlagEngine,
    pub(super) home_player_actions: super::home::HomePlayerActions,
    pub(super) home_camera: crate::services::value_lease::ValueLease<usize>,
    pub(super) home_camera_address: usize,
    pub(super) home_camera_subject: Option<usize>,
    pub(super) home_position: crate::services::value_lease::ValueLease<Vec3>,
    pub(super) home_velocity: crate::services::value_lease::ValueLease<Vec3>,
    pub(super) home_root: usize,
    pub(super) home_fling: Option<super::home::HomeFling>,
    pub(crate) universal: UniversalEngine,
    pub(crate) freecam: universal::Freecam,
    pub(crate) mouse_free: crate::games::violence_district::__mouse_free::Cursor,
    pub(super) camera_teleport: Option<super::freecam::CameraTeleport>,
    pub(super) waypoint_teleport: Option<super::waypoints::WaypointTeleport>,
    pub(super) motion_worker: super::player_cache::MotionWorker,
    pub(super) roster_worker: super::player_cache::RosterWorker,
    pub(super) friend_worker: super::player_cache::FriendWorker,
    pub(super) friends: super::player_cache::FriendSnapshot,
    pub(super) friend_scope_user_id: Option<u64>,
    pub(super) friend_pending_user_id: Option<u64>,
    pub(super) friend_refresh_after_ms: u64,
}

impl EngineSession {
    pub(crate) fn update_input_capture(&mut self) {
        self.input_capture_reason = self.input_capture.refresh(
            self.process_session.addresses.data_model,
            self.process_session.addresses.user_input_service,
            Instant::now(),
        );
        self.input_captured = self.input_capture_reason.is_some();
    }

    pub(crate) fn pause_input_capture(&mut self) {
        self.input_capture.pause();
        self.input_captured = false;
        self.input_capture_reason = None;
    }

    pub(crate) fn game_identity(&self) -> (Option<u64>, Option<u64>) {
        let data_model = self.process_session.addresses.data_model;
        let universe_id = self
            .process
            .read::<u64>(data_model + offsets::data_model::__game_id)
            .ok()
            .filter(|value| *value != 0);
        let place_id = self
            .process
            .read::<u64>(data_model + offsets::data_model::__place_id)
            .ok()
            .filter(|value| *value != 0);
        (universe_id, place_id)
    }

    pub(crate) fn game_job_id(&self) -> Option<String> {
        read_string(
            &self.process,
            self.process_session.addresses.data_model + offsets::data_model::__job_id,
        )
        .ok()
        .and_then(normalize_job_id)
    }

    pub(crate) fn session_elapsed_ms(&self) -> u64 {
        self.attached_at.elapsed().as_millis().min(u64::MAX as u128) as u64
    }

    pub fn attach(auth: AuthService) -> Result<Self, String> {
        let process = TargetProcess::attach(auth.clone()).map_err(|error| error.to_string())?;
        let addresses =
            resolve_addresses(&process, process.module_base).map_err(|error| error.to_string())?;
        super::session_resolver::require_connection(&process, addresses.network_client)?;
        let roster_worker = super::player_cache::RosterWorker::spawn(
            process
                .try_clone_reader()
                .map_err(|error| error.to_string())?,
        )?;
        let motion_worker = super::player_cache::MotionWorker::spawn(
            process
                .try_clone_reader()
                .map_err(|error| error.to_string())?,
        )?;
        let friend_worker = super::player_cache::FriendWorker::spawn()?;
        let fastflags = FastFlagEngine::new(&process);
        let input_capture = super::input_capture::Capture::spawn(
            process
                .try_clone_reader()
                .map_err(|error| error.to_string())?,
        )?;
        let mouse_free = crate::games::violence_district::__mouse_free::Cursor::spawn(&process);
        let attached_at_ms = crate::shared::time::unix_ms();
        let attached_at = Instant::now();
        Ok(Self {
            process_session: ProcessSession { process, addresses },
            attached_at_ms,
            attached_at,
            services: ServiceHub::default(),
            local_preview: None,
            local_position: Vec3::default(),
            local_position_updated_at_ms: 0,
            local_root_address: 0,
            local_team: 0,
            render_fps: None,
            roblox_fps: None,
            input_captured: true,
            input_capture_reason: Some("Waiting for current Roblox input state".into()),
            input_capture,
            fps_tracker: FrameRateTracker::default(),
            ping_ms: None,
            ping_sampled_at: None,
            player_mods: PlayerModsEngine::default(),
            fastflags,
            home_player_actions: super::home::HomePlayerActions::default(),
            home_camera: Default::default(),
            home_camera_address: 0,
            home_camera_subject: None,
            home_position: Default::default(),
            home_velocity: Default::default(),
            home_root: 0,
            home_fling: None,
            universal: UniversalEngine::with_auth(auth),
            freecam: universal::Freecam::default(),
            mouse_free,
            camera_teleport: None,
            waypoint_teleport: None,
            motion_worker,
            roster_worker,
            friend_worker,
            friends: Default::default(),
            friend_scope_user_id: None,
            friend_pending_user_id: None,
            friend_refresh_after_ms: 0,
        })
    }

    pub fn refresh(&mut self) -> Result<(), String> {
        let addresses = resolve_addresses(&self.process, self.process.module_base)
            .map_err(|error| error.to_string())?;
        super::session_resolver::require_connection(&self.process, addresses.network_client)?;
        if addresses.data_model != self.addresses.data_model
            || addresses.network_client != self.addresses.network_client
        {
            return Err("the Roblox game session changed; attach again".to_string());
        }
        let previous_render_engine = self.addresses.render_engine;
        refresh_fps_state(
            &mut self.fps_tracker,
            &mut self.roblox_fps,
            previous_render_engine,
            addresses.render_engine,
        );
        self.process_session.addresses = addresses;
        Ok(())
    }

    pub(crate) fn require_connection(&self) -> Result<(), String> {
        super::session_resolver::require_connection(&self.process, self.addresses.network_client)
    }

    pub(crate) fn explorer_state(&self, request: &ExplorerRequestDto) -> ExplorerStateDto {
        crate::diagnostics::scan_explorer(&self.process, self.addresses.data_model, request)
            .unwrap_or_else(|error| ExplorerStateDto {
                errors: vec![error],
                ..Default::default()
            })
    }

    pub fn set_render_fps(&mut self, fps: f32) {
        self.render_fps = (fps.is_finite() && fps > 0.0).then_some(fps);
    }

    pub fn update_metrics(&mut self) {
        let sampled_at = std::time::Instant::now();
        self.ping_ms =
            read_metric(&self.process, self.addresses.ping_item).and_then(normalize_ping_ms);
        self.ping_sampled_at = self.ping_ms.map(|_| sampled_at);
        self.roblox_fps = read_value::<u32>(
            &self.process,
            self.addresses.render_engine + offsets::visual_engine::__frame_counter,
        )
        .ok()
        .and_then(|counter| self.fps_tracker.update(counter, sampled_at));
    }

    pub fn reset_profile_state(&mut self) {
        self.motion_worker.clear();
        self.home_player_actions = super::home::HomePlayerActions::default();
        self.home_fling = None;
        self.universal.reset_profile();
        self.freecam = universal::Freecam::default();
        self.camera_teleport = None;
        self.waypoint_teleport = None;
        self.services.players.clear(crate::shared::time::unix_ms());
        self.services.world.clear(crate::shared::time::unix_ms());
        self.local_preview = None;
        self.local_position = Vec3::default();
        self.local_position_updated_at_ms = 0;
        self.local_root_address = 0;
        self.local_team = 0;
    }

    pub(crate) fn update_world(
        &mut self,
        active_game: &mut Option<Box<dyn crate::games::game_runtime::GameRuntime>>,
        settings: &crate::settings::AppSettings,
        now: std::time::Instant,
    ) -> Result<(), String> {
        let Some(game) = active_game.as_mut() else {
            return Ok(());
        };
        let now_ms = crate::shared::time::unix_ms();
        if !local_position_is_fresh(self.local_position_updated_at_ms, now_ms) {
            return Ok(());
        }
        let Some(observation) = game.observe_world(self, now)? else {
            return Ok(());
        };
        self.services
            .world
            .commit_observation(observation, self.local_position, now_ms)?;
        let snapshot = self.services.world.snapshot();
        game.world_committed(settings, &snapshot, now_ms)
    }

    pub fn update_player_mods_profile(
        &mut self,
        settings: &crate::settings::PlayerModsSettings,
        foreground: bool,
        keys: MovementKeys,
        now: std::time::Instant,
    ) -> PlayerModsStateDto {
        self.player_mods.update(
            &self.process_session.process,
            self.process_session.addresses.workspace,
            self.process_session.addresses.local_player,
            settings,
            foreground,
            keys,
            now,
        )
    }

    pub fn restore_player_mods(&mut self) -> PlayerModsStateDto {
        let cleanup = self.process_session.process.cleanup();
        self.player_mods.restore(&cleanup)
    }

    pub fn update_fastflags_profile(
        &mut self,
        settings: &FastFlagSettings,
        now: std::time::Instant,
    ) -> FastFlagStateDto {
        self.fastflags
            .tick(&self.process_session.process, settings, now)
    }

    pub fn restore_fastflags(&mut self) -> FastFlagStateDto {
        let cleanup = self.process_session.process.cleanup();
        self.fastflags.restore_enabled(&cleanup)
    }

    pub fn scan_workspace(&self) -> Result<WorkspaceSnapshot, String> {
        crate::diagnostics::scan(&self.process, self.addresses.workspace)
    }

    pub fn staff_names(&self) -> Vec<String> {
        self.services
            .players
            .snapshot()
            .players
            .iter()
            .filter(|player| player.staff_signal)
            .map(|player| player.name.clone())
            .collect()
    }
}

pub(super) fn refresh_fps_state(
    tracker: &mut FrameRateTracker,
    fps: &mut Option<f32>,
    previous_render_engine: usize,
    current_render_engine: usize,
) {
    if previous_render_engine != current_render_engine {
        tracker.reset();
        *fps = None;
    }
}

pub(super) fn local_position_is_fresh(updated_at_ms: u64, now_ms: u64) -> bool {
    updated_at_ms != 0
        && updated_at_ms <= now_ms
        && now_ms - updated_at_ms <= __local_position_max_age_ms
}

fn normalize_job_id(value: String) -> Option<String> {
    let value = value.trim().trim_matches(['{', '}']);

    uuid::Uuid::parse_str(value)
        .ok()
        .map(|value| value.hyphenated().to_string())
}

#[cfg(test)]
mod freshness_tests {
    use super::*;

    #[test]
    fn local_position_must_be_current_and_not_from_the_future() {
        assert!(local_position_is_fresh(1_000, 2_000));
        assert!(!local_position_is_fresh(999, 2_000));
        assert!(!local_position_is_fresh(0, 2_000));
        assert!(!local_position_is_fresh(2_001, 2_000));
    }

    #[test]
    fn job_id_requires_a_uuid_and_uses_one_format() {
        assert_eq!(
            normalize_job_id("{ABCDEF12-3456-4789-ABCD-EF1234567890}".to_string()).as_deref(),
            Some("abcdef12-3456-4789-abcd-ef1234567890")
        );
        assert_eq!(normalize_job_id("".to_string()), None);
        assert_eq!(normalize_job_id("not-a-server-id".to_string()), None);
    }
}

impl std::ops::Deref for EngineSession {
    type Target = ProcessSession;

    fn deref(&self) -> &Self::Target {
        &self.process_session
    }
}

impl std::ops::DerefMut for EngineSession {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.process_session
    }
}
