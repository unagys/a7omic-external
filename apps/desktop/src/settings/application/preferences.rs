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

impl PreferencesSettings {
    pub(super) fn apply_patch(&mut self, value: PreferencesPatch) {

        if let Some(value) = value.interface {

            set(&mut self.interface.theme, value.theme);
            set(&mut self.interface.menu_opacity, value.menu_opacity);
            set(&mut self.interface.always_on_top, value.always_on_top);
            set(&mut self.interface.scale, value.scale);
            set(&mut self.interface.motion, value.motion);

            set(&mut self.interface.background_dimming, value.background_dimming);
            set(&mut self.interface.dimming_strength, value.dimming_strength);

            set(&mut self.interface.compact_dock, value.compact_dock);
            set(&mut self.interface.wallpaper_source, value.wallpaper_source);
            if let Some(value) = value.accent_color {
                self.interface.accent_color = value;
            }

        }
        if let Some(value) = value.behavior {

            set(&mut self.behavior.fast_loading, value.fast_loading);
            set(&mut self.behavior.auto_reconnect, value.auto_reconnect);
            set(&mut self.behavior.auto_detect_roblox, value.auto_detect_roblox);

            set(&mut self.behavior.display_fps, value.display_fps);
            set(&mut self.behavior.display_ping, value.display_ping);
            set(&mut self.behavior.staff_detection, value.staff_detection);
            set(&mut self.behavior.hotkey_overlay_visible, value.hotkey_overlay_visible);

        }
        if let Some(value) = value.keybinds {

            set(&mut self.keybinds.open_external, value.open_external);
            set(&mut self.keybinds.toggle_home, value.toggle_home);
            set(&mut self.keybinds.streamer_mode, value.streamer_mode);
            set(&mut self.keybinds.rescan_roblox, value.rescan_roblox);
            set(&mut self.keybinds.apply_active_config, value.apply_active_config);
            set(&mut self.keybinds.quick_launch, value.quick_launch);

            set(&mut self.keybinds.menu_key_enabled, value.menu_key_enabled);
            set(&mut self.keybinds.menu_keybind, value.menu_keybind);
            set(&mut self.keybinds.menu_key_mode, value.menu_key_mode);
            set(&mut self.keybinds.menu_key_notify, value.menu_key_notify);

            set(&mut self.keybinds.panic_key_enabled, value.panic_key_enabled);
            set(&mut self.keybinds.panic_keybind, value.panic_keybind);
            set(&mut self.keybinds.panic_key_notify, value.panic_key_notify);

            set(&mut self.keybinds.allow_while_typing, value.allow_while_typing);
            set(&mut self.keybinds.global_shortcuts, value.global_shortcuts);

        }

    }
}
