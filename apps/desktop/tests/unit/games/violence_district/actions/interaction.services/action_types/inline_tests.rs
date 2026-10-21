use std::sync::Arc;

use crate::services::players::PlayerLifeState;
use crate::services::world::{PalletState, WorldEntityKind};
use crate::settings::ViolenceDistrictInputMode as Mode;
use crate::shared::shared_math::Vec3;

use super::*;

const __actions: [Action; 13] = [
    Action::Repair,
    Action::Heal,
    Action::SelfHeal,
    Action::Rescue,
    Action::SelfRescue,
    Action::Pallet,
    Action::Slide,
    Action::Vault,
    Action::Gate,
    Action::Carry,
    Action::Hook,
    Action::Wiggle,
    Action::Lunge,
];

#[test]
fn item_pickup_and_putdown_prompts_do_not_trigger_survivor_carry() {

    assert_eq!(Action::prompt("Carry"), Some(Action::Carry));
    assert_eq!(Action::prompt("pickup"), None);
    assert_eq!(Action::prompt("putdown"), None);

}

#[test]
fn live_progress_labels_map_to_their_action() {

    assert_eq!(Action::progress("REPAIR"), Some(Action::Repair));
    assert_eq!(Action::progress("WIGGLE"), Some(Action::Wiggle));
    assert_eq!(Action::progress("WIGGLING"), Some(Action::Wiggle));
    assert_eq!(Action::progress("RECOVERING..."), Some(Action::SelfHeal));

}

#[test]
fn repeated_actions_keep_their_own_submit_cadence() {

    assert_eq!(Action::Carry.repeat_press(), Some((60, 1_200)));
    assert_eq!(Action::Hook.repeat_press(), Some((80, 800)));
    assert_eq!(Action::Wiggle.repeat_press(), Some((100, u64::MAX)));
    assert_eq!(Action::Pallet.repeat_press(), Some((1_500, 1_700)));

}

fn offer(action: Action) -> Offer {

    Offer {
        action,
        prompt: 0x1000,
        generation: 1,
        key: None,
        mode: None,
        source: false,
    }

}

fn player(id: usize, x: f32) -> PlayerSnapshot {

    PlayerSnapshot {
        key: PlayerKey { player_address: id, generation: 1 },
        character_address: id + 0x1000,
        team_name: Some("Survivors".into()),
        life_state: PlayerLifeState::Alive,
        health: 100.0,
        max_health: 100.0,
        sequence: 1,
        updated_at_ms: 1_000,
        state_updated_at_ms: 1_000,
        position: Some(Vec3 { x, y: 0.0, z: 0.0 }),
        ..Default::default()
    }

}

#[test]
fn unreadable_prompts_do_not_invent_action_bindings() {

    let settings = ViolenceDistrictSettings::default();
    for action in __actions {

        if matches!(action, Action::Heal | Action::SelfHeal) {
            continue;
        }
        let binding = action.resolve_binding(&settings, offer(action));
        assert_eq!((binding.key, binding.mode), (0, Mode::Prompt), "{action:?}");
        assert!(action.check_binding(&settings, offer(action)).is_err());

    }

}

#[test]
fn healing_prompts_use_the_verified_left_mouse_hold_when_the_binding_is_missing() {

    let settings = ViolenceDistrictSettings::default();
    for action in [Action::Heal, Action::SelfHeal] {
        for (key, mode) in [(None, None), (Some(0x01), None), (None, Some(Mode::Hold))] {

            let offered = Offer { key, mode, ..offer(action) };
            let binding = action.resolve_binding(&settings, offered);
            assert_eq!((binding.key, binding.mode), (0x01, Mode::Hold));
            assert_eq!(action.check_binding(&settings, offered), Ok(binding));

        }
    }

}

#[test]
fn repair_uses_the_confirmed_mouse_hold_only_with_its_current_icon() {

    let mut settings = ViolenceDistrictSettings::default();
    let mut prompt = Offer { key: Some(0x01), ..offer(Action::Repair) };
    let binding = Action::Repair.check_binding(&settings, prompt).unwrap();
    assert_eq!((binding.key, binding.mode), (0x01, Mode::Hold));

    prompt.source = true;
    assert!(Action::Repair.check_binding(&settings, prompt).is_err());
    prompt.source = false;
    prompt.key = None;
    assert!(Action::Repair.check_binding(&settings, prompt).is_err());
    prompt.key = Some(0x45);
    assert!(Action::Repair.check_binding(&settings, prompt).is_err());

    prompt.key = Some(0x01);
    settings.bindings.repair = ViolenceDistrictBinding { key: 0x46, mode: Mode::Timed, hold_ms: 750 };
    assert_eq!(
        Action::Repair.check_binding(&settings, prompt),
        Ok(settings.bindings.repair)
    );

}

