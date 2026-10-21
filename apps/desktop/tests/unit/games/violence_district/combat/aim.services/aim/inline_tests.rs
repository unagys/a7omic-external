use super::*;

use crate::games::universal::engine::ViewportAnchorMode;
use crate::games::universal::engine::combat::{CombatCapabilities, CombatProcessIdentity};
use crate::process::WindowBounds;
use crate::services::players::{PlayerControlState, PlayerKey};
use crate::settings::{UniversalAimPart, ViolenceDistrictAimStyle};
use crate::shared::shared_math::{Mat3, Mat4};

fn player(address: usize, team: &str, position: Vec3) -> PlayerSnapshot {

    PlayerSnapshot {
        key: PlayerKey { player_address: address, generation: 1 },
        address,
        character_address: address + 0x1000,
        team_name: Some(team.to_string()),
        life_state: PlayerLifeState::Alive,
        health: 100.0,
        max_health: 100.0,
        position: Some(position),
        root_velocity: Some(Vec3::default()),
        updated_at_ms: 1000,
        state_updated_at_ms: 1000,
        sequence: 1,
        visible: Some(true),
        parts: [("Head".to_string(), position)].into_iter().collect(),
        part_sizes: [("Head".to_string(), Vec3 { x: 2.0, y: 2.0, z: 2.0 })].into_iter().collect(),
        control: PlayerControlState {
            weapon_aiming: Some(true),
            stunned: Some(false),
            immobile: Some(false),
            carrying: Some(false),
            ..Default::default()
        },
        ..Default::default()
    }

}

fn fixture(now: Instant, settings: ViolenceDistrictAimSettings) -> (Aim, CombatFrame, Weapon) {

    let mut aim = Aim::default();
    aim.configure(settings, Some(Arc::new(player(0x10000, "Killer", Vec3::default()))));
    let mut matrix = Mat4::default();
    matrix.data[0] = 1.0;
    matrix.data[5] = 1.0;
    matrix.data[14] = 1.0;
    let time = Duration::from_secs(1);
    let frame = CombatFrame {
        frame_id: 1,
        timestamp_qpc: time,
        process: CombatProcessIdentity { pid: 1, generation: 1, image_identity: 1 },
        settings_revision: 1,
        world_sequence: 1,
        world_timestamp_qpc: time,
        viewport_generation: 1,
        viewport_anchor_mode: ViewportAnchorMode::Free,
        viewport_timestamp_qpc: time,
        visibility_generation: 1,
        visibility_timestamp_qpc: time,
        render_interval: Duration::from_micros(2083),
        control_interval: Duration::from_micros(2083),
        matrix,
        bounds: WindowBounds { width: 1000, height: 1000, ..Default::default() },
        anchor: Vec2 { x: 500.0, y: 500.0 },
        crosshair_anchor: Vec2 { x: 500.0, y: 500.0 },
        cursor_anchor: None,
        camera_position: Vec3::default(),
        camera_forward: Vec3 { x: 0.0, y: 0.0, z: 1.0 },
        camera_address: 0x1000,
        camera_rotation: Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
        local_position: Vec3::default(),
        ping_ms: None,
        ping_timestamp_qpc: None,
        physical_mouse_down: false,
        physical_events: Arc::from([]),
        capabilities: CombatCapabilities::all(),
        players: Arc::from([player(0x20000, "Survivors", Vec3 { x: 2.0, y: 0.0, z: 10.0 })]),
        target_allowed: Some(super::super::player_role::can_act),
        screen_targets_only: true,
        aim_mouse: None,
    };
    let weapon = Weapon {
        name: "Fixture",
        identity: 1,
        charge: 1,
        captured_at: now,
        origin: Vec3::default(),
        flight: Flight::Hitscan,
        camera_origin_verified: true,
        path_verified: true,
        aiming: true,
        solution: None,
        note: None,
    };
    (aim, frame, weapon)

}

fn decision(frame: &CombatFrame) -> CombatDecision {

    let target = &frame.players[0];
    let point = target.position.unwrap();
    CombatDecision {
        aim: Some(AimDecision {
            key: target.key,
            part: UniversalAimPart::Head,
            current_world_point: point,
            world_point: point,
            screen_point: Vec2 { x: 600.0, y: 500.0 },
            output: UniversalCombatOutputMode::MouseRelative,
        }),
        owner: Some(CombatInputOwner::RelativeMouse),
        ..Default::default()
    }

}

