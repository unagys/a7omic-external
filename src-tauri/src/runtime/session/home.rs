use super::session_resolver::{humanoid, read_user_id};
use super::*;
use std::time::{Duration, Instant};

const __fling_duration: Duration = Duration::from_millis(750);
const __fling_prediction_seconds: f32 = 0.03;
const __fling_target_speed_limit: f32 = 240.0;
const __fling_world_limit: f32 = 1_000_000.0;

#[derive(Clone, Debug, Default, serde::Serialize)]
pub(crate) struct HomePlayerActions {
    pub(crate) fling: Option<String>,
    pub(crate) fling_sequence: u64,
    pub(crate) fling_status: String,
    pub(crate) fling_error: Option<String>,
    pub(crate) spectate: Option<String>,
    pub(crate) track: Option<String>,
    pub(crate) priority: std::collections::BTreeSet<String>,
    pub(crate) ignored: std::collections::BTreeSet<String>,
    #[serde(skip)]
    pub(crate) spectate_key: Option<crate::services::players::PlayerKey>,
    #[serde(skip)]
    pub(crate) track_key: Option<crate::services::players::PlayerKey>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HomePlayerAction {
    Fling,
    Ignore,
    Priority,
    Teleport,
    Spectate,
    Track,
}

#[derive(Clone, Debug)]
pub(crate) struct HomePlayerSelector {
    pub(crate) user_id: Option<u64>,
    pub(crate) name: String,
    pub(crate) player_generation: u64,
    pub(crate) target_generation: String,
}

#[derive(Clone, Debug)]
pub(crate) struct HomeSnapshot {
    pub(crate) universe_id: Option<u64>,
    pub(crate) place_id: Option<u64>,
    pub(crate) job_id: Option<String>,
    pub(crate) server_region: Option<String>,
    pub(crate) session_started_at_ms: u64,
    pub(crate) session_elapsed_ms: u64,
    pub(crate) user_id: Option<u64>,
    pub(crate) name: String,
    pub(crate) display_name: String,
    pub(crate) player_count: usize,
    pub(crate) ping_ms: Option<f32>,
    pub(crate) local_player: Option<crate::services::players::PlayerSnapshot>,
    pub(crate) player_roster: PlayerRosterSnapshot,
    pub(crate) player_actions: HomePlayerActions,
}

struct ResolvedPlayer<'a> {
    instance: Instance<'a>,
    key: String,
    identity: crate::services::players::PlayerKey,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct FlingFrame {
    position: Vec3,
    linear_velocity: Vec3,
    angular_velocity: Vec3,
}

pub(super) struct HomeFling {
    selector: HomePlayerSelector,
    player: String,
    local_root: usize,
    started_at: Instant,
    step: u64,
    restoring: bool,
    finish_status: &'static str,
    failure: Option<String>,
    position: crate::services::value_lease::ValueLease<Vec3>,
    linear_velocity: crate::services::value_lease::ValueLease<Vec3>,
    angular_velocity: crate::services::value_lease::ValueLease<Vec3>,
}

impl HomeFling {
    fn new(
        selector: HomePlayerSelector,
        player: String,
        local_root: usize,
        started_at: Instant,
    ) -> Self {
        Self {
            selector,
            player,
            local_root,
            started_at,
            step: 0,
            restoring: false,
            finish_status: "succeeded",
            failure: None,
            position: Default::default(),
            linear_velocity: Default::default(),
            angular_velocity: Default::default(),
        }
    }

    fn apply(
        &mut self,
        process: &dyn crate::process::ProcessMemory,
        frame: FlingFrame,
    ) -> Result<(), String> {
        self.position.apply(
            process,
            fling_field(self.local_root, offsets::primitive::__position, "position")?,
            frame.position,
        )?;
        self.linear_velocity.apply(
            process,
            fling_field(
                self.local_root,
                offsets::primitive::__assembly_linear_velocity,
                "linear velocity",
            )?,
            frame.linear_velocity,
        )?;
        self.angular_velocity.apply(
            process,
            fling_field(
                self.local_root,
                offsets::primitive::__assembly_angular_velocity,
                "angular velocity",
            )?,
            frame.angular_velocity,
        )?;
        self.step = self.step.saturating_add(1);
        Ok(())
    }

