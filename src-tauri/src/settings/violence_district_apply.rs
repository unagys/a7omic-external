use super::*;

impl ViolenceDistrictSettings {
    pub(crate) fn apply(&mut self, patch: ViolenceDistrictPatch) -> Result<(), String> {
        let mut next = self.clone();
        apply_bound(&mut next.mouse_free, patch.mouse_free)?;
        let camera_requested = patch
            .aim
            .and_then(|aim| aim.mode)
            .is_some_and(|mode| mode != ViolenceDistrictAimMode::Off);
        let silent_requested = patch
            .silent_aim
            .as_ref()
            .and_then(|silent| silent.binding.as_ref())
            .and_then(|binding| binding.enabled)
            == Some(true);
        let flashlight_requested =
            patch.combat.and_then(|combat| combat.flashlight_assist) == Some(true);
        if camera_requested && silent_requested {
            return Err("Camera Aim and Silent Aim cannot be enabled together".into());
        }
        if flashlight_requested && (camera_requested || silent_requested) {
            return Err(
                "Flashlight Save Assist cannot be enabled with Camera Aim or Silent Aim".into(),
            );
        }
        if let Some(aim) = patch.aim {
            set(&mut next.aim.mode, aim.mode);
            set(&mut next.aim.style, aim.style);
            set(&mut next.aim.activation, aim.activation);
            set(&mut next.aim.keybind, aim.keybind);
            set(&mut next.aim.show_prediction, aim.show_prediction);
        }
        if let Some(silent) = patch.silent_aim {
            next.silent_aim.apply(silent)?;
        }
        if camera_requested {
            next.silent_aim.binding.enabled = false;
            next.combat.flashlight_assist = false;
        } else if silent_requested {
            next.aim.mode = ViolenceDistrictAimMode::Off;
            next.combat.flashlight_assist = false;
        }
        validate_optional_key("Violence District aim key", next.aim.keybind)?;
        if next.aim.mode != ViolenceDistrictAimMode::Off && next.silent_aim.binding.enabled {
            return Err("Camera Aim and Silent Aim cannot be enabled together".into());
        }
        if let Some(bindings) = patch.bindings {
            next.bindings.apply(bindings)?;
        }
        if let Some(alerts) = patch.alerts {
            set(
                &mut next.alerts.exit_gates_powered,
                alerts.exit_gates_powered,
            );
            set(&mut next.alerts.killer_nearby, alerts.killer_nearby);
            set(
                &mut next.alerts.killer_nearby_range,
                alerts.killer_nearby_range,
            );
            set(
                &mut next.alerts.killer_nearby_rearm_range,
                alerts.killer_nearby_rearm_range,
            );
            validate_float(
                "Violence District nearby alert range",
                next.alerts.killer_nearby_range,
                1.0,
                1_000.0,
            )?;
            validate_float(
                "Violence District nearby alert rearm range",
                next.alerts.killer_nearby_rearm_range,
                next.alerts.killer_nearby_range,
                1_000.0,
            )?;
            set(
                &mut next.alerts.generator_completed,
                alerts.generator_completed,
            );
            set(&mut next.alerts.survivor_downed, alerts.survivor_downed);
        }
        if let Some(combat) = patch.combat {
            set(&mut next.combat.flashlight_assist, combat.flashlight_assist);
            set(&mut next.combat.flashlight_key, combat.flashlight_key);
            if combat.flashlight_assist == Some(true) {
                next.aim.mode = ViolenceDistrictAimMode::Off;
                next.silent_aim.binding.enabled = false;
            }
            set(&mut next.combat.lunge_assist, combat.lunge_assist);
            set(&mut next.combat.lunge_distance, combat.lunge_distance);
            set(&mut next.combat.auto_carry, combat.auto_carry);
            set(&mut next.combat.auto_hook, combat.auto_hook);
            set(&mut next.combat.auto_kick, combat.auto_kick);
            set(&mut next.combat.auto_break, combat.auto_break);
            validate_float(
                "Violence District lunge distance",
                next.combat.lunge_distance,
                1.0,
                50.0,
            )?;
            set(&mut next.combat.auto_attack, combat.auto_attack);
            set(&mut next.combat.attack_range, combat.attack_range);
            set(
                &mut next.combat.attack_range_indicator,
                combat.attack_range_indicator,
            );
            set(
                &mut next.combat.attack_interval_ms,
                combat.attack_interval_ms,
            );
            validate_float(
                "Violence District attack range",
                next.combat.attack_range,
                1.0,
                50.0,
            )?;
            if !(500..=5_000).contains(&next.combat.attack_interval_ms) {
                return Err(
                    "Violence District attack interval must be between 500 and 5000 ms".to_string(),
                );
            }
            set(&mut next.combat.auto_parry, combat.auto_parry);
            set(&mut next.combat.parry_mode, combat.parry_mode);
            set(
                &mut next.combat.parry_distance,
                combat
                    .parry_distance
                    .filter(|value| value.is_finite())
                    .map(|value| value.clamp(1.0, 50.0)),
            );
            set(
                &mut next.combat.reaction_delay_ms,
                combat.reaction_delay_ms.map(|value| value.min(500)),
            );
            set(&mut next.combat.require_facing, combat.require_facing);
            set(&mut next.combat.prediction, combat.prediction);
            set(
                &mut next.combat.prediction_strength,
                combat
                    .prediction_strength
                    .filter(|value| value.is_finite())
                    .map(|value| value.clamp(0.0, 100.0)),
            );
            set(
                &mut next.combat.parry_cooldown_ms,
                combat.parry_cooldown_ms.map(|value| value.min(2_500)),
            );
            set(&mut next.combat.parry_key, combat.parry_key);
            validate_optional_key(
                "Violence District Auto Parry activation key",
                next.combat.parry_key,
            )?;
            if next.combat.parry_key == 0x02 {
                return Err(
                    "Violence District Auto Parry activation key cannot be right mouse".to_string(),
                );
            }
            set(&mut next.combat.target_mode, combat.target_mode);
            set(
                &mut next.combat.target_max_distance,
                combat.target_max_distance,
            );
            set(&mut next.combat.target_fov, combat.target_fov);
            set(&mut next.combat.ignore_downed, combat.ignore_downed);
            set(&mut next.combat.target_indicator, combat.target_indicator);
            validate_float(
                "Violence District target maximum distance",
                next.combat.target_max_distance,
                10.0,
                1_000.0,
            )?;
            validate_float(
                "Violence District target field of view",
                next.combat.target_fov,
                10.0,
                360.0,
            )?;
        }
        validate_key(
            "Violence District flashlight activation key",
            next.combat.flashlight_key,
        )?;
        if next.combat.flashlight_assist
            && (next.aim.mode != ViolenceDistrictAimMode::Off || next.silent_aim.binding.enabled)
        {
            return Err(
                "Flashlight Save Assist cannot be enabled with Camera Aim or Silent Aim".into(),
            );
        }
        if let Some(external) = patch.external {
            set(&mut next.external.scp_esp, external.scp_esp);
            set(&mut next.external.round_status, external.round_status);
            set(
                &mut next.external.ability_hazard_esp,
                external.ability_hazard_esp,
            );
            set(&mut next.external.chase_assist, external.chase_assist);
            set(&mut next.external.cure_predictor, external.cure_predictor);
            set(&mut next.external.hidden_assist, external.hidden_assist);
            set(&mut next.external.hidden_key, external.hidden_key);
            set(&mut next.external.stalker_assist, external.stalker_assist);
            set(&mut next.external.stalker_key, external.stalker_key);
            validate_optional_key(
                "Violence District Hidden request key",
                next.external.hidden_key,
            )?;
            validate_optional_key(
                "Violence District Stalker request key",
                next.external.stalker_key,
            )?;
        }
        if let Some(player) = patch.player {
            if player.no_fall_damage == Some(true) {
                return Err(crate::games::violence_district::__fall_unavailable.into());
            }
            set(&mut next.player.auto_crouch, player.auto_crouch);
            set(&mut next.player.crouch_distance, player.crouch_distance);
            validate_float(
                "Violence District crouch detection distance",
                next.player.crouch_distance,
                1.0,
                50.0,
            )?;
            if let Some(key) = player.crouch_key {
                if !(8..=254).contains(&key) {
                    return Err("Violence District crouch key must be a keyboard binding".into());
                }
                next.player.crouch_key = key;
            }
            set(&mut next.player.auto_sprint, player.auto_sprint);
            if let Some(key) = player.sprint_key {
                if !(8..=254).contains(&key) {
                    return Err("Violence District sprint key must be a keyboard binding".into());
                }
                next.player.sprint_key = key;
            }
            set(&mut next.player.walk_speed, player.walk_speed);
            if let Some(speed) = player.speed {
                if !speed.is_finite() {
                    return Err("Violence District player speed must be finite".to_string());
                }
                next.player.speed = speed.clamp(10.0, 150.0);
            }
            set(&mut next.player.jump_mode, player.jump_mode);
            set(&mut next.player.jump_power, player.jump_power);
            set(&mut next.player.jump_height, player.jump_height);
            validate_float(
                "Violence District jump power",
                next.player.jump_power,
                0.0,
                1_000.0,
            )?;
            validate_float(
                "Violence District jump height",
                next.player.jump_height,
                0.0,
                200.0,
            )?;
            set(&mut next.player.no_slow, player.no_slow);
            set(&mut next.player.no_stun, player.no_stun);
            set(&mut next.player.no_fall_damage, player.no_fall_damage);
            set(&mut next.player.auto_wiggle, player.auto_wiggle);
            set(&mut next.player.fov_override, player.fov_override);
            if let Some(fov) = player.fov {
                if !fov.is_finite() {
                    return Err("Violence District field of view must be finite".to_string());
                }
                next.player.fov = fov.clamp(50.0, 120.0);
            }
            set(&mut next.player.no_camera_shake, player.no_camera_shake);
            set(&mut next.player.third_person, player.third_person);
        }
        if let Some(visuals) = patch.visuals {
            set(&mut next.visuals.esp, visuals.esp);
            set(&mut next.visuals.esp_preset, visuals.esp_preset);
            set(&mut next.visuals.survivor_esp, visuals.survivor_esp);
            set(&mut next.visuals.survivor_avatar, visuals.survivor_avatar);
            set(
                &mut next.visuals.survivor_display_name,
                visuals.survivor_display_name,
            );
            set(&mut next.visuals.killer_esp, visuals.killer_esp);
            set(
                &mut next.visuals.silent_target_esp,
                visuals.silent_target_esp,
            );
            set_color(
                &mut next.visuals.silent_target_color,
                visuals.silent_target_color,
            )?;
            set(&mut next.visuals.killer_avatar, visuals.killer_avatar);
            set(
                &mut next.visuals.killer_display_name,
                visuals.killer_display_name,
            );
            set(&mut next.visuals.facing_direction, visuals.facing_direction);
            set(&mut next.visuals.box_enabled, visuals.box_enabled);
            set(&mut next.visuals.box_mode, visuals.box_mode);
            set(&mut next.visuals.name, visuals.name);
            set(&mut next.visuals.player_distance, visuals.player_distance);
            set(&mut next.visuals.health_bar, visuals.health_bar);
            set(&mut next.visuals.skeleton, visuals.skeleton);
            set(
                &mut next.visuals.skeleton_thickness,
                visuals.skeleton_thickness,
            );
            set(&mut next.visuals.tracer, visuals.tracer);
            set(&mut next.visuals.role, visuals.role);
            set(&mut next.visuals.downed_indicator, visuals.downed_indicator);
            set(&mut next.visuals.equipped_item, visuals.equipped_item);
            set(&mut next.visuals.item_readiness, visuals.item_readiness);
            set(
                &mut next.visuals.player_max_distance,
                visuals.player_max_distance,
            );
            set(&mut next.visuals.distance_culling, visuals.distance_culling);
            set(&mut next.visuals.fade_by_distance, visuals.fade_by_distance);
            set(
                &mut next.visuals.character_wallcheck,
                visuals.character_wallcheck,
            );
            set(
                &mut next.visuals.fade_during_interactions,
                visuals.fade_during_interactions,
            );
            validate_float(
                "Violence District distance culling",
                next.visuals.distance_culling,
                100.0,
                5_000.0,
            )?;
            set_color(&mut next.visuals.survivor_color, visuals.survivor_color)?;
            set_color(
                &mut next.visuals.downed_survivor_color,
                visuals.downed_survivor_color,
            )?;
            set_color(&mut next.visuals.killer_color, visuals.killer_color)?;
            set(&mut next.visuals.box_thickness, visuals.box_thickness);
            set(&mut next.visuals.tracer_thickness, visuals.tracer_thickness);
            set(&mut next.visuals.text_size, visuals.text_size);
            set(&mut next.visuals.text_outline, visuals.text_outline);
            set(&mut next.visuals.esp_opacity, visuals.esp_opacity);
            set(&mut next.visuals.generators, visuals.generators);
            set(&mut next.visuals.pallets, visuals.pallets);
            set(&mut next.visuals.windows, visuals.windows);
            set(&mut next.visuals.exit_gates, visuals.exit_gates);
            set(&mut next.visuals.hooks, visuals.hooks);
            set(&mut next.visuals.hatch, visuals.hatch);
            set(&mut next.visuals.world_distance, visuals.world_distance);
            set(
                &mut next.visuals.generator_progress,
                visuals.generator_progress,
            );
            set_color(&mut next.visuals.generator_color, visuals.generator_color)?;
            set_color(&mut next.visuals.pallet_color, visuals.pallet_color)?;
            set_color(&mut next.visuals.window_color, visuals.window_color)?;
            set_color(&mut next.visuals.exit_gate_color, visuals.exit_gate_color)?;
            set_color(&mut next.visuals.hook_color, visuals.hook_color)?;
            set_color(&mut next.visuals.hatch_color, visuals.hatch_color)?;
            set(&mut next.visuals.full_bright, visuals.full_bright);
            set(&mut next.visuals.no_fog, visuals.no_fog);
            set(&mut next.visuals.no_blur, visuals.no_blur);
            validate_float(
                "Violence District player ESP maximum distance",
                next.visuals.player_max_distance,
                50.0,
                5_000.0,
            )?;
            validate_float(
                "Violence District player ESP box thickness",
                next.visuals.box_thickness,
                0.5,
                5.0,
            )?;
            validate_float(
                "Violence District player ESP tracer thickness",
                next.visuals.tracer_thickness,
                0.5,
                5.0,
            )?;
            validate_float(
                "VD skeleton thickness",
                next.visuals.skeleton_thickness,
                0.5,
                5.0,
            )?;
            validate_float(
                "Violence District player ESP text size",
                next.visuals.text_size,
                10.0,
                24.0,
            )?;
            validate_float(
                "Violence District player ESP opacity",
                next.visuals.esp_opacity,
                10.0,
                100.0,
            )?;
        }
        if let Some(world) = patch.world {
            set(&mut next.world.auto_generator, world.auto_generator);
            set(&mut next.world.auto_skill_check, world.auto_skill_check);
            if let Some(mode) = world.skill_check_mode {
                next.world.skill_check_mode = Some(mode);
            }
            set(
                &mut next.world.skill_check_delay_ms,
                world.skill_check_delay_ms.map(|value| value.min(500)),
            );
            set(
                &mut next.world.perfect_skill_check,
                world.perfect_skill_check,
            );
            set(
                &mut next.world.generator_range,
                world
                    .generator_range
                    .filter(|value| value.is_finite())
                    .map(|value| value.clamp(1.0, 50.0)),
            );
            set(&mut next.world.auto_self_heal, world.auto_self_heal);
            set(
                &mut next.world.auto_heal_teammates,
                world.auto_heal_teammates,
            );
            set(
                &mut next.world.heal_range,
                world
                    .heal_range
                    .filter(|value| value.is_finite())
                    .map(|value| value.clamp(1.0, 50.0)),
            );
            set(
                &mut next.world.auto_heal_skill_check,
                world.auto_heal_skill_check,
            );
            set(&mut next.world.auto_unhook, world.auto_unhook);
            set(&mut next.world.auto_self_unhook, world.auto_self_unhook);
            set(
                &mut next.world.unhook_range,
                world
                    .unhook_range
                    .filter(|value| value.is_finite())
                    .map(|value| value.clamp(1.0, 50.0)),
            );
            set(&mut next.world.auto_pallet, world.auto_pallet);
            set(
                &mut next.world.pallet_range,
                world
                    .pallet_range
                    .filter(|value| value.is_finite())
                    .map(|value| value.clamp(1.0, 50.0)),
            );
            set(&mut next.world.auto_vault, world.auto_vault);
            set(
                &mut next.world.vault_range,
                world
                    .vault_range
                    .filter(|value| value.is_finite())
                    .map(|value| value.clamp(1.0, 50.0)),
            );
            set(
                &mut next.world.auto_open_exit_gate,
                world.auto_open_exit_gate,
            );
            set(
                &mut next.world.exit_gate_range,
                world
                    .exit_gate_range
                    .filter(|value| value.is_finite())
                    .map(|value| value.clamp(1.0, 50.0)),
            );
        }
        *self = next;
        Ok(())
    }
}
