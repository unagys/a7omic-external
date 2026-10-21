use super::*;
use crate::services::world::WorldSnapshot;

fn identity() -> Mat4 {

    Mat4 {
        data: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
    }

}

fn geometry(vertices: &[Vec3], indices: &[u32]) -> Arc<[DepthMesh]> {

    Arc::from([DepthMesh {
        vertices: Arc::from(vertices),
        indices: Arc::from(indices),
        model: identity(),
    }])

}

fn floor() -> Arc<[DepthMesh]> {

    geometry(
        &[
            Vec3 { x: -20.0, y: 0.0, z: -20.0 },
            Vec3 { x: 20.0, y: 0.0, z: -20.0 },
            Vec3 { x: 20.0, y: 0.0, z: 20.0 },
            Vec3 { x: -20.0, y: 0.0, z: 20.0 },
        ],
        &[0, 1, 2, 0, 2, 3],
    )

}

fn sample() -> Sample {

    Sample {
        identity: Identity {
            phase: Phase::Flight { projectile: 1, generation: 2, lifecycle_source: 10 },
            owner_character: 3,
            owner_generation: 1,
            mode_source: 4,
            mode_value: 5,
        },
        subtype: super::super::mechanic_observer::Killer::Cure,
        subtype_source: 11,
        subtype_captured_at_ms: 1_000,
        phase_captured_at_ms: 1_000,
        owner_captured_at_ms: 1_000,
        mode_captured_at_ms: 1_000,
        origin: Vec3 { x: 0.0, y: 10.0, z: 0.0 },
        origin_source: 6,
        velocity: Vec3 { x: 2.0, y: 0.0, z: 0.0 },
        velocity_source: 7,
        acceleration: Vec3 { x: 0.0, y: -10.0, z: 0.0 },
        model_source: 8,
        flight_limit_seconds: 4.0,
        flight_limit_source: 9,
        captured_at_ms: 1_000,
    }

}

fn world() -> WorldSnapshot {

    WorldSnapshot { sequence: 1, updated_at_ms: 1_000, ..Default::default() }

}

fn request(sample: Sample, radius: Option<f32>) -> PredictionRequest {

    let captured_at_ms = sample.captured_at_ms;
    PredictionRequest {
        sample,
        effect: radius.map(|radius| EffectArea { radius, source: 11, captured_at_ms }),
    }

}

fn geometry_input(depth: &[DepthMesh], world: &WorldSnapshot) -> GeometryInput {

    GeometryInput {
        depth: Arc::from(depth),
        world: world.clone(),
        provenance: GeometryProvenance {
            kind: GeometryKind::VisualEstimate,
            depth_generation: 1,
            depth_captured_at_ms: 1_000,
            world_sequence: world.sequence,
            world_captured_at_ms: world.updated_at_ms,
        },
    }

}

fn predict_sample(
    sample: &Sample,
    depth: &[DepthMesh],
    world: &WorldSnapshot,
    now_ms: u64,
) -> Result<Prediction, Unavailable> {

    predict(&request(sample.clone(), Some(4.0)), &geometry_input(depth, world), now_ms)

}

#[test]
fn predicts_from_observed_launch_to_exact_geometry() {

    let result = predict_sample(&sample(), &floor(), &world(), 1_050).expect("landing");

    assert!((result.impact.point.y - 0.0).abs() < 0.001);
    assert!((result.impact.seconds - 2.0_f32.sqrt()).abs() < 0.000_001);
    assert_eq!(result.effect.expect("effect radius").radius, 4.0);
    assert!(result.path.len() > 2);
    assert_eq!(result.path.last(), Some(&result.impact.point));

}

#[test]
fn accepts_floor_root_at_horizon_with_non_axis_scaled_faces() {

    let depth = geometry(
        &[
            Vec3 { x: -17.3, y: 0.0, z: -11.2 },
            Vec3 { x: 18.7, y: 0.0, z: -8.4 },
            Vec3 { x: 16.2, y: 0.0, z: 13.9 },
            Vec3 { x: -12.6, y: 0.0, z: 15.4 },
        ],
        &[0, 1, 2, 0, 2, 3],
    );
    let result = predict_sample(&sample(), &depth, &world(), 1_050).expect("floor horizon impact");

    assert!((result.impact.seconds - 2.0_f32.sqrt()).abs() < 0.000_001);
    assert!((result.impact.point.y - 0.0).abs() < 0.000_001);

}

