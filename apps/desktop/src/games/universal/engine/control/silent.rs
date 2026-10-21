#![allow(non_upper_case_globals)]

use super::*;
use super::silent_target::SilentTarget;

const restore_retry_window: Duration = Duration::from_millis(25);
const restore_epsilon: f32 = 0.001;

pub(crate) struct SilentTransaction {
    pid: u32,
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
    pub(crate) fn emergency_restore(&mut self, players: &[PlayerData], process: &TargetProcess) -> Result<(), String> {

        let Some(transaction) = self.silent_transaction.take() else {

            self.input.release(ParryType::Mouse, 0);
            disarm_mouse_hook();
            if self.silent_restore_blocked {
                return Err(self
                    .state
                    .silent_aim_restore_error
                    .clone()
                    .unwrap_or_else(|| "silent rollback remains blocked until reset".to_string()));
            }
            return Ok(());

        };
        let identity_valid = process.pid == transaction.pid
            && silent_identity_matches(
                players,
                transaction.key,
                transaction.character_address,
                transaction.part_address,
            );
        let mut restored = false;
        if identity_valid {
            for _ in 0..3 {

                restored = process
                    .write(
                        transaction.primitive_address + offsets::primitive::position(),
                        &transaction.original_position,
                    )
                    .and_then(|_| {
                        process.read::<Vec3>(
                            transaction.primitive_address + offsets::primitive::position(),
                        )
                    })
                    .is_ok_and(|position| {
                        position.distance(transaction.original_position) <= restore_epsilon
                    });
                if restored {
                    break;
                }

            }
        }
        let result = if restored {

            self.silent_restore_blocked = false;
            self.state.silent_aim_restore_error = None;
            self.state.silent_aim_restored = true;
            self.state.silent_aim_transaction_phase = "restored".to_string();
            Ok(())

        } else {

            self.silent_restore_blocked = true;
            self.state.silent_aim_status = if identity_valid {
                "restore_error"
            } else {
                "restore_stale_generation"
            }
            .to_string();
            let error = if identity_valid {
                "part restore failed during emergency release".to_string()
            } else {
                "restore skipped because the character generation changed".to_string()
            };
            if identity_valid {
                self.silent_transaction = Some(transaction);
            }
            self.state.silent_aim_restore_error = Some(error.clone());
            Err(error)

        };
        self.input.release(ParryType::Mouse, 0);
        disarm_mouse_hook();
        result

    }

