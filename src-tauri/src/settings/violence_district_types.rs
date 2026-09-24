use super::*;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictCombatSettings {
    pub auto_attack: bool,
    pub attack_range: f32,
    pub auto_parry: bool,
    pub parry_range: f32,
    pub parry_angle: f32,
    pub parry_cooldown_ms: u16,
    pub auto_skill_check: bool,
    pub skill_check_tolerance: f32,
    pub attack_key: u16,
    pub parry_key: u16,
    pub skill_check_key: u16,
}

impl Default for ViolenceDistrictCombatSettings {
    fn default() -> Self {
        Self {
            auto_attack: false,
            attack_range: 12.0,
            auto_parry: false,
            parry_range: 15.0,
            parry_angle: 30.0,
            parry_cooldown_ms: 800,
            auto_skill_check: false,
            skill_check_tolerance: 7.0,
            attack_key: 1,
            parry_key: 2,
            skill_check_key: 0x20,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictObjectEspSettings {
    pub enabled: bool,
    pub show_distance: bool,
    pub max_distance: f32,
    pub generators: bool,
    pub gates: bool,
    pub hooks: bool,
    pub pallets: bool,
    pub windows: bool,
    pub generator_color: String,
    pub gate_color: String,
    pub hook_color: String,
    pub pallet_color: String,
    pub window_color: String,
    pub closest_hook: bool,
    pub velocity_arrows: bool,
    pub offscreen_arrows: bool,
}

impl Default for ViolenceDistrictObjectEspSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            show_distance: true,
            max_distance: 2_000.0,
            generators: true,
            gates: true,
            hooks: true,
            pallets: true,
            windows: true,
            generator_color: "#F0C75E".to_string(),
            gate_color: "#45B8FF".to_string(),
            hook_color: "#FF5A63".to_string(),
            pallet_color: "#C38A55".to_string(),
            window_color: "#B69CFF".to_string(),
            closest_hook: false,
            velocity_arrows: false,
            offscreen_arrows: false,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictWorldSettings {
    pub object_esp: ViolenceDistrictObjectEspSettings,
    pub crosshair: bool,
    pub fullbright: bool,
    pub no_fog: bool,
    pub hide_skill_check_ui: bool,
    pub third_person: bool,
    pub shift_lock: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictLabSettings {
    pub enabled: bool,
    pub teleport_generator: bool,
    pub teleport_gate: bool,
    pub teleport_hook: bool,
    pub auto_flee: bool,
    pub flee_distance: f32,
    pub hitbox_enabled: bool,
    pub hitbox_size: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictSettings {
    pub aim: UniversalAimbotSettings,
    pub player_esp: UniversalEspSettings,
    pub player_mods: UniversalPlayerModsSettings,
    pub combat: ViolenceDistrictCombatSettings,
    pub world: ViolenceDistrictWorldSettings,
    pub lab: ViolenceDistrictLabSettings,
}

impl Default for ViolenceDistrictSettings {
    fn default() -> Self {
        let aim = UniversalAimbotSettings {
            team_check: true,
            prediction_enabled: true,
            ..Default::default()
        };
        let player_esp = UniversalEspSettings {
            max_distance: 2_000.0,
            weapons: true,
            ..Default::default()
        };
        Self {
            aim,
            player_esp,
            player_mods: UniversalPlayerModsSettings::default(),
            combat: ViolenceDistrictCombatSettings::default(),
            world: ViolenceDistrictWorldSettings::default(),
            lab: ViolenceDistrictLabSettings {
                flee_distance: 40.0,
                hitbox_size: 15.0,
                ..Default::default()
            },
        }
    }
}

impl ViolenceDistrictSettings {
    pub(crate) fn universal(&self) -> UniversalSettings {
        let triggerbot = UniversalTriggerbotSettings {
            enabled: self.combat.auto_attack,
            fov: self.aim.fov,
            threshold: self.combat.attack_range,
            team_check: true,
            target_bone: UniversalAimPart::HumanoidRootPart,
            ..Default::default()
        };
        let combat_v2 = UniversalCombatSettingsV2 {
            runtime_mode: UniversalCombatRuntimeMode::Legacy,
            ..Default::default()
        };
        UniversalSettings {
            combat_v2,
            aimbot: self.aim.clone(),
            silent_aim: UniversalSilentAimSettings::default(),
            triggerbot,
            esp: self.player_esp.clone(),
            player_mods: self.player_mods.clone(),
            fastflags: UniversalFastFlagSettings::default(),
            utilities: UniversalUtilitiesSettings::default(),
        }
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.world.hide_skill_check_ui || self.world.shift_lock {
            return Err(
                "VD Shift Lock and Hide SkillCheck UI are unavailable for this build".to_string(),
            );
        }
        if self.lab.enabled
            || self.lab.teleport_generator
            || self.lab.teleport_gate
            || self.lab.teleport_hook
            || self.lab.auto_flee
            || self.lab.hitbox_enabled
        {
            return Err("VD lab capabilities are unavailable for this build".to_string());
        }
        validate_float("VD attack range", self.combat.attack_range, 1.0, 100.0)?;
        validate_float("VD parry range", self.combat.parry_range, 1.0, 100.0)?;
        validate_float("VD parry angle", self.combat.parry_angle, 0.0, 180.0)?;
        validate_float(
            "VD skill-check tolerance",
            self.combat.skill_check_tolerance,
            1.0,
            45.0,
        )?;
        validate_float(
            "VD object ESP distance",
            self.world.object_esp.max_distance,
            10.0,
            10_000.0,
        )?;
        validate_float("VD flee distance", self.lab.flee_distance, 5.0, 200.0)?;
        validate_float("VD hitbox size", self.lab.hitbox_size, 1.0, 50.0)?;
        validate_optional_key("VD skill-check key", self.combat.skill_check_key)?;
        validate_optional_key("VD attack key", self.combat.attack_key)?;
        validate_optional_key("VD parry key", self.combat.parry_key)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn implemented_world_leases_are_reachable() {
        let mut settings = ViolenceDistrictSettings::default();
        settings.world.fullbright = true;
        settings.world.no_fog = true;
        settings.world.third_person = true;

        assert_eq!(settings.validate(), Ok(()));
    }

    #[test]
    fn unavailable_world_and_lab_toggles_fail_closed() {
        let mut settings = ViolenceDistrictSettings::default();
        settings.world.shift_lock = true;
        assert!(settings.validate().is_err());

        settings.world.shift_lock = false;
        settings.lab.teleport_generator = true;
        assert!(settings.validate().is_err());
    }
}
