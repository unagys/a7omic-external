use super::*;
use std::collections::HashMap;
use std::sync::Arc;

use crate::services::players::PlayerLifeState;

const __now: u64 = 10_000;

fn source(address: usize, generation: u64) -> SourceKey {

    SourceKey { address, generation }

}

fn observed<T>(address: usize, value: T) -> Observation<T> {

    Observation { source: source(address, 1), captured_at_ms: __now, value }

}

fn point(x: f32, z: f32) -> Vec3 {

    Vec3 { x, y: 0.0, z }

}

fn player(address: usize, team: &str, head: Vec3) -> PlayerSnapshot {

    PlayerSnapshot {
        key: PlayerKey { player_address: address, generation: 1 },
        address,
        character_address: address + 1,
        team_name: Some(team.to_string()),
        health: 100.0,
        max_health: 100.0,
        life_state: PlayerLifeState::Alive,
        visible: Some(true),
        part_visibility: HashMap::from([("Head".to_string(), true), ("UpperTorso".to_string(), true)]),
        parts: HashMap::from([
            ("Head".to_string(), head),
            ("UpperTorso".to_string(), point(head.x, head.z - 1.0)),
        ]),
        position: Some(head),
        state_updated_at_ms: __now,
        updated_at_ms: __now,
        sequence: 7,
        ..Default::default()
    }

}

fn roster() -> (PlayerSnapshot, PlayerRosterSnapshot) {

    let local = player(10, "Killer", Vec3::default());
    let side = player(20, "Survivors", point(4.0, 8.0));
    let center = player(30, "Survivors", point(0.1, 9.0));
    let roster = PlayerRosterSnapshot {
        sequence: 7,
        updated_at_ms: __now,
        status: PlayerRosterStatus::Ready,
        players: Arc::from([local.clone(), side, center]),
        ..Default::default()
    };

    (local, roster)

}

fn control() -> ControlState {

    ControlState {
        request: source(50, 1),
        enabled: true,
        held: true,
        focused: true,
        input_available: true,
    }

}

fn identity_for(
    local: &PlayerSnapshot,
    subtype: super::super::mechanic_observer::Killer,
) -> Observation<IdentityEvidence> {

    observed(
        100,
        IdentityEvidence {
            data_model: 90,
            local: local.key,
            character: local.character_address,
            subtype,
            ability: source(110, 1),
        },
    )

}

fn phase_for(controllable: bool) -> Observation<PhaseEvidence> {

    observed(120, PhaseEvidence { ability: source(110, 1), active: true, controllable })

}

fn view_for(part: TargetPart) -> Observation<ViewEvidence> {

    observed(
        130,
        ViewEvidence {
            ability: source(110, 1),
            phase: source(120, 1),
            origin: Vec3::default(),
            forward: Vec3 { x: 0.0, y: 0.0, z: 1.0 },
            max_range: 20.0,
            minimum_dot: 0.8,
            target_part: part,
        },
    )

}

fn metric_for(address: usize, raw: f32) -> Observation<MetricEvidence> {

    observed(
        address,
        MetricEvidence {
            ability: source(110, 1),
            phase: source(120, 1),
            scope: MetricScope::Ability,
            raw,
        },
    )

}

fn resource_available(available: bool) -> Observation<AvailabilityEvidence> {

    observed(155, AvailabilityEvidence { ability: source(110, 1), phase: source(120, 1), available })

}

fn stalker(local: &PlayerSnapshot) -> StalkerEvidence {

    StalkerEvidence {
        identity: Some(identity_for(local, super::super::mechanic_observer::Killer::Stalker)),
        phase: Some(phase_for(true)),
        progress: Some(metric_for(140, 0.5)),
        resource: Some(metric_for(150, 1.0)),
        resource_available: Some(resource_available(true)),
        view: Some(view_for(TargetPart::Head)),
    }

}

fn hidden_mark(local: &PlayerSnapshot) -> HiddenMarkEvidence {

    HiddenMarkEvidence {
        identity: Some(identity_for(local, super::super::mechanic_observer::Killer::Hidden)),
        phase: Some(phase_for(true)),
        view: Some(view_for(TargetPart::Head)),
    }

}

fn hidden_leap(local: &PlayerSnapshot) -> HiddenLeapEvidence {

    HiddenLeapEvidence {
        identity: Some(identity_for(local, super::super::mechanic_observer::Killer::Hidden)),
        phase: Some(phase_for(true)),
        view: Some(observed(
            160,
            DirectionEvidence {
                ability: source(110, 1),
                phase: source(120, 1),
                origin: Vec3::default(),
                forward: point(0.0, 1.0),
            },
        )),
        landing: Some(observed(
            170,
            LandingEvidence {
                ability: source(110, 1),
                phase: source(120, 1),
                kind: LandingKind::Observed,
                point: point(0.0, 10.0),
                supported: true,
            },
        )),
    }

}

