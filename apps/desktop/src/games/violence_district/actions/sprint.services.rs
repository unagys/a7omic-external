mod sprint {
    use crate::games::game_runtime::GameModifierHost;
    use crate::services::players::PlayerKey;
    use crate::settings::ViolenceDistrictPlayerSettings;

    #[derive(Clone, Copy, Default)]
    pub(super) struct State {
        pub toggle: Option<bool>,
        pub running: Option<bool>,
    }

    #[derive(Default)]
    pub(super) struct Sprint {
        hold: Option<(u64, PlayerKey, usize, u16)>,
        toggled: Option<(PlayerKey, usize, u16)>,
        note: Option<&'static str>,
    }

    impl Sprint {
        pub(super) fn note(&self) -> Option<&'static str> {

            self.note

        }

        pub(super) fn active(&self) -> bool {

            self.hold.is_some()

        }

        pub(super) fn update(
            &mut self,
            host: &mut dyn GameModifierHost,
            settings: ViolenceDistrictPlayerSettings,
            input_allowed: bool,
            state: State,
        ) -> Result<(), String> {

            let now = crate::shared::time::unix_ms();
            let local = host.local_snapshot();

            self.note = settings.auto_sprint.then_some("Waiting for a current active character");
            if !settings.auto_sprint {
                self.toggled = None;
            }
            if !settings.auto_sprint || !input_allowed {

                self.note = settings.auto_sprint.then_some("Paused: another action or game focus owns input");
                return self.release(host);

            }
            let eligible = local.as_deref().filter(|local| {
                (8..=254).contains(&settings.sprint_key)
                    && super::player_role::can_act(local)
                    && local.control.stunned != Some(true)
                    && local.control.immobile != Some(true)
                    && super::action_types::fresh(local.updated_at_ms, now)
                    && super::action_types::fresh_state(local.state_updated_at_ms, now)
            });
            let Some(local) = eligible else {
                return self.release(host);
            };
            if !host.movement_pressed() {

                self.toggled = None;
                self.note = Some("Waiting for movement input");
                return self.release(host);

            }
            let identity = (local.key, local.character_address, settings.sprint_key);
            if self.toggled.is_some_and(|old| old != identity) {
                self.toggled = None;
            }
            match state.toggle {

                Some(true) => {

                    self.release(host)?;
                    return self.toggle(host, identity, state.running);

                }
                Some(false) => self.toggled = None,
                None => {

                    self.note = Some("Waiting for VD's sprint input mode");
                    return self.release(host);

                }

            }
            if let Some((token, player, character, key)) = self.hold {

                if player == local.key
                    && character == local.character_address
                    && key == settings.sprint_key
                    && host.renew_hold(token)?
                {

                    self.note = Some(running_note(state.running));
                    return Ok(());

                }
                self.release(host)?;

            }
            if let Some(token) = host.begin_movement_hold(settings.sprint_key)? {

                self.hold = Some((token, local.key, local.character_address, settings.sprint_key));
                self.note = Some(running_note(state.running));

            } else {
                self.note = Some("Waiting for the sprint key or input channel to be released");
            }
            Ok(())

        }

        pub(super) fn release(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {

            if let Some((token, ..)) = self.hold {

                host.end_hold(token)?;
                self.hold = None;

            }
            Ok(())

        }

        fn toggle(
            &mut self,
            host: &mut dyn GameModifierHost,
            identity: (PlayerKey, usize, u16),
            running: Option<bool>,
        ) -> Result<(), String> {

            if running == Some(true) {

                self.toggled = Some(identity);
                self.note = Some("VD reports running in toggle mode");

            } else if self.toggled == Some(identity) {
                self.note = Some("Toggle input already attempted; release movement to rearm");
            } else if running.is_none() {
                self.note = Some("Waiting for VD running state before toggle input");
            } else {

                // an input error may follow key-down, so never retry an ambiguous edge.
                self.toggled = Some(identity);
                if host.press_key(identity.2, 24)? {
                    self.note = Some("Experimental toggle input submitted; waiting for VD running state");
                } else {

                    self.toggled = None;
                    self.note = Some("Waiting for the sprint key or input channel to be released");

                }

            }
            Ok(())

        }
    }

    fn running_note(running: Option<bool>) -> &'static str {

        match running {

            Some(true) => "VD reports running; holding the configured sprint key",
            Some(false) => "Sprint key held; VD has not reported running",
            None => "Sprint key held; VD running state is unavailable",

        }

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/actions/sprint.services/sprint/inline_tests.rs"]
    mod tests;
}
