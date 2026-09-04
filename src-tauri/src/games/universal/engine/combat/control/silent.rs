use super::*;

#[path = "__silent_restore.rs"]
mod __silent_restore;

const __RESTORE_RETRY_WINDOW: Duration = Duration::from_millis(25);
const __RESTORE_EPSILON: f32 = 0.001;
#[derive(Clone)]
pub(super) struct SilentTarget {
    pub(super) key: PlayerKey,
    pub(super) character_address: usize,
    pub(super) player_address: usize,
    pub(super) name: String,
    pub(super) part_address: usize,
    pub(super) predicted_world: Vec3,
    pub(super) screen_distance: f32,
}
#[derive(Clone, Copy)]
pub(crate) struct SilentTransaction {
    pid: u32,
    process_token: u64,
    key: PlayerKey,
    character_address: usize,
    part_address: usize,
    primitive_address: usize,
    original_position: Vec3,
    redirect_position: Vec3,
    restore_at: Instant,
    retry_until: Instant,
    retries: u8,
}

impl UniversalEngine {
    pub(crate) fn emergency_restore(
        &mut self,
        players: &[PlayerData],
        process: &TargetProcess,
    ) -> Result<(), String> {
        let Some(transaction) = self.silent_transaction.take() else {
            self.input.release_mouse();
            disarm_mouse_hook();
            return if self.silent_restore_blocked {
                Err(self
                    .state
                    .silent_aim_restore_error
                    .clone()
                    .unwrap_or_else(|| "silent restore is blocked".to_string()))
            } else {
                Ok(())
            };
        };
        let identity_valid = process.pid == transaction.pid
            && process.identity_token() == transaction.process_token
            && silent_identity_matches(
                players,
                transaction.key,
                transaction.character_address,
                transaction.part_address,
            );
        let mut restored = false;
        if identity_valid {
            for _ in 0..3 {
                restored = restore_position(process, &transaction);
                if restored {
                    break;
                }
            }
        }
        if restored {
            self.silent_restore_blocked = false;
            self.state.silent_aim_restore_error = None;
            self.state.silent_aim_restored = true;
            self.state.silent_aim_transaction_phase = "restored".to_string();
        } else {
            self.silent_restore_blocked = true;
            self.state.silent_aim_status = if identity_valid {
                "restore_error"
            } else {
                "restore_stale_generation"
            }
            .to_string();
            self.state.silent_aim_restore_error = Some(if identity_valid {
                "part restore failed during emergency release".to_string()
            } else {
                "restore skipped because the character generation changed".to_string()
            });
            self.silent_transaction = Some(transaction);
        }
        self.input.release_mouse();
        disarm_mouse_hook();
        self.state
            .silent_aim_restore_error
            .clone()
            .map_or(Ok(()), Err)
    }

    pub(super) fn replay_physical_events(
        &mut self,
        events: &[PhysicalMouseEvent],
        allow_presses: bool,
    ) {
        for event in events {
            let pressed = *event == PhysicalMouseEvent::Down;
            if pressed
                && (!allow_presses
                    || self.silent_transaction.is_some()
                    || self.silent_restore_blocked)
            {
                continue;
            }
            self.replay_silent_button(pressed);
        }
    }

    pub(super) fn start_silent_transaction(
        &mut self,
        players: &[PlayerData],
        camera: CameraAccess<'_>,
        settings: &UniversalSilentAimSettings,
        selected: SilentTarget,
        now: Instant,
    ) {
        let valid = silent_identity_matches(
            players,
            selected.key,
            selected.character_address,
            selected.part_address,
        );
        if !valid || camera.process.pid == 0 || !camera.process.is_alive() {
            self.replay_silent_button(true);
            self.state.silent_aim_status = "stale_target".to_string();
            return;
        }
        let result = (|| -> Result<SilentTransaction, String> {
            let primitive = camera
                .process
                .read::<usize>(selected.part_address + offsets::base_part::PRIMITIVE)
                .map_err(string_error)?;
            if primitive == 0 {
                return Err("selected part primitive is unavailable".to_string());
            }
            let original = camera
                .process
                .read::<Vec3>(primitive + offsets::primitive::POSITION)
                .map_err(string_error)?;
            if ![original.x, original.y, original.z]
                .iter()
                .all(|value| value.is_finite())
            {
                return Err("selected part position is invalid".to_string());
            }
            let camera_position = camera
                .process
                .read::<Vec3>(camera.address + offsets::camera::POSITION)
                .map_err(string_error)?;
            let rotation = camera
                .process
                .read::<Mat3>(camera.address + offsets::camera::ROTATION)
                .map_err(string_error)?;
            let redirect = redirect_point(camera_position, rotation, selected.predicted_world)
                .ok_or_else(|| "camera forward ray is invalid".to_string())?;
            let transaction = SilentTransaction {
                pid: camera.process.pid,
                process_token: camera.process.identity_token(),
                key: selected.key,
                character_address: selected.character_address,
                part_address: selected.part_address,
                primitive_address: primitive,
                original_position: original,
                redirect_position: redirect,
                restore_at: now + Duration::from_millis(u64::from(settings.redirect_hold_ms)),
                retry_until: now + __RESTORE_RETRY_WINDOW,
                retries: 0,
            };
            self.silent_transaction = Some(transaction);
            camera
                .process
                .write(primitive + offsets::primitive::POSITION, &redirect)
                .map_err(string_error)?;
            let written = camera
                .process
                .read::<Vec3>(primitive + offsets::primitive::POSITION)
                .map_err(string_error)?;
            if !written.distance(redirect).is_finite()
                || written.distance(redirect) > __RESTORE_EPSILON
            {
                return Err("part redirect read-back did not match".to_string());
            }
            Ok(transaction)
        })();
        match result {
            Ok(transaction) => {
                self.state.silent_aim_part_redirected = true;
                self.state.silent_aim_redirect_point = Some(transaction.redirect_position);
                self.state.silent_aim_transaction_phase = "redirected".to_string();
                self.silent_transaction = Some(transaction);
                self.replay_silent_button(true);
            }
            Err(error) => {
                self.state.silent_aim_status = "redirect_failed".to_string();
                let cleanup = self
                    .silent_transaction
                    .is_some()
                    .then(|| self.emergency_restore(players, camera.process).err())
                    .flatten();
                self.state.silent_aim_restore_error = Some(match cleanup {
                    Some(cleanup) => format!("{error}; {cleanup}"),
                    None => error,
                });
                if self.silent_restore_blocked {
                    self.input.release_mouse();
                    disarm_mouse_hook();
                } else {
                    self.replay_silent_button(true);
                }
            }
        }
    }

