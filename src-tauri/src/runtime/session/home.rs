use super::*;
use crate::process::write_value;

#[derive(Clone, Debug, Default)]
pub(crate) struct HomePlayerActions {
    pub(crate) spectate: Option<String>,
    pub(crate) track: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HomePlayerAction {
    Teleport,
    Spectate,
    Track,
}

#[derive(Clone, Debug)]
pub(crate) struct HomePlayerSelector {
    pub(crate) user_id: Option<u64>,
    pub(crate) name: String,
}

#[derive(Clone, Debug)]
pub(crate) struct HomeServerPlayer {
    pub(crate) user_id: Option<u64>,
    pub(crate) name: String,
    pub(crate) display_name: String,
}

#[derive(Clone, Debug)]
pub(crate) struct HomeSnapshot {
    pub(crate) universe_id: Option<u64>,
    pub(crate) user_id: Option<u64>,
    pub(crate) name: String,
    pub(crate) display_name: String,
    pub(crate) player_count: usize,
    pub(crate) ping_ms: Option<f32>,
    pub(crate) server_players: Vec<HomeServerPlayer>,
    pub(crate) player_actions: HomePlayerActions,
}

struct ResolvedPlayer<'a> {
    instance: Instance<'a>,
    key: String,
}

impl EngineSession {
    pub(crate) fn home_snapshot(&mut self) -> HomeSnapshot {
        let local = Instance::new(&self.process, self.addresses.local_player);
        let name = local.name().unwrap_or_default();
        let display_name = read_string(
            &self.process,
            self.addresses.local_player + offsets::player::DISPLAY_NAME,
        )
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| name.clone());
        let user_id = read_user_id(&self.process, self.addresses.local_player);
        let players = read_server_players(
            &self.process,
            self.addresses.players,
            self.addresses.local_player,
        );
        let player_count = players.len().saturating_add(1);
        let active_keys = players
            .iter()
            .map(|player| player_key(player.user_id, &player.name))
            .collect::<Vec<_>>();
        if self
            .home_player_actions
            .track
            .as_ref()
            .is_some_and(|key| !active_keys.contains(key))
        {
            self.home_player_actions.track = None;
        }
        if self
            .home_player_actions
            .spectate
            .as_ref()
            .is_some_and(|key| !active_keys.contains(key))
            && self
                .write_camera_subject(self.addresses.local_player)
                .is_ok()
        {
            self.home_player_actions.spectate = None;
        }
        HomeSnapshot {
            universe_id: self.game_identity().0,
            user_id,
            name,
            display_name,
            player_count,
            ping_ms: read_metric(&self.process, self.addresses.ping_item)
                .and_then(normalize_ping_ms),
            server_players: players,
            player_actions: self.home_player_actions.clone(),
        }
    }

    pub(crate) fn set_home_player_action(
        &mut self,
        action: HomePlayerAction,
        selector: HomePlayerSelector,
        enabled: bool,
    ) -> Result<HomePlayerActions, String> {
        match action {
            HomePlayerAction::Teleport => {
                let player = self.resolve_player(&selector)?;
                self.teleport_to(player.instance)?;
            }
            HomePlayerAction::Spectate if enabled => {
                let player = self.resolve_player(&selector)?;
                self.write_camera_subject(player.instance.address)?;
                self.home_player_actions.spectate = Some(player.key);
            }
            HomePlayerAction::Spectate => {
                self.write_camera_subject(self.addresses.local_player)?;
                self.home_player_actions.spectate = None;
            }
            HomePlayerAction::Track if enabled => {
                let player = self.resolve_player(&selector)?;
                self.home_player_actions.track = Some(player.key);
            }
            HomePlayerAction::Track => self.home_player_actions.track = None,
        }
        Ok(self.home_player_actions.clone())
    }

    pub(crate) fn clear_home_player_actions(&mut self) -> Result<(), String> {
        self.home_player_actions.track = None;
        let Some(_) = self.home_player_actions.spectate.take() else {
            return Ok(());
        };
        let subject = humanoid(&self.process, self.addresses.local_player)?;
        let camera = current_camera(&self.process, self.addresses.workspace)?;
        write_value(
            &self.process.cleanup(),
            camera + offsets::camera::CAMERA_SUBJECT,
            &subject,
        )
        .map_err(|error| error.to_string())
    }

    fn resolve_player(&self, selector: &HomePlayerSelector) -> Result<ResolvedPlayer<'_>, String> {
        let players = Instance::new(&self.process, self.addresses.players)
            .children()
            .map_err(string_error)?;
        for player in players {
            if player.address == self.addresses.local_player {
                continue;
            }
            let user_id = read_user_id(&self.process, player.address);
            let name = player.name().map_err(string_error)?;
            let matches = selector
                .user_id
                .zip(user_id)
                .is_some_and(|(expected, actual)| expected == actual)
                || (selector.user_id.is_none() && name.eq_ignore_ascii_case(&selector.name));
            if matches {
                return Ok(ResolvedPlayer {
                    instance: player,
                    key: player_key(user_id, &name),
                });
            }
        }
        Err("player is no longer in the server".to_string())
    }

    fn teleport_to(&self, player: Instance<'_>) -> Result<(), String> {
        let target_root = root_primitive(&self.process, player.address)?;
        let local_root = root_primitive(&self.process, self.addresses.local_player)?;
        let target_position = self
            .process
            .read::<Vec3>(target_root + offsets::primitive::POSITION)
            .map_err(string_error)?;
        let destination = Vec3 {
            x: target_position.x,
            y: target_position.y + 3.0,
            z: target_position.z,
        };
        self.process
            .write(local_root + offsets::primitive::POSITION, &destination)
            .map_err(string_error)?;
        self.process
            .write(
                local_root + offsets::primitive::ASSEMBLY_LINEAR_VELOCITY,
                &Vec3::default(),
            )
            .map_err(string_error)
    }

    fn write_camera_subject(&self, player_address: usize) -> Result<(), String> {
        let subject = humanoid(&self.process, player_address)?;
        let camera = current_camera(&self.process, self.addresses.workspace)?;
        self.process
            .write(camera + offsets::camera::CAMERA_SUBJECT, &subject)
            .map_err(string_error)
    }
}

