use super::*;

fn update(
    control: &mut Control,
    epoch: u64,
    mode: ViolenceDistrictAimMode,
    style: ViolenceDistrictAimStyle,
    x: f32,
) -> Output {

    control.update(
        epoch,
        PlayerKey { player_address: 0x10000, generation: 1 },
        mode,
        style,
        Vec2 { x: 40.0, y: 0.0 },
        Motion { delta: Vec2 { x, y: 0.0 } },
    )

}

#[test]
fn manual_handoff_survives_idle_and_target_movement_until_toward_input() {

    let mut control = Control::default();
    let mode = ViolenceDistrictAimMode::Aimbot;
    let style = ViolenceDistrictAimStyle::Legit;
    assert_eq!(
        update(&mut control, 1, mode, style, -1.0).handoff,
        Handoff::Manual
    );
    assert_eq!(
        update(&mut control, 1, mode, style, 0.0).handoff,
        Handoff::Manual
    );
    let moved = control.update(
        1,
        PlayerKey { player_address: 0x20000, generation: 2 },
        mode,
        style,
        Vec2 { x: -25.0, y: 20.0 },
        Motion { delta: Vec2::default() },
    );
    assert!(moved.target_changed);
    assert_eq!(moved.handoff, Handoff::Manual);
    assert_eq!(
        update(&mut control, 1, mode, style, 2.0).handoff,
        Handoff::Aiming
    );

}

#[test]
fn a_new_activation_releases_manual_handoff() {

    let mut control = Control::default();
    let mode = ViolenceDistrictAimMode::Aimbot;
    let style = ViolenceDistrictAimStyle::Legit;
    assert_eq!(
        update(&mut control, 1, mode, style, -2.0).handoff,
        Handoff::Manual
    );
    assert_eq!(
        update(&mut control, 2, mode, style, 0.0).handoff,
        Handoff::Aiming
    );

}

#[test]
fn only_blatant_aimbot_keeps_control_against_physical_movement() {

    let mut control = Control::default();
    assert_eq!(
        update(
            &mut control,
            1,
            ViolenceDistrictAimMode::Aimbot,
            ViolenceDistrictAimStyle::Blatant,
            -4.0
        )
        .handoff,
        Handoff::Aiming
    );
    assert_eq!(
        update(
            &mut control,
            2,
            ViolenceDistrictAimMode::Assist,
            ViolenceDistrictAimStyle::Blatant,
            -4.0
        )
        .handoff,
        Handoff::Manual
    );

}

#[test]
fn assist_is_bounded_by_current_physical_motion_and_does_not_start_on_idle() {

    let mut control = Control::default();
    let mode = ViolenceDistrictAimMode::Assist;
    let style = ViolenceDistrictAimStyle::Legit;
    assert_eq!(
        update(&mut control, 1, mode, style, 0.0).handoff,
        Handoff::Waiting
    );
    let result = update(&mut control, 1, mode, style, 10.0);
    assert_eq!(result.handoff, Handoff::Assisting);
    assert_eq!(result.counts, Some(4.0));
    assert_eq!(update(&mut control, 1, mode, style, 0.0).counts, Some(0.0));

}

#[test]
fn slow_toward_input_accumulates_sub_counts_without_moving_during_idle() {

    let mut control = Control::default();
    let mut counts = 0.0;
    for _ in 0..10 {

        counts += update(&mut control, 1, ViolenceDistrictAimMode::Assist, ViolenceDistrictAimStyle::Legit, 1.0)
            .counts
            .unwrap();
        assert_eq!(
            update(
                &mut control,
                1,
                ViolenceDistrictAimMode::Assist,
                ViolenceDistrictAimStyle::Legit,
                0.0
            )
            .counts,
            Some(0.0)
        );

    }
    assert!((3.0..=4.0).contains(&counts));

}
