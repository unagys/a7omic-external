use super::silent::project_silent_target;
use super::*;

fn replay_legacy_events(
    events: &[PhysicalMouseEvent],
    input_allowed: bool,
    mut replay: impl FnMut(bool),
) {
    for event in events {
        let pressed = *event == PhysicalMouseEvent::Down;
        if pressed && !input_allowed {
            continue;
        }
        replay(pressed);
    }
}

impl UniversalEngine {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update_silent_aim(
        &mut self,
        players: &[PlayerData],
        local_position: Vec3,
        matrix: Mat4,
        bounds: WindowBounds,
        crosshair: Vec2,
        process: Option<&TargetProcess>,
        camera: Option<CameraAccess<'_>>,
        settings: &UniversalSilentAimSettings,
        active: bool,
        prediction_active: bool,
        input_allowed: bool,
        input_lost: bool,
        intent_max_age: Duration,
        now: Instant,
        part_seed: u64,
    ) {
        if input_lost {
            if let Some(camera) = camera {
                self.emergency_restore(players, camera.process);
            } else {
                self.input.release_mouse();
                disarm_mouse_hook();
            }
        }
        if let Some(camera) = camera {
            self.restore_silent(players, camera.process, now);
        }
        let events = std::iter::from_fn(next_mouse_event).collect::<Vec<_>>();
        if let Some(error) = take_hook_error() {
            self.input.release_mouse();
            self.state.silent_aim_restore_error = Some(error);
        }
        if !active {
            disarm_mouse_hook();
            self.replay_legacy_input(&events, input_allowed);
            self.silent_target = None;
            self.state.silent_aim_status = "disabled".to_string();
            self.state.silent_aim_transaction_phase = if self.silent_transaction.is_some() {
                "restoring"
            } else {
                "idle"
            }
            .to_string();
            return;
        }
        if settings.wallcheck && !self.state.wallcheck_supported {
            disarm_mouse_hook();
            self.replay_legacy_input(&events, input_allowed);
            self.silent_target = None;
            self.state.silent_aim_status = "wallcheck_unavailable".to_string();
            return;
        }
        let Some(camera) = camera else {
            disarm_mouse_hook();
            self.replay_legacy_input(&events, input_allowed);
            self.state.silent_aim_status = "camera_unavailable".to_string();
            return;
        };
        let mut effective = settings.clone();
        effective.prediction_enabled = prediction_active;
        let sticky = settings
            .sticky_aim
            .then_some(self.silent_target)
            .flatten()
            .and_then(|key| {
                players
                    .iter()
                    .find(|player| player.key == key)
                    .and_then(|player| {
                        project_silent_target(
                            player,
                            local_position,
                            matrix,
                            bounds,
                            crosshair,
                            &effective,
                            false,
                            part_seed,
                            self.observed_at_ms,
                        )
                    })
            });
        let selected = sticky.or_else(|| {
            players
                .iter()
                .filter_map(|player| {
                    project_silent_target(
                        player,
                        local_position,
                        matrix,
                        bounds,
                        crosshair,
                        &effective,
                        true,
                        part_seed,
                        self.observed_at_ms,
                    )
                })
                .min_by(|left, right| {
                    left.screen_distance
                        .total_cmp(&right.screen_distance)
                        .then_with(|| left.player_address.cmp(&right.player_address))
                })
        });
        let Some(selected) = selected else {
            disarm_mouse_hook();
            self.replay_legacy_input(&events, input_allowed);
            self.silent_target = None;
            self.state.silent_aim_status = "no_target".to_string();
            return;
        };

        self.silent_target = Some(selected.key);
        self.state.silent_aim_target = Some(selected.name.clone());
        self.state.silent_aim_redirect_point = Some(selected.predicted_world);
        if self.silent_restore_blocked {
            disarm_mouse_hook();
            self.replay_legacy_input(&events, input_allowed);
            self.state.silent_aim_status = "restore_error".to_string();
            return;
        }
        let intent_ready = pointer_intent_ready(process, now, intent_max_age);
        let armed = input_allowed
            && intent_ready
            && camera.process.can_write()
            && self.silent_transaction.is_none()
            && camera.process.is_alive();
        let hook_ready = arm_mouse_hook(camera.process.hwnd, armed);
        self.state.silent_aim_status = if !input_allowed {
            "input_blocked"
        } else if !intent_ready {
            "stale_or_unfocused"
        } else if !camera.process.can_write() {
            "write_unavailable"
        } else if !hook_ready {
            "hook_starting"
        } else if self.silent_transaction.is_some() {
            "redirecting"
        } else {
            "armed"
        }
        .to_string();
        if self.state.silent_aim_transaction_phase.is_empty() {
            self.state.silent_aim_transaction_phase = if self.silent_transaction.is_some() {
                "redirecting"
            } else {
                "idle"
            }
            .to_string();
        }

        for event in events {
            match event {
                PhysicalMouseEvent::Down => {
                    if !armed {
                        self.replay_legacy_input(std::slice::from_ref(&event), input_allowed);
                    } else {
                        self.start_silent_transaction(
                            players,
                            camera,
                            settings,
                            selected.clone(),
                            now,
                        );
                    }
                }
                PhysicalMouseEvent::Up => {
                    self.replay_legacy_input(std::slice::from_ref(&event), input_allowed);
                }
            }
        }
    }

    fn replay_legacy_input(&mut self, events: &[PhysicalMouseEvent], input_allowed: bool) {
        if input_allowed {
            self.replay_physical_events(events);
            return;
        }
        replay_legacy_events(events, false, |pressed| {
            self.replay_silent_button(pressed);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocked_legacy_input_discards_down_and_keeps_release() {
        let mut replayed = Vec::new();

        replay_legacy_events(
            &[PhysicalMouseEvent::Down, PhysicalMouseEvent::Up],
            false,
            |pressed| replayed.push(pressed),
        );

        assert_eq!(replayed, vec![false]);
    }
}