#[test]
fn source_space_actions_use_the_direct_external_fallback() {

    let settings = ViolenceDistrictSettings::default();
    for action in [Action::Pallet, Action::Carry, Action::Hook] {

        let mut offered = offer(action);
        offered.source = true;

        let binding = action.resolve_binding(&settings, offered);

        assert_eq!((binding.key, binding.mode), (0x20, Mode::Press));
        assert_eq!(action.check_binding(&settings, offered), Ok(binding));

    }

}

#[test]
fn source_self_rescue_uses_the_observed_left_mouse_press() {

    let settings = ViolenceDistrictSettings::default();
    let mut offered = offer(Action::SelfRescue);
    offered.source = true;

    let binding = Action::SelfRescue.resolve_binding(&settings, offered);

    assert_eq!((binding.key, binding.mode), (0x01, Mode::Press));
    assert_eq!(
        Action::SelfRescue.check_binding(&settings, offered),
        Ok(binding)
    );

}

#[test]
fn complete_current_prompt_wins_without_mixing_partial_binding_fields() {

    let mut settings = ViolenceDistrictSettings::default();
    let mut prompt = offer(Action::Repair);
    prompt.key = Some(0x45);
    assert!(Action::Repair.check_binding(&settings, prompt).is_err());
    prompt.mode = Some(Mode::Hold);
    let binding = Action::Repair.resolve_binding(&settings, prompt);
    assert_eq!((binding.key, binding.mode), (0x45, Mode::Hold));
    assert_eq!(Action::Repair.check_binding(&settings, prompt), Ok(binding));
    settings.bindings.repair = ViolenceDistrictBinding { key: 0x46, mode: Mode::Timed, hold_ms: 750 };
    assert_eq!(
        Action::Repair.resolve_binding(&settings, prompt),
        ViolenceDistrictBinding {
            key: 0x45,
            mode: Mode::Hold,
            hold_ms: 750,
        }
    );
    prompt.mode = None;
    assert_eq!(
        Action::Repair.resolve_binding(&settings, prompt),
        settings.bindings.repair
    );
    prompt.key = None;
    prompt.mode = Some(Mode::Hold);
    assert_eq!(
        Action::Repair.resolve_binding(&settings, prompt),
        settings.bindings.repair
    );
    settings.bindings.lunge.key = 0x01;
    settings.bindings.lunge.mode = Mode::Hold;
    assert_eq!(
        Action::Lunge
            .resolve_binding(&settings, offer(Action::Lunge))
            .mode,
        Mode::Timed
    );

}

#[test]
fn unknown_survivor_state_blocks_source_actions_but_killer_actions_stay_usable() {

    let mut local = player(1, 0.0);
    local.life_state = PlayerLifeState::Unknown;
    assert!(
        __actions
            .into_iter()
            .all(|action| !action.eligible(&local, 1_000))
    );
    assert_eq!(local.life_state, PlayerLifeState::Unknown);
    assert!(
        Action::Heal
            .check_offer_local(offer(Action::Heal), &local, 1_000)
            .is_ok()
    );
    local.team_name = Some("Killer".into());
    for action in [Action::Carry, Action::Hook, Action::Lunge, Action::Vault] {
        assert!(action.eligible(&local, 1_000), "{action:?}");
    }
    assert!(
        Action::Carry
            .check_offer_local(offer(Action::Carry), &local, 1_000)
            .is_ok()
    );
    local.team_name = Some("Survivors".into());
    local.life_state = PlayerLifeState::Alive;
    local.state_updated_at_ms = 501;
    assert!(Action::Repair.eligible(&local, 1_000));
    local.state_updated_at_ms = 499;
    assert!(!Action::Repair.eligible(&local, 1_000));
    local.state_updated_at_ms = 1_000;
    local.health = 0.0;
    assert!(!Action::Repair.eligible(&local, 1_000));

}

