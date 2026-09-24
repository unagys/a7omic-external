use super::*;

impl KeybindSettings {
    pub(super) fn apply_patch(&mut self, patch: KeybindsPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.open_external, patch.open_external);
        set(&mut next.toggle_home, patch.toggle_home);
        set(&mut next.streamer_mode, patch.streamer_mode);
        set(&mut next.rescan_roblox, patch.rescan_roblox);
        set(&mut next.apply_active_config, patch.apply_active_config);
        set(&mut next.quick_launch, patch.quick_launch);
        set(&mut next.menu_key_enabled, patch.menu_key_enabled);
        set(&mut next.menu_keybind, patch.menu_keybind);
        set(&mut next.menu_key_mode, patch.menu_key_mode);
        set(&mut next.menu_key_notify, patch.menu_key_notify);
        set(&mut next.panic_key_enabled, patch.panic_key_enabled);
        set(&mut next.panic_keybind, patch.panic_keybind);
        set(&mut next.panic_key_notify, patch.panic_key_notify);
        set(&mut next.allow_while_typing, patch.allow_while_typing);
        set(&mut next.global_shortcuts, patch.global_shortcuts);
        next.validate()?;
        *self = next;
        Ok(())
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        let keys = [
            ("open_external", self.open_external),
            ("toggle_home", self.toggle_home),
            ("streamer_mode", self.streamer_mode),
            ("rescan_roblox", self.rescan_roblox),
            ("apply_active_config", self.apply_active_config),
            ("quick_launch", self.quick_launch),
            (
                "menu_keybind",
                if self.menu_key_enabled {
                    self.menu_keybind
                } else {
                    0
                },
            ),
            (
                "panic_keybind",
                if self.panic_key_enabled {
                    self.panic_keybind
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
}