fn motion(sequence: u64, x: i64) -> Option<AimMotion> {

    Some(AimMotion {
        epoch: 1,
        sequence,
        x,
        y: 0,
        pressed: Some(false),
        right_pressed: Some(false),
        pressed_at: None,
    })

}

fn settings() -> ViolenceDistrictAimSettings {

    ViolenceDistrictAimSettings {
        mode: ViolenceDistrictAimMode::Aimbot,
        style: ViolenceDistrictAimStyle::Legit,
        show_prediction: true,
        ..Default::default()
    }

}

#[test]
fn predictor_never_claims_mouse_control_with_a_valid_solution() {

    let now = Instant::now();
    let (mut aim, mut frame, weapon) =
        fixture(now, ViolenceDistrictAimSettings { show_prediction: true, ..Default::default() });
    let mut output = decision(&frame);
    aim.prepare(&mut frame, &mut output, Ok(weapon), motion(0, 0), false, true, now, 1000);
    assert!(output.aim.is_none());
    assert!(output.owner.is_none());
    let view = aim.view(now).unwrap();
    assert!(view.prediction);
    assert!(!view.camera);
    assert!(!view.applied);

}

#[test]
fn worker_solution_is_shared_by_camera_and_marker_without_resolving_again() {

    let now = Instant::now();
    let (mut aim, mut frame, mut weapon) = fixture(now, settings());
    let mut output = decision(&frame);
    aim.prepare(&mut frame, &mut output, Ok(weapon), motion(0, 0), false, true, now, 1000);
    let solved = aim.view(now).unwrap().solution;
    weapon.solution = Some(solved);
    Arc::make_mut(&mut frame.players)[0].root_velocity = Some(Vec3 { x: 10.0, y: 0.0, z: 0.0 });
    let mut output = decision(&frame);
    aim.prepare(&mut frame, &mut output, Ok(weapon), motion(0, 0), false, true, now, 1000);
    assert_eq!(output.aim.unwrap().world_point, solved.aim_point);
    assert_eq!(
        aim.view(now).unwrap().solution.impact_point,
        solved.impact_point
    );
    Arc::make_mut(&mut frame.players)[0].key.generation += 1;
    let mut output = decision(&frame);
    aim.prepare(&mut frame, &mut output, Ok(weapon), motion(0, 0), false, true, now, 1000);
    assert!(output.aim.is_none());
    assert!(aim.view(now).is_none());

}

#[test]
fn manual_handoff_survives_idle_and_a_new_target_generation() {

    let now = Instant::now();
    let (mut aim, mut frame, weapon) = fixture(now, settings());
    for (sequence, x, expected) in [(0, 0, Handoff::Aiming), (2, -2, Handoff::Manual), (2, -2, Handoff::Manual)] {

        let mut output = decision(&frame);
        aim.prepare(&mut frame, &mut output, Ok(weapon), motion(sequence, x), true, true, now, 1000);
        assert_eq!(aim.view(now).unwrap().handoff, expected);
        assert_eq!(output.aim.is_some(), expected == Handoff::Aiming);

    }
    Arc::make_mut(&mut frame.players)[0].key.generation = 2;
    let mut output = decision(&frame);
    aim.prepare(&mut frame, &mut output, Ok(weapon), motion(2, -2), true, true, now, 1000);
    assert_eq!(aim.view(now).unwrap().handoff, Handoff::Manual);
    assert!(output.aim.is_none());
    let mut output = decision(&frame);
    aim.prepare(&mut frame, &mut output, Ok(weapon), motion(4, 1), true, true, now, 1000);
    assert!(output.aim.is_some());

}

#[test]
fn releasing_the_hold_key_keeps_prediction_and_stops_camera_output() {

    let now = Instant::now();
    let (mut aim, mut frame, weapon) = fixture(
        now,
        ViolenceDistrictAimSettings {
            activation: ViolenceDistrictAimActivation::WeaponAimKeybind,
            keybind: 0x58,
            ..settings()
        },
    );
    let mut output = decision(&frame);
    aim.prepare(&mut frame, &mut output, Ok(weapon), motion(0, 0), true, true, now, 1000);
    assert!(output.aim.is_some());
    let mut output = decision(&frame);
    assert!(aim.prepare(
        &mut frame,
        &mut output,
        Ok(weapon),
        motion(2, 3),
        false,
        true,
        now,
        1000
    ));
    assert!(output.aim.is_none());
    assert_eq!(aim.view(now).unwrap().keybind, Some(0x58));
    assert!(aim.view(now).unwrap().prediction);

}

