use super::*;

impl ApplicationSettings {
    pub(crate) fn apply(&mut self, patch: ApplicationPatch) -> Result<(), String> {
        let mut next = self.clone();

        if let Some(value) = patch.preferences {
            if let Some(value) = value.interface {
                set(&mut next.preferences.interface.theme, value.theme);
                set(&mut next.preferences.interface.menu_opacity, value.menu_opacity);
                set(&mut next.preferences.interface.always_on_top, value.always_on_top);
                set(&mut next.preferences.interface.scale, value.scale);
                set(&mut next.preferences.interface.motion, value.motion);
                set(
                    &mut next.preferences.interface.background_dimming,
                    value.background_dimming,
                );
                set(
                    &mut next.preferences.interface.dimming_strength,
                    value.dimming_strength,
                );
                set(
                    &mut next.preferences.interface.compact_dock,
                    value.compact_dock,
                );
                set(
                    &mut next.preferences.interface.wallpaper_source,
                    value.wallpaper_source,
                );
                if let Some(value) = value.accent_color {
                    next.preferences.interface.accent_color = value;
                }
            }
            if let Some(value) = value.behavior {
                set(
                    &mut next.preferences.behavior.fast_loading,
                    value.fast_loading,
                );
                set(
                    &mut next.preferences.behavior.auto_reconnect,
                    value.auto_reconnect,
                );
                set(
                    &mut next.preferences.behavior.auto_detect_roblox,
                    value.auto_detect_roblox,
                );
                set(
                    &mut next.preferences.behavior.display_fps,
                    value.display_fps,
                );
                set(
                    &mut next.preferences.behavior.display_ping,
                    value.display_ping,
                );
                set(
                    &mut next.preferences.behavior.staff_detection,
                    value.staff_detection,
                );
                set(
                    &mut next.preferences.behavior.hotkey_overlay_visible,
                    value.hotkey_overlay_visible,
                );
            }
            if let Some(value) = value.keybinds {
                set(
                    &mut next.preferences.keybinds.open_external,
                    value.open_external,
                );
                set(
                    &mut next.preferences.keybinds.toggle_home,
                    value.toggle_home,
                );
                set(
                    &mut next.preferences.keybinds.streamer_mode,
                    value.streamer_mode,
                );
                set(
                    &mut next.preferences.keybinds.rescan_roblox,
                    value.rescan_roblox,
                );
                set(
                    &mut next.preferences.keybinds.apply_active_config,
                    value.apply_active_config,
                );
                set(
                    &mut next.preferences.keybinds.quick_launch,
                    value.quick_launch,
                );
                set(
                    &mut next.preferences.keybinds.menu_key_enabled,
                    value.menu_key_enabled,
                );
                set(
                    &mut next.preferences.keybinds.menu_keybind,
                    value.menu_keybind,
                );
                set(
                    &mut next.preferences.keybinds.menu_key_mode,
                    value.menu_key_mode,
                );
                set(
                    &mut next.preferences.keybinds.menu_key_notify,
                    value.menu_key_notify,
                );
                set(
                    &mut next.preferences.keybinds.panic_key_enabled,
                    value.panic_key_enabled,
                );
                set(
                    &mut next.preferences.keybinds.panic_keybind,
                    value.panic_keybind,
                );
                set(
                    &mut next.preferences.keybinds.panic_key_notify,
                    value.panic_key_notify,
                );
                set(
                    &mut next.preferences.keybinds.allow_while_typing,
                    value.allow_while_typing,
                );
                set(
                    &mut next.preferences.keybinds.global_shortcuts,
                    value.global_shortcuts,
                );
            }
        }

        if let Some(value) = patch.security {
            set(&mut next.security.stream_proof, value.stream_proof);
            set(&mut next.security.stealth_mode, value.stealth_mode);
            set(&mut next.security.streamer_mode, value.streamer_mode);
            set(
                &mut next.security.hide_account_details,
                value.hide_account_details,
            );
            set(
                &mut next.security.hide_player_identity,
                value.hide_player_identity,
            );
            set(
                &mut next.security.hide_server_details,
                value.hide_server_details,
            );
            set(
                &mut next.security.clipboard_protection,
                value.clipboard_protection,
            );
            set(
                &mut next.security.redact_diagnostics,
                value.redact_diagnostics,
            );
            set(
                &mut next.security.sensitive_notification_previews,
                value.sensitive_notification_previews,
            );
        }

        if let Some(value) = patch.client {
            set(&mut next.client.auto_detect, value.auto_detect);
            set(&mut next.client.watch_process, value.watch_process);
            set(&mut next.client.client_log_policy, value.client_log_policy);
        }

        if let Some(value) = patch.launch {
            set(&mut next.launch.mode, value.mode);
            set(
                &mut next.launch.apply_active_config,
                value.apply_active_config,
            );
            set(
                &mut next.launch.minimize_after_launch,
                value.minimize_after_launch,
            );
            set(
                &mut next.launch.restore_last_server,
                value.restore_last_server,
            );
            set(
                &mut next.launch.default_join_link_handler,
                value.default_join_link_handler,
            );
            set(&mut next.launch.auto_attach, value.auto_attach);
        }

        if let Some(value) = patch.notifications {
            set(&mut next.notifications.enabled, value.enabled);
            set(
                &mut next.notifications.client_connection,
                value.client_connection,
            );
            set(&mut next.notifications.config_applied, value.config_applied);
            set(&mut next.notifications.fflags_applied, value.fflags_applied);
            set(&mut next.notifications.feature_status, value.feature_status);
            set(
                &mut next.notifications.performance_warning,
                value.performance_warning,
            );
            set(
                &mut next.notifications.performance_critical,
                value.performance_critical,
            );
            set(
                &mut next.notifications.performance_recovery,
                value.performance_recovery,
            );
            set(
                &mut next.notifications.update_available,
                value.update_available,
            );
            set(&mut next.notifications.sounds, value.sounds);
            set(&mut next.notifications.volume, value.volume);
        }

        if let Some(value) = patch.performance {
            set(
                &mut next.performance.sample_interval_ms,
                value.sample_interval_ms,
            );
            set(
                &mut next.performance.sustained_samples,
                value.sustained_samples,
            );
            set(
                &mut next.performance.cooldown_seconds,
                value.cooldown_seconds,
            );
            set(
                &mut next.performance.recovery_notifications,
                value.recovery_notifications,
            );
            set(&mut next.performance.cpu_warning, value.cpu_warning);
            set(&mut next.performance.cpu_critical, value.cpu_critical);
            set(&mut next.performance.ram_warning, value.ram_warning);
            set(&mut next.performance.ram_critical, value.ram_critical);
            set(&mut next.performance.ping_warning_ms, value.ping_warning_ms);
            set(
                &mut next.performance.ping_critical_ms,
                value.ping_critical_ms,
            );
            set(
                &mut next.performance.fps_warning_ratio,
                value.fps_warning_ratio,
            );
            set(
                &mut next.performance.fps_critical_ratio,
                value.fps_critical_ratio,
            );
            set(
                &mut next.performance.present_warning_ratio,
                value.present_warning_ratio,
            );
            set(
                &mut next.performance.present_critical_ratio,
                value.present_critical_ratio,
            );
        }

        next.validate()?;
        *self = next;
        Ok(())
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        if !matches!(self.preferences.interface.theme.as_str(), "dark" | "light") {
            return Err("application.preferences.interface.theme must be dark or light".to_string());
        }
        if !(35..=100).contains(&self.preferences.interface.menu_opacity) {
            return Err("application.preferences.interface.menu_opacity must be between 35 and 100".to_string());
        }
        if !(0.75..=1.5).contains(&self.preferences.interface.scale) {
            return Err(
                "application.preferences.interface.scale must be between 0.75 and 1.5".to_string(),
            );
        }
        if self.preferences.interface.dimming_strength > 100 {
            return Err(
                "application.preferences.interface.dimming_strength must be at most 100"
                    .to_string(),
            );
        }
        if self.notifications.volume > 100 {
            return Err("application.notifications.volume must be at most 100".to_string());
        }
        if !(250..=5_000).contains(&self.performance.sample_interval_ms) {
            return Err(
                "application.performance.sample_interval_ms must be between 250 and 5000"
                    .to_string(),
            );
        }
        if !(1..=10).contains(&self.performance.sustained_samples) {
            return Err(
                "application.performance.sustained_samples must be between 1 and 10".to_string(),
            );
        }
        if !(5..=600).contains(&self.performance.cooldown_seconds) {
            return Err(
                "application.performance.cooldown_seconds must be between 5 and 600".to_string(),
            );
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

fn validate_pair(
    path: &str,
    warning: f32,
    critical: f32,
    min: f32,
    max: f32,
) -> Result<(), String> {
    if !warning.is_finite()
        || !critical.is_finite()
        || warning < min
        || critical > max
        || warning >= critical
    {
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
        if let Some((right_name, _)) = keys[index + 1..]
            .iter()
            .find(|(_, right_key)| right_key == left_key)
        {
            return Err(format!(
                "application.preferences.keybinds.{left_name} conflicts with {right_name}"
            ));
        }
    }
    Ok(())
}
