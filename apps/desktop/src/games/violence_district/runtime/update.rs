use super::*;

impl RuntimeEngine {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update(
        &mut self,
        process: &TargetProcess,
        data_model: usize,
        workspace: usize,
        local_player: usize,
        local_team: usize,
        local_root: usize,
        local_position: Vec3,
        local_sampled_at: Option<Instant>,
        players: &PlayerRosterSnapshot,
        ping_ms: Option<f32>,
        settings: &ViolenceDistrictSettings,
        input_allowed: bool,
        intent_max_age: Duration,
        now: Instant,
    ) -> ViolenceDistrictStateDto {

        let local_samples = [local_sampled_at];
        let player_samples = [players.sample_time.map(|sample| sample.at), local_sampled_at];
        let local_input = InputFrame {
            allowed: input_allowed,
            sampled_at: &local_samples,
            max_age: intent_max_age,
        };
        let player_input = InputFrame { sampled_at: &player_samples, ..local_input };
        let players = &players.players;

        let place_id = process.read::<u64>(data_model + offsets::data_model::place_id()).unwrap_or_default();
        let universe_id = process.read::<u64>(data_model + offsets::data_model::game_id()).unwrap_or_default();
        let offset_compatible = process.version == offsets::active_version();
        let compatible_game = place_id == vd_place_id && universe_id == vd_universe_id;

        self.reader.refresh_map(process, workspace, now);
        self.reader.refresh_motion(process, now);

        let role = self.reader.role(process, local_team);
        let item = self.reader.equipped_tool(process, local_player, now);
        let animation = self.reader.active_animation(process, local_player, now);
        let qte = self.reader.qte(process, local_player, now);
        let local_forward = Instance::new(process, local_root).rotation().ok().flatten().map(|rotation| Vec3 {
            x: -rotation.data[2],
            y: -rotation.data[5],
            z: -rotation.data[8],
        });
        if !qte.active {
            self.qte_fired = false;
        }

        let threat = aim::nearest_threat(players);
        let last_action = self.state.last_action.clone();
        let last_action_reason = self.state.last_action_reason.clone();
        let input_dispatched = self.state.input_dispatched;
        let game_state_observed = self.state.game_state_observed;

        self.state = ViolenceDistrictStateDto {
            active: true,
            compatible_game,
            offset_compatible,
            roblox_build: process.version.clone(),
            place_id,
            universe_id,

            role,
            map_name: self.reader.map_name(),
            player_count: players.len() + 1,
            ping_ms,

            equipped_item: item.clone(),
            active_animation: animation.clone(),
            animation_mapping: if animation.is_some() {
                "observed_unmapped".to_string()
            } else {
                "kinematic_heuristic".to_string()
            },
            qte_mapping: if qte.mapped {
                "mapped".to_string()
            } else if qte.active {
                "mapping_unavailable".to_string()
            } else {
                "idle".to_string()
            },
            qte_active: qte.active,
            qte_delta_degrees: qte.delta_degrees,

            object_count: self.reader.objects().len(),
            nearest_threat: threat.map(|player| player.name.clone()),
            nearest_threat_distance: threat.and_then(|player| player.distance),

            last_action,
            last_action_reason,
            runtime_status: "idle".to_string(),
            input_dispatched,
            game_state_observed,

            world_status: "idle".to_string(),
            world_error: None,
            unavailable_reason: if !offset_compatible {
                Some(format!(
                    "offset build mismatch: expected {}, got {}",
                    offsets::active_version(),
                    process.version
                ))
            } else if !compatible_game {
                Some(format!(
                    "expected place {vd_place_id} / universe {vd_universe_id}, got {place_id} / {universe_id}"
                ))
            } else {
                None
            },
            updated_at_ms: unix_ms(),
        };

        match self.world.update(
            process,
            data_model,
            local_player,
            &settings.world,
            role,
            offset_compatible && compatible_game && input_allowed,
            now,
        ) {

            Ok(status) => self.state.world_status = status.to_string(),
            Err(error) => {

                self.state.world_status = "restore_or_write_error".to_string();
                self.state.world_error = Some(error);

            }

        }
        if !offset_compatible || !compatible_game {

            self.state.runtime_status = if offset_compatible {
                "wrong_game"
            } else {
                "offset_mismatch"
            }
            .to_string();
            return self.state.clone();

        }
        if !local_input.is_fresh(Instant::now()) {

            self.state.runtime_status = "input_blocked".to_string();
            return self.state.clone();

        }

        if role == ViolenceDistrictRole::Survivor
            && settings.combat.auto_skill_check
            && skill_check::should_press(qte, settings.combat.skill_check_tolerance, self.qte_fired)
        {

            if self.dispatch_key("skill_check", settings.combat.skill_check_key, &local_input) {
                self.qte_fired = true;
            }
            return self.state.clone();

        }

        let player_combat = (role == ViolenceDistrictRole::Survivor && settings.combat.auto_parry)
            || (role == ViolenceDistrictRole::Killer && settings.combat.auto_attack);
        if player_combat && !player_input.is_fresh(Instant::now()) {

            self.state.runtime_status = "input_blocked".to_string();
            return self.state.clone();

        }

        if role == ViolenceDistrictRole::Survivor && settings.combat.auto_parry {

            let dagger_ready = item.as_deref().is_some_and(|name| {

                let normalized = name.to_ascii_lowercase();
                normalized.contains("dagger") || normalized.contains("parry")

            });
            let cooldown = Duration::from_millis(u64::from(settings.combat.parry_cooldown_ms));
            let cooldown_ready = self.last_parry.is_none_or(|last| now.duration_since(last) >= cooldown);
            if dagger_ready
                && cooldown_ready
                && threat.is_some_and(|player| {
                    parry::should_parry(
                        player,
                        local_position,
                        local_forward,
                        settings.combat.parry_range,
                        settings.combat.parry_angle,
                    )
                })
            {

                if self.dispatch_binding("parry", settings.combat.parry_key, &player_input) {
                    self.last_parry = Some(now);
                }
                return self.state.clone();

            }
            self.state.runtime_status = if !dagger_ready {
                "dagger_not_ready"
            } else if !cooldown_ready {
                "parry_cooldown"
            } else {
                "no_parry_threat"
            }
            .to_string();

        }

        let attack_target = if role == ViolenceDistrictRole::Killer && settings.combat.auto_attack {
            threat.filter(|player| {
                player.distance.is_some_and(|distance| distance <= settings.combat.attack_range)
                    && player.position.is_some_and(|position| {
                        local_forward.is_some_and(|forward| {
                            parry::is_facing(forward, local_position, position, 90.0)
                        })
                    })
            })
        } else {
            None
        };
        if let Some(player) = attack_target {

            let generation = (player.key.player_address, player.key.generation);
            if self.attack_generation != Some(generation) && attack::ready(self.last_attack, now) {
                if self.dispatch_binding("attack", settings.combat.attack_key, &player_input) {

                    self.last_attack = Some(now);
                    self.attack_generation = Some(generation);

                }
            } else if self.attack_generation == Some(generation) {
                self.state.runtime_status = "attack_generation_consumed".to_string();
            } else {
                self.state.runtime_status = "attack_cooldown".to_string();
            }

        } else {

            self.attack_generation = None;
            if role == ViolenceDistrictRole::Killer && settings.combat.auto_attack {
                self.state.runtime_status = "no_attack_target".to_string();
            }

        }
        self.state.clone()

    }
}