#[test]
fn finds_upward_ceiling_crossing_before_apex() {

    let ceiling = geometry(
        &[
            Vec3 { x: 0.5, y: 4.0, z: -1.0 },
            Vec3 { x: 1.5, y: 4.0, z: -1.0 },
            Vec3 { x: 1.5, y: 4.0, z: 1.0 },
            Vec3 { x: 0.5, y: 4.0, z: 1.0 },
        ],
        &[0, 1, 2, 0, 2, 3],
    );
    let mut value = sample();
    value.origin = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
    value.velocity = Vec3 { x: 2.0, y: 10.0, z: 0.0 };
    let result = predict_sample(&value, &ceiling, &world(), 1_050).expect("upward ceiling impact");
    let expected = (10.0_f32 - 20.0_f32.sqrt()) / 10.0;

    assert!((result.impact.seconds - expected).abs() < 0.000_001);
    assert!(result.impact.seconds < 1.0);
    assert!((result.impact.point.x - 2.0 * expected).abs() < 0.000_001);
    assert!((result.impact.point.y - 4.0).abs() < 0.000_001);

}

#[test]
fn returns_earliest_of_two_plane_roots() {

    let ceiling = geometry(
        &[
            Vec3 { x: -5.0, y: 4.0, z: -5.0 },
            Vec3 { x: 5.0, y: 4.0, z: -5.0 },
            Vec3 { x: 5.0, y: 4.0, z: 5.0 },
            Vec3 { x: -5.0, y: 4.0, z: 5.0 },
        ],
        &[0, 1, 2, 0, 2, 3],
    );
    let mut value = sample();
    value.origin = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
    value.velocity = Vec3 { x: 0.0, y: 10.0, z: 0.0 };
    let result = predict_sample(&value, &ceiling, &world(), 1_050).expect("earliest plane root");
    let early = (10.0_f32 - 20.0_f32.sqrt()) / 10.0;
    let late = (10.0_f32 + 20.0_f32.sqrt()) / 10.0;

    assert!((result.impact.seconds - early).abs() < 0.000_001);
    assert!(result.impact.seconds < late);

}

#[test]
fn returns_wall_before_floor() {

    let depth = geometry(
        &[
            Vec3 { x: -20.0, y: 0.0, z: -20.0 },
            Vec3 { x: 20.0, y: 0.0, z: -20.0 },
            Vec3 { x: 20.0, y: 0.0, z: 20.0 },
            Vec3 { x: -20.0, y: 0.0, z: 20.0 },
            Vec3 { x: 3.0, y: 0.0, z: -2.0 },
            Vec3 { x: 3.0, y: 6.0, z: -2.0 },
            Vec3 { x: 3.0, y: 6.0, z: 2.0 },
            Vec3 { x: 3.0, y: 0.0, z: 2.0 },
        ],
        &[0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7],
    );
    let mut value = sample();
    value.origin = Vec3 { x: 0.0, y: 3.0, z: 0.0 };
    value.velocity = Vec3 { x: 6.0, y: 4.0, z: 0.0 };
    let result = predict_sample(&value, &depth, &world(), 1_050).expect("wall impact");

    assert!((result.impact.seconds - 0.5).abs() < 0.000_001);
    assert!((result.impact.point.x - 3.0).abs() < 0.000_001);
    assert!((result.impact.point.y - 3.75).abs() < 0.000_001);

}

#[test]
fn impact_is_independent_of_aoe_radius() {

    let depth = floor();
    let sample = sample();
    let world = world();
    let geometry = geometry_input(&depth, &world);
    let small_result = predict(&request(sample.clone(), Some(0.001)), &geometry, 1_050).expect("small radius landing");
    let large_result = predict(&request(sample, Some(10_000.0)), &geometry, 1_050).expect("large radius landing");

    assert_eq!(small_result.impact, large_result.impact);
    assert_eq!(small_result.path, large_result.path);

}

#[test]
fn downward_motion_with_small_gravity_keeps_positive_horizon() {

    let mut value = sample();
    value.origin = Vec3 { x: 0.0, y: 1.0, z: 0.0 };
    value.velocity = Vec3 { x: 0.0, y: -100_000.0, z: 0.0 };
    value.acceleration.y = -1.0e-20;
    let result = predict_sample(&value, &floor(), &world(), 1_050).expect("stable downward impact");

    assert!((result.impact.seconds - 0.000_01).abs() < 0.000_000_001);
    assert!(result.impact.seconds > 0.0);

}

#[test]
fn intersects_thin_triangle_without_world_scale_epsilon() {

    let depth = geometry(
        &[
            Vec3 { x: 1.0, y: 0.0, z: 0.0 },
            Vec3 { x: 1.0, y: 0.000_001, z: 0.0 },
            Vec3 { x: 1.0, y: 0.0, z: 0.000_001 },
        ],
        &[0, 1, 2],
    );
    let mut value = sample();
    value.origin = Vec3 { x: 0.0, y: 0.000_000_25, z: 0.000_000_25 };
    value.velocity = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
    value.acceleration = Vec3::default();
    let result = predict_sample(&value, &depth, &world(), 1_050).expect("thin triangle impact");

    assert!((result.impact.seconds - 1.0).abs() < 0.000_001);
    assert_eq!(result.impact.point.x, 1.0);

}

