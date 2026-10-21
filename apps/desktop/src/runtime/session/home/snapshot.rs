use super::*;
use super::lookup::active_player_is_live;
use crate::services::players::PlayerSnapshot;

impl EngineSession {
    pub(crate) fn home_snapshot(&mut self) -> HomeSnapshot {

        let local = Instance::new(&self.process, self.addresses.local_player);
        let name = local.name().unwrap_or_default();
        let display_name = read_string(&self.process, self.addresses.local_player + offsets::player::display_name())
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| name.clone());
        let user_id = read_user_id(&self.process, self.addresses.local_player);

        let cached_players = self.services.players.snapshot();
        let players = if cached_players.players.is_empty() {
            read_server_players(&self.process, self.addresses.players, self.addresses.local_player)
        } else {
            cached_players.players.iter().map(home_server_player).collect()
        };
        let player_count = players.len().saturating_add(1);

        if self.home_player_actions.track.as_ref().is_some_and(|key| {
            !active_player_is_live(
                &self.process,
                self.addresses.players,
                &players,
                key,
                self.home_player_actions.track_generation.as_deref(),
                self.home_player_actions.track_identity,
            )
        }) {

            self.home_player_actions.track = None;
            self.home_player_actions.track_generation = None;
            self.home_player_actions.track_identity = None;

        }
        if self.home_player_actions.spectate.as_ref().is_some_and(|key| {
            !active_player_is_live(
                &self.process,
                self.addresses.players,
                &players,
                key,
                self.home_player_actions.spectate_generation.as_deref(),
                self.home_player_actions.spectate_identity,
            )
        }) && self.write_camera_subject(self.addresses.local_player, None).is_ok()
        {

            self.home_player_actions.spectate = None;
            self.home_player_actions.spectate_generation = None;
            self.home_player_actions.spectate_identity = None;

        }

        HomeSnapshot {
            target_generation: self.target_generation().to_string(),
            universe_id: self.game_identity().0,
            user_id,
            name,
            display_name,

            player_count,
            ping_ms: read_ping(&self.process, self.addresses.ping.as_ref()),
            server_players: players,

            player_actions: self.home_player_actions.clone(),
        }

    }
}

pub(super) fn home_server_player(player: &PlayerSnapshot) -> HomeServerPlayer {

    HomeServerPlayer {
        player_generation: Some(cached_player_generation(player)),
        player_address: (player.key.player_address != 0).then(|| player.key.player_address.to_string()),
        character_address: (player.character_address != 0).then(|| player.character_address.to_string()),
        bot: player.bot,
        user_id: player.user_id,
        name: player.name.clone(),
        display_name: player.display_name.clone(),

        distance: player.distance,
        health: Some(player.health),
        max_health: Some(player.max_health),

        life_state: Some(if player.health > 0.0 { "alive" } else { "dead" }.to_string()),
        teammate: Some(player.teammate),
    }

}

fn read_server_players(process: &TargetProcess, players_address: usize, local_player: usize) -> Vec<HomeServerPlayer> {

    let Ok(players) = Instance::new(process, players_address).children() else {
        return Vec::new();
    };
    let local_position = read_home_position(process, local_player);
    let local_team = process.read::<usize>(local_player + offsets::player::team()).ok().filter(|value| *value != 0);
    players
        .into_iter()
        .filter(|player| player.address != local_player)
        .filter_map(|player| {

            let name = player.name().ok()?.trim().to_string();
            if name.is_empty() {
                return None;
            }
            let display_name = read_string(process, player.address + offsets::player::display_name())
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| name.clone());
            let position = read_home_position(process, player.address);
            let distance = local_position.zip(position).map(|(local, target)| target.distance(local));
            let health = read_home_health(process, player.address);
            let team = process.read::<usize>(player.address + offsets::player::team()).ok().filter(|value| *value != 0);
            let player_generation = read_player_generation(process, player.address, None);
            Some(HomeServerPlayer {
                character_address: player_generation.clone(),
                player_generation,
                player_address: Some(player.address.to_string()),
                bot: false,
                user_id: read_user_id(process, player.address),
                name,
                display_name,

                distance,
                health: health.map(|value| value.0),
                max_health: health.map(|value| value.1),

                life_state: health.map(|value| if value.0 > 0.0 { "alive" } else { "dead" }.to_string()),
                teammate: local_team.zip(team).map(|(local, target)| local == target),
            })

        })
        .collect()

}

pub(super) fn read_player_generation(
    process: &dyn ProcessIo,
    player: usize,
    cached: Option<&PlayerSnapshot>,
) -> Option<String> {

    read_player_incarnation(process, player, cached).map(|(generation, _)| generation)

}

pub(super) fn read_player_incarnation(
    process: &dyn ProcessIo,
    player: usize,
    cached: Option<&PlayerSnapshot>,
) -> Option<(String, usize)> {

    let character = Instance::new(process, player).model().ok()??;
    match cached {

        Some(cached) if cached.character_address != character.address => None,
        Some(cached) => Some((cached_player_generation(cached), character.address)),
        None => Some((character.address.to_string(), character.address)),

    }

}

pub(super) fn cached_player_generation(player: &PlayerSnapshot) -> String {

    format!("{}:{}", player.key.generation, player.parts_generation)

}

fn read_home_position(process: &TargetProcess, player: usize) -> Option<Vec3> {

    let root = root_primitive(process, player, None, None).ok()?;
    process.read::<Vec3>(root + offsets::primitive::position()).ok()

}

fn read_home_health(process: &TargetProcess, player: usize) -> Option<(f32, f32)> {

    let character = Instance::new(process, player).model().ok()??;
    let humanoid = character.find_class("Humanoid").ok()??;
    let health = process
        .read::<f32>(humanoid.address + offsets::humanoid::health())
        .ok()
        .filter(|value| value.is_finite())?;
    let max_health = process
        .read::<f32>(humanoid.address + offsets::humanoid::max_health())
        .ok()
        .filter(|value| value.is_finite() && *value > 0.0)?;
    Some((health, max_health))

}

pub(super) fn read_user_id(process: &TargetProcess, player: usize) -> Option<u64> {

    process.read::<u64>(player + offsets::player::user_id()).ok().filter(|value| *value != 0)

}
