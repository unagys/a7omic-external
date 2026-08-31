use super::*;

impl ViolenceDistrictSettings {
    pub(crate) fn apply(&mut self, patch: ViolenceDistrictPatch) -> Result<(), String> {
        let mut next = self.clone();
        if let Some(alerts) = patch.alerts {
            set(
                &mut next.alerts.generator_completed,
                alerts.generator_completed,
            );
            set(&mut next.alerts.survivor_downed, alerts.survivor_downed);
        }
        if let Some(player) = patch.player {
            set(&mut next.player.auto_sprint, player.auto_sprint);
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
            set(&mut next.visuals.survivor_esp, visuals.survivor_esp);
            set(&mut next.visuals.killer_esp, visuals.killer_esp);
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
            set(
                &mut next.visuals.player_max_distance,
                visuals.player_max_distance,
            );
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