    fn restore(&mut self, process: &dyn crate::process::ProcessMemory) -> Result<(), String> {
        let angular = self.angular_velocity.restore(process);
        let linear = self.linear_velocity.restore(process);
        let position = self.position.restore(process);
        let errors = angular
            .err()
            .into_iter()
            .chain(linear.err())
            .chain(position.err())
            .collect::<Vec<_>>();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    fn commit(&mut self) {
        self.angular_velocity.commit();
        self.linear_velocity.commit();
        self.position.commit();
    }
}

impl EngineSession {
    pub(crate) fn home_player_actions(&self) -> &HomePlayerActions {
        &self.home_player_actions
    }

    pub(crate) fn home_snapshot(&mut self) -> HomeSnapshot {
        let local = Instance::new(&self.process, self.addresses.local_player);
        let name = local.name().unwrap_or_default();
        let display_name = read_string(
            &self.process,
            self.addresses.local_player + offsets::player::__display_name,
        )
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| name.clone());
        let user_id = read_user_id(&self.process, self.addresses.local_player);
        let local_player = self.services.players.local();
        let player_roster = self.services.players.snapshot();
        let player_count = human_player_count(&player_roster.players);
        let (universe_id, place_id) = self.game_identity();
        HomeSnapshot {
            universe_id,
            place_id,
            job_id: self.game_job_id(),
            server_region: self.current_server_region(),
            session_started_at_ms: self.attached_at_ms,
            session_elapsed_ms: self.session_elapsed_ms(),
            user_id,
            name,
            display_name,
            player_count,
            ping_ms: read_metric(&self.process, self.addresses.ping_item)
                .and_then(normalize_ping_ms),
            local_player,
            player_roster,
            player_actions: self.home_player_actions.clone(),
        }
    }

    fn current_server_region(&self) -> Option<String> {
        let data_model = Instance::new(&self.process, self.process_session.addresses.data_model);
        let replicated_storage = data_model.find_class("ReplicatedStorage").ok().flatten()?;
        ["ServerRegion", "CountryCode"]
            .into_iter()
            .find_map(
                |name| match replicated_storage.typed_attribute(name).ok().flatten()? {
                    crate::sdk::AttributeValue::String(value) => normalize_server_region(value),
                    _ => None,
                },
            )
    }

    pub(crate) fn set_home_player_action(
        &mut self,
        action: HomePlayerAction,
        selector: HomePlayerSelector,
        enabled: bool,
    ) -> Result<HomePlayerActions, String> {
        if !enabled {
            let current = match action {
                HomePlayerAction::Fling => self.home_player_actions.fling.as_ref(),
                HomePlayerAction::Ignore | HomePlayerAction::Priority => None,
                HomePlayerAction::Track => self.home_player_actions.track.as_ref(),
                HomePlayerAction::Spectate => self.home_player_actions.spectate.as_ref(),
                HomePlayerAction::Teleport => None,
            };
            if current.is_some_and(|key| *key != player_key(selector.user_id, &selector.name)) {
                return Err("selected player changed; refresh the player list".to_string());
            }
        }
        match action {
            HomePlayerAction::Fling if enabled => {
                self.start_fling(selector)?;
            }
            HomePlayerAction::Fling => {
                self.cancel_home_fling()?;
            }
            HomePlayerAction::Ignore | HomePlayerAction::Priority => {
                let player = self.resolve_player(&selector)?;
                let (key, identity) = (player.key, player.identity);
                if action == HomePlayerAction::Priority {
                    if enabled {
                        self.home_player_actions.priority.insert(key.clone());
                        self.home_player_actions.ignored.remove(&key);
                    } else {
                        self.home_player_actions.priority.remove(&key);
                    }
                } else if enabled {
                    self.home_player_actions.ignored.insert(key.clone());
                    self.home_player_actions.priority.remove(&key);
                } else {
                    self.home_player_actions.ignored.remove(&key);
                }
                let priority = self.home_player_actions.priority.contains(&key);
                let ignored = self.home_player_actions.ignored.contains(&key);
                if !self.services.players.set_player_status(
                    identity,
                    priority,
                    ignored,
                    crate::shared::time::unix_ms(),
                ) {
                    return Err("player generation changed; refresh the player list".to_string());
                }
            }
            HomePlayerAction::Teleport => {
                let player = self.resolve_player(&selector)?;
                let address = player.instance.address;
                self.teleport_to(address)?;
            }
            HomePlayerAction::Spectate if enabled => {
                let player = self.resolve_player(&selector)?;
                let (address, key, identity) =
                    (player.instance.address, player.key, player.identity);
                self.write_camera_subject(address)?;
                self.home_player_actions.spectate = Some(key);
                self.home_player_actions.spectate_key = Some(identity);
            }
            HomePlayerAction::Spectate => {
                self.restore_spectate()?;
                self.home_player_actions.spectate = None;
            }
            HomePlayerAction::Track if enabled => {
                let player = self.resolve_player(&selector)?;
                let (key, identity) = (player.key, player.identity);
                self.home_player_actions.track_key = Some(identity);
                self.home_player_actions.track = Some(key);
            }
            HomePlayerAction::Track => {
                self.home_player_actions.track = None;
                self.home_player_actions.track_key = None;
            }
        }
        Ok(self.home_player_actions.clone())
    }