#[test]
fn a_new_raw_input_session_does_not_invent_a_physical_drag() {

    let now = Instant::now();
    let (mut aim, mut frame, weapon) = fixture(now, settings());
    let mut output = decision(&frame);
    aim.prepare(&mut frame, &mut output, Ok(weapon), motion(4, 700), true, true, now, 1000);
    let mut next = motion(6, 0).unwrap();
    next.epoch = 2;
    let mut output = decision(&frame);
    aim.prepare(&mut frame, &mut output, Ok(weapon), Some(next), true, true, now, 1000);
    assert_eq!(aim.view(now).unwrap().handoff, Handoff::Aiming);
    assert!(!frame.aim_mouse.unwrap().moved);

}

#[test]
fn an_unsupported_weapon_is_never_reported_ready_or_hidden_by_no_target() {

    let now = Instant::now();
    let (mut aim, mut frame, _) = fixture(now, settings());
    for aiming in [false, true] {

        Arc::make_mut(aim.local.as_mut().unwrap()).control.weapon_aiming = Some(aiming);
        let mut output = decision(&frame);
        output.drop_reason = Some(crate::games::universal::engine::combat::CombatDropReason::NoTarget);
        aim.prepare(&mut frame, &mut output, Err("Charge unavailable"), motion(0, 0), false, true, now, 1000);
        assert_eq!(aim.state().status, "Unavailable");
        assert_eq!(aim.state().reason.as_deref(), Some("Charge unavailable"));
        assert!(output.aim.is_none());
        assert!(aim.view(now).is_none());

    }

}

#[test]
fn unavailable_data_does_not_end_manual_handoff_while_activation_is_held() {

    let now = Instant::now();
    let (mut aim, mut frame, weapon) = fixture(now, settings());
    for (sequence, x) in [(0, 0), (2, -2)] {

        let mut output = decision(&frame);
        aim.prepare(&mut frame, &mut output, Ok(weapon), motion(sequence, x), true, true, now, 1000);

    }
    for missing in 0..4 {

        let mut output = decision(&frame);
        if missing == 0 {
            output.drop_reason = Some(crate::games::universal::engine::combat::CombatDropReason::NoTarget);
        }
        if missing == 3 {
            output.drop_reason = Some(crate::games::universal::engine::combat::CombatDropReason::InputBlocked);
        }
        aim.prepare(
            &mut frame,
            &mut output,
            if missing == 1 {
                Err("Charge unavailable")
            } else {
                Ok(weapon)
            },
            if missing == 2 { None } else { motion(2, -2) },
            true,
            true,
            now,
            1000,
        );
        assert!(output.aim.is_none());
        assert!(aim.view(now).is_none());
        let mut output = decision(&frame);
        aim.prepare(&mut frame, &mut output, Ok(weapon), motion(2, -2), true, true, now, 1000);
        assert_eq!(aim.view(now).unwrap().handoff, Handoff::Manual);
        assert!(output.aim.is_none());

    }

}

#[test]
fn a_new_weapon_releases_manual_handoff_and_a_charge_update_preserves_it() {

    let now = Instant::now();
    let (mut aim, mut frame, mut weapon) = fixture(now, settings());
    for (sequence, x) in [(0, 0), (2, -2)] {

        let mut output = decision(&frame);
        aim.prepare(&mut frame, &mut output, Ok(weapon), motion(sequence, x), true, true, now, 1000);

    }
    weapon.charge += 1;
    let mut output = decision(&frame);
    aim.prepare(&mut frame, &mut output, Ok(weapon), motion(2, -2), true, true, now, 1000);
    assert_eq!(aim.view(now).unwrap().handoff, Handoff::Manual);
    assert_eq!(
        aim.view(now).unwrap().solution.identity.charge,
        weapon.charge
    );
    weapon.identity += 1;
    let mut output = decision(&frame);
    aim.prepare(&mut frame, &mut output, Ok(weapon), motion(2, -2), true, true, now, 1000);
    assert_eq!(aim.view(now).unwrap().handoff, Handoff::Aiming);

}