fn read_server_players(
    process: &TargetProcess,
    players_address: usize,
    local_player: usize,
) -> Vec<HomeServerPlayer> {
    let Ok(players) = Instance::new(process, players_address).children() else {
        return Vec::new();
    };
    players
        .into_iter()
        .filter(|player| player.address != local_player)
        .filter_map(|player| {
            let name = player.name().ok()?.trim().to_string();
            if name.is_empty() {
                return None;
            }
            let display_name = read_string(process, player.address + offsets::player::DISPLAY_NAME)
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| name.clone());
            Some(HomeServerPlayer {
                user_id: read_user_id(process, player.address),
                name,
                display_name,
            })
        })
        .collect()
}

fn read_user_id(process: &TargetProcess, player: usize) -> Option<u64> {
    process
        .read::<u64>(player + offsets::player::USER_ID)
        .ok()
        .filter(|value| *value != 0)
}

fn player_key(user_id: Option<u64>, name: &str) -> String {
    user_id.map_or_else(|| name.to_string(), |value| value.to_string())
}

fn humanoid(process: &TargetProcess, player: usize) -> Result<usize, String> {
    let character = Instance::new(process, player)
        .model()
        .map_err(string_error)?
        .ok_or_else(|| "player character is unavailable".to_string())?;
    character
        .find_class("Humanoid")
        .map_err(string_error)?
        .map(|instance| instance.address)
        .ok_or_else(|| "player humanoid is unavailable".to_string())
}

fn root_primitive(process: &TargetProcess, player: usize) -> Result<usize, String> {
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
        .read::<usize>(workspace + offsets::workspace::CURRENT_CAMERA)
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
}