#[test]
fn an_unknown_role_does_not_block_an_exact_current_prompt() {

    let mut local = player(1, 0.0);
    local.team_name = None;
    local.life_state = PlayerLifeState::Unknown;
    for action in [Action::Repair, Action::Heal, Action::SelfHeal, Action::Pallet, Action::Wiggle] {
        assert!(
            action
                .check_offer_local(offer(action), &local, 1_000)
                .is_ok(),
            "{action:?}"
        );
    }
    assert!(Action::Repair.check_local(&local, 1_000).is_err());
    local.team_name = Some("Killer".into());
    assert!(
        Action::Repair
            .check_offer_local(offer(Action::Repair), &local, 1_000)
            .is_err()
    );
    local.team_name = Some("Survivors".into());
    assert!(
        Action::Carry
            .check_offer_local(offer(Action::Carry), &local, 1_000)
            .is_err()
    );

}

#[test]
fn observed_prompt_outcomes_keep_unknown_state_usable_but_source_outcomes_stay_strict() {

    let mut local = player(1, 0.0);
    local.team_name = None;
    local.life_state = PlayerLifeState::Unknown;
    local.health = 0.0;
    for action in [Action::SelfHeal, Action::Wiggle] {

        let observed = offer(action);
        assert!(action.check_offer_outcome(observed, &local, 1_000).is_ok());

        let mut source = observed;
        source.source = true;
        assert!(action.check_offer_outcome(source, &local, 1_000).is_err());

    }

    local.health = 100.0;
    let observed = offer(Action::Repair);
    assert!(
        Action::Repair
            .check_offer_outcome(observed, &local, 1_000)
            .is_ok()
    );
    let mut source = observed;
    source.source = true;
    assert!(
        Action::Repair
            .check_offer_outcome(source, &local, 1_000)
            .is_err()
    );

}

#[test]
fn known_incapacity_only_allows_its_matching_escape_or_recovery_action() {

    let mut local = player(1, 0.0);
    for state in [PlayerLifeState::Downed, PlayerLifeState::Carried, PlayerLifeState::Hooked] {

        local.life_state = state;
        local.health = 0.0;
        for action in [
            Action::Repair,
            Action::Heal,
            Action::Pallet,
            Action::Slide,
            Action::Vault,
            Action::Gate,
        ] {
            assert!(
                !action.eligible(&local, 1_000),
                "{action:?} during {state:?}"
            );
        }
        assert_eq!(
            Action::SelfHeal.eligible(&local, 1_000),
            state == PlayerLifeState::Downed
        );
        assert_eq!(
            Action::SelfRescue.eligible(&local, 1_000),
            state == PlayerLifeState::Hooked
        );
        assert_eq!(
            Action::Wiggle.eligible(&local, 1_000),
            state == PlayerLifeState::Carried
        );

    }

}

#[test]
fn nearby_candidates_are_deterministic_and_an_active_candidate_does_not_switch() {

    let local = player(1, 0.0);
    let mut near = player(2, 2.0);
    let mut far = player(3, 4.0);
    near.life_state = PlayerLifeState::Injured;
    far.life_state = PlayerLifeState::Injured;
    let settings = ViolenceDistrictSettings::default();
    let mut roster = roster(vec![far.clone(), near.clone()]);
    let near_key = Target::Player(near.key, near.character_address);
    let far_key = Target::Player(far.key, far.character_address);
    assert_eq!(
        Action::Heal.target(&local, &roster, None, &settings, 1_000, None),
        Some(near_key)
    );
    assert_eq!(
        Action::Heal.target(&local, &roster, None, &settings, 1_000, Some(far_key)),
        Some(far_key)
    );
    Arc::make_mut(&mut roster.players).reverse();
    assert_eq!(
        Action::Heal.target(&local, &roster, None, &settings, 1_000, None),
        Some(near_key)
    );
    assert!(
        roster
            .players
            .iter()
            .all(|player| player.life_state == PlayerLifeState::Injured)
    );

}

fn roster(players: Vec<PlayerSnapshot>) -> PlayerRosterSnapshot {

    PlayerRosterSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        status: PlayerRosterStatus::Ready,
        players: Arc::from(players),
        error: None,
    }

}