#[test]
fn prediction_requires_fresh_identity_and_physics() {

    let depth = floor();
    let world = world();
    let mut value = sample();
    value.identity.mode_source = 0;
    assert_eq!(
        predict_sample(&value, &depth, &world, 1_050),
        Err(Unavailable::Identity)
    );

    value = sample();
    value.subtype = super::super::mechanic_observer::Killer::Stalker;
    assert_eq!(
        predict_sample(&value, &depth, &world, 1_050),
        Err(Unavailable::Identity)
    );

    value = sample();
    assert_eq!(
        predict_sample(&value, &depth, &world, 1_101),
        Err(Unavailable::Stale)
    );

    value = sample();
    value.acceleration.y = f32::NAN;
    assert_eq!(
        predict_sample(&value, &depth, &world, 1_050),
        Err(Unavailable::Inputs)
    );

    value = sample();
    value.flight_limit_source = 0;
    assert_eq!(
        predict_sample(&value, &depth, &world, 1_050),
        Err(Unavailable::Inputs)
    );

    value = sample();
    value.captured_at_ms = 2_000;
    value.subtype_captured_at_ms = 2_000;
    value.phase_captured_at_ms = 2_000;
    value.owner_captured_at_ms = 2_000;
    value.mode_captured_at_ms = 2_000;
    assert_eq!(
        predict_sample(&value, &depth, &world, 2_001),
        Err(Unavailable::WorldState)
    );

}

#[test]
fn absent_geometry_never_falls_back_to_a_flat_ground_guess() {

    assert_eq!(
        predict_sample(&sample(), &[], &world(), 1_050),
        Err(Unavailable::Geometry)
    );

}

#[test]
fn invalid_geometry_and_nonfinite_inputs_fail_closed() {

    let invalid = geometry(
        &[
            Vec3 { x: -1.0, y: 0.0, z: -1.0 },
            Vec3 { x: f32::NAN, y: 0.0, z: 1.0 },
            Vec3 { x: 1.0, y: 0.0, z: 1.0 },
        ],
        &[0, 1, 2],
    );
    assert_eq!(
        predict_sample(&sample(), &invalid, &world(), 1_050),
        Err(Unavailable::Geometry)
    );

    let mut value = sample();
    value.velocity.z = f32::INFINITY;
    assert_eq!(
        predict_sample(&value, &floor(), &world(), 1_050),
        Err(Unavailable::Inputs)
    );

}

#[test]
fn relevant_coplanar_trajectory_is_reported_as_unsupported_geometry() {

    let mut value = sample();
    value.origin = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
    value.velocity = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
    value.acceleration = Vec3::default();

    assert_eq!(
        predict_sample(&value, &floor(), &world(), 1_050),
        Err(Unavailable::Geometry)
    );

}

#[test]
fn preparation_uses_an_attempt_generation_without_a_fake_projectile() {

    let mut value = sample();
    value.identity.phase = Phase::Preparing { attempt: 90, generation: 2, source: 91 };
    let request = request(value, None);
    let geometry = geometry_input(&floor(), &world());
    let result = predict(&request, &geometry, 1_050).expect("preparation estimate");

    assert!(matches!(result.identity.phase, Phase::Preparing { .. }));
    assert!(result.effect.is_none());
    assert_eq!(result.impact.geometry_kind, GeometryKind::VisualEstimate);

}

#[test]
fn irregular_observations_fit_current_motion_and_hold_out_the_last_sample() {

    let identity = sample().identity;
    let position = |captured_at_ms: u64| {

        let time = (captured_at_ms - 1_000) as f32 / 1_000.0;
        Vec3 {
            x: 1.0 + 2.0 * time + 1.5 * time * time,
            y: 3.0 + 4.0 * time - 5.0 * time * time,
            z: -2.0 - time + 0.25 * time * time,
        }

    };
    let observations = [1_000, 1_100, 1_300, 1_600]
        .into_iter()
        .map(|captured_at_ms| MotionObservation {
            identity,
            position: position(captured_at_ms),
            position_source: 40,
            lifecycle_source: 10,
            active: Some(true),
            captured_at_ms,
        })
        .collect::<Vec<_>>();
    let calibration = CalibrationRequest {
        identity,
        subtype: super::super::mechanic_observer::Killer::Cure,
        subtype_source: 13,
        subtype_captured_at_ms: 1_600,
        owner_captured_at_ms: 1_600,
        mode_captured_at_ms: 1_600,
        model_source: 41,
        maximum_error: 0.001,
        error_source: 42,
        observations: observations.into(),
    };
    let model = fit_motion(&calibration, 1_650).expect("constant acceleration fit");

    assert_eq!(model.sample_count, 4);
    assert!((model.velocity.x - 3.8).abs() < 0.001);
    assert!((model.velocity.y + 2.0).abs() < 0.001);
    assert!((model.velocity.z + 0.7).abs() < 0.001);
    assert!((model.acceleration.x - 3.0).abs() < 0.001);
    assert!((model.acceleration.y + 10.0).abs() < 0.001);
    assert!((model.acceleration.z - 0.5).abs() < 0.001);
    assert!(model.held_out_error < calibration.maximum_error);

    let sample = sample_from_model(&calibration, model, 2.0, 43).expect("coherent sample");
    assert_eq!(sample.origin, position(1_600));
    assert_eq!(sample.captured_at_ms, 1_600);

    let mut changed = model;
    changed.velocity.x += 1.0;
    assert_eq!(
        sample_from_model(&calibration, changed, 2.0, 43),
        Err(Unavailable::Inputs)
    );

}