    pub(super) fn replay_silent_button(&mut self, pressed: bool) {
        match self.input.send_input(InputRequest::MouseButton { pressed }) {
            Ok(InputDispatchReceipt::MouseButton(value)) if value == pressed => {
                self.state.silent_aim_input_replayed = true;
            }
            Ok(_) => {
                self.state.silent_aim_restore_error =
                    Some("input dispatcher returned the wrong receipt".to_string());
            }
            Err(error) => self.state.silent_aim_restore_error = Some(error),
        }
    }

}

#[allow(clippy::too_many_arguments)]
pub(super) fn project_silent_target(
    player: &PlayerData,
    local_position: Vec3,
    matrix: Mat4,
    bounds: WindowBounds,
    center: Vec2,
    settings: &UniversalSilentAimSettings,
    require_fov: bool,
    seed: u64,
    observed_at_ms: u64,
) -> Option<SilentTarget> {
    if !allowed(
        player,
        local_position,
        settings.team_check,
        settings.render_bots,
        settings.range,
        settings.health_check,
        false,
    ) {
        return None;
    }
    let part = match settings.target_bone {
        UniversalAimPart::Random => {
            let available = __AIM_PARTS
                .iter()
                .filter_map(|part| fixed_part_entry(player, *part))
                .collect::<Vec<_>>();
            available
                .get(random_part_index(seed, player.address, available.len())?)
                .cloned()
        }
        UniversalAimPart::ClosestPart => __AIM_PARTS
            .iter()
            .filter_map(|part| fixed_part_entry(player, *part))
            .filter_map(|entry| {
                let screen =
                    world_to_screen(entry.1, matrix, bounds.width as f32, bounds.height as f32)?;
                Some((entry, screen_distance(center, screen)))
            })
            .min_by(|left, right| left.1.total_cmp(&right.1))
            .map(|entry| entry.0),
        part => fixed_part_entry(player, part),
    }?;
    if settings.wallcheck
        && !player
            .part_visibility
            .get(&part.0)
            .copied()
            .unwrap_or(false)
    {
        return None;
    }
    let predicted = predict_silent_position(
        part.1,
        player.root_velocity,
        settings,
        prediction_age_ms(player.updated_at_ms, observed_at_ms),
    );
    let screen = world_to_screen(predicted, matrix, bounds.width as f32, bounds.height as f32)?;
    let distance = screen_distance(center, screen);
    if require_fov && distance > settings.fov {
        return None;
    }
    Some(SilentTarget {
        key: player.key,
        character_address: player.character_address,
        player_address: player.address,
        name: player.name.clone(),
        part_address: part.2,
        predicted_world: predicted,
        screen_distance: distance,
    })
}

pub(crate) fn redirect_point(position: Vec3, rotation: Mat3, target: Vec3) -> Option<Vec3> {
    let forward = normalize(Vec3 {
        x: -rotation.data[2],
        y: -rotation.data[5],
        z: -rotation.data[8],
    })?;
    let depth = position.distance(target);
    if !depth.is_finite() || depth <= f32::EPSILON {
        return None;
    }
    Some(Vec3 {
        x: position.x + forward.x * depth,
        y: position.y + forward.y * depth,
        z: position.z + forward.z * depth,
    })
}

pub(crate) fn silent_identity_matches(
    players: &[PlayerData],
    key: PlayerKey,
    character_address: usize,
    part_address: usize,
) -> bool {
    players.iter().any(|player| {
        player.key == key
            && player.character_address == character_address
            && player
                .part_addresses
                .values()
                .any(|address| *address == part_address)
    })
}

pub(crate) fn restore_retry_allowed(retries: u8, now: Instant, deadline: Instant) -> bool {
    retries < 3 && now <= deadline
}

fn restore_position(process: &TargetProcess, transaction: &SilentTransaction) -> bool {
    if process
        .read::<usize>(transaction.part_address + offsets::base_part::PRIMITIVE)
        .ok()
        != Some(transaction.primitive_address)
    {
        return false;
    }
    let address = transaction.primitive_address + offsets::primitive::POSITION;
    crate::process::write_value(&process.cleanup(), address, &transaction.original_position)
        .and_then(|_| process.read::<Vec3>(address))
        .is_ok_and(|position| position.distance(transaction.original_position) <= __RESTORE_EPSILON)
}