#[test]
fn remote_actions_reject_retained_players_from_an_unready_or_mixed_roster() {

    let local = player(1, 0.0);
    let settings = ViolenceDistrictSettings::default();
    for action in [Action::Heal, Action::Rescue, Action::Carry] {

        let mut target = player(2, 2.0);
        target.life_state = match action {

            Action::Heal => PlayerLifeState::Injured,
            Action::Rescue => PlayerLifeState::Hooked,
            _ => PlayerLifeState::Downed,

        };
        let ready = roster(vec![target.clone()]);
        assert!(
            action
                .target(&local, &ready, None, &settings, 1_000, None)
                .is_some()
        );
        for status in [
            PlayerRosterStatus::Stale,
            PlayerRosterStatus::Error,
            PlayerRosterStatus::Loading,
            PlayerRosterStatus::Empty,
        ] {

            let mut invalid = ready.clone();
            invalid.status = status;
            assert!(
                action
                    .target(&local, &invalid, None, &settings, 1_000, None)
                    .is_none()
            );

        }
        for change in 0..5 {

            let mut invalid = ready.clone();
            match change {

                0 => invalid.sequence = 0,
                1 => Arc::make_mut(&mut invalid.players)[0].sequence += 1,
                2 => invalid.updated_at_ms = 899,
                3 => invalid.updated_at_ms = 1_001,
                _ => Arc::make_mut(&mut invalid.players)[0].updated_at_ms = 999,

            }
            assert!(
                action
                    .target(&local, &invalid, None, &settings, 1_000, None)
                    .is_none()
            );

        }

    }

}

#[test]
fn unknown_remote_state_never_becomes_a_source_target_but_prompt_fallback_survives() {

    let survivor = player(1, 0.0);
    let mut killer = survivor.clone();
    killer.team_name = Some("Killer".into());
    let mut unknown = player(2, 2.0);
    unknown.life_state = PlayerLifeState::Unknown;
    unknown.health = 50.0;
    let ready = roster(vec![unknown]);
    let settings = ViolenceDistrictSettings::default();
    for (action, local) in [(Action::Heal, &survivor), (Action::Rescue, &survivor), (Action::Carry, &killer)] {

        assert!(
            action
                .target(local, &ready, None, &settings, 1_000, None)
                .is_none()
        );
        assert_eq!(
            action.offered_candidate(offer(action), local, &ready, None, &settings, 1_000),
            Ok(Target::Prompt(0x1000, 1)),
        );

    }

}

#[test]
fn explicit_downed_targets_remain_eligible_at_zero_health() {

    let survivor = player(1, 0.0);
    let mut killer = survivor.clone();
    killer.team_name = Some("Killer".into());
    let mut downed = player(2, 2.0);
    downed.life_state = PlayerLifeState::Downed;
    downed.health = 0.0;
    let ready_roster = roster(vec![downed.clone()]);
    let settings = ViolenceDistrictSettings::default();
    assert_eq!(
        Action::Heal.target(&survivor, &ready_roster, None, &settings, 1_000, None),
        Some(Target::Player(downed.key, downed.character_address))
    );
    assert_eq!(
        Action::Carry.target(&killer, &ready_roster, None, &settings, 1_000, None),
        Some(Target::Player(downed.key, downed.character_address))
    );
    downed.life_state = PlayerLifeState::Hooked;
    let hooked = roster(vec![downed]);
    assert!(
        Action::Heal
            .target(&survivor, &hooked, None, &settings, 1_000, None)
            .is_none()
    );
    assert!(
        Action::Carry
            .target(&killer, &hooked, None, &settings, 1_000, None)
            .is_none()
    );

}

