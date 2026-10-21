use super::*;

#[test]
fn timing_controls_change_input_lead_and_prediction_off_really_removes_ping() {

    let mut settings = ViolenceDistrictCombatSettings::default();
    settings.prediction = false;
    settings.parry_mode = ViolenceDistrictParryMode::Legit;
    assert_eq!(input_lead(settings, Some(80.0)), 13.0);
    settings.parry_mode = ViolenceDistrictParryMode::Normal;
    assert_eq!(input_lead(settings, Some(80.0)), 26.0);
    settings.parry_mode = ViolenceDistrictParryMode::Aggressive;
    assert_eq!(input_lead(settings, Some(80.0)), 43.0);
    settings.prediction = true;
    settings.prediction_strength = 50.0;
    assert_eq!(input_lead(settings, Some(80.0)), 63.0);
    assert_eq!(input_lead(settings, Some(f32::NAN)), 43.0);

}

#[test]
fn parry_requires_known_active_survivor_state() {

    let now_ms = 1_000;
    for life_state in [
        PlayerLifeState::Alive,
        PlayerLifeState::Injured,
        PlayerLifeState::Downed,
        PlayerLifeState::Carried,
        PlayerLifeState::Hooked,
        PlayerLifeState::Unknown,
    ] {

        let local = PlayerSnapshot {
            life_state,
            state_updated_at_ms: now_ms,
            ..Default::default()
        };
        assert_eq!(
            local_state_fresh(&local, now_ms),
            matches!(
                life_state,
                PlayerLifeState::Alive | PlayerLifeState::Injured
            )
        );

    }
    for state_updated_at_ms in [0, 899, 1_001] {

        let local = PlayerSnapshot {
            life_state: PlayerLifeState::Alive,
            state_updated_at_ms,
            updated_at_ms: now_ms,
            ..Default::default()
        };
        assert!(!local_state_fresh(&local, now_ms));

    }

}

#[test]
fn parry_output_is_always_right_mouse_and_not_the_activation_key() {

    let mut settings = ViolenceDistrictCombatSettings::default();
    settings.parry_key = 0x46;
    let (key, release_ms) = parry_press();
    assert_eq!(key, 0x02);
    assert_ne!(key, settings.parry_key);
    assert_eq!(release_ms, __parry_key_hold_ms);

}
