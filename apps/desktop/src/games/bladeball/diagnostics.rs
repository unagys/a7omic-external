use super::auto_parry::BallTelemetryDto;
use crate::state::{ConnectionStatus, GameProfile, ProfileStatus};

pub(crate) fn sof(
    ball: &BallTelemetryDto,
    pid: u32,
    generation: &str,
    pause_ms: impl FnOnce() -> u64,
) -> serde_json::Value {

    serde_json::json!({
        "target_pid": pid,
        "target_generation": generation,
        "active": ball.slashes_fury_active,
        "counter": ball.slashes_fury_counter,
        "updated_at_ms": ball.updated_at_ms,
        "input_pause_remaining_ms": pause_ms(),
    })

}

pub(crate) fn input_pause_allowed(
    connection: &ConnectionStatus,
    identity_verified: bool,
    status: &ProfileStatus,
    profile: Option<GameProfile>,
    menu_open: bool,
) -> bool {

    *connection == ConnectionStatus::Attached
        && identity_verified
        && *status == ProfileStatus::Active
        && profile == Some(GameProfile::BladeBall)
        && !menu_open

}

#[cfg(test)]
#[path = "../../../tests/unit/games/bladeball/diagnostics.rs"]
mod tests;