    pub(crate) fn clear_home_player_actions(&mut self) -> Result<(), String> {
        self.home_player_actions.track = None;
        self.home_player_actions.track_key = None;
        self.home_player_actions.priority.clear();
        self.home_player_actions.ignored.clear();
        let fling = self.cancel_home_fling();
        let camera = self.restore_spectate();
        let root = self.restore_teleport();
        let errors = fling
            .err()
            .into_iter()
            .chain(camera.err())
            .chain(root.err())
            .collect::<Vec<_>>();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    pub(crate) fn home_fling_active(&self) -> bool {
        self.home_fling.is_some()
    }

    pub(crate) fn fail_home_fling(&mut self, error: String) -> Result<bool, String> {
        let Some(mut fling) = self.home_fling.take() else {
            return Ok(false);
        };
        fling.restoring = true;
        fling.finish_status = "failed";
        fling.failure = Some(error);
        self.finish_home_fling(fling)
    }

    pub(crate) fn update_home_targets(&mut self, now: Instant) -> Result<bool, String> {
        let roster = self.services.players.snapshot();
        let mut changed = self.update_home_fling(&roster, now)?;
        if !matches!(
            roster.status,
            PlayerRosterStatus::Ready | PlayerRosterStatus::Empty
        ) {
            return Ok(changed);
        }
        let contains = |key| roster.players.iter().any(|player| player.key == key);
        if self
            .home_player_actions
            .track_key
            .is_some_and(|key| !contains(key))
        {
            self.home_player_actions.track = None;
            self.home_player_actions.track_key = None;
            changed = true;
        }
        if self
            .home_player_actions
            .spectate_key
            .is_some_and(|key| !contains(key))
            || (self.home_camera_subject.is_some()
                && self.home_camera_subject != Some(self.read_camera_subject()?))
        {
            self.restore_spectate()?;
            changed = true;
        }
        Ok(changed)
    }

    fn resolve_player(&self, selector: &HomePlayerSelector) -> Result<ResolvedPlayer<'_>, String> {
        let roster = self.services.players.snapshot();
        self.resolve_player_in_roster(selector, &roster)
    }

