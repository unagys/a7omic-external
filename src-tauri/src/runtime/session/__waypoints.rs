use std::time::{Duration, Instant};

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub(crate) struct WaypointPositionDto {
    pub(crate) place_id: u64,
    pub(crate) position: Vec3,
    pub(crate) sampled_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub(crate) struct WaypointTeleportDto {
    pub(crate) ticket: String,
    pub(crate) waypoint_id: String,
    pub(crate) position: Vec3,
    pub(crate) applied: bool,
}

pub(super) struct WaypointTeleport {
    receipt: WaypointTeleportDto,
    place_id: u64,
    root: usize,
    expires: Instant,
}

impl EngineSession {
    pub(crate) fn waypoint_position(&self) -> Result<WaypointPositionDto, String> {
        let now_ms = crate::shared::time::unix_ms();
        if !super::session_engine::local_position_is_fresh(
            self.local_position_updated_at_ms,
            now_ms,
        ) || !position_valid(self.local_position)
        {
            return Err("current character position is unavailable".to_string());
        }
        let (root_part, _) =
            super::home::root_addresses(&self.process, self.addresses.local_player)?;
        if !waypoint_root_is_current(self.local_root_address, root_part) {
            return Err("the character changed; wait for a fresh position".to_string());
        }
        let place_id = self
            .game_identity()
            .1
            .ok_or_else(|| "current Roblox Place ID is unavailable".to_string())?;

        Ok(WaypointPositionDto {
            place_id,
            position: self.local_position,
            sampled_at_ms: self.local_position_updated_at_ms,
        })
    }

    pub(crate) fn waypoint_teleport(
        &mut self,
        waypoint_id: String,
        place_id: u64,
        position: Vec3,
        ticket: Option<String>,
    ) -> Result<WaypointTeleportDto, String> {
        if self.freecam.owns_camera() {
            self.waypoint_teleport = None;
            return Err("turn off Freecam before teleporting to a waypoint".to_string());
        }
        if !position_valid(position) {
            self.waypoint_teleport = None;
            return Err("waypoint position is invalid".to_string());
        }
        if place_id == 0 || self.game_identity().1 != Some(place_id) {
            self.waypoint_teleport = None;
            return Err("this waypoint belongs to a different Roblox place".to_string());
        }
        let (root_part, root) =
            super::home::root_addresses(&self.process, self.addresses.local_player)?;
        if !waypoint_root_is_current(self.local_root_address, root_part) {
            self.waypoint_teleport = None;
            return Err("the character changed; refresh the waypoint".to_string());
        }
        if let Some(ticket) = ticket {
            let plan = self
                .waypoint_teleport
                .as_ref()
                .filter(|plan| {
                    plan.receipt.ticket == ticket
                        && plan.receipt.waypoint_id == waypoint_id
                        && plan.receipt.position == position
                        && plan.place_id == place_id
                        && plan.root == root
                        && Instant::now() < plan.expires
                })
                .ok_or_else(|| {
                    "waypoint confirmation expired or the destination changed".to_string()
                })?;
            let mut receipt = plan.receipt.clone();
            self.waypoint_teleport = None;
            self.teleport_to_position(receipt.position)?;
            receipt.applied = true;
            return Ok(receipt);
        }
        let receipt = WaypointTeleportDto {
            ticket: uuid::Uuid::new_v4().to_string(),
            waypoint_id,
            position,
            applied: false,
        };
        self.waypoint_teleport = Some(WaypointTeleport {
            receipt: receipt.clone(),
            place_id,
            root,
            expires: Instant::now() + Duration::from_secs(30),
        });

        Ok(receipt)
    }
}

pub(crate) fn position_valid(position: Vec3) -> bool {
    [position.x, position.y, position.z]
        .into_iter()
        .all(|value| value.is_finite() && value.abs() <= 10_000_000.0)
}

fn waypoint_root_is_current(cached_root_part: usize, current_root_part: usize) -> bool {
    cached_root_part != 0 && cached_root_part == current_root_part
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waypoint_positions_are_finite_and_bounded() {
        assert!(position_valid(Vec3::default()));
        assert!(!position_valid(Vec3 {
            x: f32::NAN,
            ..Default::default()
        }));
        assert!(!position_valid(Vec3 {
            z: 10_000_001.0,
            ..Default::default()
        }));
    }

    #[test]
    fn waypoint_identity_uses_the_root_part_address() {
        let root_part = 0x1000;
        let primitive = 0x2000;

        assert!(waypoint_root_is_current(root_part, root_part));
        assert!(!waypoint_root_is_current(root_part, primitive));
        assert!(!waypoint_root_is_current(0, 0));
    }
}
