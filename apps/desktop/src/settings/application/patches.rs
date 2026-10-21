use super::{Deserialize, FeatureMode};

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
