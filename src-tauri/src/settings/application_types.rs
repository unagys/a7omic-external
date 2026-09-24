use super::*;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct InterfaceSettings {
    pub theme: String,
    pub menu_opacity: u8,
    pub always_on_top: bool,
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
            theme: "dark".to_string(),
            menu_opacity: 100,
            always_on_top: true,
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
    pub panic_key_enabled: bool,
    pub panic_keybind: u16,
    pub panic_key_notify: bool,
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
            panic_key_enabled: true,
            panic_keybind: 123,
            panic_key_notify: true,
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
    pub theme: Option<String>,
    pub menu_opacity: Option<u8>,
    pub always_on_top: Option<bool>,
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
    pub panic_key_enabled: Option<bool>,
    pub panic_keybind: Option<u16>,
    pub panic_key_notify: Option<bool>,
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
