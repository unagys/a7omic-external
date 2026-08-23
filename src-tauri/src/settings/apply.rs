use super::*;

impl AppSettings {
    pub fn load() -> Self {
        settings_path()
            .ok()
            .and_then(|path| fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = settings_path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let bytes = serde_json::to_vec_pretty(self).map_err(|error| error.to_string())?;
        fs::write(path, bytes).map_err(|error| error.to_string())
    }

    pub fn apply(&mut self, patch: SettingsPatch) -> Result<(), String> {
        let mut next = self.clone();

        if let Some(value) = patch.universal {
            next.universal.apply(value)?;
        }

        if let Some(value) = patch.violence_district {
            value.validate()?;
            next.violence_district = value;
        }

        if let Some(value) = patch.team_check {
            next.team_check = value;
        }

        set(&mut next.combat_logic_mode, patch.combat_logic_mode);

        if let Some(value) = patch.auto_parry {
            next.auto_parry.apply(value)?;
        }

        if let Some(value) = patch.triggerbot {
            next.triggerbot.apply(value)?;
        }

        if let Some(value) = patch.ability_triggerbot {
            next.ability_triggerbot.apply(value)?;
        }

        if let Some(value) = patch.auto_spam {
            next.auto_spam.apply(value)?;
        }

        if let Some(value) = patch.manual_spam {
            next.manual_spam.apply(value)?;
        }

        if let Some(value) = patch.ball_stats {
            set(&mut next.ball_stats.targeting, value.targeting);
            set_color(&mut next.ball_stats.targeting_color, value.targeting_color)?;
            set(&mut next.ball_stats.speed, value.speed);
            set_color(&mut next.ball_stats.speed_color, value.speed_color)?;
            set(&mut next.ball_stats.peak_speed, value.peak_speed);
            set_color(
                &mut next.ball_stats.peak_speed_color,
                value.peak_speed_color,
            )?;
            set(&mut next.ball_stats.distance, value.distance);
            set_color(&mut next.ball_stats.distance_color, value.distance_color)?;
            set(&mut next.ball_stats.dot, value.dot);
            set_color(&mut next.ball_stats.dot_color, value.dot_color)?;
            set(&mut next.ball_stats.curve_check, value.curve_check);
            set_color(
                &mut next.ball_stats.curve_check_color,
                value.curve_check_color,
            )?;
        }

        if let Some(value) = patch.esp {
            set(&mut next.esp.enabled, value.enabled);
            set(&mut next.esp.names, value.names);
            set_color(&mut next.esp.names_color, value.names_color)?;
            set(&mut next.esp.ability_esp, value.ability_esp);
            set(&mut next.esp.ability_esp_keybind, value.ability_esp_keybind);
            set(&mut next.esp.ability_esp_mode, value.ability_esp_mode);
            set(&mut next.esp.ability_esp_notify, value.ability_esp_notify);
            set_color(&mut next.esp.ability_esp_color, value.ability_esp_color)?;
            set(&mut next.esp.distance, value.distance);
            set_color(&mut next.esp.distance_color, value.distance_color)?;
            set(&mut next.esp.layout, value.layout);
            validate_optional_key("ability ESP keybind", next.esp.ability_esp_keybind)?;
        }

        if let Some(value) = patch.player_mods {
            next.player_mods.apply(value)?;
        }

        if let Some(value) = patch.fastflags {
            next.fastflags.apply(value)?;
        }

        if let Some(value) = patch.ranked_tracker {
            next.ranked_tracker.apply(value)?;
        }

        if let Some(value) = patch.misc {
            set(&mut next.misc.display_fps, value.display_fps);
            set(&mut next.misc.display_ping, value.display_ping);
            set(&mut next.misc.stream_proof, value.stream_proof);
            set(&mut next.misc.stealth_mode, value.stealth_mode);
            set(&mut next.misc.fast_loading, value.fast_loading);
            set(&mut next.misc.auto_select_game, value.auto_select_game);
            set(&mut next.misc.menu_key_enabled, value.menu_key_enabled);
            set(&mut next.misc.menu_keybind, value.menu_keybind);
            set(&mut next.misc.menu_key_mode, value.menu_key_mode);
            set(&mut next.misc.menu_key_notify, value.menu_key_notify);
            set(&mut next.misc.staff_detection, value.staff_detection);
            if next.misc.menu_key_enabled {
                validate_key("menu keybind", next.misc.menu_keybind)?;
            } else {
                validate_optional_key("menu keybind", next.misc.menu_keybind)?;
            }
        }

        *self = next;
        Ok(())
    }
}

fn settings_path() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|path| path.join("Fatomic").join("settings.json"))
        .ok_or_else(|| "LOCALAPPDATA is unavailable".to_string())
}