    fn resolve_player_in_roster<'a>(
        &'a self,
        selector: &HomePlayerSelector,
        roster: &PlayerRosterSnapshot,
    ) -> Result<ResolvedPlayer<'a>, String> {
        if roster.status != PlayerRosterStatus::Ready {
            return Err("player roster is not ready; refresh the player list".to_string());
        }
        for player in roster.players.iter() {
            if player.key.player_address == self.addresses.local_player || player.bot {
                continue;
            }
            let user_id = player.user_id;
            let name = &player.name;
            let matches = selector
                .user_id
                .zip(user_id)
                .is_some_and(|(expected, actual)| expected == actual)
                || (selector.user_id.is_none() && name.eq_ignore_ascii_case(&selector.name));
            if matches {
                if selector.player_generation != player.key.generation {
                    return Err("player generation changed; refresh the player list".to_string());
                }
                let instance = Instance::new(&self.process, player.key.player_address);
                let character = instance.model().map_err(string_error)?;
                if character.is_none_or(|character| character.address != player.character_address)
                    || read_user_id(&self.process, player.key.player_address) != user_id
                {
                    return Err("player generation changed; refresh the player list".to_string());
                }
                return Ok(ResolvedPlayer {
                    instance,
                    key: player_key(user_id, name),
                    identity: player.key,
                });
            }
        }
        Err("player is no longer in the server".to_string())
    }

    fn start_fling(&mut self, selector: HomePlayerSelector) -> Result<(), String> {
        self.cancel_home_fling()?;
        self.stop_freecam()?;
        self.clear_universal_input(true)?;
        if let Some(error) = self.restore_player_mods().last_error {
            return Err(format!("player modifier release failed: {error}"));
        }
        self.restore_teleport()?;
        let (target_player, player) = {
            let target = self.resolve_player(&selector)?;
            (target.instance.address, target.key)
        };
        let local_root = root_primitive(&self.process, self.addresses.local_player)?;
        validate_fling_root(&self.process_session.process, local_root)?;
        let mut fling = HomeFling::new(selector, player.clone(), local_root, Instant::now());
        self.home_player_actions.fling_sequence =
            self.home_player_actions.fling_sequence.saturating_add(1);
        self.home_player_actions.fling = Some(player);
        self.home_player_actions.fling_status = "running".to_string();
        self.home_player_actions.fling_error = None;
        let result = read_fling_frame(&self.process, target_player, fling.step)
            .and_then(|frame| fling.apply(&self.process_session.process, frame));
        if let Err(error) = result {
            fling.restoring = true;
            fling.finish_status = "failed";
            fling.failure = Some(error);
            return self
                .finish_home_fling(fling)
                .and_then(|_| Err("fling failed before its first frame".to_string()));
        }
        fling.step = fling.step.saturating_add(1);
        self.home_fling = Some(fling);
        Ok(())
    }

    fn update_home_fling(
        &mut self,
        roster: &PlayerRosterSnapshot,
        now: Instant,
    ) -> Result<bool, String> {
        let Some(mut fling) = self.home_fling.take() else {
            return Ok(false);
        };
        if fling.restoring || now.saturating_duration_since(fling.started_at) >= __fling_duration {
            fling.restoring = true;
            return self.finish_home_fling(fling);
        }
        let result = (|| {
            if roster.status != PlayerRosterStatus::Ready {
                return Err("fling target roster is no longer ready".to_string());
            }
            let target_player = self
                .resolve_player_in_roster(&fling.selector, roster)?
                .instance
                .address;
            let current_root = root_primitive(&self.process, self.addresses.local_player)?;
            if current_root != fling.local_root {
                return Err("local character changed during fling".to_string());
            }
            let frame = read_fling_frame(&self.process, target_player, fling.step)?;
            fling.apply(&self.process_session.process, frame)
        })();
        if let Err(error) = result {
            fling.restoring = true;
            fling.finish_status = "failed";
            fling.failure = Some(error);
            return self.finish_home_fling(fling);
        }
        fling.step = fling.step.saturating_add(1);
        self.home_fling = Some(fling);
        Ok(false)
    }

    fn finish_home_fling(&mut self, mut fling: HomeFling) -> Result<bool, String> {
        match self.restore_home_fling(&mut fling) {
            Ok(None) => {
                let failure = fling.failure.take();
                self.home_player_actions.fling = None;
                self.home_player_actions.fling_status = fling.finish_status.to_string();
                self.home_player_actions.fling_error.clone_from(&failure);
                failure.map_or(Ok(true), Err)
            }
            Ok(Some(error)) => {
                self.home_player_actions.fling = None;
                self.home_player_actions.fling_status = "failed".to_string();
                self.home_player_actions.fling_error = Some(error.clone());
                Err(error)
            }
            Err(restore) => {
                let error = fling.failure.as_ref().map_or_else(
                    || format!("fling cleanup is pending: {restore}"),
                    |failure| format!("{failure}; fling cleanup is pending: {restore}"),
                );
                fling.restoring = true;
                self.home_player_actions.fling = Some(fling.player.clone());
                self.home_player_actions.fling_status = "cleanup_pending".to_string();
                self.home_player_actions.fling_error = Some(error.clone());
                self.home_fling = Some(fling);
                Err(error)
            }
        }
    }

    fn restore_home_fling(&self, fling: &mut HomeFling) -> Result<Option<String>, String> {
        let current_root = root_primitive(&self.process, self.addresses.local_player)
            .map_err(|error| format!("fling local root validation failed: {error}"))?;
        if current_root != fling.local_root {
            fling.commit();
            return Ok(Some(
                "local character changed; stale fling memory was not written during cleanup"
                    .to_string(),
            ));
        }
        fling
            .restore(&self.process_session.process.cleanup())
            .map_err(|error| format!("fling restore failed: {error}"))?;
        Ok(None)
    }

    fn cancel_home_fling(&mut self) -> Result<bool, String> {
        let Some(mut fling) = self.home_fling.take() else {
            return Ok(false);
        };
        fling.restoring = true;
        fling.finish_status = "cancelled";
        fling.failure = None;
        self.finish_home_fling(fling)
    }

    fn teleport_to(&mut self, player: usize) -> Result<(), String> {
        let target_root = root_primitive(&self.process, player)?;
        let target_position = self
            .process
            .read::<Vec3>(target_root + offsets::primitive::__position)
            .map_err(string_error)?;
        let destination = Vec3 {
            x: target_position.x,
            y: target_position.y + 3.0,
            z: target_position.z,
        };
        self.teleport_to_position(destination)
    }

    pub(super) fn teleport_to_position(&mut self, destination: Vec3) -> Result<(), String> {
        self.stop_freecam()?;
        self.clear_universal_input(true)?;
        if let Some(error) = self.restore_player_mods().last_error {
            return Err(format!("player modifier release failed: {error}"));
        }
        self.restore_teleport()?;
        let local_root = root_primitive(&self.process, self.addresses.local_player)?;
        if !destination.x.is_finite() || !destination.y.is_finite() || !destination.z.is_finite() {
            return Err("player position is invalid".to_string());
        }
        self.home_root = local_root;
        let result = self
            .home_position
            .apply(
                &self.process_session.process,
                local_root + offsets::primitive::__position,
                destination,
            )
            .and_then(|_| {
                self.home_velocity.apply(
                    &self.process_session.process,
                    local_root + offsets::primitive::__assembly_linear_velocity,
                    Vec3::default(),
                )
            });
        if let Err(error) = result {
            return Err(match self.restore_teleport() {
                Ok(()) => error,
                Err(rollback) => format!("{error}; teleport rollback: {rollback}"),
            });
        }
        self.home_position.commit();
        self.home_velocity.commit();
        self.home_root = 0;
        Ok(())
    }

    pub(crate) fn click_teleport(
        &mut self,
        max_distance: f32,
        now: std::time::Instant,
    ) -> Result<Vec3, String> {
        let destination = universal::click_tp_destination(
            &self.universal,
            &self.process_session.process,
            self.process_session.addresses.workspace,
            max_distance,
            now,
        );
        let result = destination.and_then(|destination| {
            self.teleport_to_position(destination)?;
            Ok(destination)
        });
        self.universal.record_click_tp(&result);
        result
    }

    fn write_camera_subject(&mut self, player_address: usize) -> Result<(), String> {
        let subject = humanoid(&self.process, player_address)?;
        let camera = current_camera(&self.process, self.addresses.workspace)?;
        if self.home_camera.active() && self.home_camera_address != camera {
            return Err("camera changed while spectating; restore is pending".to_string());
        }
        self.home_camera_address = camera;
        self.home_camera_subject = None;
        if let Err(error) = self.home_camera.apply(
            &self.process_session.process,
            camera + offsets::camera::__camera_subject,
            subject,
        ) {
            return Err(match self.restore_spectate() {
                Ok(()) => error,
                Err(restore) => format!("{error}; spectate rollback: {restore}"),
            });
        }
        self.home_camera_subject = Some(subject);
        Ok(())
    }

    fn read_camera_subject(&self) -> Result<usize, String> {
        let camera = current_camera(&self.process, self.addresses.workspace)?;
        self.process
            .read(camera + offsets::camera::__camera_subject)
            .map_err(string_error)
    }

    pub(super) fn restore_spectate(&mut self) -> Result<(), String> {
        if self.home_camera.active() {
            let camera = current_camera(&self.process, self.addresses.workspace)?;
            if camera != self.home_camera_address {
                return Err(
                    "camera changed; spectate restore requires the original camera".to_string(),
                );
            }
            let subject = self.read_camera_subject()?;
            if self
                .home_camera_subject
                .is_some_and(|owned| owned != subject)
            {
                self.home_camera.commit();
            } else {
                self.home_camera
                    .restore(&self.process_session.process.cleanup())?;
            }
        }
        self.home_camera_address = 0;
        self.home_camera_subject = None;
        self.home_player_actions.spectate = None;
        self.home_player_actions.spectate_key = None;
        Ok(())
    }

    fn restore_teleport(&mut self) -> Result<(), String> {
        if !self.home_position.active() && !self.home_velocity.active() {
            return Ok(());
        }
        if root_primitive(&self.process, self.addresses.local_player)? != self.home_root {
            return Err(
                "character changed; teleport rollback requires the original root".to_string(),
            );
        }
        let cleanup = self.process_session.process.cleanup();
        let velocity = self.home_velocity.restore(&cleanup);
        let position = self.home_position.restore(&cleanup);
        let errors = velocity
            .err()
            .into_iter()
            .chain(position.err())
            .collect::<Vec<_>>();
        if !errors.is_empty() {
            return Err(errors.join("; "));
        }
        self.home_root = 0;
        Ok(())
    }
}