#[test]
fn calibration_rejects_cross_lifecycle_samples_and_bad_held_out_motion() {

    let identity = sample().identity;
    let mut observations = [1_000, 1_100, 1_200, 1_300]
        .into_iter()
        .map(|captured_at_ms| MotionObservation {
            identity,
            position: Vec3 { x: (captured_at_ms - 1_000) as f32 / 100.0, y: 0.0, z: 0.0 },
            position_source: 40,
            lifecycle_source: 10,
            active: Some(true),
            captured_at_ms,
        })
        .collect::<Vec<_>>();
    let request = |observations: Vec<MotionObservation>| CalibrationRequest {
        identity,
        subtype: super::super::mechanic_observer::Killer::Cure,
        subtype_source: 13,
        subtype_captured_at_ms: 1_300,
        owner_captured_at_ms: 1_300,
        mode_captured_at_ms: 1_300,
        model_source: 41,
        maximum_error: 0.01,
        error_source: 42,
        observations: observations.into(),
    };

    observations[2].lifecycle_source = 99;
    assert_eq!(fit_motion(&request(observations.clone()), 1_350), Err(Unavailable::Calibration));

    observations[2].lifecycle_source = 10;
    observations[3].position.y = 1.0;
    assert_eq!(fit_motion(&request(observations), 1_350), Err(Unavailable::ModelMismatch));

}

#[test]
fn result_freshness_keeps_state_and_geometry_generations_bound() {

    let request = request(sample(), None);
    let geometry = geometry_input(&floor(), &world());
    let result = predict(&request, &geometry, 1_050).expect("estimate");

    assert!(result.current_for(&request, geometry.provenance, 1_050));
    let mut replaced = geometry.provenance;
    replaced.depth_generation += 1;
    assert!(!result.current_for(&request, replaced, 1_050));
    let mut changed_motion = request.clone();
    changed_motion.sample.velocity.x += 1.0;
    assert!(!result.current_for(&changed_motion, geometry.provenance, 1_050));
    assert!(!result.current_for(&request, geometry.provenance, 1_101));

}

#[test]
fn worker_never_surfaces_an_error_from_an_old_model_source() {

    use std::sync::atomic::{AtomicBool, AtomicU64};

    let request = request(sample(), None);
    let geometry = geometry_input(&floor(), &world()).provenance;
    let worker = Worker {
        mailbox: Arc::new(Mailbox::default()),
        running: Arc::new(AtomicBool::new(true)),
        epoch: Arc::new(AtomicU64::new(1)),
        worker: None,
    };
    let mut old = request.clone();
    old.sample.model_source += 1;
    worker.mailbox.result.publish((1, old, geometry, Err(Unavailable::Inputs)));

    assert_eq!(worker.take(&request, geometry, 1_050), None);

    worker.mailbox.result.publish((1, request.clone(), geometry, Err(Unavailable::Inputs)));
    assert_eq!(
        worker.take(&request, geometry, 1_050),
        Some(Err(Unavailable::Inputs))
    );

}

#[test]
fn worker_cancel_retires_a_completed_result_epoch() {

    use std::sync::atomic::{AtomicBool, AtomicU64};

    let request = request(sample(), None);
    let geometry = geometry_input(&floor(), &world()).provenance;
    let worker = Worker {
        mailbox: Arc::new(Mailbox::default()),
        running: Arc::new(AtomicBool::new(true)),
        epoch: Arc::new(AtomicU64::new(1)),
        worker: None,
    };
    worker.mailbox.result.publish((1, request.clone(), geometry, Err(Unavailable::Inputs)));

    worker.cancel();

    assert_eq!(worker.take(&request, geometry, 1_050), None);

}
