use super::*;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct InterfaceSettings {
    pub scale: f32,
    pub motion: bool,
    pub background_dimming: bool,
    pub dimming_strength: u8,
    pub compact_dock: bool,
    pub wallpaper_source: String,
    pub accent_color: Option<String>,
}

impl Default for InterfaceSettings {
    fn default() -> Self {
        Self {
            scale: 1.0,
            motion: true,
            background_dimming: true,
            dimming_strength: 70,
            compact_dock: false,
            wallpaper_source: "default".to_string(),
            accent_color: None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BehaviorSettings {
    pub fast_loading: bool,
    pub auto_reconnect: bool,
    pub auto_detect_roblox: bool,
    pub display_fps: bool,
    pub display_ping: bool,
    pub staff_detection: bool,
    pub hotkey_overlay_visible: bool,
}

impl Default for BehaviorSettings {
    fn default() -> Self {
        Self {
            fast_loading: true,
            auto_reconnect: false,
            auto_detect_roblox: true,
            display_fps: false,
            display_ping: false,
            staff_detection: false,
            hotkey_overlay_visible: true,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct KeybindSettings {
    pub open_external: u16,
    pub toggle_home: u16,
    pub streamer_mode: u16,
    pub rescan_roblox: u16,
    pub apply_active_config: u16,
    pub quick_launch: u16,
    pub menu_key_enabled: bool,
    pub menu_keybind: u16,
    pub menu_key_mode: FeatureMode,
    pub menu_key_notify: bool,
    pub allow_while_typing: bool,
    pub global_shortcuts: bool,
}

impl Default for KeybindSettings {
    fn default() -> Self {
        Self {
            open_external: 0,
            toggle_home: 36,
            streamer_mode: 0,
            rescan_roblox: 0,
            apply_active_config: 0,
            quick_launch: 0,
            menu_key_enabled: true,
            menu_keybind: 45,
            menu_key_mode: FeatureMode::Toggle,
            menu_key_notify: false,
            allow_while_typing: false,
            global_shortcuts: true,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct PreferencesSettings {
    pub interface: InterfaceSettings,
    pub behavior: BehaviorSettings,
    pub keybinds: KeybindSettings,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct SecuritySettings {
    pub stream_proof: bool,
    pub stealth_mode: bool,
    pub streamer_mode: bool,
    pub hide_account_details: bool,
    pub hide_player_identity: bool,
    pub hide_server_details: bool,
    pub clipboard_protection: bool,
    pub redact_diagnostics: bool,
    pub sensitive_notification_previews: bool,
}

impl Default for SecuritySettings {
    fn default() -> Self {
        Self {
            stream_proof: true,
            stealth_mode: false,
            streamer_mode: false,
            hide_account_details: false,
            hide_player_identity: false,
            hide_server_details: true,
            clipboard_protection: true,
            redact_diagnostics: true,
            sensitive_notification_previews: false,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ClientSettings {
    pub auto_detect: bool,
    pub watch_process: bool,
    pub client_log_policy: String,
}

impl Default for ClientSettings {
    fn default() -> Self {
        Self {
            auto_detect: true,
            watch_process: true,
            client_log_policy: "errors_only".to_string(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct LaunchSettings {
    pub mode: String,
    pub apply_active_config: bool,
    pub minimize_after_launch: bool,
    pub restore_last_server: bool,
    pub default_join_link_handler: bool,
    pub auto_attach: bool,
}

impl Default for LaunchSettings {
    fn default() -> Self {
        Self {
            mode: "normal".to_string(),
            apply_active_config: true,
            minimize_after_launch: false,
            restore_last_server: false,
            default_join_link_handler: false,
            auto_attach: true,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct NotificationSettings {
    pub enabled: bool,
    pub client_connection: bool,
    pub config_applied: bool,
    pub fflags_applied: bool,
    pub feature_status: bool,
    pub performance_warning: bool,
    pub performance_critical: bool,
    pub performance_recovery: bool,
    pub update_available: bool,
    pub sounds: bool,
    pub volume: u8,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            client_connection: true,
            config_applied: true,
            fflags_applied: true,
            feature_status: true,
            performance_warning: true,
            performance_critical: true,
            performance_recovery: true,
            update_available: true,
            sounds: true,
            volume: 70,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct PerformanceSettings {
    pub sample_interval_ms: u64,
    pub sustained_samples: u8,
    pub cooldown_seconds: u16,
    pub recovery_notifications: bool,
    pub cpu_warning: f32,
    pub cpu_critical: f32,
    pub ram_warning: f32,
    pub ram_critical: f32,
    pub ping_warning_ms: f32,
    pub ping_critical_ms: f32,
    pub fps_warning_ratio: f32,
    pub fps_critical_ratio: f32,
    pub present_warning_ratio: f32,
    pub present_critical_ratio: f32,
}

impl Default for PerformanceSettings {
    fn default() -> Self {
        Self {
            sample_interval_ms: 1_000,
            sustained_samples: 3,
            cooldown_seconds: 30,
            recovery_notifications: true,
            cpu_warning: 85.0,
            cpu_critical: 95.0,
            ram_warning: 85.0,
            ram_critical: 95.0,
            ping_warning_ms: 120.0,
            ping_critical_ms: 250.0,
            fps_warning_ratio: 0.9,
            fps_critical_ratio: 0.6,
            present_warning_ratio: 0.9,
            present_critical_ratio: 0.75,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ApplicationSettings {
    pub preferences: PreferencesSettings,
    pub security: SecuritySettings,
    pub client: ClientSettings,
    pub launch: LaunchSettings,
    pub notifications: NotificationSettings,
    pub performance: PerformanceSettings,
}

impl ApplicationSettings {
    pub(crate) fn from_legacy(value: MiscSettings) -> Self {
        let mut settings = Self::default();
        settings.preferences.behavior.display_fps = value.display_fps;
        settings.preferences.behavior.display_ping = value.display_ping;
        settings.preferences.behavior.fast_loading = value.fast_loading;
        settings.preferences.behavior.auto_reconnect = value.auto_select_game;
        settings.preferences.behavior.staff_detection = value.staff_detection;
        settings.preferences.keybinds.menu_key_enabled = value.menu_key_enabled;
        settings.preferences.keybinds.menu_keybind = value.menu_keybind;
        settings.preferences.keybinds.menu_key_mode = value.menu_key_mode;
        settings.preferences.keybinds.menu_key_notify = value.menu_key_notify;
        settings.security.stream_proof = value.stream_proof;
        settings.security.stealth_mode = value.stealth_mode;
        settings
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct InterfacePatch {
    pub scale: Option<f32>,
    pub motion: Option<bool>,
    pub background_dimming: Option<bool>,
    pub dimming_strength: Option<u8>,
    pub compact_dock: Option<bool>,
    pub wallpaper_source: Option<String>,
    pub accent_color: Option<Option<String>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BehaviorPatch {
    pub fast_loading: Option<bool>,
    pub auto_reconnect: Option<bool>,
    pub auto_detect_roblox: Option<bool>,
    pub display_fps: Option<bool>,
    pub display_ping: Option<bool>,
    pub staff_detection: Option<bool>,
    pub hotkey_overlay_visible: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct KeybindsPatch {
    pub open_external: Option<u16>,
    pub toggle_home: Option<u16>,
    pub streamer_mode: Option<u16>,
    pub rescan_roblox: Option<u16>,
    pub apply_active_config: Option<u16>,
    pub quick_launch: Option<u16>,
    pub menu_key_enabled: Option<bool>,
    pub menu_keybind: Option<u16>,
    pub menu_key_mode: Option<FeatureMode>,
    pub menu_key_notify: Option<bool>,
    pub allow_while_typing: Option<bool>,
    pub global_shortcuts: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PreferencesPatch {
    pub interface: Option<InterfacePatch>,
    pub behavior: Option<BehaviorPatch>,
    pub keybinds: Option<KeybindsPatch>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct SecurityPatch {
    pub stream_proof: Option<bool>,
    pub stealth_mode: Option<bool>,
    pub streamer_mode: Option<bool>,
    pub hide_account_details: Option<bool>,
    pub hide_player_identity: Option<bool>,
    pub hide_server_details: Option<bool>,
    pub clipboard_protection: Option<bool>,
    pub redact_diagnostics: Option<bool>,
    pub sensitive_notification_previews: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ClientPatch {
    pub auto_detect: Option<bool>,
    pub watch_process: Option<bool>,
    pub client_log_policy: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct LaunchPatch {
    pub mode: Option<String>,
    pub apply_active_config: Option<bool>,
    pub minimize_after_launch: Option<bool>,
    pub restore_last_server: Option<bool>,
    pub default_join_link_handler: Option<bool>,
    pub auto_attach: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct NotificationsPatch {
    pub enabled: Option<bool>,
    pub client_connection: Option<bool>,
    pub config_applied: Option<bool>,
    pub fflags_applied: Option<bool>,
    pub feature_status: Option<bool>,
    pub performance_warning: Option<bool>,
    pub performance_critical: Option<bool>,
    pub performance_recovery: Option<bool>,
    pub update_available: Option<bool>,
    pub sounds: Option<bool>,
    pub volume: Option<u8>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PerformancePatch {
    pub sample_interval_ms: Option<u64>,
    pub sustained_samples: Option<u8>,
    pub cooldown_seconds: Option<u16>,
    pub recovery_notifications: Option<bool>,
    pub cpu_warning: Option<f32>,
    pub cpu_critical: Option<f32>,
    pub ram_warning: Option<f32>,
    pub ram_critical: Option<f32>,
    pub ping_warning_ms: Option<f32>,
    pub ping_critical_ms: Option<f32>,
    pub fps_warning_ratio: Option<f32>,
    pub fps_critical_ratio: Option<f32>,
    pub present_warning_ratio: Option<f32>,
    pub present_critical_ratio: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ApplicationPatch {
    pub preferences: Option<PreferencesPatch>,
    pub security: Option<SecurityPatch>,
    pub client: Option<ClientPatch>,
    pub launch: Option<LaunchPatch>,
    pub notifications: Option<NotificationsPatch>,
    pub performance: Option<PerformancePatch>,
}

impl ApplicationSettings {
    pub(crate) fn apply(&mut self, patch: ApplicationPatch) -> Result<(), String> {
        let mut next = self.clone();

        if let Some(value) = patch.preferences {
            if let Some(value) = value.interface {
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
