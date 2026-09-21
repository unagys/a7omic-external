use serde::{Deserialize, Serialize};

use crate::games::esp_geometry::{point_on_screen, project_player_core};
use crate::process::WindowBounds;
use crate::services::players::PlayerSnapshot;
use crate::shared::math::{Mat4, Vec2};

pub(crate) const __TARGET_MAX_AGE_MS: u64 = 100;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct CursorTarget {
    pub player_address: usize,
    pub character_address: usize,
    pub generation: u64,
    pub name: String,
    pub screen: Vec2,
    pub cursor: Vec2,
    pub screen_distance: f32,
    pub sampled_at_ms: u64,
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
                || now_ms.saturating_sub(player.updated_at_ms) > __TARGET_MAX_AGE_MS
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
                screen,
                cursor,
                screen_distance: distance,
                sampled_at_ms: player.updated_at_ms,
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
mod tests {
    use super::*;
    use crate::shared::math::Vec3;

    fn player(id: usize, x: f32, distance: f32) -> PlayerSnapshot {
        let mut player = PlayerSnapshot {
            key: crate::services::players::PlayerKey {
                player_address: id,
                generation: 1,
            },
            address: id,
            character_address: id + 100,
            health: 100.0,
            distance,
            updated_at_ms: 1000,
            ..Default::default()
        };
        player
            .parts
            .insert("Head".into(), Vec3 { x, y: 1.0, z: 0.0 });
        player
            .parts
            .insert("HumanoidRootPart".into(), Vec3 { x, y: 0.0, z: 0.0 });
        player
    }

    fn select(
        players: &[PlayerSnapshot],
        previous: Option<&CursorTarget>,
        now: u64,
    ) -> Option<CursorTarget> {
        let mut matrix = Mat4::default();
        matrix.data[0] = 0.1;
        matrix.data[5] = 0.1;
        matrix.data[15] = 1.0;
        select_target(
            players,
            999,
            matrix,
            WindowBounds {
                x: 30,
                y: 40,
                width: 1000,
                height: 1000,
            },
            Vec2 { x: 550.0, y: 500.0 },
            true,
            previous,
            now,
        )
    }

    #[test]
    fn cursor_wins_over_world_distance_and_empty_space_is_allowed() {
        let players = [player(1, -2.0, 1.0), player(2, 1.0, 10000.0)];
        assert_eq!(select(&players, None, 1000).unwrap().player_address, 2);
    }

    #[test]
    fn ties_preserve_identity_but_not_respawn() {
        let players = [player(1, 1.0, 1.0), player(2, 1.0, 1.0)];
        let previous = select(&players[1..], None, 1000).unwrap();
        assert_eq!(
            select(&players, Some(&previous), 1000)
                .unwrap()
                .player_address,
            2
        );
        let mut respawn = players.clone();
        respawn[1].character_address += 1;
        assert_eq!(
            select(&respawn, Some(&previous), 1000)
                .unwrap()
                .player_address,
            1
        );
    }

    #[test]
    fn rejects_dead_team_offscreen_and_stale_players() {
        let mut players = [
            player(1, 1.0, 1.0),
            player(2, 1.0, 1.0),
            player(3, 100.0, 1.0),
        ];
        players[0].health = 0.0;
        players[1].teammate = true;
        assert!(select(&players, None, 1000).is_none());
        assert!(select(&[player(4, 1.0, 1.0)], None, 1101).is_none());
    }
}