#[test]
fn prediction_overlay_disappears_before_drawing_for_stale_or_invalid_targets() {

    use crate::games::game_runtime::GameFrameSource;
    use crate::services::players::{PlayerRosterSnapshot, PlayerRosterStatus};
    use crate::shared::frame::RenderFrame;

    let now = Instant::now();
    let cfg = ViolenceDistrictAimSettings { show_prediction: true, ..Default::default() };
    let (mut aim, mut combat, weapon) = fixture(now, cfg);
    let mut output = decision(&combat);
    aim.prepare(&mut combat, &mut output, Ok(weapon), motion(0, 0), false, true, now, 1000);
    let source = GameFrameSource {
        profile: crate::state::GameProfile::ViolenceDistrict,
        roster_sequence: 1,
        roster: PlayerRosterSnapshot {
            sequence: 1,
            updated_at_ms: 1000,
            status: PlayerRosterStatus::Ready,
            players: combat.players.clone(),
            ..Default::default()
        },
        local_player: aim.local.clone(),
        place_id: None,
        camera_forward: None,
        view_projection: combat.matrix,
        bounds: combat.bounds,
    };
    let blank = || RenderFrame { width: 1000, height: 1000, ..Default::default() };
    let mut frame = blank();
    assert!(aim.render(&mut frame, &source, cfg, now, 1000).is_none());
    assert_eq!(frame.commands.len(), 2);
    for invalid in 0..6 {

        let mut source = source.clone();
        let mut cfg = cfg;
        let player = &mut Arc::make_mut(&mut source.roster.players)[0];
        match invalid {

            0 => player.updated_at_ms = 949,
            1 => player.character_address += 1,
            2 => player.life_state = PlayerLifeState::Downed,
            3 => {
                player.parts.insert("Head".to_string(), Vec3 { x: 100.0, y: 0.0, z: 10.0 });
            }
            4 => cfg.show_prediction = false,
            _ => {
                Arc::make_mut(source.local_player.as_mut().unwrap())
                    .control
                    .weapon_aiming = Some(false)
            }

        }
        let mut frame = blank();
        assert!(aim.render(&mut frame, &source, cfg, now, 1000).is_none());
        assert!(frame.commands.is_empty(), "stale draw for case {invalid}");

    }

}

#[test]
fn unsupported_weapon_and_lost_input_remove_both_marker_and_output() {

    let now = Instant::now();
    let (mut aim, mut frame, weapon) = fixture(now, settings());
    for (available, input_allowed) in [(false, true), (true, false)] {

        let mut output = decision(&frame);
        let observed = if available {
            Ok(weapon)
        } else {
            Err("Current charge is not verified")
        };
        assert!(aim.prepare(
            &mut frame,
            &mut output,
            observed,
            motion(0, 0),
            true,
            input_allowed,
            now,
            1000
        ));
        assert!(output.aim.is_none());
        assert!(output.owner.is_none());
        assert!(aim.view(now).is_none());

    }

}

#[test]
fn aiming_status_requires_a_successful_mouse_receipt() {

    let now = Instant::now();
    let (mut aim, mut frame, weapon) = fixture(now, settings());
    let mut output = decision(&frame);
    aim.prepare(&mut frame, &mut output, Ok(weapon), motion(0, 0), true, true, now, 1000);
    assert_ne!(aim.state().status, "Aiming");
    aim.dispatched(&DispatchReceipt {
        owner: Some(CombatInputOwner::RelativeMouse),
        ..Default::default()
    });
    assert!(!aim.view(now).unwrap().applied);
    aim.dispatched(&DispatchReceipt {
        owner: Some(CombatInputOwner::RelativeMouse),
        applied: true,
        ..Default::default()
    });
    assert_eq!(aim.state().status, "Aiming");
    assert!(aim.view(now).unwrap().applied);

}

#[test]
fn omitted_idle_action_flags_allow_aim_and_active_flags_stop_it() {

    let now = Instant::now();
    let (mut aim, mut frame, weapon) = fixture(now, settings());
    let local = Arc::make_mut(aim.local.as_mut().unwrap());
    local.control.stunned = None;
    local.control.immobile = None;
    local.control.carrying = None;
    let mut output = decision(&frame);
    aim.prepare(&mut frame, &mut output, Ok(weapon), motion(0, 0), true, true, now, 1000);
    assert!(output.aim.is_some());
    assert!(aim.view(now).is_some());

    for blocked in 0..3 {

        let local = Arc::make_mut(aim.local.as_mut().unwrap());
        local.control.stunned = (blocked == 0).then_some(true);
        local.control.immobile = (blocked == 1).then_some(true);
        local.control.carrying = (blocked == 2).then_some(true);
        let mut output = decision(&frame);
        aim.prepare(&mut frame, &mut output, Ok(weapon), motion(0, 0), true, true, now, 1000);
        assert!(output.aim.is_none());
        assert!(aim.view(now).is_none());

    }

}
