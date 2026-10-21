use super::*;
use crate::process::write_value;

struct ResolvedPlayer<'a> {
    instance: Instance<'a>,
    key: String,
    generation: String,
    character: usize,
}

impl EngineSession {
    pub(crate) fn set_home_player_action(
        &mut self,
        action: HomePlayerAction,
        selector: HomePlayerSelector,
        enabled: bool,
    ) -> Result<HomePlayerActions, String> {

        if selector.target_generation != self.target_generation() {
            return Err("player list belongs to an old Roblox session".to_string());
        }
        match action {

            HomePlayerAction::Teleport => {

                let target_root = self.teleport_root(&selector)?;
                self.teleport_to(target_root)?;

            }
            HomePlayerAction::Spectate if enabled => {

                let player = self.resolve_player(&selector)?;
                let address = player.instance.address;
                let character = player.character;
                let key = player.key;
                let generation = player.generation;

                self.write_camera_subject(address, Some(character))?;
                self.home_player_actions.spectate_identity = Some((address, character));
                self.home_player_actions.spectate = Some(key);
                self.home_player_actions.spectate_generation = Some(generation);

            }
            HomePlayerAction::Spectate => {

                self.write_camera_subject(self.addresses.local_player, None)?;
                self.home_player_actions.spectate = None;
                self.home_player_actions.spectate_generation = None;
                self.home_player_actions.spectate_identity = None;

            }
            HomePlayerAction::Track if enabled => {

                let player = self.resolve_player(&selector)?;
                let address = player.instance.address;
                let character = player.character;
                let key = player.key;
                let generation = player.generation;

                self.home_player_actions.track_identity = Some((address, character));
                self.home_player_actions.track = Some(key);
                self.home_player_actions.track_generation = Some(generation);

            }
            HomePlayerAction::Track => {

                self.home_player_actions.track = None;
                self.home_player_actions.track_generation = None;
                self.home_player_actions.track_identity = None;

            }

        }
        Ok(self.home_player_actions.clone())

    }

    pub(crate) fn clear_home_player_actions(&mut self) -> Result<(), String> {

        self.home_player_actions.track = None;
        self.home_player_actions.track_generation = None;
        self.home_player_actions.track_identity = None;
        if self.home_player_actions.spectate.is_none() {
            return Ok(());
        }
        let subject = humanoid(&self.process, self.addresses.local_player, None)?;
        let camera = current_camera(&self.process, self.addresses.workspace)?;
        write_value(&self.process.cleanup(), camera + offsets::camera::camera_subject(), &subject)
            .map_err(|error| error.to_string())?;
        self.home_player_actions.spectate = None;
        self.home_player_actions.spectate_generation = None;
        self.home_player_actions.spectate_identity = None;
        Ok(())

    }

    fn resolve_player(&self, selector: &HomePlayerSelector) -> Result<ResolvedPlayer<'_>, String> {

        if selector.bot == Some(true) {
            return Err("training bot does not have a player instance for this action".to_string());
        }

        let players = Instance::new(&self.process, self.addresses.players).children().map_err(string_error)?;
        let mut selected = None;
        for player in players {

            if player.address == self.addresses.local_player {
                continue;
            }
            let user_id = read_user_id(&self.process, player.address);
            let name = player.name().map_err(string_error)?;
            let matches = selector.user_id.zip(user_id).is_some_and(|(expected, actual)| expected == actual)
                || (selector.user_id.is_none() && name.eq_ignore_ascii_case(&selector.name));
            if !matches || selector.player_address.is_some_and(|address| address != player.address) {
                continue;
            }
            if selected.is_some() {
                return Err("multiple players match; refresh the player list".to_string());
            }
            selected = Some((player, user_id, name));

        }

        let (player, user_id, name) = selected.ok_or_else(|| "player is no longer in the server".to_string())?;

        let roster = self.services.players.snapshot();
        let cached = roster.players.iter().find(|value| value.key.player_address == player.address);
        let (generation, character) = read_player_incarnation(&self.process, player.address, cached)
            .ok_or_else(|| "player character changed; refresh the player list".to_string())?;
        if selector.player_generation != generation {
            return Err("player character changed; refresh the player list".to_string());
        }

        Ok(ResolvedPlayer {
            key: player_action_key(user_id, &name, Some(player.address), Some(character)),
            instance: player,
            generation,
            character,
        })

    }

    fn teleport_root(&self, selector: &HomePlayerSelector) -> Result<usize, String> {

        let roster = self.services.players.snapshot();
        if let Some(bot) = matching_bot(&roster.players, selector)? {

            if cached_player_generation(bot) != selector.player_generation {
                return Err("player character changed; refresh the player list".to_string());
            }
            // bots are live models, not children of the players service.
            let alive = Instance::new(&self.process, self.addresses.workspace)
                .find_child("Alive")
                .map_err(string_error)?
                .ok_or_else(|| "training actors are unavailable".to_string())?;
            let character = alive
                .children()
                .map_err(string_error)?
                .into_iter()
                .find(|character| character.address == bot.character_address)
                .ok_or_else(|| "training bot is no longer active".to_string())?;
            if character.name().map_err(string_error)? != bot.name {
                return Err("training bot identity changed".to_string());
            }
            let root = character
                .find_child("HumanoidRootPart")
                .map_err(string_error)?
                .ok_or_else(|| "training bot root is unavailable".to_string())?;
            if bot.part_addresses.get("HumanoidRootPart").copied() != Some(root.address) {
                return Err("training bot root changed; refresh the player list".to_string());
            }
            return root
                .primitive()
                .map_err(string_error)?
                .ok_or_else(|| "training bot primitive is unavailable".to_string());

        }
        let player = self.resolve_player(selector)?;
        let expected_root = roster
            .players
            .iter()
            .find(|cached| cached.key.player_address == player.instance.address)
            .and_then(|cached| cached.part_addresses.get("HumanoidRootPart").copied());
        root_primitive(&self.process, player.instance.address, Some(player.character), expected_root)

    }

    fn teleport_to(&self, target_root: usize) -> Result<(), String> {

        let local_root = root_primitive(&self.process, self.addresses.local_player, None, None)?;
        let target_position =
            self.process.read::<Vec3>(target_root + offsets::primitive::position()).map_err(string_error)?;
        let destination = Vec3 {
            x: target_position.x,
            y: target_position.y + 3.0,
            z: target_position.z,
        };

        self.process
            .write(local_root + offsets::primitive::position(), &destination)
            .map_err(string_error)?;
        self.process
            .write(local_root + offsets::primitive::assembly_linear_velocity(), &Vec3::default())
            .map_err(string_error)

    }

    pub(super) fn write_camera_subject(
        &self,
        player_address: usize,
        expected_character: Option<usize>,
    ) -> Result<(), String> {

        if expected_character.is_some() {

            let parent = Instance::new(&self.process, player_address).parent().map_err(string_error)?;
            if parent.is_none_or(|parent| parent.address != self.addresses.players) {
                return Err("player is no longer in the server".to_string());
            }

        }
        let subject = humanoid(&self.process, player_address, expected_character)?;
        let camera = current_camera(&self.process, self.addresses.workspace)?;
        self.process.write(camera + offsets::camera::camera_subject(), &subject).map_err(string_error)

    }
}
