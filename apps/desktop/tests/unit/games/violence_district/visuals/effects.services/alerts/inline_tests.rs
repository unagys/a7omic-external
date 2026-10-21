use std::sync::Arc;

use super::*;
use crate::services::world::WorldEntitySnapshot;

fn world(sequence: u64, updated_at_ms: u64, progress: f32) -> WorldSnapshot {

    WorldSnapshot {
        sequence,
        updated_at_ms,
        entities: Arc::from([WorldEntitySnapshot {
            key: WorldEntityKey { address: 0x1000, generation: 1 },
            kind: WorldEntityKind::Generator,
            name: "Generator".into(),
            position: Default::default(),
            distance: 10.0,
            geometry: Arc::from([]),
            occlusion_parts: Arc::from([]),
            generator_progress: Some(progress),
            generator_activity: Default::default(),
            pallet_state: None,
        }]),
    }

}

fn enabled() -> ViolenceDistrictAlertSettings {

    ViolenceDistrictAlertSettings { generator_completed: true, ..Default::default() }

}

#[test]
fn generator_completion_requires_a_continuous_observation_clock() {

    for (sequence, updated_at_ms) in [(2, 999), (2, 2_001)] {

        let mut alerts = AlertState::default();
        alerts.update(enabled(), &world(1, 1_000, 0.5), 1_000);
        alerts.update(enabled(), &world(sequence, updated_at_ms, 1.0), updated_at_ms);
        assert_eq!(
            alerts.take_generator_completed(),
            None,
            "clock {updated_at_ms}"
        );

    }

    let mut alerts = AlertState::default();
    alerts.update(enabled(), &world(1, 1_000, 0.5), 1_000);
    alerts.update(enabled(), &world(2, 2_000, 1.0), 2_000);
    assert!(alerts.take_generator_completed().is_some());
    alerts.update(enabled(), &world(3, 2_010, 1.0), 2_010);
    assert_eq!(alerts.take_generator_completed(), None);

}

#[test]
fn changed_time_on_the_same_world_sequence_discards_the_baseline_and_pending_notice() {

    let mut alerts = AlertState::default();
    alerts.update(enabled(), &world(1, 1_000, 0.5), 1_000);
    alerts.update(enabled(), &world(1, 1_010, 0.5), 1_010);
    alerts.update(enabled(), &world(2, 1_020, 1.0), 1_020);
    assert_eq!(alerts.take_generator_completed(), None);

    alerts.clear();
    alerts.update(enabled(), &world(1, 1_000, 0.5), 1_000);
    alerts.update(enabled(), &world(2, 1_010, 1.0), 1_010);
    alerts.update(enabled(), &world(2, 1_020, 1.0), 1_020);
    assert_eq!(alerts.take_generator_completed(), None);

}

#[test]
fn a_gap_establishes_a_new_baseline_before_the_next_completion() {

    let mut alerts = AlertState::default();
    alerts.update(enabled(), &world(1, 1_000, 0.5), 1_000);
    alerts.update(enabled(), &world(2, 2_001, 0.75), 2_001);
    assert_eq!(alerts.take_generator_completed(), None);
    alerts.update(enabled(), &world(3, 2_011, 1.0), 2_011);
    let token = alerts.take_generator_completed().expect("fresh baseline can observe completion");
    assert_eq!(token.observed_at_ms, 2_011);
    assert_eq!(token.sequence, 3);

}

fn pair(sequence: u64, updated_at_ms: u64, progress: f32) -> WorldSnapshot {

    let mut snapshot = world(sequence, updated_at_ms, progress);
    let first = snapshot.entities[0].clone();
    let mut second = first.clone();
    second.key.address = 0x2000;
    snapshot.entities = Arc::from([second, first]);
    snapshot

}

#[test]
fn simultaneous_completions_are_independent_and_keep_the_original_time() {

    let mut alerts = AlertState::default();
    alerts.update(enabled(), &pair(1, 1_000, 0.5), 1_000);
    assert!(!alerts.has_notice());
    alerts.update(enabled(), &pair(2, 1_010, 1.0), 1_010);
    alerts.update(enabled(), &pair(3, 1_020, 1.0), 1_020);
    for address in [0x1000, 0x2000] {

        let token = alerts.take_generator_completed().expect("each completion must survive");
        assert_eq!(token.key.address, address);
        assert_eq!(token.observed_at_ms, 1_010);
        assert_eq!(token.sequence, 2);

    }
    assert!(!alerts.has_notice());
    alerts.update(enabled(), &pair(4, 1_030, 1.0), 1_030);
    assert_eq!(alerts.take_generator_completed(), None);

}

