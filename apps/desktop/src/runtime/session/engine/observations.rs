use super::*;

impl EngineSession {
    pub(crate) fn explorer_state(&self, request: &ExplorerRequestDto) -> ExplorerStateDto {

        crate::diagnostics::scan_explorer(&self.process, self.addresses.data_model, request)
            .unwrap_or_else(|error| ExplorerStateDto { errors: vec![error], ..Default::default() })

    }

    pub fn set_render_fps(&mut self, fps: f32) {

        self.render_fps = (fps.is_finite() && fps > 0.0).then_some(fps);
        self.render_fps_sampled_at = self.render_fps.map(|_| std::time::Instant::now());

    }

    pub fn update_metrics(&mut self) {

        let sampled_at = std::time::Instant::now();
        self.ping_ms = read_ping(&self.process, self.addresses.ping.as_ref());
        self.ping_sampled_at = self.ping_ms.map(|_| sampled_at);

        self.roblox_fps = self
            .addresses
            .render_engine
            .checked_add(offsets::visual_engine::frame_counter())
            .and_then(|address| read_value::<u32>(&self.process, address).ok())
            .and_then(|counter| {
                self.fps_tracker
                    .update(self.addresses.render_engine, counter, sampled_at)
            });
        self.roblox_fps_sampled_at = self.roblox_fps.map(|_| sampled_at);

    }

    pub(super) fn ranked_snapshot(&self, enabled: bool) -> Result<RankedSnapshot, String> {

        let data_model = self.addresses.data_model;
        let universe_id = self
            .process
            .read(add(data_model, offsets::data_model::game_id()).map_err(string_error)?)
            .map_err(string_error)?;
        let place_id = self
            .process
            .read(add(data_model, offsets::data_model::place_id()).map_err(string_error)?)
            .map_err(string_error)?;
        let game_loaded: u8 = self
            .process
            .read(add(data_model, offsets::data_model::game_loaded()).map_err(string_error)?)
            .map_err(string_error)?;

        let local = Instance::new(&self.process, self.addresses.local_player);
        let display_name = self
            .addresses
            .local_player
            .checked_add(offsets::player::display_name())
            .and_then(|address| read_string(&self.process, address).ok())
            .filter(|name| !name.trim().is_empty())
            .or_else(|| local.name().ok())
            .unwrap_or_default();
        let elo = read_ranked_elo(&self.process, local, enabled);

        let player_names = if let Some(names) = &self.ranked_player_names {
            names.clone()
        } else if enabled {

            let mut names = Vec::new();
            for player in Instance::new(&self.process, self.addresses.players).children().map_err(string_error)? {

                let name = player.name().map_err(string_error)?;
                if !name.is_empty() {
                    names.push(name);
                }

            }
            names

        } else {
            Vec::new()
        };

        Ok(RankedSnapshot {
            universe_id,
            place_id,
            selected_game: 0,
            data_ready: data_model != 0 && self.addresses.local_player != 0,
            game_loaded: game_loaded != 0,
            display_name,
            elo,
            player_names,
        })

    }

    pub fn scan_workspace(&self) -> Result<WorkspaceSnapshot, String> {

        self.require_current_target()?;

        crate::diagnostics::scan(&self.process, self.addresses.workspace)

    }

    pub fn recorder_world(&self) -> RecorderWorldDto {

        RecorderWorldDto {
            local_position: self.local_position.position,
            local_position_available: self.local_position.sampled_at().is_some(),
            ping_ms: self.ping_ms,
            players: self
                .services
                .players
                .snapshot()
                .players
                .iter()
                .filter_map(|player| {

                    let distance = player.distance.filter(|distance| distance.is_finite())?;
                    Some(RecorderPlayerDto {
                        name: player.name.clone(),
                        equipped_ability: player.equipped_ability.clone(),
                        distance,
                        position: player.parts.get("HumanoidRootPart").copied(),
                        velocity: player.root_velocity,
                    })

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
