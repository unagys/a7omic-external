use std::sync::Arc;

use crate::services::players::{PlayerKey, PlayerRosterStatus};
use crate::services::world::{WorldEntityKey, WorldEntitySnapshot};
use crate::shared::shared_math::Vec3;

use super::*;

fn player(state: PlayerLifeState, at_ms: u64) -> PlayerSnapshot {

    PlayerSnapshot {
        key: PlayerKey { player_address: 0x1000, generation: 1 },
        character_address: 0x2000,
        life_state: state,
        state_updated_at_ms: at_ms,
        ..Default::default()
    }

}

fn target(player: &PlayerSnapshot) -> Target {

    Target::Player(player.key, player.character_address)

}

fn world(kind: WorldEntityKind, at_ms: u64) -> WorldSnapshot {

    WorldSnapshot {
        sequence: at_ms,
        updated_at_ms: at_ms,
        entities: Arc::from([WorldEntitySnapshot {
            key: WorldEntityKey { address: 0x3000, generation: 1 },
            kind,
            name: String::new(),
            position: Vec3 { x: 0.0, y: 0.0, z: 0.0 },
            distance: 1.0,
            geometry: Arc::from([]),
            occlusion_parts: Arc::from([]),
            generator_activity: Default::default(),
            generator_progress: (kind == WorldEntityKind::Generator).then_some(0.5),
            pallet_state: (kind == WorldEntityKind::Pallet).then_some(PalletState::Available),
        }]),
    }

}

#[test]
fn an_already_finished_state_does_not_complete_a_new_attempt() {

    let roster = PlayerRosterSnapshot::default();
    let mut local = player(PlayerLifeState::Alive, 1_000);
    let key = target(&local);
    for action in [
        Action::Heal,
        Action::SelfHeal,
        Action::Rescue,
        Action::SelfRescue,
        Action::Wiggle,
    ] {

        let mut feedback = Feedback::capture(key, &local, &roster, None, 1_000);
        local.state_updated_at_ms = 1_010;
        assert!(
            feedback
                .observe(action, key, &local, &roster, None, 1_010)
                .is_none()
        );
        local.state_updated_at_ms = 1_000;

    }

}

#[test]
fn feedback_requires_a_new_sample_after_input_submission() {

    let roster = PlayerRosterSnapshot::default();
    let mut local = player(PlayerLifeState::Injured, 1_000);
    let key = target(&local);
    let mut feedback = Feedback::capture(key, &local, &roster, None, 1_005);
    local.life_state = PlayerLifeState::Alive;
    local.state_updated_at_ms = 1_004;
    assert!(
        feedback
            .observe(Action::Heal, key, &local, &roster, None, 1_010)
            .is_none()
    );
    local.life_state = PlayerLifeState::Injured;
    local.state_updated_at_ms = 1_011;
    assert!(
        feedback
            .observe(Action::Heal, key, &local, &roster, None, 1_011)
            .is_none()
    );
    local.life_state = PlayerLifeState::Alive;
    local.state_updated_at_ms = 1_012;
    assert_eq!(
        feedback.observe(Action::Heal, key, &local, &roster, None, 1_012),
        Some("Selected player became healthy; healing attribution is unconfirmed")
    );
    assert!(
        feedback
            .observe(Action::Heal, key, &local, &roster, None, 1_012)
            .is_none()
    );

}

#[test]
fn unknown_stale_or_replaced_players_break_the_transition_baseline() {

    let roster = PlayerRosterSnapshot::default();
    for gap in 0..3 {

        let mut local = player(PlayerLifeState::Carried, 1_000);
        let key = target(&local);
        let mut feedback = Feedback::capture(key, &local, &roster, None, 1_000);
        match gap {

            0 => local.life_state = PlayerLifeState::Unknown,
            1 => local.state_updated_at_ms = 800,
            _ => local.character_address += 1,

        }
        assert!(
            feedback
                .observe(Action::Wiggle, key, &local, &roster, None, 1_010)
                .is_none()
        );
        local = player(PlayerLifeState::Injured, 1_020);
        assert!(
            feedback
                .observe(Action::Wiggle, key, &local, &roster, None, 1_020)
                .is_none()
        );

    }

}

