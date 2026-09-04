use std::time::Instant;

use crate::offsets;
use crate::platform::platform_input::{InputSink, WindowsInput};
use crate::process::{ProcessMemory, TargetProcess, read_value, write_value};
use crate::sdk::Instance;
use crate::settings::BladeBallAntiPhantomProtection;
use crate::shared::shared_math::{Mat3, Vec3};

use super::anti_phantom_reader::detect;
use super::reader::{BallReader, ReaderRequest, ReaderSignals, validate_candidate};
use super::worker::dispatch_key;

const __TELEPORT_DISTANCE: f32 = 1.5;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ActionFailure {
    Unavailable,
    NoValidBall,
    Input,
    Write,
    Readback,
}

#[derive(Debug, Default)]
pub(super) struct ActionOutcome {
    pub(super) ball: Option<usize>,
    pub(super) real_ball: Option<bool>,
    pub(super) local_target: bool,
    pub(super) teleport_written: bool,
    pub(super) teleport_read_back: bool,
    pub(super) input_submitted: bool,
    pub(super) failure: Option<ActionFailure>,
    pub(super) error: Option<String>,
}

pub(super) fn execute(
    reader: &TargetProcess,
    ball_reader: &mut BallReader,
    input: &mut WindowsInput,
    request: ReaderRequest,
    protection: BladeBallAntiPhantomProtection,
    mut allowed: impl FnMut() -> bool,
) -> ActionOutcome {
    let mut outcome = ActionOutcome::default();
    if let Err((failure, error)) = execute_inner(
        reader,
        ball_reader,
        input,
        request,
        protection,
        &mut allowed,
        &mut outcome,
    ) {
        outcome.failure = Some(failure);
        outcome.error = Some(error);
    }
    outcome
}

fn execute_inner(
    reader: &TargetProcess,
    ball_reader: &mut BallReader,
    input: &mut WindowsInput,
    request: ReaderRequest,
    protection: BladeBallAntiPhantomProtection,
    allowed: &mut dyn FnMut() -> bool,
    outcome: &mut ActionOutcome,
) -> Result<(), (ActionFailure, String)> {
    if !allowed() {
        return Err(unavailable_text(
            "Blade Ball Anti Phantom dispatch is no longer active",
        ));
    }
    if !reader.is_alive() {
        return Err((
            ActionFailure::Unavailable,
            "Blade Ball Anti Phantom target identity changed".to_string(),
        ));
    }
    match detect(reader, request) {
        Ok(Some(_)) => {}
        Ok(None) => {
            return Err((
                ActionFailure::Unavailable,
                "Blade Ball Anti Phantom marker cleared before dispatch".to_string(),
            ));
        }
        Err(error) => return Err((ActionFailure::Unavailable, error)),
    }

    let generation = ball_reader
        .scan(reader, request, ReaderSignals::default(), Instant::now())
        .ok_or_else(|| {
            (
                ActionFailure::NoValidBall,
                "Blade Ball Anti Phantom current ball generation is unavailable".to_string(),
            )
        })?;
    let candidate = generation.balls.first().ok_or_else(|| {
        (
            ActionFailure::NoValidBall,
            "Blade Ball Anti Phantom found no real ball targeting the local player".to_string(),
        )
    })?;
    let local_player = generation.local_player.clone();
    let current = validate_candidate(reader, request.workspace, candidate, &local_player)
        .ok_or_else(|| {
            (
                ActionFailure::NoValidBall,
                "Blade Ball Anti Phantom ball changed before dispatch".to_string(),
            )
        })?;
    outcome.ball = Some(current.ball);
    outcome.real_ball = Some(current.real_ball);
    outcome.local_target = current.real_ball && current.target == local_player;
    if !outcome.local_target {
        return Err((
            ActionFailure::NoValidBall,
            "Blade Ball Anti Phantom rejected a non-local ball target".to_string(),
        ));
    }

    match protection {
        BladeBallAntiPhantomProtection::Teleport => {
            let (root_primitive, local_position) =
                local_root(reader, request.data_model, &local_player)?;
            let destination = teleport_destination(current.ball_position, local_position)
                .ok_or_else(|| {
                    (
                        ActionFailure::Unavailable,
                        "Blade Ball Anti Phantom teleport vector is invalid".to_string(),
                    )
                })?;
            apply_teleport(reader, root_primitive, destination, allowed, outcome)
        }
        BladeBallAntiPhantomProtection::UseAbility => {
            if !allowed() {
                return Err(unavailable_text(
                    "Blade Ball Anti Phantom dispatch is no longer active",
                ));
            }
            if let Some(error) = input.take_error() {
                return Err((ActionFailure::Input, error));
            }
            match dispatch_key(input, reader, 0x51) {
                Ok(true) => outcome.input_submitted = true,
                Ok(false) => {
                    return Err((
                        ActionFailure::Input,
                        "Blade Ball Anti Phantom key pulse was not completed".to_string(),
                    ));
                }
                Err(error) => return Err((ActionFailure::Input, error)),
            }
            if let Some(error) = input.take_error() {
                input.release_keyboard();
                return Err((ActionFailure::Input, error));
            }
            Ok(())
        }
    }
}

