use super::*;

fn id(generation: u64) -> TargetId {

    TargetId {
        key: PlayerKey { player_address: generation as usize, generation },
        bone: UniversalAimPart::Head,
    }

}

#[test]
fn legacy_challenger_keeps_the_frozen_rollback_contract() {

    let now = Instant::now();
    let mut challenge = None;
    assert!(!challenge_ready(&mut challenge, id(1), now));
    assert!(challenge_ready(
        &mut challenge,
        id(1),
        now + Duration::from_millis(2)
    ));

    let mut challenge = None;
    assert!(!challenge_ready(&mut challenge, id(2), now));
    assert!(challenge_ready(
        &mut challenge,
        id(2),
        now + Duration::from_millis(8)
    ));

}

#[test]
fn air_state_uses_split_threshold_and_exit_hold() {

    let now = Instant::now();
    let key = PlayerKey { player_address: 1, generation: 1 };
    let mut state = AirState::default();
    assert!(state.update(key, 6.1, now));
    assert!(state.update(key, 2.9, now));
    assert!(state.update(key, 2.9, now + Duration::from_millis(29)));
    assert!(!state.update(key, 2.9, now + Duration::from_millis(30)));
    assert!(!state.update(key, 5.0, now + Duration::from_millis(31)));

}

#[test]
fn character_generation_resets_air_state() {

    let now = Instant::now();
    let mut state = AirState::default();
    assert!(state.update(
        PlayerKey {
            player_address: 1,
            generation: 1,
        },
        7.0,
        now
    ));
    assert!(!state.update(
        PlayerKey {
            player_address: 1,
            generation: 2,
        },
        0.0,
        now
    ));

}