#[test]
fn each_player_action_observes_its_own_state_transition() {

    let roster = PlayerRosterSnapshot::default();
    let transitions = [
        (Action::Heal, PlayerLifeState::Injured, PlayerLifeState::Alive),
        (Action::SelfHeal, PlayerLifeState::Downed, PlayerLifeState::Alive),
        (Action::Rescue, PlayerLifeState::Hooked, PlayerLifeState::Injured),
        (Action::SelfRescue, PlayerLifeState::Hooked, PlayerLifeState::Downed),
        (Action::Wiggle, PlayerLifeState::Carried, PlayerLifeState::Downed),
        (Action::Carry, PlayerLifeState::Downed, PlayerLifeState::Carried),
        (Action::Lunge, PlayerLifeState::Injured, PlayerLifeState::Downed),
    ];
    for (action, before, after) in transitions {

        let mut local = player(before, 1_000);
        let key = target(&local);
        let mut feedback = Feedback::capture(key, &local, &roster, None, 1_000);
        local.life_state = after;
        local.state_updated_at_ms = 1_010;
        assert!(
            feedback
                .observe(action, key, &local, &roster, None, 1_010)
                .is_some_and(|result| result.contains("unconfirmed")),
            "{action:?}"
        );

    }

}

#[test]
fn hook_feedback_requires_the_local_killers_carried_survivor() {

    let local = PlayerSnapshot {
        team_name: Some("Killer".to_string()),
        control: crate::services::players::PlayerControlState {
            carrying: Some(true),
            carried_user_id: Some(123),
            ..Default::default()
        },
        ..player(PlayerLifeState::Alive, 1_000)
    };
    let survivor = PlayerSnapshot {
        key: PlayerKey { player_address: 0x4000, generation: 1 },
        character_address: 0x5000,
        user_id: Some(123),
        team_name: Some("Survivors".to_string()),
        sequence: 1,
        updated_at_ms: 1_000,
        ..player(PlayerLifeState::Carried, 1_000)
    };
    let world = world(WorldEntityKind::Hook, 1_000);
    let target = Target::World(world.entities[0].key);
    let baseline = PlayerRosterSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        status: PlayerRosterStatus::Ready,
        error: None,
        players: Arc::from([survivor]),
    };
    let mut feedback = Feedback::capture(target, &local, &baseline, Some(&world), 1_000);
    assert!(feedback.can_observe(Action::Hook));

    let mut hooked = baseline.clone();
    hooked.sequence = 2;
    hooked.updated_at_ms = 1_010;
    let survivor = &mut Arc::make_mut(&mut hooked.players)[0];
    survivor.sequence = 2;
    survivor.updated_at_ms = 1_010;
    survivor.state_updated_at_ms = 1_010;
    survivor.life_state = PlayerLifeState::Hooked;
    assert_eq!(
        feedback.observe(Action::Hook, target, &local, &hooked, Some(&world), 1_010),
        Some("Selected survivor became hooked; hook attribution is unconfirmed")
    );

    let second = PlayerSnapshot {
        key: PlayerKey { player_address: 0x6000, generation: 1 },
        character_address: 0x7000,
        user_id: Some(456),
        team_name: Some("Survivors".to_string()),
        sequence: 1,
        updated_at_ms: 1_000,
        ..player(PlayerLifeState::Carried, 1_000)
    };
    let mut ambiguous = PlayerRosterSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        status: PlayerRosterStatus::Ready,
        error: None,
        players: Arc::from([baseline.players[0].clone(), second]),
    };
    let feedback = Feedback::capture(target, &local, &ambiguous, Some(&world), 1_000);
    assert!(feedback.can_observe(Action::Hook));
    Arc::make_mut(&mut ambiguous.players)[1].user_id = Some(123);
    let feedback = Feedback::capture(target, &local, &ambiguous, Some(&world), 1_000);
    assert!(!feedback.can_observe(Action::Hook));

}

#[test]
fn recovery_to_injured_is_observed_without_claiming_full_health() {

    let roster = PlayerRosterSnapshot::default();
    for action in [Action::Heal, Action::SelfHeal] {

        let mut local = player(PlayerLifeState::Downed, 1_000);
        let key = target(&local);
        let mut feedback = Feedback::capture(key, &local, &roster, None, 1_000);
        local.life_state = PlayerLifeState::Injured;
        local.state_updated_at_ms = 1_020;
        assert_eq!(
            feedback.observe(action, key, &local, &roster, None, 1_020),
            Some("Selected player recovered from downed; healing attribution is unconfirmed")
        );
        assert!(
            feedback
                .observe(action, key, &local, &roster, None, 1_020)
                .is_none()
        );

    }

}

#[test]
fn out_of_order_or_conflicting_samples_cannot_reintroduce_an_old_state() {

    let roster = PlayerRosterSnapshot::default();
    for at_ms in [999, 1_000] {

        let mut local = player(PlayerLifeState::Alive, 1_000);
        let key = target(&local);
        let mut feedback = Feedback::capture(key, &local, &roster, None, 1_000);
        local.life_state = PlayerLifeState::Injured;
        local.state_updated_at_ms = at_ms;
        assert!(
            feedback
                .observe(Action::Heal, key, &local, &roster, None, 1_010)
                .is_none()
        );
        local = player(PlayerLifeState::Alive, 1_020);
        assert!(
            feedback
                .observe(Action::Heal, key, &local, &roster, None, 1_020)
                .is_none()
        );

    }

}