    pub(super) fn replay_physical_events(&mut self, events: &[PhysicalMouseEvent]) {

        for event in events {
            self.replay_silent_button(*event == PhysicalMouseEvent::Down);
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

        let valid = silent_identity_matches(players, selected.key, selected.character_address, selected.part_address);
        if !valid || camera.process.pid == 0 || !camera.process.is_alive() {

            self.replay_silent_button(true);
            self.state.silent_aim_status = "stale_target".to_string();
            return;

        }
        let mut redirected_part = None;
        let result = (|| -> Result<SilentTransaction, String> {

            let primitive = camera
                .process
                .read::<usize>(selected.part_address + offsets::base_part::primitive())
                .map_err(string_error)?;
            if primitive == 0 {
                return Err("selected part primitive is unavailable".to_string());
            }
            let original =
                camera.process.read::<Vec3>(primitive + offsets::primitive::position()).map_err(string_error)?;
            let camera_position =
                camera.process.read::<Vec3>(camera.address + offsets::camera::position()).map_err(string_error)?;
            let rotation =
                camera.process.read::<Mat3>(camera.address + offsets::camera::rotation()).map_err(string_error)?;
            let redirect = redirect_point(camera_position, rotation, selected.predicted_world)
                .ok_or_else(|| "camera forward ray is invalid".to_string())?;
            camera.process.write(primitive + offsets::primitive::position(), &redirect).map_err(string_error)?;
            redirected_part = Some((primitive, original));
            let written =
                camera.process.read::<Vec3>(primitive + offsets::primitive::position()).map_err(string_error)?;
            if written.distance(redirect) > restore_epsilon {
                return Err("part redirect read-back did not match".to_string());
            }
            Ok(SilentTransaction {
                pid: camera.process.pid,
                key: selected.key,
                character_address: selected.character_address,
                part_address: selected.part_address,
                primitive_address: primitive,
                original_position: original,
                redirect_position: redirect,
                restore_at: now + Duration::from_millis(u64::from(settings.redirect_hold_ms)),
                retry_until: now + restore_retry_window,
                retries: 0,
            })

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
                if let Some((primitive, original)) = redirected_part {
                    if restore_position(camera.process, primitive, original) {

                        self.state.silent_aim_restored = true;
                        self.state.silent_aim_transaction_phase = "restored".to_string();
                        self.state.silent_aim_restore_error = Some(error);

                    } else {

                        self.silent_restore_blocked = true;
                        self.state.silent_aim_restore_error =
                            Some(format!("{error}; part restore failed after three attempts"));

                    }
                } else {
                    self.state.silent_aim_restore_error = Some(error);
                }
                self.replay_silent_button(true);

            }

        }

    }

    pub(super) fn replay_silent_button(&mut self, pressed: bool) {

        match self.input.send_input(InputRequest::MouseButton { pressed }) {

            Ok(InputDispatchReceipt::MouseButton(value)) if value == pressed => {
                self.state.silent_aim_input_replayed = true;
            }
            Ok(_) => {
                self.state.silent_aim_restore_error = Some("input dispatcher returned the wrong receipt".to_string());
            }
            Err(error) => self.state.silent_aim_restore_error = Some(error),

        }

    }

    pub(super) fn restore_silent(&mut self, players: &[PlayerData], process: &TargetProcess, now: Instant) {

        if self.silent_restore_blocked {
            return;
        }
        let Some(mut transaction) = self.silent_transaction.take() else {
            return;
        };
        if now < transaction.restore_at {

            self.silent_transaction = Some(transaction);
            return;

        }
        let identity_valid = process.pid == transaction.pid
            && silent_identity_matches(
                players,
                transaction.key,
                transaction.character_address,
                transaction.part_address,
            );
        if !identity_valid {

            self.silent_restore_blocked = true;
            self.state.silent_aim_status = "restore_stale_generation".to_string();
            self.state.silent_aim_restore_error =
                Some("restore skipped because the character generation changed".to_string());
            self.input.release(ParryType::Mouse, 0);
            return;

        }
        let restored = process
            .write(transaction.primitive_address + offsets::primitive::position(), &transaction.original_position)
            .and_then(|_| process.read::<Vec3>(transaction.primitive_address + offsets::primitive::position()))
            .is_ok_and(|position| position.distance(transaction.original_position) <= restore_epsilon);
        if restored {

            self.state.silent_aim_restored = true;
            self.state.silent_aim_transaction_phase = "restored".to_string();
            self.state.silent_aim_status = "armed".to_string();
            return;

        }
        transaction.retries += 1;
        if restore_retry_allowed(transaction.retries, now, transaction.retry_until) {

            transaction.restore_at = now;
            self.silent_transaction = Some(transaction);
            self.state.silent_aim_transaction_phase = "restore_retry".to_string();
            return;

        }
        self.silent_transaction = Some(transaction);
        self.silent_restore_blocked = true;
        self.state.silent_aim_status = "restore_error".to_string();
        self.state.silent_aim_restore_error = Some("part restore failed after three attempts".to_string());
        self.input.release(ParryType::Mouse, 0);

    }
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
            && player.part_addresses.values().any(|address| *address == part_address)
    })

}

pub(crate) fn restore_retry_allowed(retries: u8, now: Instant, deadline: Instant) -> bool {

    retries < 3 && now <= deadline

}

fn restore_position(process: &TargetProcess, primitive: usize, original: Vec3) -> bool {

    for _ in 0..3 {

        let restored = process
            .write(primitive + offsets::primitive::position(), &original)
            .and_then(|_| process.read::<Vec3>(primitive + offsets::primitive::position()))
            .is_ok_and(|position| position.distance(original) <= restore_epsilon);
        if restored {
            return true;
        }

    }
    false

}
