#![allow(non_upper_case_globals)]

use super::resolve::{add, data_model};
use super::*;
use crate::services::players::SampleTime;

const fps_max_counter_step: u32 = 4_000;
const fps_min_window: std::time::Duration = std::time::Duration::from_millis(400);

#[cfg(test)]
#[path = "../../../tests/unit/runtime/session/engine/frame_rate_tests.rs"]
mod frame_rate_tests;
#[cfg(test)]
#[path = "../../../tests/unit/runtime/session/engine/player_owner.rs"]
mod player_owner_tests;
#[cfg(test)]
#[path = "../../../tests/unit/runtime/session/engine/identity.rs"]
mod identity_tests;
#[cfg(test)]
#[path = "../../../tests/unit/runtime/session/engine/local_position.rs"]
mod local_position_tests;
mod frame_rate;
mod observations;
mod profile;
pub(super) use frame_rate::FrameRateTracker;

#[derive(Default)]
pub(super) struct LocalPosition {
    pub(super) position: Vec3,
    sample_time: Option<SampleTime>,
    available: bool,
}

impl LocalPosition {
    pub(super) fn sample(&mut self, position: Option<Vec3>, sample_time: SampleTime) {

        if self.sample_time.is_some_and(|previous| sample_time.id <= previous.id) {
            return;
        }
        let position = position.filter(|value| value.x.is_finite() && value.y.is_finite() && value.z.is_finite());

        self.sample_time = Some(sample_time);
        self.available = position.is_some();
        if let Some(position) = position {
            self.position = position;
        }

    }

    pub(super) fn sampled_at(&self) -> Option<std::time::Instant> {

        self.sample_time.filter(|_| self.available).map(|sample| sample.at)

    }

    pub(super) fn is_fresh(&self, now: std::time::Instant, max_age: std::time::Duration) -> bool {

        let age = self.sample_time.and_then(|sample| now.checked_duration_since(sample.at));
        self.available && age.is_some_and(|age| age <= max_age)

    }
}

struct SessionIdentity {
    data_model: usize,
    universe_id: Option<u64>,
    place_id: Option<u64>,
    generation: String,
    available: bool,
}

impl SessionIdentity {
    fn new(data_model: usize, universe_id: Option<u64>, place_id: Option<u64>) -> Self {

        Self {
            data_model,
            universe_id,
            place_id,
            generation: uuid::Uuid::new_v4().to_string(),
            available: true,
        }

    }

    fn refresh(&mut self, data_model: usize, universe_id: Option<u64>, place_id: Option<u64>) -> bool {

        if !self.available {

            self.data_model = data_model;
            self.universe_id = universe_id;
            self.place_id = place_id;
            self.available = true;
            return true;

        }
        if (self.data_model, self.universe_id, self.place_id) == (data_model, universe_id, place_id) {
            return false;
        }
        // a returning address must not recover an earlier target incarnation.
        *self = Self::new(data_model, universe_id, place_id);
        true

    }

    fn invalidate_owner(&mut self, data_model: usize) {

        *self = Self::new(data_model, None, None);
        self.available = false;

    }

    fn validate(&self, process: &dyn ProcessIo, base: usize, addresses: &ResolvedAddresses) -> Result<(), String> {

        if !self.available {
            return Err("target ownership is awaiting game identity".to_string());
        }
        let current_model = data_model(process, base).map_err(string_error)?;
        if current_model != self.data_model {
            return Err("player list belongs to an old Roblox session".to_string());
        }
        let current_ids = read_game_identity(process, current_model).map_err(string_error)?;
        if current_ids != (self.universe_id, self.place_id) {
            return Err("player list belongs to an old Roblox session".to_string());
        }

        let players_parent = Instance::new(process, addresses.players).parent().map_err(string_error)?;
        let workspace_parent = Instance::new(process, addresses.workspace).parent().map_err(string_error)?;
        let local_address = add(addresses.players, offsets::player::local_player()).map_err(string_error)?;
        let local_player: usize = read_value(process, local_address).map_err(string_error)?;
        let local_parent = Instance::new(process, addresses.local_player).parent().map_err(string_error)?;
        if players_parent.map(|parent| parent.address) != Some(current_model)
            || workspace_parent.map(|parent| parent.address) != Some(current_model)
            || local_player != addresses.local_player
            || local_parent.map(|parent| parent.address) != Some(addresses.players)
        {
            return Err("player list belongs to an old Roblox session".to_string());
        }
        Ok(())

    }
}

