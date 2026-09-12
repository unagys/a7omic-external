use std::time::{Duration, Instant};

use super::*;

#[test]
fn hidden_time_is_not_counted_as_a_visible_frame_stall() {
    let metrics = RuntimeMetrics::for_tests(false, 16);
    let start = Instant::now();
    metrics.record_present(1, start);
    metrics.record_present(2, start + Duration::from_millis(2));
    metrics.pause_present();
    assert_eq!(
        metrics
            .snapshot(500.0, 0, 0, "free", 0, None, 0, None, None)
            .present_fps,
        0.0
    );
    metrics.record_present(3, start + Duration::from_secs(10));
    metrics.record_present(4, start + Duration::from_millis(10_002));
    let resumed = metrics.snapshot(500.0, 0, 0, "free", 0, None, 0, None, None);
    assert_eq!(resumed.present_fps, 500.0);
    assert_eq!(resumed.present_interval.p95_us, 2_000);
}

#[test]
fn performance_snapshot_reports_present_percentiles_and_deadline_misses() {
    let metrics = RuntimeMetrics::for_tests(false, 16);
    let frame = RenderFrame {
        world_scene: Some(crate::shared::frame::WorldScene {
            generation: 1,
            view_projection: crate::shared::shared_math::Mat4::default(),
            depth_meshes: std::sync::Arc::from([crate::shared::frame::DepthMesh {
                vertices: std::sync::Arc::from([
                    crate::shared::shared_math::Vec3::default(),
                    crate::shared::shared_math::Vec3::default(),
                    crate::shared::shared_math::Vec3::default(),
                ]),
                indices: std::sync::Arc::from([0, 1, 2]),
                model: crate::shared::shared_math::Mat4::default(),
            }]),
            batches: std::sync::Arc::from([crate::shared::frame::WorldMeshBatch {
                key: 1,
                vertices: std::sync::Arc::from([]),
                indices: std::sync::Arc::from([]),
                instances: std::sync::Arc::from([crate::shared::frame::WorldMeshInstance {
                    model: crate::shared::shared_math::Mat4::default(),
                    fill_color: [0; 4],
                    outline_color: [0; 4],
                }]),
            }]),
        }),
        ..Default::default()
    };
    metrics.record_frame(&frame);
    let start = Instant::now();
    for frame in 0..6 {
        metrics.record_present(frame, start + Duration::from_millis(frame * 2));
    }
    metrics.record_present(6, start + Duration::from_millis(20));
    metrics.record_lane(
        RuntimeLane::Control,
        Duration::from_millis(3),
        Duration::from_millis(2),
    );

    let snapshot = metrics.snapshot(479.0, 7, 10, "captured", 42, Some(1), 84, Some(2), Some(1));

    assert_eq!(snapshot.present_interval.p50_us, 2_000);
    assert_eq!(snapshot.present_interval.p95_us, 10_000);
    assert_eq!(snapshot.present_fps, 300.0);
    assert_eq!(snapshot.control.deadline_misses, 1);
    assert_eq!(snapshot.dropped_frames, 7);
    assert_eq!(snapshot.coalesced_events, 10);
    assert_eq!(snapshot.viewport_generation, 42);
    assert_eq!(snapshot.world_generation, 84);
    assert_eq!(snapshot.output_intent_age_ms, Some(1));
    assert!(snapshot.frame_world_scene);
    assert!(!snapshot.frame_world_drawn);
    assert_eq!(snapshot.frame_world_depth_meshes, 1);
    assert_eq!(snapshot.frame_world_depth_triangles, 1);
    assert_eq!(snapshot.frame_world_batches, 1);
    assert_eq!(snapshot.frame_world_instances, 1);
    assert!(!snapshot.world_renderer_ready);
    assert_eq!(snapshot.world_renderer_error, None);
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
            v2_drop_reason: Some(
                crate::games::universal::engine::CombatDropReason::VisibilityStale,
            ),
        }),
        combat_v2_drop_reason: Some(
            crate::games::universal::engine::CombatDropReason::VisibilityStale,
        ),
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
