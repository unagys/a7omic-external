use super::*;
use crate::services::players::{PlayerKey, PlayerSnapshot};

#[test]
fn universal_enemy_filter_excludes_the_local_player_and_teammates_only() {

    let local = PlayerKey { player_address: 1, generation: 7 };
    let players = [
        PlayerSnapshot { key: local, ..Default::default() },
        PlayerSnapshot {
            key: PlayerKey { player_address: 2, generation: 7 },
            teammate: true,
            ..Default::default()
        },
        PlayerSnapshot {
            key: PlayerKey { player_address: 3, generation: 7 },
            ..Default::default()
        },
    ];
    let enemies = players
        .iter()
        .filter(|player| actor_included(player, local, true))
        .map(|player| player.key)
        .collect::<Vec<_>>();
    let all = players
        .iter()
        .filter(|player| actor_included(player, local, false))
        .map(|player| player.key)
        .collect::<Vec<_>>();

    assert_eq!(enemies, vec![players[2].key]);
    assert_eq!(all, vec![players[1].key, players[2].key]);

}

#[test]
fn geometry_freshness_never_accepts_future_or_expired_samples() {

    let now = Instant::now();
    assert!(__geometry_current(now, now));
    assert!(__geometry_current(now - __geometry_max_age, now));
    assert!(!__geometry_current(
        now - __geometry_max_age - Duration::from_millis(1),
        now,
    ));
    assert!(!__geometry_current(now + Duration::from_millis(1), now));

}

#[test]
fn geometry_request_can_receive_the_current_advanced_revision() {

    assert!(__geometry_requested(9, 8));
    assert!(__geometry_requested(9, 9));
    assert!(!__geometry_requested(8, 9));

}

#[test]
fn snapshot_freshness_survives_one_geometry_stall_but_rejects_long_gaps() {

    assert!(__snapshot_current(1_000, 1_750));
    assert!(!__snapshot_current(1_000, 1_751));
    assert!(!__snapshot_current(0, 1_000));
    assert!(!__snapshot_current(1_001, 1_000));

}

#[test]
fn local_identity_ignores_generation_churn_but_rejects_a_real_character_change() {

    let current = Some((0x1000, 0x2000));
    assert!(__same_local(current, 0x1000, 0x2000));
    assert!(!__same_local(current, 0x1000, 0x3000));
    assert!(!__same_local(current, 0x4000, 0x2000));
    assert!(!__same_local(None, 0x1000, 0x2000));

}