pub(super) fn player_key(user_id: Option<u64>, name: &str) -> String {
    user_id.map_or_else(|| name.to_string(), |value| value.to_string())
}

fn fling_field(root: usize, offset: usize, field: &str) -> Result<usize, String> {
    root.checked_add(offset)
        .ok_or_else(|| format!("fling {field} address overflowed"))
}

fn validate_fling_vector(value: Vec3, field: &str, limit: f32) -> Result<Vec3, String> {
    if ![value.x, value.y, value.z]
        .into_iter()
        .all(|component| component.is_finite() && component.abs() <= limit)
    {
        return Err(format!("fling {field} is invalid"));
    }
    Ok(value)
}

fn fling_magnitude(value: Vec3) -> f32 {
    (value.x * value.x + value.y * value.y + value.z * value.z).sqrt()
}

fn clamp_fling_velocity(value: Vec3) -> Result<Vec3, String> {
    let value = validate_fling_vector(value, "target velocity", __fling_world_limit)?;
    let speed = fling_magnitude(value);
    if speed <= __fling_target_speed_limit || speed <= f32::EPSILON {
        return Ok(value);
    }
    let scale = __fling_target_speed_limit / speed;
    Ok(Vec3 {
        x: value.x * scale,
        y: value.y * scale,
        z: value.z * scale,
    })
}