#[test]
fn missing_or_wrong_subtype_identity_stays_unavailable() {

    let (local, roster) = roster();
    let mut controller = StalkerController::default();
    assert!(matches!(
        controller.update(
            &local,
            &roster,
            control(),
            StalkerEvidence::default(),
            __now,
        ),
        ControlOutput::Clear {
            reason: Unavailable::Identity,
            ..
        }
    ));
    let mut evidence = stalker(&local);
    evidence.identity.as_mut().unwrap().value.subtype = super::super::mechanic_observer::Killer::Hidden;
    assert!(matches!(
        controller.update(&local, &roster, control(), evidence, __now),
        ControlOutput::Clear {
            reason: Unavailable::Identity,
            ..
        }
    ));

}

#[test]
fn progress_resource_view_and_landing_age_independently() {

    let (local, roster) = roster();
    for (field, expected) in [
        ("progress", Unavailable::Progress),
        ("resource", Unavailable::Resource),
        ("availability", Unavailable::Resource),
        ("view", Unavailable::View),
    ] {

        let mut evidence = stalker(&local);
        match field {

            "progress" => evidence.progress.as_mut().unwrap().captured_at_ms -= 101,
            "resource" => evidence.resource.as_mut().unwrap().captured_at_ms -= 101,
            "availability" => {
                evidence
                    .resource_available
                    .as_mut()
                    .unwrap()
                    .captured_at_ms -= 101
            }
            "view" => evidence.view.as_mut().unwrap().captured_at_ms -= 101,
            _ => unreachable!(),

        }
        let mut controller = StalkerController::default();
        assert!(matches!(
            controller.update(&local, &roster, control(), evidence, __now),
            ControlOutput::Clear { reason, .. } if reason == expected
        ));

    }
    let mut leap = hidden_leap(&local);
    leap.landing.as_mut().unwrap().captured_at_ms -= 101;
    let mut controller = HiddenController::default();
    assert!(matches!(
        controller.update(
            &local,
            &roster,
            control(),
            Some(HiddenEvidence::Leap(leap)),
            __now,
        ),
        ControlOutput::Clear {
            reason: Unavailable::Landing,
            ..
        }
    ));

}

#[test]
fn selected_point_requires_visibility_for_that_same_part() {

    let (local, mut roster) = roster();
    let mut players = roster.players.to_vec();
    for player in &mut players[1..] {

        player.part_visibility.insert("Head".into(), false);
        player.part_visibility.insert("UpperTorso".into(), true);

    }
    roster.players = Arc::from(players);
    let mut controller = StalkerController::default();

    assert!(matches!(
        controller.update(&local, &roster, control(), stalker(&local), __now),
        ControlOutput::Clear {
            reason: Unavailable::NoTarget,
            ..
        }
    ));

}

#[test]
fn attempt_never_silently_retargets() {

    let (local, mut roster) = roster();
    let mut controller = StalkerController::default();
    let ControlOutput::Guide { attempt, .. } = controller.update(&local, &roster, control(), stalker(&local), __now)
    else {
        panic!("expected guidance");
    };
    assert_eq!(attempt.target.unwrap().player.player_address, 30);

    let mut players = roster.players.to_vec();
    players[2].part_visibility.insert("Head".into(), false);
    roster.players = Arc::from(players);
    assert!(matches!(
        controller.update(&local, &roster, control(), stalker(&local), __now),
        ControlOutput::Clear {
            reason: Unavailable::TargetChanged,
            ..
        }
    ));
    assert!(matches!(
        controller.update(&local, &roster, control(), stalker(&local), __now),
        ControlOutput::Clear {
            reason: Unavailable::TargetChanged,
            ..
        }
    ));

}

#[test]
fn request_phase_focus_and_input_owner_clear_guidance() {

    let (local, roster) = roster();
    let mut controller = StalkerController::default();
    assert!(matches!(
        controller.update(&local, &roster, control(), stalker(&local), __now),
        ControlOutput::Guide { .. }
    ));

    let mut no_input = control();
    no_input.input_available = false;
    assert!(matches!(
        controller.update(&local, &roster, no_input, stalker(&local), __now),
        ControlOutput::Clear {
            reason: Unavailable::InputOwner,
            ..
        }
    ));
    assert!(matches!(
        controller.update(&local, &roster, no_input, stalker(&local), __now),
        ControlOutput::Preview { .. }
    ));

    let mut next_request = control();
    next_request.request.generation = 2;
    assert!(matches!(
        controller.update(&local, &roster, next_request, stalker(&local), __now),
        ControlOutput::Clear {
            reason: Unavailable::SourceChanged,
            ..
        }
    ));

    let mut unfocused = next_request;
    unfocused.focused = false;
    assert!(matches!(
        controller.update(&local, &roster, unfocused, stalker(&local), __now),
        ControlOutput::Clear {
            reason: Unavailable::Focus,
            ..
        }
    ));

}

