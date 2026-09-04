use super::*;

#[test]
fn changing_the_killer_rejects_the_previous_observation() {
    let observer = ParryObserver {
        mailbox: Arc::new(AnimationMailbox::default()),
        running: Arc::new(AtomicBool::new(false)),
        thread: None,
    };
    let player = PlayerKey {
        player_address: 0x8000,
        generation: 1,
    };
    assert!(observer.refresh(player, 0x1000).is_none());
    observer.mailbox.result.publish(Some(AnimationObservation {
        player,
        character: 0x1000,
        animation: AttackAnimation {
            id: 91,
            playing: true,
            time_position: 0.4,
            speed: 1.0,
            started_generation: 7,
        },
        contact_time: None,
        observed_at: Instant::now(),
        read_span: Duration::ZERO,
    }));
    assert!(observer.refresh(player, 0x2000).is_none());
}

#[test]
fn recorded_swings_are_recognized_without_classifying_idle_lunge_hold_or_run_as_attacks() {
    let track = AnimationSample {
        address: 0x1000,
        node: 0x2000,
        animation: 0x3000,
        id: 139369275981139,
        playing: true,
        looped: false,
        time_position: 0.020833336,
        speed: 1.0,
        named_attack: false,
    };
    let player = PlayerKey {
        player_address: 0x4000,
        generation: 1,
    };
    let mut states = HashMap::new();
    let mut generation = 0;
    for profile in __ATTACKS {
        let observed = sample_tracks(
            &[AnimationSample {
                id: profile.id,
                ..track
            }],
            &mut states,
            &mut generation,
            player,
            0x5000,
            Instant::now(),
        )
        .expect("every recorded direct attack must be recognized at its first sample");
        assert_eq!(observed.animation.id, profile.id);
        assert_eq!(observed.contact_time, None);
    }
    for id in __NON_ATTACKS {
        assert!(
            sample_tracks(
                &[AnimationSample { id: *id, ..track }],
                &mut states,
                &mut generation,
                player,
                0x5000,
                Instant::now()
            )
            .is_none()
        );
    }
}

#[test]
fn unknown_non_looped_tracks_are_not_attacks() {
    let track = AnimationSample {
        address: 0x1000,
        node: 0x2000,
        animation: 0x3000,
        id: 112166042383605,
        playing: true,
        looped: false,
        time_position: 0.01,
        speed: 1.0,
        named_attack: false,
    };
    let mut states = HashMap::new();
    let mut generation = 0;
    let player = PlayerKey {
        player_address: 0x4000,
        generation: 1,
    };
    assert!(
        sample_tracks(
            &[track],
            &mut states,
            &mut generation,
            player,
            0x5000,
            Instant::now()
        )
        .is_none()
    );
    assert!(
        sample_tracks(
            &[AnimationSample {
                time_position: 0.42,
                ..track
            }],
            &mut states,
            &mut generation,
            player,
            0x5000,
            Instant::now()
        )
        .is_none()
    );
}

#[test]
fn recorded_clock_advance_can_identify_a_swing_without_inventing_the_raw_flag() {
    let mut track = AnimationSample {
        address: 0x1000,
        node: 0x2000,
        animation: 0x3000,
        id: 139369275981139,
        playing: false,
        looped: false,
        time_position: 0.020833336,
        speed: 1.0,
        named_attack: false,
    };
    let player = PlayerKey {
        player_address: 0x4000,
        generation: 1,
    };
    let mut states = HashMap::new();
    let mut generation = 0;
    let start = Instant::now();
    assert!(
        sample_tracks(
            &[track],
            &mut states,
            &mut generation,
            player,
            0x5000,
            start
        )
        .is_none()
    );
    track.time_position = 0.054166667;
    let observed = sample_tracks(
        &[track],
        &mut states,
        &mut generation,
        player,
        0x5000,
        start + Duration::from_millis(31),
    )
    .unwrap();
    assert!(!track.playing);
    assert!(observed.animation.playing);
    assert_eq!(observed.contact_time, None);
    for elapsed in [32, 36, 40] {
        let repeated = sample_tracks(
            &[track],
            &mut states,
            &mut generation,
            player,
            0x5000,
            start + Duration::from_millis(elapsed),
        )
        .unwrap();
        assert_eq!(
            repeated.animation.started_generation,
            observed.animation.started_generation
        );
    }
    assert!(
        sample_tracks(
            &[track],
            &mut states,
            &mut generation,
            player,
            0x5000,
            start + Duration::from_millis(82)
        )
        .is_none()
    );
    track.time_position = 0.06666667;
    let resumed = sample_tracks(
        &[track],
        &mut states,
        &mut generation,
        player,
        0x5000,
        start + Duration::from_millis(85),
    )
    .unwrap();
    assert_eq!(
        resumed.animation.started_generation,
        observed.animation.started_generation
    );
}