fn fling_contact_position(target: Vec3, velocity: Vec3, step: u64) -> Result<Vec3, String> {
    let target = validate_fling_vector(target, "target position", __fling_world_limit)?;
    let velocity = clamp_fling_velocity(velocity)?;
    let offsets = [
        Vec3 {
            x: 0.0,
            y: 0.5,
            z: 0.0,
        },
        Vec3 {
            x: 0.0,
            y: 1.5,
            z: 0.0,
        },
        Vec3 {
            x: 0.0,
            y: -0.75,
            z: 0.0,
        },
        Vec3 {
            x: 1.25,
            y: 0.5,
            z: 0.0,
        },
        Vec3 {
            x: -1.25,
            y: 0.5,
            z: 0.0,
        },
        Vec3 {
            x: 0.0,
            y: 0.5,
            z: 1.25,
        },
        Vec3 {
            x: 0.0,
            y: 0.5,
            z: -1.25,
        },
        Vec3 {
            x: 0.0,
            y: 2.0,
            z: 0.0,
        },
    ];
    let offset = offsets[step as usize % offsets.len()];
    validate_fling_vector(
        Vec3 {
            x: target.x + velocity.x * __fling_prediction_seconds + offset.x,
            y: target.y + velocity.y * __fling_prediction_seconds + offset.y,
            z: target.z + velocity.z * __fling_prediction_seconds + offset.z,
        },
        "contact position",
        __fling_world_limit,
    )
}

fn fling_impulse(step: u64) -> (Vec3, Vec3) {
    let linear = match step % 4 {
        0 => Vec3 {
            x: 600.0,
            y: 280.0,
            z: 0.0,
        },
        1 => Vec3 {
            x: -600.0,
            y: 280.0,
            z: 0.0,
        },
        2 => Vec3 {
            x: 0.0,
            y: 280.0,
            z: 600.0,
        },
        _ => Vec3 {
            x: 0.0,
            y: 280.0,
            z: -600.0,
        },
    };
    let angular = Vec3 {
        x: 0.0,
        y: if step % 2 == 0 { 900.0 } else { -900.0 },
        z: 0.0,
    };
    (linear, angular)
}

