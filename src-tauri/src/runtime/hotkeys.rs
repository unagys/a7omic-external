use super::*;

#[derive(Clone, Copy, Default)]
pub(super) struct HotkeySample {
    pub(super) menu_down: bool,
    pub(super) menu_pressed: bool,
    pub(super) panic_pressed: bool,
}

#[derive(Default)]
pub(super) struct HotkeyState {
    menu_key: u16,
    menu_down: bool,
    panic_key: u16,
    panic_down: bool,
}

impl HotkeyState {
    pub(super) fn sample(&mut self, settings: &AppSettings, manage_menu: bool) -> HotkeySample {
        self.sample_keys(settings, manage_menu, key_down)
    }

    #[cfg(test)]
    pub(super) fn sample_with(
        &mut self,
        settings: &AppSettings,
        manage_menu: bool,
        read: impl FnMut(u16) -> bool,
    ) -> HotkeySample {
        self.sample_keys(settings, manage_menu, read)
    }

    fn sample_keys(
        &mut self,
        settings: &AppSettings,
        manage_menu: bool,
        mut read: impl FnMut(u16) -> bool,
    ) -> HotkeySample {
        let keybinds = &settings.application.preferences.keybinds;
        let menu_key = enabled_key(
            manage_menu && keybinds.global_shortcuts && keybinds.menu_key_enabled,
            keybinds.menu_keybind,
        );
        let panic_key = enabled_key(
            keybinds.global_shortcuts && keybinds.panic_key_enabled,
            keybinds.panic_keybind,
        );
        let menu_down = menu_key != 0 && read(menu_key);
        let panic_down = if panic_key == menu_key {
            menu_down
        } else {
            panic_key != 0 && read(panic_key)
        };
        let menu_pressed =
            sample_edge(&mut self.menu_key, &mut self.menu_down, menu_key, menu_down);
        let panic_pressed = sample_edge(
            &mut self.panic_key,
            &mut self.panic_down,
            panic_key,
            panic_down,
        );

        HotkeySample {
            menu_down,
            menu_pressed: menu_pressed && !panic_pressed,
            panic_pressed,
        }
    }
}

fn enabled_key(enabled: bool, key: u16) -> u16 {
    if enabled { key } else { 0 }
}

fn sample_edge(current_key: &mut u16, was_down: &mut bool, key: u16, down: bool) -> bool {
    if *current_key != key {
        *current_key = key;
        *was_down = down;
        return false;
    }

    let pressed = down && !*was_down;
    *was_down = down;
    pressed
}
