#![allow(non_upper_case_globals)]

use serde::{Deserialize, Serialize};

use crate::games::esp_geometry::{point_on_screen, project_player_core};
use crate::process::WindowBounds;
use crate::services::players::PlayerSnapshot;
use crate::shared::math::{Mat4, Vec2, Vec3};

pub(crate) const target_max_age_ms: u64 = 100;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct CursorTarget {
    pub player_address: usize,
    pub character_address: usize,
    pub generation: u64,
    pub name: String,
    #[serde(default)]
    pub projected: bool,
    pub screen: Vec2,
    pub cursor: Vec2,
    #[serde(default)]
    pub view_center: Vec2,
    pub screen_distance: f32,
    pub sampled_at_ms: u64,
    #[serde(default)]
    pub position: Option<Vec3>,
}

impl CursorTarget {
    pub(crate) fn matches(&self, player: &PlayerSnapshot) -> bool {

        self.player_address == player.key.player_address
            && self.character_address == player.character_address
            && self.generation == player.key.generation

    }

    pub(crate) fn same_identity(&self, other: &Self) -> bool {

        self.player_address == other.player_address
            && self.character_address == other.character_address
            && self.generation == other.generation

    }

    pub(crate) fn curve_side(&self) -> Option<i32> {

        if !self.projected {
            return None;
        }
        let offset = self.screen.x - self.view_center.x;
        (offset.is_finite() && offset.abs() >= 24.0).then_some(if offset < 0.0 { -1 } else { 1 })

    }

    pub(crate) fn in_rally(&self, ball: &super::auto_parry::BallTelemetryDto) -> bool {

        let Some(local) = ball.local_player.as_deref().filter(|name| !name.is_empty()) else {
            return false;
        };
        ball.local_alive
            && ball.real_ball
            && ball.snapshot_consistent
            && ball.observation_age_ms.is_some_and(|age| (0.0..=100.0).contains(&age))
            && ((ball.target.as_deref() == Some(self.name.as_str()) && ball.from.as_deref() == Some(local))
                || (ball.local_target
                    && ball.target.as_deref() == Some(local)
                    && ball.from.as_deref() == Some(self.name.as_str())))

    }
}

pub(crate) fn retain_target(
    players: &[PlayerSnapshot],
    local_player: usize,
    team_check: bool,
    previous: &CursorTarget,
    now_ms: u64,
) -> Option<CursorTarget> {

    let player = players.iter().find(|player| {
        previous.matches(player)
            && player.key.player_address != local_player
            && player.character_address != 0
            && player.health.is_finite()
            && player.health > 0.0
            && (!team_check || !player.teammate)
            && now_ms.saturating_sub(player.updated_at_ms) <= target_max_age_ms
    })?;
    let mut retained = previous.clone();
    retained.projected = false;
    retained.sampled_at_ms = player.updated_at_ms;
    retained.position = player.position;
    Some(retained)

}

pub(crate) fn rally_target(
    players: &[PlayerSnapshot],
    local_player: usize,
    team_check: bool,
    ball: &super::auto_parry::BallTelemetryDto,
    now_ms: u64,
) -> Option<CursorTarget> {

    let local = ball.local_player.as_deref().filter(|name| !name.is_empty())?;
    if !ball.local_alive
        || !ball.real_ball
        || !ball.snapshot_consistent
        || ball.ball_id.is_none()
        || !ball.observation_age_ms.is_some_and(|age| (0.0..=100.0).contains(&age))
    {
        return None;
    }
    let opponent = if ball.local_target && ball.target.as_deref() == Some(local) {
        ball.from.as_deref()?
    } else if !ball.local_target && ball.from.as_deref() == Some(local) {
        ball.target.as_deref()?
    } else {
        return None;
    };
    if opponent.is_empty() || opponent == local {
        return None;
    }
    let mut matches = players.iter().filter(|player| {
        player.name == opponent
            && player.key.player_address != 0
            && player.key.player_address != local_player
            && player.character_address != 0
            && player.health.is_finite()
            && player.health > 0.0
            && (!team_check || !player.teammate)
            && now_ms.checked_sub(player.updated_at_ms).is_some_and(|age| age <= target_max_age_ms)
    });
    let player = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    // camera projection cannot erase a fresh, unambiguous rally partner.
    Some(CursorTarget {
        player_address: player.key.player_address,
        character_address: player.character_address,
        generation: player.key.generation,
        name: player.name.clone(),
        projected: false,
        screen: Vec2::default(),
        cursor: Vec2::default(),
        view_center: Vec2::default(),
        screen_distance: 0.0,
        sampled_at_ms: player.updated_at_ms,
        position: player.position,
    })

}

pub(crate) fn select_target(
    players: &[PlayerSnapshot],
    local_player: usize,
    matrix: Mat4,
    bounds: WindowBounds,
    cursor: Vec2,
    team_check: bool,
    previous: Option<&CursorTarget>,
    now_ms: u64,
) -> Option<CursorTarget> {

    if !point_on_screen(cursor, bounds) {
        return None;
    }
    players
        .iter()
        .filter_map(|player| {

            if player.key.player_address == local_player
                || player.character_address == 0
                || !player.health.is_finite()
                || player.health <= 0.0
                || (team_check && player.teammate)
                || now_ms.saturating_sub(player.updated_at_ms) > target_max_age_ms
            {
                return None;
            }
            let screen = project_player_core(player, matrix, bounds)?.center;
            if !point_on_screen(screen, bounds) {
                return None;
            }
            let distance = (screen.x - cursor.x).hypot(screen.y - cursor.y);
            Some(CursorTarget {
                player_address: player.key.player_address,
                character_address: player.character_address,
                generation: player.key.generation,
                name: player.name.clone(),
                projected: true,
                screen,
                cursor,
                view_center: Vec2 { x: bounds.width as f32 * 0.5, y: bounds.height as f32 * 0.5 },
                screen_distance: distance,
                sampled_at_ms: player.updated_at_ms,
                position: player.position,
            })

        })
        .min_by(|a, b| {
            a.screen_distance
                .total_cmp(&b.screen_distance)
                .then_with(|| {

                    let a_previous = previous.is_some_and(|previous| previous.same_identity(a));
                    let b_previous = previous.is_some_and(|previous| previous.same_identity(b));
                    b_previous.cmp(&a_previous)

                })
                .then_with(|| a.player_address.cmp(&b.player_address))
        })

}

#[cfg(test)]
#[path = "../../../tests/unit/games/bladeball/target/inline_tests.rs"]
mod tests;