#[test]
fn generator_and_pallet_feedback_require_same_identity_transitions() {

    let local = player(PlayerLifeState::Alive, 1_000);
    let roster = PlayerRosterSnapshot::default();
    for (kind, action) in [
        (WorldEntityKind::Generator, Action::Repair),
        (WorldEntityKind::Pallet, Action::Pallet),
    ] {

        let mut snapshot = world(kind, 1_000);
        let key = Target::World(snapshot.entities[0].key);
        let mut feedback = Feedback::capture(key, &local, &roster, Some(&snapshot), 1_000);
        snapshot.updated_at_ms = 1_010;
        snapshot.sequence += 1;
        let entity = &mut Arc::make_mut(&mut snapshot.entities)[0];
        entity.generator_progress = (kind == WorldEntityKind::Generator).then_some(1.0);
        entity.pallet_state = (kind == WorldEntityKind::Pallet).then_some(PalletState::Dropped);
        assert!(
            feedback
                .observe(action, key, &local, &roster, Some(&snapshot), 1_010)
                .is_some()
        );
        assert!(
            feedback
                .observe(action, key, &local, &roster, Some(&snapshot), 1_011)
                .is_none()
        );

        let baseline = world(kind, 1_000);
        let mut replaced = Feedback::capture(key, &local, &roster, Some(&baseline), 1_000);
        Arc::make_mut(&mut snapshot.entities)[0].key.generation += 1;
        assert!(
            replaced
                .observe(action, key, &local, &roster, Some(&snapshot), 1_010)
                .is_none()
        );

    }

}

#[test]
fn invalid_progress_and_long_observation_gaps_do_not_confirm_completion() {

    let local = player(PlayerLifeState::Alive, 1_000);
    let roster = PlayerRosterSnapshot::default();
    for progress in [f32::NAN, -1.0, 2.0, 1.0] {

        let mut snapshot = world(WorldEntityKind::Generator, 1_000);
        let key = Target::World(snapshot.entities[0].key);
        let mut feedback = Feedback::capture(key, &local, &roster, Some(&snapshot), 1_000);
        snapshot.updated_at_ms = if progress == 1.0 { 2_001 } else { 1_010 };
        snapshot.sequence += 1;
        Arc::make_mut(&mut snapshot.entities)[0].generator_progress = Some(progress);
        assert!(
            feedback
                .observe(
                    Action::Repair,
                    key,
                    &local,
                    &roster,
                    Some(&snapshot),
                    snapshot.updated_at_ms
                )
                .is_none()
        );

    }

}

#[test]
fn remote_feedback_requires_a_current_coherent_roster_and_rebases_after_a_gap() {

    let local = player(PlayerLifeState::Alive, 1_000);
    let mut remote = player(PlayerLifeState::Injured, 1_000);
    remote.key.player_address = 0x3000;
    remote.character_address = 0x4000;
    remote.sequence = 1;
    remote.updated_at_ms = 1_000;
    let key = target(&remote);
    let baseline = PlayerRosterSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        status: PlayerRosterStatus::Ready,
        error: None,
        players: Arc::from([remote]),
    };
    let mut ready = baseline.clone();
    ready.sequence = 2;
    ready.updated_at_ms = 1_010;
    let remote = &mut Arc::make_mut(&mut ready.players)[0];
    remote.sequence = 2;
    remote.updated_at_ms = 1_010;
    remote.state_updated_at_ms = 1_010;
    remote.life_state = PlayerLifeState::Alive;
    let mut valid = Feedback::capture(key, &local, &baseline, None, 1_000);
    assert!(
        valid
            .observe(Action::Heal, key, &local, &ready, None, 1_010)
            .is_some()
    );
    for change in 0..4 {

        let mut feedback = Feedback::capture(key, &local, &baseline, None, 1_000);
        let mut invalid = ready.clone();
        match change {

            0 => invalid.status = PlayerRosterStatus::Stale,
            1 => invalid.sequence = 0,
            2 => Arc::make_mut(&mut invalid.players)[0].sequence = 1,
            _ => Arc::make_mut(&mut invalid.players)[0].updated_at_ms = 1_009,

        }
        assert!(
            feedback
                .observe(Action::Heal, key, &local, &invalid, None, 1_010)
                .is_none()
        );
        assert!(
            feedback
                .observe(Action::Heal, key, &local, &ready, None, 1_010)
                .is_none()
        );

    }

}