pub(crate) struct EngineSession {
    pub(crate) process_session: ProcessSession,
    identity: SessionIdentity,
    pub(crate) services: ServiceHub,
    pub(super) local_position: LocalPosition,
    pub(crate) local_root_address: usize,
    pub(super) local_character_address: usize,
    pub(super) local_generation: u64,
    pub(crate) local_team: usize,
    pub(crate) local_head: Option<crate::games::universal::avatar_visuals::HeadTarget>,
    pub(crate) head_error: Option<String>,
    pub(crate) render_fps: Option<f32>,
    pub(crate) render_fps_sampled_at: Option<std::time::Instant>,
    pub(crate) roblox_fps: Option<f32>,
    pub(crate) roblox_fps_sampled_at: Option<std::time::Instant>,
    fps_tracker: FrameRateTracker,
    pub(crate) ping_ms: Option<f32>,
    pub(crate) ping_sampled_at: Option<std::time::Instant>,
    ping_worker: super::ping::PingWorker,
    pub(crate) ball_telemetry: BallTelemetryDto,
    pub(super) ball_peak_id: Option<String>,
    pub(crate) ball_peak_speed: Option<f32>,
    pub(super) combat: CombatEngine,
    pub(super) cursor_viewport: crate::games::universal::engine::ViewportTracker,
    pub(super) target_outline: crate::games::bladeball::target_outline::OutlineWorker,
    pub(super) parry_visualizer: crate::games::bladeball::parry_visualizer::ParryVisualizer,
    pub(super) bladeball_debug_target: bool,
    player_mods: PlayerModsEngine,
    avatar_visuals: crate::games::universal::avatar_visuals::AvatarVisuals,
    fastflags: FastFlagEngine,
    ranked_tracker: RankedTrackerEngine,
    pub(super) ranked_player_names: Option<Vec<String>>,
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