#[test]
fn pending_completions_follow_current_identity_and_progress() {

    let mut alerts = AlertState::default();
    alerts.update(enabled(), &pair(1, 1_000, 0.5), 1_000);
    alerts.update(enabled(), &pair(2, 1_010, 1.0), 1_010);
    let mut changed = pair(3, 1_020, 1.0);
    let entities = Arc::make_mut(&mut changed.entities);
    entities[0].generator_progress = Some(0.75);
    entities[1].key.generation = 2;
    alerts.update(enabled(), &changed, 1_020);
    assert!(!alerts.has_notice());
    changed.sequence = 4;
    changed.updated_at_ms = 1_030;
    Arc::make_mut(&mut changed.entities)[0].generator_progress = Some(1.0);
    alerts.update(enabled(), &changed, 1_030);
    assert_eq!(
        alerts.take_generator_completed().unwrap().key.address,
        0x2000
    );
    assert!(!alerts.has_notice());

}

fn survivors(sequence: u64, updated_at_ms: u64, state: PlayerLifeState) -> PlayerRosterSnapshot {

    PlayerRosterSnapshot {
        sequence,
        updated_at_ms,
        status: PlayerRosterStatus::Ready,
        players: [0x2000, 0x1000]
            .into_iter()
            .map(|address| PlayerSnapshot {
                key: PlayerKey { player_address: address, generation: 1 },
                character_address: address + 0x5000,
                team_name: Some("Survivors".into()),
                life_state: state,
                state_updated_at_ms: updated_at_ms,
                updated_at_ms,
                ..Default::default()
            })
            .collect::<Vec<_>>()
            .into(),
        ..Default::default()
    }

}

#[test]
fn simultaneous_downs_are_independent_and_prune_expired_actor_state() {

    let settings = ViolenceDistrictAlertSettings { survivor_downed: true, ..enabled() };
    let mut alerts = AlertState::default();
    alerts.update_players(settings, &survivors(1, 1_000, PlayerLifeState::Alive));
    alerts.update_players(settings, &survivors(2, 1_010, PlayerLifeState::Downed));
    alerts.update_players(settings, &survivors(3, 1_020, PlayerLifeState::Downed));
    for address in [0x1000, 0x2000] {

        let token = alerts.take_survivor_downed().expect("each down transition must survive");
        assert_eq!(token.key.player_address, address);
        assert_eq!(token.observed_at_ms, 1_010);

    }
    assert!(!alerts.has_notice());
    alerts.update_players(settings, &survivors(4, 1_030, PlayerLifeState::Alive));
    alerts.update_players(settings, &survivors(5, 1_040, PlayerLifeState::Downed));
    let mut stale = survivors(6, 1_050, PlayerLifeState::Downed);
    for player in Arc::make_mut(&mut stale.players) {
        player.state_updated_at_ms = 0;
    }
    alerts.update_players(settings, &stale);
    assert!(!alerts.has_notice());

}

#[test]
fn carried_or_hooked_release_does_not_rearm_a_down_notice() {

    let settings = ViolenceDistrictAlertSettings { survivor_downed: true, ..enabled() };
    for held in [PlayerLifeState::Carried, PlayerLifeState::Hooked] {

        let mut alerts = AlertState::default();
        alerts.update_players(settings, &survivors(1, 1_000, PlayerLifeState::Alive));
        alerts.update_players(settings, &survivors(2, 1_010, PlayerLifeState::Downed));
        assert!(alerts.has_notice());
        alerts.update_players(settings, &survivors(3, 1_020, held));
        assert!(!alerts.has_notice());
        alerts.update_players(settings, &survivors(4, 1_030, PlayerLifeState::Downed));
        assert!(
            !alerts.has_notice(),
            "release from {held:?} is not a new down"
        );
        alerts.update_players(settings, &survivors(5, 1_040, PlayerLifeState::Injured));
        alerts.update_players(settings, &survivors(6, 1_050, PlayerLifeState::Downed));
        for _ in 0..2 {

            let token = alerts.take_survivor_downed().expect("recovery rearms a real down");
            assert_eq!(token.observed_at_ms, 1_050);

        }
        assert!(!alerts.has_notice());

    }

}
