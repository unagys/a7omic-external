use super::session_resolver::{humanoid, read_user_id};
use super::*;

#[derive(Clone, Debug, Default, serde::Serialize)]
pub(crate) struct HomePlayerActions {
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
        let player_count = player_roster
            .players
            .iter()
            .filter(|player| !player.filtered_bot())
            .count()
            .saturating_add(1);
        let (universe_id, place_id) = self.game_identity();
        HomeSnapshot {
            universe_id,
            place_id,
            job_id: self.game_job_id(),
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

    pub(crate) fn set_home_player_action(
        &mut self,
        action: HomePlayerAction,
        selector: HomePlayerSelector,
        enabled: bool,
    ) -> Result<HomePlayerActions, String> {
        if !enabled {
            let current = match action {
                HomePlayerAction::Fling => None,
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
            HomePlayerAction::Fling => {
                let player = self.resolve_player(&selector)?;
                self.fling_player(player.instance.address)?;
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
        let camera = self.restore_spectate();
        let root = self.restore_teleport();
        let errors = camera
            .err()
            .into_iter()
            .chain(root.err())
            .collect::<Vec<_>>();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    pub(crate) fn update_home_targets(&mut self) -> Result<bool, String> {
        let roster = self.services.players.snapshot();
        if !matches!(
            roster.status,
            PlayerRosterStatus::Ready | PlayerRosterStatus::Empty
        ) {
            return Ok(false);
        }
        let contains = |key| roster.players.iter().any(|player| player.key == key);
        let mut changed = false;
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

    fn fling_player(&self, player: usize) -> Result<(), String> {
        let target_root = root_primitive(&self.process, player)?;
        let local_root = root_primitive(&self.process, self.addresses.local_player)?;
        let target_position = self
            .process
            .read::<Vec3>(target_root + offsets::primitive::__position)
            .map_err(string_error)?;
        let local_position = self
            .process
            .read::<Vec3>(local_root + offsets::primitive::__position)
            .map_err(string_error)?;
        let velocity = fling_velocity(local_position, target_position)?;
        let velocity_field = target_root + offsets::primitive::__assembly_linear_velocity;

        self.process
            .write(velocity_field, &velocity)
            .map_err(string_error)?;
        let observed = self
            .process
            .read::<Vec3>(velocity_field)
            .map_err(string_error)?;
        if !velocity_matches(observed, velocity) {
            return Err(
                "fling impulse was rejected; the target may not be locally owned".to_string(),
            );
        }
        Ok(())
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

fn fling_velocity(local: Vec3, target: Vec3) -> Result<Vec3, String> {
    if ![local.x, local.y, local.z, target.x, target.y, target.z]
        .into_iter()
        .all(f32::is_finite)
    {
        return Err("player position is invalid".to_string());
    }
    let x = target.x - local.x;
    let z = target.z - local.z;
    let length = x.hypot(z);
    let [x, z] = if length > 0.001 {
        [x / length, z / length]
    } else {
        [1.0, 0.0]
    };

    Ok(Vec3 {
        x: x * 220.0,
        y: 140.0,
        z: z * 220.0,
    })
}

fn velocity_matches(observed: Vec3, expected: Vec3) -> bool {
    [
        (observed.x - expected.x).abs(),
        (observed.y - expected.y).abs(),
        (observed.z - expected.z).abs(),
    ]
    .into_iter()
    .all(|difference| difference <= 5.0)
}

pub(super) fn root_primitive(process: &TargetProcess, player: usize) -> Result<usize, String> {
    let character = Instance::new(process, player)
        .model()
        .map_err(string_error)?
        .ok_or_else(|| "player character is unavailable".to_string())?;
    character
        .find_child("HumanoidRootPart")
        .map_err(string_error)?
        .ok_or_else(|| "player root part is unavailable".to_string())?
        .primitive()
        .map_err(string_error)?
        .ok_or_else(|| "player root primitive is unavailable".to_string())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_keys_prefer_stable_user_ids() {
        assert_eq!(player_key(Some(245), "nova"), "245");
        assert_eq!(player_key(None, "bot"), "bot");
    }

    #[test]
    fn fling_velocity_pushes_away_from_the_local_player() {
        let velocity = fling_velocity(
            Vec3 {
                x: 10.0,
                y: 4.0,
                z: 10.0,
            },
            Vec3 {
                x: 13.0,
                y: 4.0,
                z: 14.0,
            },
        )
        .unwrap();

        assert_eq!(
            velocity,
            Vec3 {
                x: 132.0,
                y: 140.0,
                z: 176.0
            }
        );
        assert!(velocity_matches(velocity, velocity));
    }

    #[test]
    fn fling_velocity_rejects_invalid_positions() {
        assert!(
            fling_velocity(
                Vec3::default(),
                Vec3 {
                    x: f32::NAN,
                    ..Vec3::default()
                }
            )
            .is_err()
        );
    }
}
