use super::*;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictVisualSettings {
    pub esp: bool,
    pub survivor_esp: bool,
    pub killer_esp: bool,
    pub box_enabled: bool,
    pub name: bool,
    pub player_distance: bool,
    pub health_bar: bool,
    pub skeleton: bool,
    pub tracer: bool,
    pub role: bool,
    pub player_max_distance: f32,
    pub survivor_color: String,
    pub killer_color: String,
    pub box_thickness: f32,
    pub tracer_thickness: f32,
    pub text_size: f32,
    pub text_outline: bool,
    pub esp_opacity: f32,
    pub full_bright: bool,
    pub no_fog: bool,
    pub no_blur: bool,
}

impl Default for ViolenceDistrictVisualSettings {
    fn default() -> Self {
        Self {
            esp: false,
            survivor_esp: false,
            killer_esp: false,
            box_enabled: false,
            name: false,
            player_distance: false,
            health_bar: false,
            skeleton: false,
            tracer: false,
            role: false,
            player_max_distance: 1_000.0,
            survivor_color: "#57C786".to_string(),
            killer_color: "#E66B61".to_string(),
            box_thickness: 1.5,
            tracer_thickness: 1.5,
            text_size: 14.0,
            text_outline: true,
            esp_opacity: 100.0,
            full_bright: false,
            no_fog: false,
            no_blur: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictAlertSettings {
    pub generator_completed: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictPlayerSettings {
    pub auto_sprint: bool,
    pub walk_speed: bool,
    pub speed: f32,
    pub jump_power: bool,
    pub jump_height: f32,
    pub no_slow: bool,
    pub no_stun: bool,
    pub no_fall_damage: bool,
    pub auto_wiggle: bool,
    pub fov: f32,
    pub no_camera_shake: bool,
    pub third_person: bool,
}

impl Default for ViolenceDistrictPlayerSettings {
    fn default() -> Self {
        Self {
            auto_sprint: false,
            walk_speed: false,
            speed: 32.0,
            jump_power: false,
            jump_height: 50.0,
            no_slow: false,
            no_stun: false,
            no_fall_damage: false,
            auto_wiggle: false,
            fov: 70.0,
            no_camera_shake: false,
            third_person: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictWorldSettings {
    pub auto_generator: bool,
    pub auto_skill_check: bool,
    pub skill_check_delay_ms: u16,
    pub perfect_skill_check: bool,
    pub generator_range: f32,
    pub auto_self_heal: bool,
    pub auto_heal_teammates: bool,
    pub heal_range: f32,
    pub auto_heal_skill_check: bool,
    pub auto_unhook: bool,
    pub auto_self_unhook: bool,
    pub unhook_range: f32,
    pub auto_pallet: bool,
    pub pallet_range: f32,
    pub auto_vault: bool,
    pub vault_range: f32,
    pub auto_open_exit_gate: bool,
    pub exit_gate_range: f32,
}

impl Default for ViolenceDistrictWorldSettings {
    fn default() -> Self {
        Self {
            auto_generator: false,
            auto_skill_check: false,
            skill_check_delay_ms: 40,
            perfect_skill_check: false,
            generator_range: 12.0,
            auto_self_heal: false,
            auto_heal_teammates: false,
            heal_range: 10.0,
            auto_heal_skill_check: false,
            auto_unhook: false,
            auto_self_unhook: false,
            unhook_range: 10.0,
            auto_pallet: false,
            pallet_range: 10.0,
            auto_vault: false,
            vault_range: 8.0,
            auto_open_exit_gate: false,
            exit_gate_range: 15.0,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictSettings {
    pub alerts: ViolenceDistrictAlertSettings,
    pub player: ViolenceDistrictPlayerSettings,
    pub visuals: ViolenceDistrictVisualSettings,
    pub world: ViolenceDistrictWorldSettings,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct ViolenceDistrictAlertPatch {
    pub generator_completed: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ViolenceDistrictVisualPatch {
    pub esp: Option<bool>,
    pub survivor_esp: Option<bool>,
    pub killer_esp: Option<bool>,
    pub box_enabled: Option<bool>,
    pub name: Option<bool>,
    pub player_distance: Option<bool>,
    pub health_bar: Option<bool>,
    pub skeleton: Option<bool>,
    pub tracer: Option<bool>,
    pub role: Option<bool>,
    pub player_max_distance: Option<f32>,
    pub survivor_color: Option<String>,
    pub killer_color: Option<String>,
    pub box_thickness: Option<f32>,
    pub tracer_thickness: Option<f32>,
    pub text_size: Option<f32>,
    pub text_outline: Option<bool>,
    pub esp_opacity: Option<f32>,
    pub full_bright: Option<bool>,
    pub no_fog: Option<bool>,
    pub no_blur: Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct ViolenceDistrictPlayerPatch {
    pub auto_sprint: Option<bool>,
    pub walk_speed: Option<bool>,
    pub speed: Option<f32>,
    pub jump_power: Option<bool>,
    pub jump_height: Option<f32>,
    pub no_slow: Option<bool>,
    pub no_stun: Option<bool>,
    pub no_fall_damage: Option<bool>,
    pub auto_wiggle: Option<bool>,
    pub fov: Option<f32>,
    pub no_camera_shake: Option<bool>,
    pub third_person: Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct ViolenceDistrictWorldPatch {
    pub auto_generator: Option<bool>,
    pub auto_skill_check: Option<bool>,
    pub skill_check_delay_ms: Option<u16>,
    pub perfect_skill_check: Option<bool>,
    pub generator_range: Option<f32>,
    pub auto_self_heal: Option<bool>,
    pub auto_heal_teammates: Option<bool>,
    pub heal_range: Option<f32>,
    pub auto_heal_skill_check: Option<bool>,
    pub auto_unhook: Option<bool>,
    pub auto_self_unhook: Option<bool>,
    pub unhook_range: Option<f32>,
    pub auto_pallet: Option<bool>,
    pub pallet_range: Option<f32>,
    pub auto_vault: Option<bool>,
    pub vault_range: Option<f32>,
    pub auto_open_exit_gate: Option<bool>,
    pub exit_gate_range: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ViolenceDistrictPatch {
    pub alerts: Option<ViolenceDistrictAlertPatch>,
    pub player: Option<ViolenceDistrictPlayerPatch>,
    pub visuals: Option<ViolenceDistrictVisualPatch>,
    pub world: Option<ViolenceDistrictWorldPatch>,
}

impl ViolenceDistrictSettings {
    pub(crate) fn apply(&mut self, patch: ViolenceDistrictPatch) -> Result<(), String> {
        let mut next = self.clone();
        if let Some(alerts) = patch.alerts {
            set(
                &mut next.alerts.generator_completed,
                alerts.generator_completed,
            );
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
            set(&mut next.player.jump_power, player.jump_power);
            set(&mut next.player.jump_height, player.jump_height);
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
            set(&mut next.visuals.name, visuals.name);
            set(&mut next.visuals.player_distance, visuals.player_distance);
            set(&mut next.visuals.health_bar, visuals.health_bar);
            set(&mut next.visuals.skeleton, visuals.skeleton);
            set(&mut next.visuals.tracer, visuals.tracer);
            set(&mut next.visuals.role, visuals.role);
            set(
                &mut next.visuals.player_max_distance,
                visuals.player_max_distance,
            );
            set_color(&mut next.visuals.survivor_color, visuals.survivor_color)?;
            set_color(&mut next.visuals.killer_color, visuals.killer_color)?;
            set(&mut next.visuals.box_thickness, visuals.box_thickness);
            set(&mut next.visuals.tracer_thickness, visuals.tracer_thickness);
            set(&mut next.visuals.text_size, visuals.text_size);
            set(&mut next.visuals.text_outline, visuals.text_outline);
            set(&mut next.visuals.esp_opacity, visuals.esp_opacity);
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
