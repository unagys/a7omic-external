use std::time::{Duration, Instant};

use super::*;

#[test]
fn maintenance_above_the_display_budget_counts_as_a_deadline_miss() {

    let metrics = RuntimeMetrics::for_tests(false, 16);
    let cadence = RuntimeCadence::for_refresh_hz(480.0);
    record_maintenance(&metrics, Instant::now() - Duration::from_millis(3), cadence);

    let snapshot = metrics.snapshot(480.0, 0, 0, "captured", 0, None, 0, None, None);
    assert_eq!(snapshot.maintenance.deadline_misses, 1);
    assert!(snapshot.maintenance.p95_us >= 3_000);

}

#[test]
fn performance_snapshot_reports_present_percentiles_and_deadline_misses() {

    let metrics = RuntimeMetrics::for_tests(false, 16);
    let start = Instant::now();
    for frame in 0..6 {
        metrics.record_present(frame, start + Duration::from_millis(frame * 2), Duration::from_micros(2083));
    }
    metrics.record_lane(RuntimeLane::Control, Duration::from_millis(3), Duration::from_millis(2));

    let snapshot = metrics.snapshot(479.0, 7, 10, "captured", 42, Some(1), 84, Some(2), Some(1));

    assert_eq!(snapshot.present_interval.p95_us, 2_000);
    assert_eq!(snapshot.present_fps, 500.0);
    assert_eq!(snapshot.control.deadline_misses, 1);
    assert_eq!(snapshot.dropped_frames, 7);
    assert_eq!(snapshot.coalesced_events, 10);
    assert_eq!(snapshot.viewport_generation, 42);
    assert_eq!(snapshot.world_generation, 84);
    assert_eq!(snapshot.output_intent_age_ms, Some(1));

}

#[test]
fn present_rate_counts_elapsed_time_including_a_long_stall() {

    let metrics = RuntimeMetrics::for_tests(false, 16);
    let start = Instant::now();
    for (generation, millis) in [0, 2, 4, 6, 8, 28].into_iter().enumerate() {
        metrics.record_present(generation as u64, start + Duration::from_millis(millis), Duration::from_micros(2083));
    }
    let snapshot = metrics.snapshot(480.0, 9, 12, "captured", 0, None, 0, None, None);
    assert_eq!(snapshot.present_interval.p50_us, 2_000);
    assert!((snapshot.present_fps - 178.571_43).abs() < 0.001);
    assert_eq!(snapshot.presented_frames, 6);
    assert_eq!(snapshot.dropped_frames, 9);
    assert_eq!(snapshot.coalesced_events, 12);
    assert_eq!(snapshot.present_interval.deadline_misses, 1);
    metrics.pause_present();
    assert_eq!(metrics.present_fps(), 0.0);
    let paused = metrics.snapshot(480.0, 9, 12, "captured", 0, None, 0, None, None);
    assert_eq!(paused.present_interval.samples, 0);

}

#[test]
fn trace_ring_keeps_only_the_latest_bounded_events() {

    let metrics = RuntimeMetrics::for_tests(true, 3);
    for sequence in 0..5 {
        metrics.record_trace("control", sequence, sequence * 10, 0);
    }

    let trace = metrics.trace_snapshot();

    assert_eq!(trace.len(), 3);
    assert_eq!(trace[0].generation, 2);
    assert_eq!(trace[2].generation, 4);

}

#[test]
fn trace_runtime_state_excludes_player_identity() {

    let metrics = RuntimeMetrics::for_tests(true, 3);
    let mut world_snapshot = UniversalStateDto::default().world_snapshot;
    world_snapshot.generation = 9;
    world_snapshot.age_ms = 2;
    let universal = UniversalStateDto {
        viewport_generation: 7,
        viewport_age_ms: Some(1),
        world_snapshot,
        aimbot_target: Some("private-player-name".to_string()),
        aimbot_target_bone: Some(crate::settings::UniversalAimPart::Head),
        aimbot_screen_distance: Some(4.5),
        combat_v2_shadow: Some(crate::games::universal::engine::CombatShadowDiffDto {
            frame_id: 11,
            aimbot: crate::games::universal::engine::CombatShadowReason::TargetMismatch,
            trigger: crate::games::universal::engine::CombatShadowReason::Match,
            silent: crate::games::universal::engine::CombatShadowReason::V2Dropped,
            v2_drop_reason: Some(crate::games::universal::engine::CombatDropReason::VisibilityStale),
        }),
        combat_v2_drop_reason: Some(crate::games::universal::engine::CombatDropReason::VisibilityStale),
        ..Default::default()
    };

    metrics.record_runtime_state(&universal, 2, 3);
    let trace = metrics.trace_snapshot();
    let encoded = serde_json::to_string(&trace).unwrap();

    assert_eq!(trace[0].world_generation, 9);
    assert_eq!(trace[0].target_bone.as_deref(), Some("Head"));
    assert_eq!(
        trace[0].shadow_aimbot,
        Some(crate::games::universal::engine::CombatShadowReason::TargetMismatch)
    );
    assert_eq!(
        trace[0].combat_v2_drop_reason,
        Some(crate::games::universal::engine::CombatDropReason::VisibilityStale)
    );
    assert!(!encoded.contains("private-player-name"));

}
