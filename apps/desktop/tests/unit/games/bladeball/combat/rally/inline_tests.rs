use super::*;

fn ball(target: &str, pass_generation: u64, velocity_x: f32) -> BallTelemetryDto {

    BallTelemetryDto {
        ball_id: Some("ball@1".to_string()),
        target: Some(target.to_string()),
        local_player: Some("local".to_string()),
        real_ball: true,
        local_target: target == "local",
        local_alive: true,
        snapshot_consistent: true,
        position: Some(Vec3 { x: pass_generation as f32, ..Vec3::default() }),
        observed_ball_velocity: Some(Vec3 { x: velocity_x, ..Vec3::default() }),
        closing_speed: (target == "local").then_some(velocity_x.abs()),
        approach_dot: (target == "local").then_some(1.0),
        pass_phase: if target == "local" { "armed" } else { "tracking" }.to_string(),
        pass_generation,
        ..Default::default()
    }

}

#[test]
fn current_contact_keeps_its_primary_permit() {

    let now = Instant::now();
    let mut tracker = RallyTracker::default();
    let mut contact = ball("local", 704, 172.29112);
    contact.distance = Some(1.0115982);
    contact.closing_speed = Some(0.0);
    contact.approach_dot = Some(-0.71955055);
    contact.time_to_impact_ms = Some(0.0);
    contact.stationary_fallback = true;
    contact.swept_contact = true;
    assert!(tracker.observe(&contact, now).primary_token().is_none());
    contact.would_fire = true;
    assert!(tracker.observe(&contact, now).primary_token().is_none());
    contact.current_contact = true;
    assert!(tracker.observe(&contact, now).primary_token().is_some());
    contact.current_contact = false;
    assert!(tracker.observe(&contact, now).primary_token().is_none());

}

#[test]
fn outbound_phase_needs_an_accepted_physical_return() {

    for case in 0..8 {

        let mut incoming = ball("local", 54, -218.30956);
        incoming.pass_phase = "outbound_proof".into();
        incoming.would_fire = true;
        incoming.return_confirmed = true;
        incoming.reported_velocity_valid = true;
        incoming.relative_position = Some(Vec3 { x: 28.866638, ..Vec3::default() });
        incoming.player_velocity = Some(Vec3::default());
        match case {

            1 => incoming.would_fire = false,
            2 => incoming.return_confirmed = false,
            3 => {
                incoming.observed_ball_velocity = Some(Vec3 {
                    x: 218.30956,
                    ..Vec3::default()
                })
            }
            4 => incoming.observed_ball_velocity = None,
            5 => incoming.snapshot_consistent = false,
            6 => incoming.local_target = false,
            7 => incoming.reported_velocity_valid = false,
            _ => {}

        }
        let mut tracker = RallyTracker::default();
        assert_eq!(
            tracker
                .observe(&incoming, Instant::now())
                .primary_token()
                .is_some(),
            matches!(case, 0 | 2),
            "case {case}"
        );

    }

}

#[test]
fn curve_and_late_labels_keep_the_same_primary_token() {

    let now = Instant::now();
    let mut tracker = RallyTracker::default();
    let mut incoming = ball("local", 1, 100.0);
    let first = tracker.observe(&incoming, now).primary_token().unwrap();
    incoming.observed_ball_velocity = Some(Vec3 { y: 100.0, ..Vec3::default() });
    assert_eq!(
        tracker.observe(&incoming, now).primary_token(),
        Some(first.clone())
    );
    incoming.local_target = false;
    incoming.target = Some("other".to_string());
    assert!(tracker.observe(&incoming, now).primary_token().is_none());
    incoming.local_target = true;
    incoming.target = Some("local".to_string());
    assert_eq!(tracker.observe(&incoming, now).primary_token(), Some(first));

}

#[test]
fn proven_predictive_return_does_not_wait_for_target_label() {

    let now = Instant::now();
    let mut tracker = RallyTracker::default();
    let mut incoming = ball("other", 1, 100.0);
    incoming.closing_speed = Some(100.0);
    assert!(tracker.observe(&incoming, now).primary_token().is_none());
    incoming.predictive_return = true;
    incoming.would_fire = true;
    let first = tracker.observe(&incoming, now).primary_token();
    assert!(first.is_some());
    incoming.local_target = true;
    incoming.target = Some("local".to_string());
    assert_eq!(tracker.observe(&incoming, now).primary_token(), first);

}

#[test]
fn inconsistent_snapshot_cannot_expose_a_primary_token() {

    let now = Instant::now();
    let mut tracker = RallyTracker::default();
    let mut incoming = ball("local", 1, 100.0);
    assert!(tracker.observe(&incoming, now).primary_token().is_some());
    incoming.snapshot_consistent = false;
    assert!(tracker.observe(&incoming, now).primary_token().is_none());

}

#[test]
fn tracks_other_player_exchanges_before_the_local_threat() {

    let now = Instant::now();
    let mut tracker = RallyTracker::default();
    let first = tracker.observe(&ball("a", 1, 100.0), now);
    let second = tracker.observe(&ball("b", 2, -100.0), now);
    let local = tracker.observe(&ball("local", 3, 100.0), now);

    assert!(second.exchange_id > first.exchange_id);
    assert!(local.exchange_id > second.exchange_id);
    assert!(local.threat_id.is_some());

}

#[test]
fn duplicate_observations_do_not_increase_revision_or_exchange() {

    let now = Instant::now();
    let mut tracker = RallyTracker::default();
    let source = ball("a", 1, 100.0);
    let first = tracker.observe(&source, now);
    let second = tracker.observe(&source, now);

    assert_eq!(second.observation_revision, first.observation_revision);
    assert_eq!(second.exchange_id, first.exchange_id);
    assert_eq!(second.reason, "duplicate_observation");

}

#[test]
fn a_late_label_merges_without_manufacturing_an_exchange() {

    let now = Instant::now();
    let mut tracker = RallyTracker::default();
    let first = tracker.observe(&ball("a", 1, 100.0), now);
    let mut late = ball("b", 1, 100.0);
    late.position = Some(Vec3 { x: 1.01, ..Vec3::default() });
    let merged = tracker.observe(&late, now);

    assert_eq!(merged.exchange_id, first.exchange_id);
    assert_eq!(merged.reason, "late_label_merged");

}

#[test]
fn fresh_other_target_never_creates_a_local_threat() {

    let mut tracker = RallyTracker::default();
    let snapshot = tracker.observe(&ball("other", 1, 100.0), Instant::now());

    assert_eq!(snapshot.threat_id, None);
    assert_eq!(snapshot.reason, "watching_other_target");

}

#[test]
fn respawn_changes_character_identity() {

    let now = Instant::now();
    let mut tracker = RallyTracker::default();
    let alive = tracker.observe(&ball("a", 1, 100.0), now);
    let mut dead_ball = ball("a", 1, 100.0);
    dead_ball.local_alive = false;
    tracker.observe(&dead_ball, now);
    let respawned = tracker.observe(&ball("a", 1, 100.0), now);

    assert!(respawned.character_epoch > alive.character_epoch);

}