fn read_fling_frame(
    process: &TargetProcess,
    player: usize,
    step: u64,
) -> Result<FlingFrame, String> {
    let target_root = root_primitive(process, player)?;
    let target_position = process
        .read::<Vec3>(fling_field(
            target_root,
            offsets::primitive::__position,
            "target position",
        )?)
        .map_err(string_error)?;
    let target_velocity = process
        .read::<Vec3>(fling_field(
            target_root,
            offsets::primitive::__assembly_linear_velocity,
            "target velocity",
        )?)
        .map_err(string_error)?;
    let (linear_velocity, angular_velocity) = fling_impulse(step);
    Ok(FlingFrame {
        position: fling_contact_position(target_position, target_velocity, step)?,
        linear_velocity,
        angular_velocity,
    })
}

fn validate_fling_root(
    process: &dyn crate::process::ProcessMemory,
    root: usize,
) -> Result<(), String> {
    let position = crate::process::read_value::<Vec3>(
        process,
        fling_field(root, offsets::primitive::__position, "position")?,
    )
    .map_err(|error| format!("fling local position read failed: {error}"))?;
    let linear_velocity = crate::process::read_value::<Vec3>(
        process,
        fling_field(
            root,
            offsets::primitive::__assembly_linear_velocity,
            "linear velocity",
        )?,
    )
    .map_err(|error| format!("fling local linear velocity read failed: {error}"))?;
    let angular_velocity = crate::process::read_value::<Vec3>(
        process,
        fling_field(
            root,
            offsets::primitive::__assembly_angular_velocity,
            "angular velocity",
        )?,
    )
    .map_err(|error| format!("fling local angular velocity read failed: {error}"))?;
    validate_fling_vector(position, "local position", __fling_world_limit)?;
    validate_fling_vector(
        linear_velocity,
        "local linear velocity",
        __fling_world_limit,
    )?;
    validate_fling_vector(
        angular_velocity,
        "local angular velocity",
        __fling_world_limit,
    )?;
    Ok(())
}

pub(super) fn root_addresses(
    process: &TargetProcess,
    player: usize,
) -> Result<(usize, usize), String> {
    let character = Instance::new(process, player)
        .model()
        .map_err(string_error)?
        .ok_or_else(|| "player character is unavailable".to_string())?;
    let root = character
        .find_child("HumanoidRootPart")
        .map_err(string_error)?
        .ok_or_else(|| "player root part is unavailable".to_string())?;
    let primitive = root
        .primitive()
        .map_err(string_error)?
        .ok_or_else(|| "player root primitive is unavailable".to_string())?;

    Ok((root.address, primitive))
}

pub(super) fn root_primitive(process: &TargetProcess, player: usize) -> Result<usize, String> {
    root_addresses(process, player).map(|(_, primitive)| primitive)
}

fn current_camera(process: &TargetProcess, workspace: usize) -> Result<usize, String> {
    process
        .read::<usize>(workspace + offsets::workspace::__current_camera)
        .map_err(string_error)
        .and_then(|camera| {
            (camera != 0)
                .then_some(camera)
                .ok_or_else(|| "current camera is unavailable".to_string())
        })
}

fn normalize_server_region(value: String) -> Option<String> {
    let value = value.trim();
    (!value.is_empty() && value.len() <= 80 && !value.chars().any(char::is_control))
        .then(|| value.to_string())
}