fn local_root(
    process: &TargetProcess,
    data_model: usize,
    expected_name: &str,
) -> Result<(usize, Vec3), (ActionFailure, String)> {
    let data_model = Instance::new(process, data_model);
    let players = data_model
        .find_class("Players")
        .map_err(unavailable)?
        .ok_or_else(|| unavailable_text("Blade Ball Players is unavailable"))?;
    let local_player = read_value::<usize>(
        process,
        players
            .address
            .checked_add(offsets::player::LOCAL_PLAYER)
            .ok_or_else(|| unavailable_text("Blade Ball local player address overflow"))?,
    )
    .map_err(unavailable)?;
    let player = Instance::new(process, local_player);
    if player.name().map_err(unavailable)? != expected_name {
        return Err(unavailable_text(
            "Blade Ball local player changed before Anti Phantom dispatch",
        ));
    }
    let character = player
        .model()
        .map_err(unavailable)?
        .ok_or_else(|| unavailable_text("Blade Ball local character is unavailable"))?;
    let root = character
        .find_child("HumanoidRootPart")
        .map_err(unavailable)?
        .ok_or_else(|| unavailable_text("Blade Ball local root is unavailable"))?;
    let primitive = root
        .primitive()
        .map_err(unavailable)?
        .ok_or_else(|| unavailable_text("Blade Ball local root primitive is unavailable"))?;
    let position = read_value::<Vec3>(
        process,
        primitive
            .checked_add(offsets::primitive::POSITION)
            .ok_or_else(|| unavailable_text("Blade Ball root position address overflow"))?,
    )
    .map_err(unavailable)?;
    Ok((primitive, position))
}

pub(super) fn apply_teleport(
    process: &dyn ProcessMemory,
    primitive: usize,
    destination: Vec3,
    allowed: &mut dyn FnMut() -> bool,
    outcome: &mut ActionOutcome,
) -> Result<(), (ActionFailure, String)> {
    let position_address = primitive
        .checked_add(offsets::primitive::POSITION)
        .ok_or_else(|| unavailable_text("Blade Ball teleport position address overflow"))?;
    let rotation_address = primitive
        .checked_add(offsets::primitive::ROTATION)
        .ok_or_else(|| unavailable_text("Blade Ball teleport rotation address overflow"))?;
    let rotation = read_value::<Mat3>(process, rotation_address).map_err(unavailable)?;
    if !allowed() {
        return Err(unavailable_text(
            "Blade Ball Anti Phantom dispatch is no longer active",
        ));
    }
    write_value(process, position_address, &destination)
        .map_err(|error| (ActionFailure::Write, error.to_string()))?;
    outcome.teleport_written = true;
    let read_back = read_value::<Vec3>(process, position_address)
        .map_err(|error| (ActionFailure::Readback, error.to_string()))?;
    let preserved_rotation = read_value::<Mat3>(process, rotation_address)
        .map_err(|error| (ActionFailure::Readback, error.to_string()))?;
    if read_back != destination || preserved_rotation != rotation {
        return Err((
            ActionFailure::Readback,
            "Blade Ball Anti Phantom teleport read-back did not preserve the requested transform"
                .to_string(),
        ));
    }
    outcome.teleport_read_back = true;
    Ok(())
}

pub(super) fn teleport_destination(ball: Vec3, local: Vec3) -> Option<Vec3> {
    let delta = Vec3 {
        x: local.x - ball.x,
        y: local.y - ball.y,
        z: local.z - ball.z,
    };
    let length = (delta.x * delta.x + delta.y * delta.y + delta.z * delta.z).sqrt();
    if !length.is_finite() || length <= f32::EPSILON {
        return None;
    }
    let scale = __TELEPORT_DISTANCE / length;
    let destination = Vec3 {
        x: ball.x + delta.x * scale,
        y: ball.y + delta.y * scale,
        z: ball.z + delta.z * scale,
    };
    (destination.x.is_finite() && destination.y.is_finite() && destination.z.is_finite())
        .then_some(destination)
}

fn unavailable(error: impl ToString) -> (ActionFailure, String) {
    (ActionFailure::Unavailable, error.to_string())
}

fn unavailable_text(error: &str) -> (ActionFailure, String) {
    (ActionFailure::Unavailable, error.to_string())
}