#[test]
fn pallet_threat_range_is_independent_and_requires_the_current_roster_generation() {

    let local = player(1, 0.0);
    let mut killer = player(2, 0.0);
    killer.team_name = Some("Killer".into());
    killer.position = Some(Vec3 { x: 0.0, y: 0.0, z: 12.0 });
    killer.part_rotations.insert(
        "HumanoidRootPart".into(),
        crate::shared::shared_math::Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
    );
    let settings = ViolenceDistrictSettings::default();
    let mut roster = roster(vec![killer]);
    let key = WorldEntityKey { address: 42, generation: 1 };
    let mut world = WorldSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        entities: Arc::from([crate::services::world::WorldEntitySnapshot {
            key,
            kind: WorldEntityKind::Pallet,
            name: "Pallet".into(),
            position: Vec3 { x: 1.0, y: 0.0, z: 0.0 },
            distance: 1.0,
            geometry: Arc::from([]),
            occlusion_parts: Arc::from([]),
            generator_activity: Default::default(),
            generator_progress: None,
            pallet_state: Some(PalletState::Available),
        }]),
    };
    assert_eq!(
        Action::Pallet.target(&local, &roster, Some(&world), &settings, 1_000, None),
        Some(Target::World(key))
    );
    Arc::make_mut(&mut world.entities)[0].position = Vec3 { x: 8.0, y: 0.0, z: 0.0 };
    assert_eq!(
        Action::Pallet.target(&local, &roster, Some(&world), &settings, 1_000, None),
        Some(Target::World(key))
    );
    let prompt = Offer {
        action: Action::Pallet,
        prompt: 0x5000,
        generation: 1,
        key: Some(0x20),
        mode: Some(Mode::Press),
        source: false,
    };
    assert_eq!(
        Action::Pallet.offered_candidate(prompt, &local, &roster, Some(&world), &settings, 1_000,),
        Ok(Target::World(key))
    );
    Arc::make_mut(&mut world.entities)[0].position = Vec3 { x: 10.0, y: 0.0, z: 0.0 };
    assert_eq!(
        Action::Pallet.target(&local, &roster, Some(&world), &settings, 1_000, None),
        Some(Target::World(key))
    );
    Arc::make_mut(&mut world.entities)[0].position = Vec3 { x: 10.1, y: 0.0, z: 0.0 };
    assert!(
        Action::Pallet
            .target(&local, &roster, Some(&world), &settings, 1_000, None)
            .is_none()
    );
    Arc::make_mut(&mut roster.players)[0].position = Some(Vec3 { x: 20.0, y: 0.0, z: 12.0 });
    let mut wide = settings.clone();
    wide.world.pallet_range = 50.0;
    Arc::make_mut(&mut world.entities)[0].position = Vec3 { x: 20.0, y: 0.0, z: 0.0 };
    assert_eq!(
        Action::Pallet.target(&local, &roster, Some(&world), &wide, 1_000, None),
        Some(Target::World(key))
    );
    Arc::make_mut(&mut world.entities)[0].position = Vec3 { x: 20.1, y: 0.0, z: 0.0 };
    assert!(
        Action::Pallet
            .target(&local, &roster, Some(&world), &wide, 1_000, None)
            .is_none()
    );
    roster.status = PlayerRosterStatus::Stale;
    assert!(
        Action::Pallet
            .target(&local, &roster, Some(&world), &settings, 1_000, None)
            .is_none()
    );
    roster.status = PlayerRosterStatus::Ready;
    Arc::make_mut(&mut roster.players)[0].sequence += 1;
    assert!(
        Action::Pallet
            .target(&local, &roster, Some(&world), &settings, 1_000, None)
            .is_none()
    );

}

#[test]
fn local_escape_actions_do_not_depend_on_remote_roster_health() {

    let local = player(1, 0.0);
    let settings = ViolenceDistrictSettings::default();
    for action in [Action::SelfHeal, Action::SelfRescue, Action::Wiggle] {
        assert_eq!(
            action.target(
                &local,
                &PlayerRosterSnapshot::default(),
                None,
                &settings,
                1_000,
                None
            ),
            Some(Target::Player(local.key, local.character_address))
        );
    }

}

#[test]
fn dropped_pallet_slide_uses_the_vault_control_range() {

    let local = player(1, 0.0);
    let roster = roster(Vec::new());
    let key = WorldEntityKey { address: 42, generation: 1 };
    let world = WorldSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        entities: Arc::from([crate::services::world::WorldEntitySnapshot {
            key,
            kind: WorldEntityKind::Pallet,
            name: "Palletwrong".into(),
            position: Vec3 { x: 9.0, y: 0.0, z: 0.0 },
            distance: 9.0,
            geometry: Arc::from([]),
            occlusion_parts: Arc::from([]),
            generator_activity: Default::default(),
            generator_progress: None,
            pallet_state: Some(PalletState::Dropped),
        }]),
    };
    let mut settings = ViolenceDistrictSettings::default();
    settings.world.vault_range = 8.0;
    settings.world.pallet_range = 50.0;
    assert!(
        Action::Slide
            .target(&local, &roster, Some(&world), &settings, 1_000, None)
            .is_none()
    );
    settings.world.vault_range = 10.0;
    assert_eq!(
        Action::Slide.target(&local, &roster, Some(&world), &settings, 1_000, None),
        Some(Target::World(key))
    );
    settings.world.pallet_range = 1.0;
    assert_eq!(
        Action::Slide.target(&local, &roster, Some(&world), &settings, 1_000, None),
        Some(Target::World(key))
    );
    assert_eq!(Action::Pallet.range(&settings), 1.0);

}
