use super::*;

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
