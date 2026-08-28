use super::*;

const __FPS_MAX_COUNTER_STEP: u32 = 4_000;
const __FPS_MIN_WINDOW: std::time::Duration = std::time::Duration::from_millis(400);

#[derive(Clone, Copy)]
struct FrameCounterSample {
    counter: u32,
    sampled_at: std::time::Instant,
}

#[derive(Default)]
pub(super) struct FrameRateTracker {
    samples: std::collections::VecDeque<FrameCounterSample>,
}

impl FrameRateTracker {
    /**BEGIN update */
    pub(super) fn update(&mut self, counter: u32, sampled_at: std::time::Instant) -> Option<f32> {
        if self
            .samples
            .back()
            .is_some_and(|sample| counter.wrapping_sub(sample.counter) > __FPS_MAX_COUNTER_STEP)
        {
            self.samples.clear();
        }
        self.samples.push_back(FrameCounterSample {
            counter,
            sampled_at,
        });
        while self.samples.len() > 2
            && self.samples.get(1).is_some_and(|sample| {
                sampled_at.saturating_duration_since(sample.sampled_at) >= __FPS_MIN_WINDOW
            })
        {
            self.samples.pop_front();
        }
        let first = self.samples.front()?;
        let elapsed = sampled_at.saturating_duration_since(first.sampled_at);
        if elapsed < __FPS_MIN_WINDOW || elapsed.is_zero() {
            return None;
        }
        let frames = counter.wrapping_sub(first.counter);
        let fps = frames as f32 / elapsed.as_secs_f32();
        (fps.is_finite() && (0.0..=2_000.0).contains(&fps)).then_some(fps)
    }

    /**BEGIN reset */
    fn reset(&mut self) {
        self.samples.clear();
    }
}

pub(crate) struct EngineSession {
    pub(crate) process_session: ProcessSession,
    pub(crate) services: ServiceHub,
    pub(crate) local_position: Vec3,
    pub(crate) local_root_address: usize,
    pub(crate) local_team: usize,
    pub(crate) render_fps: Option<f32>,
    pub(crate) roblox_fps: Option<f32>,
    fps_tracker: FrameRateTracker,
    pub(crate) ping_ms: Option<f32>,
    pub(crate) ping_sampled_at: Option<std::time::Instant>,
    pub(crate) ball_telemetry: BallTelemetryDto,
    ball_peak_id: Option<String>,
    pub(crate) ball_peak_speed: Option<f32>,
    combat: CombatEngine,
    player_mods: PlayerModsEngine,
    fastflags: FastFlagEngine,
    ranked_tracker: RankedTrackerEngine,
    pub(super) home_player_actions: super::home::HomePlayerActions,
    pub(crate) universal: UniversalEngine,
    pub(crate) violence_district: ViolenceDistrictEngine,
    pub(super) motion_worker: super::player_cache::MotionWorker,
    pub(super) roster_worker: super::player_cache::RosterWorker,
}

impl EngineSession {
    pub(crate) fn ball_connection(&self) -> BallConnection {
        self.combat.ball_connection()
    }

    pub(crate) fn game_identity(&self) -> (Option<u64>, Option<u64>) {
        let data_model = self.process_session.addresses.data_model;
        let universe_id = self
            .process
            .read::<u64>(data_model + offsets::data_model::GAME_ID)
            .ok()
            .filter(|value| *value != 0);
        let place_id = self
            .process
            .read::<u64>(data_model + offsets::data_model::PLACE_ID)
            .ok()
            .filter(|value| *value != 0);
        (universe_id, place_id)
    }

    pub fn attach(auth: AuthService) -> Result<Self, String> {
        let process = TargetProcess::attach(auth.clone()).map_err(|error| error.to_string())?;
        let addresses =
            resolve_addresses(&process, process.module_base).map_err(|error| error.to_string())?;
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
        let fastflags = FastFlagEngine::new(&process);
        Ok(Self {
            process_session: ProcessSession { process, addresses },
            services: ServiceHub::default(),
            local_position: Vec3::default(),
            local_root_address: 0,
            local_team: 0,
            render_fps: None,
            roblox_fps: None,
            fps_tracker: FrameRateTracker::default(),
            ping_ms: None,
            ping_sampled_at: None,
            ball_telemetry: BallTelemetryDto::default(),
            ball_peak_id: None,
            ball_peak_speed: None,
            combat: CombatEngine::with_auth(auth.clone()),
            player_mods: PlayerModsEngine::default(),
            fastflags,
            ranked_tracker: RankedTrackerEngine::default(),
            home_player_actions: super::home::HomePlayerActions::default(),
            universal: UniversalEngine::with_auth(auth.clone()),
            violence_district: ViolenceDistrictEngine::new(auth),
            motion_worker,
            roster_worker,
        })
    }

