mod __sprint {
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
        self.note = settings
            .auto_sprint
            .then_some("Waiting for a current active character");
        if !settings.auto_sprint {
            self.toggled = None;
        }
        if !settings.auto_sprint || !input_allowed {
            self.note = settings
                .auto_sprint
                .then_some("Paused: another action or game focus owns input");
            return self.release(host);
        }
        let eligible = local.as_deref().filter(|local| {
            (8..=254).contains(&settings.sprint_key)
                && super::player_role::can_act(local)
                && local.control.stunned != Some(true)
                && local.control.immobile != Some(true)
                && super::__action_types::fresh(local.updated_at_ms, now)
                && super::__action_types::fresh_state(local.state_updated_at_ms, now)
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
            self.hold = Some((
                token,
                local.key,
                local.character_address,
                settings.sprint_key,
            ));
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
                self.note =
                    Some("Experimental toggle input submitted; waiting for VD running state");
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
mod tests {
use super::*;
use crate::process::{ProcessMemory, TargetProcess};
use crate::services::players::{PlayerLifeState, PlayerSnapshot};
use std::sync::Arc;

struct Host {
    local: PlayerSnapshot,
    moving: bool,
    presses: usize,
    holds: usize,
    releases: usize,
    fail_press: bool,
}

impl GameModifierHost for Host {
    fn process(&self) -> &dyn ProcessMemory {
        panic!("sprint must use observed state and native input")
    }

    fn data_model(&self) -> usize {
        0
    }

    fn workspace(&self) -> usize {
        0
    }

    fn clone_reader(&self) -> Result<TargetProcess, String> {
        panic!("sprint must not discover instances")
    }

    fn refresh_world_depth(
        &mut self,
        _: Arc<[usize]>,
        _: std::time::Instant,
    ) -> Result<Arc<[crate::shared::frame::DepthMesh]>, String> {
        panic!("sprint must not scan geometry")
    }

    fn local_snapshot(&self) -> Option<Arc<PlayerSnapshot>> {
        let mut local = self.local.clone();
        local.updated_at_ms = crate::shared::time::unix_ms();
        local.state_updated_at_ms = local.updated_at_ms;
        Some(Arc::new(local))
    }

    fn movement_pressed(&self) -> bool {
        self.moving
    }

    fn press_key(&mut self, _: u16, _: u16) -> Result<bool, String> {
        self.presses += 1;
        if self.fail_press {
            Err("receipt lost after key down".into())
        } else {
            Ok(true)
        }
    }

    fn begin_movement_hold(&mut self, _: u16) -> Result<Option<u64>, String> {
        self.holds += 1;
        Ok(Some(1))
    }

    fn renew_hold(&mut self, _: u64) -> Result<bool, String> {
        Ok(true)
    }

    fn end_hold(&mut self, _: u64) -> Result<(), String> {
        self.releases += 1;
        Ok(())
    }
}

fn fixture() -> (Sprint, Host, ViolenceDistrictPlayerSettings) {
    (
        Sprint::default(),
        Host {
            local: PlayerSnapshot {
                key: PlayerKey {
                    player_address: 0x1000,
                    generation: 1,
                },
                character_address: 0x2000,
                team_name: Some("Survivors".into()),
                life_state: PlayerLifeState::Alive,
                health: 100.0,
                max_health: 100.0,
                ..Default::default()
            },
            moving: true,
            presses: 0,
            holds: 0,
            releases: 0,
            fail_press: false,
        },
        ViolenceDistrictPlayerSettings {
            auto_sprint: true,
            ..Default::default()
        },
    )
}

#[test]
fn toggle_attempt_is_not_replayed_by_feedback_gaps_or_input_pauses() {
    let (mut sprint, mut host, settings) = fixture();
    for running in [Some(false), None, Some(false), Some(true), Some(false)] {
        sprint
            .update(
                &mut host,
                settings,
                true,
                State {
                    toggle: Some(true),
                    running,
                },
            )
            .unwrap();
    }
    sprint
        .update(&mut host, settings, false, State::default())
        .unwrap();
    sprint
        .update(
            &mut host,
            settings,
            true,
            State {
                toggle: Some(true),
                running: Some(false),
            },
        )
        .unwrap();
    assert_eq!(host.presses, 1);
    host.moving = false;
    sprint
        .update(
            &mut host,
            settings,
            true,
            State {
                toggle: Some(true),
                running: Some(false),
            },
        )
        .unwrap();
    host.moving = true;
    sprint
        .update(
            &mut host,
            settings,
            true,
            State {
                toggle: Some(true),
                running: Some(false),
            },
        )
        .unwrap();
    assert_eq!(host.presses, 2);
}

#[test]
fn unknown_or_already_running_toggle_state_never_sends_a_blind_edge() {
    let (mut sprint, mut host, settings) = fixture();
    for state in [
        State::default(),
        State {
            toggle: Some(true),
            running: None,
        },
        State {
            toggle: Some(true),
            running: Some(true),
        },
        State {
            toggle: Some(true),
            running: Some(false),
        },
    ] {
        sprint.update(&mut host, settings, true, state).unwrap();
    }
    assert_eq!(host.presses, 0);
}

#[test]
fn ambiguous_toggle_failure_stays_latched() {
    let (mut sprint, mut host, settings) = fixture();
    host.fail_press = true;
    let state = State {
        toggle: Some(true),
        running: Some(false),
    };
    assert!(sprint.update(&mut host, settings, true, state).is_err());
    sprint.update(&mut host, settings, true, state).unwrap();
    assert_eq!(host.presses, 1);
}

#[test]
fn hold_mode_releases_on_unknown_mode_and_toggle_does_not_reuse_the_hold() {
    let (mut sprint, mut host, settings) = fixture();
    let hold = State {
        toggle: Some(false),
        running: Some(false),
    };
    sprint.update(&mut host, settings, true, hold).unwrap();
    sprint.update(&mut host, settings, true, hold).unwrap();
    assert_eq!(host.holds, 1);
    sprint
        .update(&mut host, settings, true, State::default())
        .unwrap();
    assert_eq!(host.releases, 1);
    sprint
        .update(
            &mut host,
            settings,
            true,
            State {
                toggle: Some(true),
                running: Some(false),
            },
        )
        .unwrap();
    assert_eq!(host.presses, 1);
    host.local.life_state = PlayerLifeState::Carried;
    sprint.update(&mut host, settings, true, hold).unwrap();
    assert_eq!(host.holds, 1);
}

}

}
