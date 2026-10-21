use super::*;

impl ApplicationSettings {
    pub(crate) fn validate(&self) -> Result<(), String> {

        if !matches!(self.preferences.interface.theme.as_str(), "dark" | "light") {
            return Err("application.preferences.interface.theme must be dark or light".to_string());
        }
        if !(35..=100).contains(&self.preferences.interface.menu_opacity) {
            return Err("application.preferences.interface.menu_opacity must be between 35 and 100".to_string());
        }
        if !(0.75..=1.5).contains(&self.preferences.interface.scale) {
            return Err("application.preferences.interface.scale must be between 0.75 and 1.5".to_string());
        }
        if self.preferences.interface.dimming_strength > 100 {
            return Err("application.preferences.interface.dimming_strength must be at most 100".to_string());
        }

        if self.notifications.volume > 100 {
            return Err("application.notifications.volume must be at most 100".to_string());
        }

        if !(250..=5_000).contains(&self.performance.sample_interval_ms) {
            return Err("application.performance.sample_interval_ms must be between 250 and 5000".to_string());
        }
        if !(1..=10).contains(&self.performance.sustained_samples) {
            return Err("application.performance.sustained_samples must be between 1 and 10".to_string());
        }
        if !(5..=600).contains(&self.performance.cooldown_seconds) {
            return Err("application.performance.cooldown_seconds must be between 5 and 600".to_string());
        }

        validate_pair(
            "application.performance.cpu",
            self.performance.cpu_warning,
            self.performance.cpu_critical,
            0.0,
            100.0,
        )?;
        validate_pair(
            "application.performance.ram",
            self.performance.ram_warning,
            self.performance.ram_critical,
            0.0,
            100.0,
        )?;
        validate_pair(
            "application.performance.ping",
            self.performance.ping_warning_ms,
            self.performance.ping_critical_ms,
            1.0,
            10_000.0,
        )?;
        validate_ratio_pair(
            "application.performance.fps",
            self.performance.fps_warning_ratio,
            self.performance.fps_critical_ratio,
        )?;
        validate_ratio_pair(
            "application.performance.present",
            self.performance.present_warning_ratio,
            self.performance.present_critical_ratio,
        )?;

        validate_keybinds(&self.preferences.keybinds)

    }
}

fn validate_pair(path: &str, warning: f32, critical: f32, min: f32, max: f32) -> Result<(), String> {

    if !warning.is_finite() || !critical.is_finite() || warning < min || critical > max || warning >= critical {
        return Err(format!(
            "{path} warning must be lower than critical within {min}..={max}"
        ));
    }

    Ok(())

}

fn validate_ratio_pair(path: &str, warning: f32, critical: f32) -> Result<(), String> {

    if !warning.is_finite()
        || !critical.is_finite()
        || !(0.1..=1.0).contains(&warning)
        || !(0.1..=1.0).contains(&critical)
        || critical >= warning
    {
        return Err(format!(
            "{path} critical ratio must be lower than warning within 0.1..=1.0"
        ));
    }

    Ok(())

}

fn validate_keybinds(settings: &KeybindSettings) -> Result<(), String> {

    let keys = [
        ("open_external", settings.open_external),
        ("toggle_home", settings.toggle_home),
        ("streamer_mode", settings.streamer_mode),
        ("rescan_roblox", settings.rescan_roblox),
        ("apply_active_config", settings.apply_active_config),
        ("quick_launch", settings.quick_launch),
        (
            "menu_keybind",
            if settings.menu_key_enabled {
                settings.menu_keybind
            } else {
                0
            },
        ),
        (
            "panic_keybind",
            if settings.panic_key_enabled {
                settings.panic_keybind
            } else {
                0
            },
        ),
    ];

    for (index, (left_name, left_key)) in keys.iter().enumerate() {

        validate_optional_key(left_name, *left_key)?;

        if *left_key == 0 {
            continue;
        }
        if let Some((right_name, _)) = keys[index + 1..].iter().find(|(_, right_key)| right_key == left_key) {
            return Err(format!(
                "application.preferences.keybinds.{left_name} conflicts with {right_name}"
            ));
        }

    }

    Ok(())

}