        (self.identity.universe_id, self.identity.place_id)

    }

    pub(crate) fn target_generation(&self) -> &str {

        &self.identity.generation

    }

    pub(crate) fn rotate_target_generation(&mut self) {

        self.identity.generation = uuid::Uuid::new_v4().to_string();

    }

    pub(crate) fn require_current_target(&self) -> Result<(), String> {

        self.identity.validate(&self.process, self.process.module_base, &self.addresses)

    }

    pub fn attach(auth: AuthService) -> Result<Self, String> {

        let process = TargetProcess::attach(auth.clone()).map_err(|error| error.to_string())?;
        let addresses = resolve_addresses(&process, process.module_base).map_err(|error| error.to_string())?;
        let (universe_id, place_id) = read_game_identity(&process, addresses.data_model).unwrap_or_default();
        let identity = SessionIdentity::new(addresses.data_model, universe_id, place_id);

        let ping_reader = process.try_clone_reader().map_err(|error| error.to_string())?;
        let ping_worker = super::ping::PingWorker::spawn(ping_reader)?;
        ping_worker.request(addresses.data_model);

        let roster_reader = process.try_clone_reader().map_err(|error| error.to_string())?;
        let roster_worker = super::player_cache::RosterWorker::spawn(roster_reader)?;
        let motion_reader = process.try_clone_reader().map_err(|error| error.to_string())?;
        let motion_worker = super::player_cache::MotionWorker::spawn(motion_reader)?;

        let fastflags = FastFlagEngine::new(&process);
        let mut combat = CombatEngine::with_auth(auth.clone());
        let fury_reader = process.try_clone_reader().map_err(|error| error.to_string())?;
        combat.start_fury_reader(fury_reader)?;

        Ok(Self {
            process_session: ProcessSession { process, addresses },
            identity,
            services: ServiceHub::default(),

            local_position: LocalPosition::default(),
            local_root_address: 0,
            local_character_address: 0,
            local_generation: 0,
            local_team: 0,
            local_head: None,
            head_error: None,

            render_fps: None,
            render_fps_sampled_at: None,
            roblox_fps: None,
            roblox_fps_sampled_at: None,
            fps_tracker: FrameRateTracker::default(),
            ping_ms: None,
            ping_sampled_at: None,
            ping_worker,

            ball_telemetry: BallTelemetryDto::default(),
            ball_peak_id: None,
            ball_peak_speed: None,
            combat,
            cursor_viewport: Default::default(),
            target_outline: Default::default(),
            parry_visualizer: Default::default(),
            bladeball_debug_target: false,

            player_mods: PlayerModsEngine::default(),
            avatar_visuals: Default::default(),
            fastflags,
            ranked_tracker: RankedTrackerEngine::default(),
            ranked_player_names: None,
            home_player_actions: super::home::HomePlayerActions::default(),
            universal: UniversalEngine::with_auth(auth.clone()),
            violence_district: ViolenceDistrictEngine::new(auth),

            motion_worker,
            roster_worker,
        })

    }

    pub fn refresh(&mut self) -> Result<(), String> {

        let mut addresses =
            resolve_addresses(&self.process, self.process.module_base).map_err(|error| error.to_string())?;
        let owner_changed = player_owner_changed(&self.addresses, &addresses);
        let identity = read_game_identity(&self.process, addresses.data_model);
        if owner_changed {
            self.identity.invalidate_owner(addresses.data_model);
        }
        let identity_changed = match &identity {

            Ok((universe_id, place_id)) => self.identity.refresh(addresses.data_model, *universe_id, *place_id),
            Err(_) => false,

        };
        if owner_changed || identity_changed {

            self.ranked_player_names = None;
            self.reset_profile_state();
            // address-bound leases belong to the previous player/session, not its replacement.
            self.player_mods.invalidate();
            self.avatar_visuals = Default::default();
            self.home_player_actions = Default::default();

        }
        if addresses.data_model == self.addresses.data_model {
            addresses.ping = self.addresses.ping.clone();
        } else {

            self.ping_ms = None;
            self.ping_sampled_at = None;

        }
        if let Some((data_model, ping)) = self.ping_worker.poll()
            && data_model == addresses.data_model
        {
            addresses.ping = ping;
        }
        self.ping_worker.request(addresses.data_model);
        if addresses.render_engine != self.addresses.render_engine {

            self.roblox_fps = None;
            self.roblox_fps_sampled_at = None;

        }
        self.process_session.addresses = addresses;
        identity.map(|_| ()).map_err(string_error)

    }
}

fn read_game_identity(process: &dyn ProcessIo, data_model: usize) -> Result<(Option<u64>, Option<u64>), ProcessError> {

    let universe_id = read_value::<u64>(process, add(data_model, offsets::data_model::game_id())?)?;
    let place_id = read_value::<u64>(process, add(data_model, offsets::data_model::place_id())?)?;

    Ok(((universe_id != 0).then_some(universe_id), (place_id != 0).then_some(place_id)))

}

fn player_owner_changed(previous: &ResolvedAddresses, next: &ResolvedAddresses) -> bool {

    previous.data_model != next.data_model
        || previous.players != next.players
        || previous.workspace != next.workspace
        || previous.local_player != next.local_player

}

pub(super) fn anti_phantom_destination(ball: Vec3, local: Vec3) -> Option<Vec3> {

    let delta = Vec3 {
        x: local.x - ball.x,
        y: local.y - ball.y,
        z: local.z - ball.z,
    };
    let length = (delta.x * delta.x + delta.y * delta.y + delta.z * delta.z).sqrt();
    if !length.is_finite() || length <= f32::EPSILON {
        return None;
    }
    let scale = 1.5 / length;
    let destination = Vec3 {
        x: ball.x + delta.x * scale,
        y: ball.y + delta.y * scale,
        z: ball.z + delta.z * scale,
    };

    (destination.x.is_finite() && destination.y.is_finite() && destination.z.is_finite()).then_some(destination)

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

#[cfg(test)]
#[path = "../../../tests/unit/runtime/session/engine/test_support.rs"]
mod test_support;