fn human_player_count(players: &[crate::services::players::PlayerSnapshot]) -> usize {

    players
        .iter()
        .filter(|player| !player.bot)
        .count()
        .saturating_add(1)

}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use crate::process::{ProcessError, ProcessIo, ProcessWrite, read_value, write_value};

    use super::*;

    struct FakeMemory {
        bytes: Mutex<Vec<u8>>,
    }

    impl FakeMemory {
        fn new(bytes: usize) -> Self {
            Self {
                bytes: Mutex::new(vec![0; bytes]),
            }
        }
    }

    impl ProcessIo for FakeMemory {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            let bytes = self.bytes.lock().unwrap();
            let Some(source) = bytes.get(address..address.saturating_add(buffer.len())) else {
                return Err(ProcessError::PartialTransfer {
                    address,
                    actual: 0,
                    expected: buffer.len(),
                });
            };
            buffer.copy_from_slice(source);
            Ok(())
        }
    }

    impl ProcessWrite for FakeMemory {
        fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {
            let mut bytes = self.bytes.lock().unwrap();
            let Some(target) = bytes.get_mut(address..address.saturating_add(buffer.len())) else {
                return Err(ProcessError::PartialTransfer {
                    address,
                    actual: 0,
                    expected: buffer.len(),
                });
            };
            target.copy_from_slice(buffer);
            Ok(())
        }
    }

    #[test]
    fn player_keys_prefer_stable_user_ids() {
        assert_eq!(player_key(Some(245), "nova"), "245");
        assert_eq!(player_key(None, "bot"), "bot");
    }

    #[test]
    fn server_region_accepts_bounded_text_and_rejects_control_data() {
        assert_eq!(
            normalize_server_region("  United States  ".to_string()).as_deref(),
            Some("United States")
        );
        assert!(normalize_server_region("\0local".to_string()).is_none());
        assert!(normalize_server_region("x".repeat(81)).is_none());
    }

    #[test]
    fn server_player_count_excludes_profile_bots() {

        let human = crate::services::players::PlayerSnapshot::default();
        let bot = crate::services::players::PlayerSnapshot {
            bot: true,
            control: crate::services::players::PlayerControlState {
                profile_actor: true,
                ..Default::default()
            },
            ..Default::default()
        };

        assert_eq!(human_player_count(&[human, bot]), 2);

    }

    #[test]
    fn fling_contact_tracks_bounded_target_motion() {
        let position = fling_contact_position(
            Vec3 {
                x: 10.0,
                y: 20.0,
                z: 30.0,
            },
            Vec3 {
                x: 1000.0,
                y: 0.0,
                z: 0.0,
            },
            0,
        )
        .unwrap();

        assert_eq!(
            position,
            Vec3 {
                x: 17.2,
                y: 20.5,
                z: 30.0,
            }
        );
    }

    #[test]
    fn fling_frames_reject_invalid_positions_and_keep_impulses_bounded() {
        assert!(
            fling_contact_position(
                Vec3 {
                    x: f32::NAN,
                    ..Vec3::default()
                },
                Vec3::default(),
                0,
            )
            .is_err()
        );
        for step in 0..1_000 {
            let (linear, angular) = fling_impulse(step);
            assert!(fling_magnitude(linear) < 700.0);
            assert_eq!(fling_magnitude(angular), 900.0);
            assert!(
                [
                    linear.x, linear.y, linear.z, angular.x, angular.y, angular.z
                ]
                .into_iter()
                .all(f32::is_finite)
            );
        }
    }

    #[test]
    fn fling_leases_restore_exact_local_position_and_velocities() {
        let root = 0x100;
        let memory = FakeMemory::new(0x1000);
        let position_address = root + offsets::primitive::__position;
        let linear_address = root + offsets::primitive::__assembly_linear_velocity;
        let angular_address = root + offsets::primitive::__assembly_angular_velocity;
        let original_position = Vec3 {
            x: 1.0,
            y: 2.0,
            z: 3.0,
        };
        let original_linear = Vec3 {
            x: 4.0,
            y: 5.0,
            z: 6.0,
        };
        let original_angular = Vec3 {
            x: 7.0,
            y: 8.0,
            z: 9.0,
        };
        write_value(&memory, position_address, &original_position).unwrap();
        write_value(&memory, linear_address, &original_linear).unwrap();
        write_value(&memory, angular_address, &original_angular).unwrap();
        let mut fling = HomeFling::new(
            HomePlayerSelector {
                user_id: Some(9),
                name: "target".to_string(),
                player_generation: 2,
                target_generation: "generation".to_string(),
            },
            "9".to_string(),
            root,
            Instant::now(),
        );
        let frame = FlingFrame {
            position: Vec3 {
                x: 11.0,
                y: 12.0,
                z: 13.0,
            },
            linear_velocity: Vec3 {
                x: 600.0,
                y: 280.0,
                z: 0.0,
            },
            angular_velocity: Vec3 {
                x: 0.0,
                y: 900.0,
                z: 0.0,
            },
        };

        fling.apply(&memory, frame).unwrap();
        assert_eq!(
            read_value::<Vec3>(&memory, position_address).unwrap(),
            frame.position
        );
        assert_eq!(
            read_value::<Vec3>(&memory, linear_address).unwrap(),
            frame.linear_velocity
        );
        assert_eq!(
            read_value::<Vec3>(&memory, angular_address).unwrap(),
            frame.angular_velocity
        );
        fling.restore(&memory).unwrap();
        assert_eq!(
            read_value::<Vec3>(&memory, position_address).unwrap(),
            original_position
        );
        assert_eq!(
            read_value::<Vec3>(&memory, linear_address).unwrap(),
            original_linear
        );
        assert_eq!(
            read_value::<Vec3>(&memory, angular_address).unwrap(),
            original_angular
        );
    }
}