#[test]
fn exact_attack_named_candidates_still_exclude_recorded_idle_and_hold_assets() {
    let track = AnimationSample {
        address: 0x1000,
        node: 0x2000,
        animation: 0x3000,
        id: 12345,
        playing: true,
        looped: false,
        time_position: 0.02,
        speed: 1.0,
        named_attack: true,
    };
    let player = PlayerKey {
        player_address: 0x4000,
        generation: 1,
    };
    let mut states = HashMap::new();
    let mut generation = 0;
    assert!(
        sample_tracks(
            &[track],
            &mut states,
            &mut generation,
            player,
            0x5000,
            Instant::now()
        )
        .is_some()
    );
    for id in __NON_ATTACKS {
        assert!(
            sample_tracks(
                &[AnimationSample { id: *id, ..track }],
                &mut states,
                &mut generation,
                player,
                0x5000,
                Instant::now()
            )
            .is_none()
        );
    }
}

#[test]
fn a_stale_read_gap_rearms_the_same_attack_track_with_a_new_generation() {

    let track = AnimationSample {
        address: 0x1000,
        node: 0x2000,
        animation: 0x3000,
        id: 139369275981139,
        playing: true,
        looped: false,
        time_position: 0.02,
        speed: 1.0,
        named_attack: false,
    };
    let player = PlayerKey {
        player_address: 0x4000,
        generation: 1,
    };
    let mut states = HashMap::new();
    let mut generation = 0;
    let start = Instant::now();
    let first = sample_tracks(
        &[track],
        &mut states,
        &mut generation,
        player,
        0x5000,
        start,
    )
    .expect("the first sample must start the attack track");

    // the worker clears this state after a failed or over-age read.
    states.clear();
    let resumed = sample_tracks(
        &[AnimationSample {
            time_position: 0.08,
            ..track
        }],
        &mut states,
        &mut generation,
        player,
        0x5000,
        start + Duration::from_millis(30),
    )
    .expect("the same attack must re-arm after stale state is cleared");
    assert!(resumed.animation.started_generation > first.animation.started_generation);
}

#[test]
fn parry_sample_age_includes_the_read_span_and_rejects_future_times() {
    let now = Instant::now();
    let mut observation = AnimationObservation {
        player: PlayerKey {
            player_address: 0x4000,
            generation: 1,
        },
        character: 0x5000,
        animation: AttackAnimation {
            id: 1,
            playing: true,
            time_position: 0.02,
            speed: 1.0,
            started_generation: 1,
        },
        contact_time: None,
        observed_at: now,
        read_span: Duration::from_millis(40),
    };
    assert!(observation.fresh(now + Duration::from_millis(10)));
    assert!(!observation.fresh(now + Duration::from_millis(10) + Duration::from_micros(1)));
    assert!(!observation.fresh(now - Duration::from_micros(1)));
    observation.read_span = __CLOCK_AGE + Duration::from_micros(1);
    assert!(!observation.fresh(now));
    observation.read_span = Duration::MAX;
    assert!(!observation.fresh(now + Duration::from_micros(1)));
}