#[test]
fn phase_generation_change_clears_the_old_attempt() {

    let (local, roster) = roster();
    let mut controller = StalkerController::default();
    assert!(matches!(
        controller.update(&local, &roster, control(), stalker(&local), __now),
        ControlOutput::Guide { .. }
    ));
    let mut evidence = stalker(&local);
    evidence.phase.as_mut().unwrap().source.generation = 2;
    evidence.progress.as_mut().unwrap().value.phase.generation = 2;
    evidence.resource.as_mut().unwrap().value.phase.generation = 2;
    evidence.resource_available.as_mut().unwrap().value.phase.generation = 2;
    evidence.view.as_mut().unwrap().value.phase.generation = 2;

    assert!(matches!(
        controller.update(&local, &roster, control(), evidence, __now),
        ControlOutput::Clear {
            reason: Unavailable::SourceChanged,
            ..
        }
    ));

}

#[test]
fn dependent_source_change_clears_the_old_attempt() {

    let (local, roster) = roster();
    let mut controller = StalkerController::default();
    assert!(matches!(
        controller.update(&local, &roster, control(), stalker(&local), __now),
        ControlOutput::Guide { .. }
    ));
    let mut evidence = stalker(&local);
    evidence.progress.as_mut().unwrap().source.generation = 2;

    assert!(matches!(
        controller.update(&local, &roster, control(), evidence, __now),
        ControlOutput::Clear {
            reason: Unavailable::SourceChanged,
            attempt: Some(_),
        }
    ));

}

#[test]
fn observed_phase_end_resets_the_attempt() {

    let (local, roster) = roster();
    let mut controller = StalkerController::default();
    assert!(matches!(
        controller.update(&local, &roster, control(), stalker(&local), __now),
        ControlOutput::Guide { .. }
    ));
    let mut evidence = stalker(&local);
    evidence.phase.as_mut().unwrap().value.active = false;

    assert!(matches!(
        controller.update(&local, &roster, control(), evidence, __now),
        ControlOutput::Clear {
            reason: Unavailable::Phase,
            attempt: Some(_),
        }
    ));

}

#[test]
fn hidden_never_defaults_missing_evidence_to_mark() {

    let (local, roster) = roster();
    let mut controller = HiddenController::default();

    assert!(matches!(
        controller.update(&local, &roster, control(), None, __now),
        ControlOutput::Clear {
            reason: Unavailable::Identity,
            ..
        }
    ));

}

#[test]
fn mark_and_leap_are_separate_source_bound_paths() {

    let (local, roster) = roster();
    let mut controller = HiddenController::default();
    assert!(matches!(
        controller.update(
            &local,
            &roster,
            control(),
            Some(HiddenEvidence::Mark(hidden_mark(&local))),
            __now,
        ),
        ControlOutput::Guide {
            output: HiddenOutput::Mark(_),
            ..
        }
    ));
    assert!(matches!(
        controller.update(
            &local,
            &roster,
            control(),
            Some(HiddenEvidence::Leap(hidden_leap(&local))),
            __now,
        ),
        ControlOutput::Clear {
            reason: Unavailable::SourceChanged,
            ..
        }
    ));
    assert!(matches!(
        controller.update(
            &local,
            &roster,
            control(),
            Some(HiddenEvidence::Leap(hidden_leap(&local))),
            __now,
        ),
        ControlOutput::Preview {
            output: HiddenOutput::Leap { .. },
            ..
        }
    ));

}

#[test]
fn raw_resource_does_not_prove_stalker_availability() {

    let (local, roster) = roster();
    let mut evidence = stalker(&local);
    evidence.resource_available = None;
    let mut controller = StalkerController::default();
    assert!(matches!(
        controller.update(&local, &roster, control(), evidence, __now),
        ControlOutput::Clear {
            reason: Unavailable::Resource,
            ..
        }
    ));

    let mut evidence = stalker(&local);
    evidence.resource_available = Some(resource_available(false));
    assert!(matches!(
        controller.update(&local, &roster, control(), evidence, __now),
        ControlOutput::Clear {
            reason: Unavailable::Resource,
            ..
        }
    ));

}

#[test]
fn leap_requires_a_supported_source_bound_landing() {

    let (local, roster) = roster();
    let mut evidence = hidden_leap(&local);
    evidence.landing.as_mut().unwrap().value.supported = false;
    let mut controller = HiddenController::default();
    assert!(matches!(
        controller.update(
            &local,
            &roster,
            control(),
            Some(HiddenEvidence::Leap(evidence)),
            __now,
        ),
        ControlOutput::Clear {
            reason: Unavailable::Landing,
            ..
        }
    ));

}