    pub fn refresh(&mut self) -> Result<(), String> {
        self.process_session.addresses = resolve_addresses(&self.process, self.process.module_base)
            .map_err(|error| error.to_string())?;
        self.fps_tracker.reset();
        self.roblox_fps = None;
        Ok(())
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
            self.addresses.render_engine + offsets::visual_engine::FRAME_COUNTER,
        )
        .ok()
        .and_then(|counter| self.fps_tracker.update(counter, sampled_at));
    }

    pub fn update_combat(
        &mut self,
        settings: &AppSettings,
        activity: CombatActivity,
        guards: CombatGuards,
        input_allowed: bool,
        poll_interval_ms: f32,
        now: std::time::Instant,
    ) -> Result<CombatUpdate, String> {
        let players = self.services.players.snapshot();
        let closest_player_distance = players
            .players
            .iter()
            .filter(|player| !settings.team_check || !player.teammate)
            .map(|player| player.distance)
            .filter(|distance| distance.is_finite())
            .min_by(f32::total_cmp);
        let mut update = self.combat.update(
            &self.process_session.process,
            self.process_session.addresses.workspace,
            self.process_session.addresses.local_player,
            self.ping_ms,
            self.render_fps,
            settings,
            activity,
            guards,
            closest_player_distance,
            input_allowed,
            poll_interval_ms,
            now,
        )?;
        let display_speed = update.ball.stable_speed.or(update.ball.speed);
        if update.ball.ball_id != self.ball_peak_id {
            self.ball_peak_id = update.ball.ball_id.clone();
            self.ball_peak_speed = display_speed;
        } else if let Some(speed) = display_speed
            && self.ball_peak_speed.is_none_or(|peak| speed > peak)
        {
            self.ball_peak_speed = Some(speed);
        }
        self.ball_telemetry = update.ball.clone();
        update.ball = self.ball_telemetry.clone();
        Ok(update)
    }

    pub fn clear_combat_input(&mut self) {
        self.combat.clear_input();
    }

    pub fn reset_profile_state(&mut self) {
        self.motion_worker.clear();
        self.clear_universal_input();
        self.combat.reset_profile();
        self.universal.reset_profile();
        self.violence_district.reset();
        self.ranked_tracker = RankedTrackerEngine::default();
        self.services.players.clear(crate::shared::time::unix_ms());
        self.local_position = Vec3::default();
        self.local_root_address = 0;
        self.local_team = 0;
        self.ball_telemetry = BallTelemetryDto::default();
        self.ball_peak_id = None;
        self.ball_peak_speed = None;
    }

    pub fn restore_violence_district(&mut self) -> Result<(), String> {
        let cleanup = self.process_session.process.cleanup();
        self.violence_district.restore(&cleanup)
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

    pub fn update_ranked_tracker(&mut self, settings: &AppSettings) -> RankedTrackerStateDto {
        let snapshot = self.ranked_snapshot().unwrap_or_else(|_| RankedSnapshot {
            universe_id: self
                .process
                .read(self.addresses.data_model + offsets::data_model::GAME_ID)
                .unwrap_or_default(),
            place_id: self
                .process
                .read(self.addresses.data_model + offsets::data_model::PLACE_ID)
                .unwrap_or_default(),
            ..Default::default()
        });
        self.ranked_tracker.tick(snapshot, &settings.ranked_tracker)
    }

    fn ranked_snapshot(&self) -> Result<RankedSnapshot, String> {
        let data_model = self.addresses.data_model;
        let universe_id = self
            .process
            .read(data_model + offsets::data_model::GAME_ID)
            .map_err(string_error)?;
        let place_id = self
            .process
            .read(data_model + offsets::data_model::PLACE_ID)
            .map_err(string_error)?;
        let game_loaded = self
            .process
            .read::<u8>(data_model + offsets::data_model::GAME_LOADED)
            .map(|value| value != 0)
            .unwrap_or(false);
        let local = Instance::new(&self.process, self.addresses.local_player);
        let display_name = read_string(
            &self.process,
            self.addresses.local_player + offsets::player::DISPLAY_NAME,
        )
        .ok()
        .filter(|name| !name.trim().is_empty())
        .or_else(|| local.name().ok())
        .unwrap_or_default();
        let elo = read_ranked_elo(&self.process, local);
        let player_names = Instance::new(&self.process, self.addresses.players)
            .children()
            .map_err(string_error)?
            .into_iter()
            .filter_map(|player| player.name().ok())
            .filter(|name| !name.is_empty())
            .collect();
        Ok(RankedSnapshot {
            universe_id,
            place_id,
            selected_game: 0,
            data_ready: data_model != 0 && self.addresses.local_player != 0,
            game_loaded,
            display_name,
            elo,
            player_names,
        })
    }

    #[cfg(test)]
    pub fn update_auto_parry(
        &mut self,
        settings: &AutoParrySettings,
        activity: FeatureActivity,
        input_allowed: bool,
        poll_interval_ms: f32,
        now: std::time::Instant,
    ) -> Result<BallTelemetryDto, String> {
        let settings = AppSettings {
            auto_parry: settings.clone(),
            ..Default::default()
        };
        self.update_combat(
            &settings,
            CombatActivity {
                auto_parry: activity.auto_parry,
                humanizer: activity.humanizer,
                auto_curve: activity.auto_curve,
                ..Default::default()
            },
            CombatGuards::default(),
            input_allowed,
            poll_interval_ms,
            now,
        )
        .map(|update| update.ball)
    }

    pub fn scan_workspace(&self) -> Result<WorkspaceSnapshot, String> {
        crate::diagnostics::scan(&self.process, self.addresses.workspace)
    }

    pub fn recorder_world(&self) -> RecorderWorldDto {
        RecorderWorldDto {
            local_position: self.local_position,
            ping_ms: self.ping_ms,
            players: self
                .services
                .players
                .snapshot()
                .players
                .iter()
                .map(|player| RecorderPlayerDto {
                    name: player.name.clone(),
                    equipped_ability: player.equipped_ability.clone(),
                    distance: player.distance,
                    position: player.parts.get("HumanoidRootPart").copied(),
                    velocity: player.root_velocity,
                })
                .collect(),
        }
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
