mod __cure_predictor {
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::services::world::WorldSnapshot;
use crate::shared::frame::DepthMesh;
use crate::shared::latest_slot::LatestSlot;
use crate::shared::shared_math::{Mat4, Vec3};

const __max_age_ms: u64 = 100;
const __max_path_segments: usize = 4_096;
const __max_geometry_triangles: usize = 262_144;
const __path_error: f64 = 0.025;
const __float_epsilon: f64 = f64::EPSILON * 128.0;
const __min_fit_samples: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Phase {
    Preparing {
        attempt: usize,
        generation: u64,
        source: usize,
    },
    Flight {
        projectile: usize,
        generation: u64,
        lifecycle_source: usize,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Identity {
    pub(crate) phase: Phase,
    pub(crate) owner_character: usize,
    pub(crate) owner_generation: u64,
    pub(crate) mode_source: usize,
    pub(crate) mode_value: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sample {
    pub(crate) identity: Identity,
    pub(crate) subtype: super::__mechanic_observer::Killer,
    pub(crate) subtype_source: usize,
    pub(crate) subtype_captured_at_ms: u64,
    pub(crate) phase_captured_at_ms: u64,
    pub(crate) owner_captured_at_ms: u64,
    pub(crate) mode_captured_at_ms: u64,
    pub(crate) origin: Vec3,
    pub(crate) origin_source: usize,
    pub(crate) velocity: Vec3,
    pub(crate) velocity_source: usize,
    pub(crate) acceleration: Vec3,
    pub(crate) model_source: usize,
    pub(crate) flight_limit_seconds: f32,
    pub(crate) flight_limit_source: usize,
    pub(crate) captured_at_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EffectArea {
    pub(crate) radius: f32,
    pub(crate) source: usize,
    pub(crate) captured_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PredictionRequest {
    pub(crate) sample: Sample,
    pub(crate) effect: Option<EffectArea>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GeometryKind {
    VisualEstimate,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GeometryProvenance {
    pub(crate) kind: GeometryKind,
    pub(crate) depth_generation: u64,
    pub(crate) depth_captured_at_ms: u64,
    pub(crate) world_sequence: u64,
    pub(crate) world_captured_at_ms: u64,
}

#[derive(Clone)]
pub(crate) struct GeometryInput {
    pub(crate) depth: Arc<[DepthMesh]>,
    pub(crate) world: WorldSnapshot,
    pub(crate) provenance: GeometryProvenance,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Impact {
    pub(crate) point: Vec3,
    pub(crate) normal: Vec3,
    pub(crate) seconds: f32,
    pub(crate) geometry_kind: GeometryKind,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Prediction {
    pub(crate) identity: Identity,
    pub(crate) impact: Impact,
    pub(crate) effect: Option<EffectArea>,
    pub(crate) path: Arc<[Vec3]>,
    pub(crate) request_source: PredictionRequest,
    pub(crate) state_captured_at_ms: u64,
    pub(crate) predicted_at_ms: u64,
    pub(crate) model_source: usize,
    pub(crate) geometry: GeometryProvenance,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MotionObservation {
    pub(crate) identity: Identity,
    pub(crate) position: Vec3,
    pub(crate) position_source: usize,
    pub(crate) lifecycle_source: usize,
    pub(crate) active: Option<bool>,
    pub(crate) captured_at_ms: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct CalibrationRequest {
    pub(crate) identity: Identity,
    pub(crate) subtype: super::__mechanic_observer::Killer,
    pub(crate) subtype_source: usize,
    pub(crate) subtype_captured_at_ms: u64,
    pub(crate) owner_captured_at_ms: u64,
    pub(crate) mode_captured_at_ms: u64,
    pub(crate) model_source: usize,
    pub(crate) maximum_error: f32,
    pub(crate) error_source: usize,
    pub(crate) observations: Arc<[MotionObservation]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MotionModel {
    pub(crate) identity: Identity,
    pub(crate) subtype: super::__mechanic_observer::Killer,
    pub(crate) subtype_source: usize,
    pub(crate) subtype_captured_at_ms: u64,
    pub(crate) position: Vec3,
    pub(crate) velocity: Vec3,
    pub(crate) acceleration: Vec3,
    pub(crate) model_source: usize,
    pub(crate) sample_count: usize,
    pub(crate) first_captured_at_ms: u64,
    pub(crate) captured_at_ms: u64,
    pub(crate) fit_rms: f32,
    pub(crate) held_out_error: f32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Unavailable {
    Identity,
    Inputs,
    Stale,
    WorldState,
    Geometry,
    NoImpact,
    Calibration,
    ModelMismatch,
}

impl Unavailable {
    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::Identity => "Waiting for a stable Cure subtype, attempt, owner, and mode identity",
            Self::Inputs => "Waiting for a coherent Cure motion model and supported flight limit",
            Self::Stale => "Waiting for a fresh Cure flask sample",
            Self::WorldState => "Waiting for fresh supplied world geometry",
            Self::Geometry => "Waiting for supported visual-estimate geometry",
            Self::NoImpact => "No estimated flask impact is visible in the supplied geometry",
            Self::Calibration => "Waiting for enough ordered Cure flight observations",
            Self::ModelMismatch => "Observed Cure flight does not match the supplied motion error bound",
        }
    }
}

#[derive(Default)]
struct Mailbox {
    request: LatestSlot<(u64, PredictionRequest, GeometryInput, u64)>,
    result: LatestSlot<(
        u64,
        PredictionRequest,
        GeometryProvenance,
        Result<Prediction, Unavailable>,
    )>,
}

pub(crate) struct Worker {
    mailbox: Arc<Mailbox>,
    running: Arc<AtomicBool>,
    epoch: Arc<AtomicU64>,
    worker: Option<JoinHandle<()>>,
}

impl PredictionRequest {
    pub(crate) fn current(&self, now_ms: u64) -> bool {

        let sample = &self.sample;
        valid_identity(sample.identity)
            && sample.subtype == super::__mechanic_observer::Killer::Cure
            && sample.subtype_source != 0
            && fresh(sample.subtype_captured_at_ms, now_ms)
            && fresh(sample.phase_captured_at_ms, now_ms)
            && fresh(sample.owner_captured_at_ms, now_ms)
            && fresh(sample.mode_captured_at_ms, now_ms)
            && fresh(sample.captured_at_ms, now_ms)
            && self.effect.is_none_or(|effect| {
                effect.source != 0
                    && effect.radius.is_finite()
                    && effect.radius > 0.0
                    && fresh(effect.captured_at_ms, now_ms)
            })

    }
}

impl Prediction {
    pub(crate) fn current_for(
        &self,
        request: &PredictionRequest,
        geometry: GeometryProvenance,
        now_ms: u64,
    ) -> bool {

        self.request_source == *request
            && self.identity == request.sample.identity
            && self.state_captured_at_ms == request.sample.captured_at_ms
            && self.model_source == request.sample.model_source
            && self.effect == request.effect
            && self.geometry == geometry
            && valid_geometry_provenance(self.geometry, now_ms)
            && self.predicted_at_ms >= self.state_captured_at_ms
            && fresh(self.predicted_at_ms, now_ms)
            && request.current(now_ms)

    }
}

impl Worker {
    pub(crate) fn spawn() -> Result<Self, String> {

        let mailbox = Arc::new(Mailbox::default());
        let pending = Arc::clone(&mailbox);
        let running = Arc::new(AtomicBool::new(true));
        let alive = Arc::clone(&running);
        let epoch = Arc::new(AtomicU64::new(0));
        let current_epoch = Arc::clone(&epoch);
        let worker = thread::Builder::new()
            .name("a7omic-vd-cure-prediction".into())
            .spawn(move || {
                while alive.load(Ordering::Acquire) {
                    let Some((work_epoch, request, geometry, now_ms)) =
                        pending.request.wait(Duration::from_millis(100))
                    else {
                        continue;
                    };
                    if !alive.load(Ordering::Acquire) {
                        break;
                    }
                    let provenance = geometry.provenance;
                    let result = predict_inner(&request, &geometry, now_ms, || {
                        alive.load(Ordering::Acquire)
                            && current_epoch.load(Ordering::Acquire) == work_epoch
                    });
                    if alive.load(Ordering::Acquire)
                        && current_epoch.load(Ordering::Acquire) == work_epoch
                    {
                        pending
                            .result
                            .publish((work_epoch, request, provenance, result));
                    }
                }
            })
            .map_err(|error| format!("Cure prediction worker could not start: {error}"))?;

        Ok(Self {
            mailbox,
            running,
            epoch,
            worker: Some(worker),
        })

    }

    pub(crate) fn submit(
        &self,
        request: PredictionRequest,
        geometry: GeometryInput,
        now_ms: u64,
    ) {

        let epoch = self.epoch.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        self.mailbox
            .request
            .publish((epoch, request, geometry, now_ms));

    }

    pub(crate) fn take(
        &self,
        request: &PredictionRequest,
        geometry: GeometryProvenance,
        now_ms: u64,
    ) -> Option<Result<Prediction, Unavailable>> {

        let epoch = self.epoch.load(Ordering::Acquire);
        self.mailbox
            .result
            .take()
            .filter(|(completed_epoch, completed, completed_geometry, result)| {
                let same_source = *completed_epoch == epoch
                    && *completed == *request
                    && *completed_geometry == geometry
                    && request.current(now_ms)
                    && valid_geometry_provenance(geometry, now_ms);
                if !same_source {
                    return false;
                }
                match result {
                    Ok(prediction) => prediction.current_for(request, geometry, now_ms),
                    Err(_) => true,
                }
            })
            .map(|(_, _, _, result)| result)

    }

    pub(crate) fn cancel(&self) {

        self.epoch.fetch_add(1, Ordering::AcqRel);
        let _ = self.mailbox.result.take();

    }

    pub(crate) fn stopped(&self) -> bool {

        self.worker.as_ref().is_none_or(JoinHandle::is_finished)

    }
}

impl Drop for Worker {
    fn drop(&mut self) {

        self.running.store(false, Ordering::Release);
        self.epoch.fetch_add(1, Ordering::AcqRel);
        self.mailbox.request.wake();
        drop(self.worker.take());

    }
}

pub(crate) fn predict(
    request: &PredictionRequest,
    geometry: &GeometryInput,
    now_ms: u64,
) -> Result<Prediction, Unavailable> {

    predict_inner(request, geometry, now_ms, || true)

}

fn predict_inner(
    request: &PredictionRequest,
    geometry: &GeometryInput,
    now_ms: u64,
    current: impl Fn() -> bool,
) -> Result<Prediction, Unavailable> {

    let sample = &request.sample;
    if !current() {
        return Err(Unavailable::Stale);
    }
    if !valid_identity(sample.identity)
        || sample.subtype != super::__mechanic_observer::Killer::Cure
        || sample.subtype_source == 0
    {
        return Err(Unavailable::Identity);
    }
    if !request.current(now_ms) {
        return Err(Unavailable::Stale);
    }
    if sample.origin_source == 0
        || sample.velocity_source == 0
        || sample.model_source == 0
        || sample.flight_limit_source == 0
        || !finite(sample.origin)
        || !finite(sample.velocity)
        || !finite(sample.acceleration)
        || !sample.flight_limit_seconds.is_finite()
        || sample.flight_limit_seconds <= 0.0
    {
        return Err(Unavailable::Inputs);
    }
    if !valid_geometry(geometry, now_ms) {
        return Err(Unavailable::WorldState);
    }
    let triangles = triangles(&geometry.depth, &geometry.world, &current)?;
    let horizon = sample.flight_limit_seconds as f64;
    let travel_bounds = trajectory_bounds(sample, horizon).ok_or(Unavailable::Geometry)?;
    let mut found = None;
    // visual triangles only; this never claims the game's collision body or filters.
    for triangle in &triangles {
        if !current() {
            return Err(Unavailable::Stale);
        }
        let Some(time) = point_trajectory_triangle(sample, *triangle, horizon, travel_bounds)? else {
            continue;
        };
        if found.as_ref().is_none_or(|(current, _)| time < *current) {
            found = Some((time, *triangle));
        }
    }
    let (time, triangle) = found.ok_or(Unavailable::NoImpact)?;
    let point = trajectory_point(sample, time).ok_or(Unavailable::Geometry)?;
    let seconds = time as f32;
    if !seconds.is_finite() || seconds <= 0.0 {
        return Err(Unavailable::Geometry);
    }
    let normal = triangle_normal(triangle).ok_or(Unavailable::Geometry)?;
    let path = trajectory_path(sample, time, point, &current)?;

    Ok(Prediction {
        identity: sample.identity,
        impact: Impact {
            point,
            normal,
            seconds,
            geometry_kind: geometry.provenance.kind,
        },
        effect: request.effect,
        path,
        request_source: request.clone(),
        state_captured_at_ms: sample.captured_at_ms,
        predicted_at_ms: now_ms,
        model_source: sample.model_source,
        geometry: geometry.provenance,
    })

}

pub(crate) fn fit_motion(
    request: &CalibrationRequest,
    now_ms: u64,
) -> Result<MotionModel, Unavailable> {

    let Phase::Flight {
        lifecycle_source,
        ..
    } = request.identity.phase
    else {
        return Err(Unavailable::Identity);
    };
    if !valid_identity(request.identity)
        || request.subtype != super::__mechanic_observer::Killer::Cure
        || request.subtype_source == 0
    {
        return Err(Unavailable::Identity);
    }
    if request.model_source == 0
        || request.error_source == 0
        || !request.maximum_error.is_finite()
        || request.maximum_error <= 0.0
    {
        return Err(Unavailable::Inputs);
    }
    if !fresh(request.subtype_captured_at_ms, now_ms)
        || !fresh(request.owner_captured_at_ms, now_ms)
        || !fresh(request.mode_captured_at_ms, now_ms)
    {
        return Err(Unavailable::Stale);
    }
    if request.observations.len() < __min_fit_samples {
        return Err(Unavailable::Calibration);
    }
    let mut previous_time = 0;
    for observation in request.observations.iter() {
        if observation.identity != request.identity
            || observation.position_source == 0
            || observation.lifecycle_source != lifecycle_source
            || observation.active != Some(true)
            || !finite(observation.position)
            || observation.captured_at_ms == 0
            || observation.captured_at_ms <= previous_time
            || observation.captured_at_ms > now_ms
        {
            return Err(Unavailable::Calibration);
        }
        previous_time = observation.captured_at_ms;
    }
    let last = request
        .observations
        .last()
        .copied()
        .ok_or(Unavailable::Calibration)?;
    if !fresh(last.captured_at_ms, now_ms) {
        return Err(Unavailable::Stale);
    }
    let first = request.observations[0];
    let training = &request.observations[..request.observations.len() - 1];
    let coefficients = [
        fit_axis(training, first.captured_at_ms, |point| point.x),
        fit_axis(training, first.captured_at_ms, |point| point.y),
        fit_axis(training, first.captured_at_ms, |point| point.z),
    ]
    .into_iter()
    .collect::<Option<Vec<_>>>()
    .ok_or(Unavailable::Calibration)?;
    let training_squared = training
        .iter()
        .map(|observation| {
            let predicted = fitted_point(&coefficients, first.captured_at_ms, observation.captured_at_ms);
            squared_distance(predicted, observation.position)
        })
        .sum::<f64>();
    let fit_rms = (training_squared / training.len() as f64).sqrt();
    let held_out = fitted_point(&coefficients, first.captured_at_ms, last.captured_at_ms);
    let held_out_error = squared_distance(held_out, last.position).sqrt();
    if !fit_rms.is_finite()
        || !held_out_error.is_finite()
        || fit_rms > request.maximum_error as f64
        || held_out_error > request.maximum_error as f64
    {
        return Err(Unavailable::ModelMismatch);
    }
    let time = seconds_between(first.captured_at_ms, last.captured_at_ms)?;
    let velocity = Vec3 {
        x: (coefficients[0][1] + 2.0 * coefficients[0][2] * time) as f32,
        y: (coefficients[1][1] + 2.0 * coefficients[1][2] * time) as f32,
        z: (coefficients[2][1] + 2.0 * coefficients[2][2] * time) as f32,
    };
    let acceleration = Vec3 {
        x: (2.0 * coefficients[0][2]) as f32,
        y: (2.0 * coefficients[1][2]) as f32,
        z: (2.0 * coefficients[2][2]) as f32,
    };
    if !finite(velocity) || !finite(acceleration) {
        return Err(Unavailable::Calibration);
    }

    Ok(MotionModel {
        identity: request.identity,
        subtype: request.subtype,
        subtype_source: request.subtype_source,
        subtype_captured_at_ms: request.subtype_captured_at_ms,
        position: last.position,
        velocity,
        acceleration,
        model_source: request.model_source,
        sample_count: request.observations.len(),
        first_captured_at_ms: first.captured_at_ms,
        captured_at_ms: last.captured_at_ms,
        fit_rms: fit_rms as f32,
        held_out_error: held_out_error as f32,
    })

}

pub(crate) fn sample_from_model(
    calibration: &CalibrationRequest,
    model: MotionModel,
    flight_limit_seconds: f32,
    flight_limit_source: usize,
) -> Result<Sample, Unavailable> {

    let validation_ms = model
        .captured_at_ms
        .max(calibration.subtype_captured_at_ms)
        .max(calibration.owner_captured_at_ms)
        .max(calibration.mode_captured_at_ms);
    if fit_motion(calibration, validation_ms)? != model
        || flight_limit_source == 0
        || !flight_limit_seconds.is_finite()
        || flight_limit_seconds <= 0.0
    {
        return Err(Unavailable::Inputs);
    }
    let last = calibration
        .observations
        .last()
        .filter(|observation| observation.captured_at_ms == model.captured_at_ms)
        .ok_or(Unavailable::Calibration)?;

    Ok(Sample {
        identity: model.identity,
        subtype: model.subtype,
        subtype_source: model.subtype_source,
        subtype_captured_at_ms: model.subtype_captured_at_ms,
        phase_captured_at_ms: model.captured_at_ms,
        owner_captured_at_ms: calibration.owner_captured_at_ms,
        mode_captured_at_ms: calibration.mode_captured_at_ms,
        origin: model.position,
        origin_source: last.position_source,
        velocity: model.velocity,
        velocity_source: model.model_source,
        acceleration: model.acceleration,
        model_source: model.model_source,
        flight_limit_seconds,
        flight_limit_source,
        captured_at_ms: model.captured_at_ms,
    })

}

fn fit_axis(
    observations: &[MotionObservation],
    origin_ms: u64,
    axis: impl Fn(Vec3) -> f32,
) -> Option<[f64; 3]> {

    let mut normal = [[0.0; 3]; 3];
    let mut values = [0.0; 3];
    for observation in observations {
        let time = seconds_between(origin_ms, observation.captured_at_ms).ok()?;
        let basis = [1.0, time, time * time];
        let value = axis(observation.position) as f64;
        for row in 0..3 {
            values[row] += basis[row] * value;
            for column in 0..3 {
                normal[row][column] += basis[row] * basis[column];
            }
        }
    }

    solve_3x3(normal, values)

}

fn solve_3x3(mut matrix: [[f64; 3]; 3], mut values: [f64; 3]) -> Option<[f64; 3]> {

    for column in 0..3 {
        let pivot = (column..3)
            .max_by(|left, right| {
                matrix[*left][column]
                    .abs()
                    .total_cmp(&matrix[*right][column].abs())
            })?;
        if !matrix[pivot][column].is_finite() || matrix[pivot][column].abs() <= f64::EPSILON {
            return None;
        }
        matrix.swap(column, pivot);
        values.swap(column, pivot);
        let divisor = matrix[column][column];
        for item in &mut matrix[column][column..] {
            *item /= divisor;
        }
        values[column] /= divisor;
        for row in 0..3 {
            if row == column {
                continue;
            }
            let factor = matrix[row][column];
            for item in column..3 {
                matrix[row][item] -= factor * matrix[column][item];
            }
            values[row] -= factor * values[column];
        }
    }

    values.iter().all(|value| value.is_finite()).then_some(values)

}

fn fitted_point(coefficients: &[[f64; 3]], origin_ms: u64, captured_at_ms: u64) -> Vec3 {

    let time = seconds_between(origin_ms, captured_at_ms).unwrap_or(f64::NAN);
    let value = |axis: usize| {
        coefficients[axis][0] + coefficients[axis][1] * time + coefficients[axis][2] * time * time
    };

    Vec3 {
        x: value(0) as f32,
        y: value(1) as f32,
        z: value(2) as f32,
    }

}

fn seconds_between(first_ms: u64, last_ms: u64) -> Result<f64, Unavailable> {

    last_ms
        .checked_sub(first_ms)
        .map(|elapsed| elapsed as f64 / 1_000.0)
        .ok_or(Unavailable::Calibration)

}

fn squared_distance(left: Vec3, right: Vec3) -> f64 {

    let x = left.x as f64 - right.x as f64;
    let y = left.y as f64 - right.y as f64;
    let z = left.z as f64 - right.z as f64;

    x * x + y * y + z * z

}

fn trajectory_point(sample: &Sample, time: f64) -> Option<Vec3> {

    let point = trajectory_point_f64(sample, time);
    if !point.iter().all(|value| {
        value.is_finite() && value.abs() <= f32::MAX as f64
    }) {
        return None;
    }

    Some(Vec3 {
        x: point[0] as f32,
        y: point[1] as f32,
        z: point[2] as f32,
    })

}

fn trajectory_point_f64(sample: &Sample, time: f64) -> [f64; 3] {

    [
        sample.origin.x as f64
            + sample.velocity.x as f64 * time
            + 0.5 * sample.acceleration.x as f64 * time * time,
        sample.origin.y as f64
            + sample.velocity.y as f64 * time
            + 0.5 * sample.acceleration.y as f64 * time * time,
        sample.origin.z as f64
            + sample.velocity.z as f64 * time
            + 0.5 * sample.acceleration.z as f64 * time * time,
    ]

}

fn trajectory_path(
    sample: &Sample,
    flight_seconds: f64,
    landing: Vec3,
    current: &impl Fn() -> bool,
) -> Result<Arc<[Vec3]>, Unavailable> {

    let acceleration = length_f64(vec3_f64(sample.acceleration));
    let segments = if acceleration > 0.0 {
        let seconds_step = (8.0 * __path_error / acceleration).sqrt();
        let required = (flight_seconds / seconds_step).ceil().max(1.0);
        if !required.is_finite() || required > __max_path_segments as f64 {
            return Err(Unavailable::Geometry);
        }
        required as usize
    } else {
        1
    };
    let mut path = Vec::with_capacity(segments + 1);
    path.push(sample.origin);
    for index in 1..segments {
        if !current() {
            return Err(Unavailable::Stale);
        }
        let time = flight_seconds * index as f64 / segments as f64;
        path.push(trajectory_point(sample, time).ok_or(Unavailable::Geometry)?);
    }
    path.push(landing);

    Ok(Arc::from(path))

}

fn trajectory_bounds(sample: &Sample, horizon: f64) -> Option<([f64; 3], [f64; 3])> {

    let start = trajectory_point_f64(sample, 0.0);
    let end = trajectory_point_f64(sample, horizon);
    if !start.iter().chain(end.iter()).all(|value| value.is_finite()) {
        return None;
    }
    let mut minimum = [
        start[0].min(end[0]),
        start[1].min(end[1]),
        start[2].min(end[2]),
    ];
    let mut maximum = [
        start[0].max(end[0]),
        start[1].max(end[1]),
        start[2].max(end[2]),
    ];
    let velocity = vec3_f64(sample.velocity);
    let acceleration = vec3_f64(sample.acceleration);
    for axis in 0..3 {
        if acceleration[axis] == 0.0 {
            continue;
        }
        let turning_time = -velocity[axis] / acceleration[axis];
        if turning_time > 0.0 && turning_time < horizon {
            let turning = trajectory_point_f64(sample, turning_time);
            if !turning[axis].is_finite() {
                return None;
            }
            minimum[axis] = minimum[axis].min(turning[axis]);
            maximum[axis] = maximum[axis].max(turning[axis]);
        }
    }

    Some((minimum, maximum))

}

fn point_trajectory_triangle(
    sample: &Sample,
    triangle: [Vec3; 3],
    horizon: f64,
    travel_bounds: ([f64; 3], [f64; 3]),
) -> Result<Option<f64>, Unavailable> {

    let points = triangle.map(vec3_f64);
    let edge_a = subtract_f64(points[1], points[0]);
    let edge_b = subtract_f64(points[2], points[0]);
    let normal = cross_f64(edge_a, edge_b);
    let normal_squared = dot_f64(normal, normal);
    if !normal_squared.is_finite() || normal_squared <= 0.0 {
        return Err(Unavailable::Geometry);
    }
    let acceleration = 0.5 * dot_f64(normal, vec3_f64(sample.acceleration));
    let velocity = dot_f64(normal, vec3_f64(sample.velocity));
    let offset = dot_f64(
        normal,
        subtract_f64(vec3_f64(sample.origin), points[0]),
    );
    if !acceleration.is_finite() || !velocity.is_finite() || !offset.is_finite() {
        return Err(Unavailable::Geometry);
    }
    if acceleration == 0.0 && velocity == 0.0 && offset == 0.0 {
        return if bounds_overlap(travel_bounds, triangle_bounds(points)) {
            Err(Unavailable::Geometry)
        } else {
            Ok(None)
        };
    }
    let roots = quadratic_roots(acceleration, velocity, offset);
    let mut earliest = None;
    for time in roots.into_iter().flatten() {
        if !time.is_finite() || time <= 0.0 {
            continue;
        }
        let horizon_tolerance = __float_epsilon * horizon.abs().max(time.abs());
        if time > horizon + horizon_tolerance {
            continue;
        }
        let point = trajectory_point_f64(sample, time);
        if barycentric_contains(point, points, normal, normal_squared)?
            && earliest.map_or(true, |current| time < current)
        {
            earliest = Some(time);
        }
    }

    Ok(earliest)

}

fn quadratic_roots(quadratic: f64, linear: f64, constant: f64) -> [Option<f64>; 2] {

    if quadratic == 0.0 {
        return if linear == 0.0 {
            [None, None]
        } else {
            [Some(-constant / linear), None]
        };
    }
    let product = 4.0 * quadratic * constant;
    let discriminant = linear.mul_add(linear, -product);
    let Some(root) = nonnegative_sqrt(discriminant, linear * linear + product.abs()) else {
        return [None, None];
    };
    if root == 0.0 {
        return [Some(-linear / (2.0 * quadratic)), None];
    }
    let q = -0.5 * (linear + root.copysign(linear));
    let mut roots = [q / quadratic, constant / q];
    roots.sort_by(f64::total_cmp);

    [Some(roots[0]), Some(roots[1])]

}

fn nonnegative_sqrt(value: f64, scale: f64) -> Option<f64> {

    if !value.is_finite() || !scale.is_finite() {
        return None;
    }
    let tolerance = __float_epsilon * scale.max(value.abs());
    if value < -tolerance {
        return None;
    }

    Some(value.max(0.0).sqrt())

}

fn barycentric_contains(
    point: [f64; 3],
    triangle: [[f64; 3]; 3],
    normal: [f64; 3],
    normal_squared: f64,
) -> Result<bool, Unavailable> {

    if !point.iter().all(|value| value.is_finite()) {
        return Err(Unavailable::Geometry);
    }
    let weight_a = dot_f64(
        cross_f64(
            subtract_f64(triangle[1], point),
            subtract_f64(triangle[2], point),
        ),
        normal,
    ) / normal_squared;
    let weight_b = dot_f64(
        cross_f64(
            subtract_f64(triangle[2], point),
            subtract_f64(triangle[0], point),
        ),
        normal,
    ) / normal_squared;
    let weight_c = 1.0 - weight_a - weight_b;
    if !weight_a.is_finite() || !weight_b.is_finite() || !weight_c.is_finite() {
        return Err(Unavailable::Geometry);
    }
    let scale = 1.0_f64
        .max(weight_a.abs())
        .max(weight_b.abs())
        .max(weight_c.abs());
    let tolerance = __float_epsilon * scale;

    Ok([weight_a, weight_b, weight_c]
        .into_iter()
        .all(|weight| weight >= -tolerance && weight <= 1.0 + tolerance))

}

fn triangle_bounds(triangle: [[f64; 3]; 3]) -> ([f64; 3], [f64; 3]) {

    let mut minimum = triangle[0];
    let mut maximum = triangle[0];
    for point in &triangle[1..] {
        for axis in 0..3 {
            minimum[axis] = minimum[axis].min(point[axis]);
            maximum[axis] = maximum[axis].max(point[axis]);
        }
    }

    (minimum, maximum)

}

fn bounds_overlap(left: ([f64; 3], [f64; 3]), right: ([f64; 3], [f64; 3])) -> bool {

    (0..3).all(|axis| left.0[axis] <= right.1[axis] && right.0[axis] <= left.1[axis])

}

fn triangles(
    depth: &[DepthMesh],
    world: &WorldSnapshot,
    current: &impl Fn() -> bool,
) -> Result<Vec<[Vec3; 3]>, Unavailable> {

    let mut result = Vec::new();
    for mesh in depth {
        if !current() {
            return Err(Unavailable::Stale);
        }
        append_triangles(
            &mut result,
            &mesh.vertices,
            &mesh.indices,
            mesh.model,
            current,
        )?;
    }
    for entity in world.entities.iter() {
        for part in entity.geometry.iter() {
            if !current() {
                return Err(Unavailable::Stale);
            }
            let Some(mesh) = part.mesh.as_ref() else {
                continue;
            };
            let Some(model) = super::world_overlay::mesh_model(part, mesh.center, mesh.extent)
            else {
                return Err(Unavailable::Geometry);
            };
            let vertices = mesh
                .render_vertices
                .iter()
                .map(|vertex| Vec3 {
                    x: vertex.position[0],
                    y: vertex.position[1],
                    z: vertex.position[2],
                })
                .collect::<Vec<_>>();
            append_triangles(&mut result, &vertices, &mesh.render_indices, model, current)?;
        }
    }

    (!result.is_empty())
        .then_some(result)
        .ok_or(Unavailable::Geometry)
}

fn append_triangles(
    output: &mut Vec<[Vec3; 3]>,
    vertices: &[Vec3],
    indices: &[u32],
    model: Mat4,
    current: &impl Fn() -> bool,
) -> Result<(), Unavailable> {
    if indices.is_empty()
        || indices.len() % 3 != 0
        || vertices.is_empty()
        || !model.data.iter().all(|value| value.is_finite())
    {
        return Err(Unavailable::Geometry);
    }
    for face in indices.chunks_exact(3) {
        if !current() {
            return Err(Unavailable::Stale);
        }
        if output.len() >= __max_geometry_triangles {
            return Err(Unavailable::Geometry);
        }
        let points = face
            .iter()
            .map(|index| {
                vertices
                    .get(*index as usize)
                    .copied()
                    .map(|point| transform(model, point))
            })
            .collect::<Option<Vec<_>>>()
            .ok_or(Unavailable::Geometry)?;
        if !points.iter().all(|point| finite(*point)) {
            return Err(Unavailable::Geometry);
        }
        let triangle = [points[0], points[1], points[2]];
        let points = triangle.map(vec3_f64);
        let normal = cross_f64(
            subtract_f64(points[1], points[0]),
            subtract_f64(points[2], points[0]),
        );
        let normal_squared = dot_f64(normal, normal);
        if !normal_squared.is_finite() || normal_squared <= 0.0 {
            return Err(Unavailable::Geometry);
        }
        output.push(triangle);
    }
    Ok(())
}

fn transform(model: Mat4, point: Vec3) -> Vec3 {
    Vec3 {
        x: model.data[0] * point.x
            + model.data[1] * point.y
            + model.data[2] * point.z
            + model.data[3],
        y: model.data[4] * point.x
            + model.data[5] * point.y
            + model.data[6] * point.z
            + model.data[7],
        z: model.data[8] * point.x
            + model.data[9] * point.y
            + model.data[10] * point.z
            + model.data[11],
    }
}

fn vec3_f64(point: Vec3) -> [f64; 3] {

    [point.x as f64, point.y as f64, point.z as f64]

}

fn subtract_f64(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {

    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]

}

fn cross_f64(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {

    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]

}

fn dot_f64(left: [f64; 3], right: [f64; 3]) -> f64 {

    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]

}

fn length_f64(value: [f64; 3]) -> f64 {

    value[0].hypot(value[1]).hypot(value[2])

}

fn triangle_normal(triangle: [Vec3; 3]) -> Option<Vec3> {

    let points = triangle.map(vec3_f64);
    let normal = cross_f64(
        subtract_f64(points[1], points[0]),
        subtract_f64(points[2], points[0]),
    );
    let length = length_f64(normal);
    if !length.is_finite() || length <= 0.0 {
        return None;
    }
    let normal = Vec3 {
        x: (normal[0] / length) as f32,
        y: (normal[1] / length) as f32,
        z: (normal[2] / length) as f32,
    };

    finite(normal).then_some(normal)

}

fn valid_identity(identity: Identity) -> bool {

    let phase = match identity.phase {
        Phase::Preparing {
            attempt,
            generation,
            source,
        } => attempt != 0 && generation != 0 && source != 0,
        Phase::Flight {
            projectile,
            generation,
            lifecycle_source,
        } => projectile != 0 && generation != 0 && lifecycle_source != 0,
    };

    phase
        && identity.owner_character != 0
        && identity.owner_generation != 0
        && identity.mode_source != 0
        && identity.mode_value != 0

}

fn valid_geometry(input: &GeometryInput, now_ms: u64) -> bool {

    valid_geometry_provenance(input.provenance, now_ms)
        && input.world.sequence == input.provenance.world_sequence
        && input.world.updated_at_ms == input.provenance.world_captured_at_ms
        && input.world.fresh(now_ms)

}

fn valid_geometry_provenance(provenance: GeometryProvenance, now_ms: u64) -> bool {

    provenance.kind == GeometryKind::VisualEstimate
        && provenance.depth_generation != 0
        && provenance.world_sequence != 0
        && fresh(provenance.depth_captured_at_ms, now_ms)
        && fresh(provenance.world_captured_at_ms, now_ms)

}

fn fresh(captured_at_ms: u64, now_ms: u64) -> bool {

    captured_at_ms != 0
        && captured_at_ms <= now_ms
        && now_ms - captured_at_ms <= __max_age_ms

}

fn finite(point: Vec3) -> bool {
    point.x.is_finite()
        && point.y.is_finite()
        && point.z.is_finite()
        && point.x.abs() <= 100_000.0
        && point.y.abs() <= 100_000.0
        && point.z.abs() <= 100_000.0
}

#[cfg(test)]
mod tests {
use super::*;
use crate::services::world::WorldSnapshot;

fn identity() -> Mat4 {
    Mat4 {
        data: [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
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
            Vec3 {
                x: -20.0,
                y: 0.0,
                z: -20.0,
            },
            Vec3 {
                x: 20.0,
                y: 0.0,
                z: -20.0,
            },
            Vec3 {
                x: 20.0,
                y: 0.0,
                z: 20.0,
            },
            Vec3 {
                x: -20.0,
                y: 0.0,
                z: 20.0,
            },
        ],
        &[0, 1, 2, 0, 2, 3],
    )

}

fn sample() -> Sample {
    Sample {
        identity: Identity {
            phase: Phase::Flight {
                projectile: 1,
                generation: 2,
                lifecycle_source: 10,
            },
            owner_character: 3,
            owner_generation: 1,
            mode_source: 4,
            mode_value: 5,
        },
        subtype: super::super::__mechanic_observer::Killer::Cure,
        subtype_source: 11,
        subtype_captured_at_ms: 1_000,
        phase_captured_at_ms: 1_000,
        owner_captured_at_ms: 1_000,
        mode_captured_at_ms: 1_000,
        origin: Vec3 {
            x: 0.0,
            y: 10.0,
            z: 0.0,
        },
        origin_source: 6,
        velocity: Vec3 {
            x: 2.0,
            y: 0.0,
            z: 0.0,
        },
        velocity_source: 7,
        acceleration: Vec3 {
            x: 0.0,
            y: -10.0,
            z: 0.0,
        },
        model_source: 8,
        flight_limit_seconds: 4.0,
        flight_limit_source: 9,
        captured_at_ms: 1_000,
    }
}

fn world() -> WorldSnapshot {
    WorldSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        ..Default::default()
    }
}

fn request(sample: Sample, radius: Option<f32>) -> PredictionRequest {

    let captured_at_ms = sample.captured_at_ms;
    PredictionRequest {
        sample,
        effect: radius.map(|radius| EffectArea {
            radius,
            source: 11,
            captured_at_ms,
        }),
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

    predict(
        &request(sample.clone(), Some(4.0)),
        &geometry_input(depth, world),
        now_ms,
    )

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
            Vec3 {
                x: -17.3,
                y: 0.0,
                z: -11.2,
            },
            Vec3 {
                x: 18.7,
                y: 0.0,
                z: -8.4,
            },
            Vec3 {
                x: 16.2,
                y: 0.0,
                z: 13.9,
            },
            Vec3 {
                x: -12.6,
                y: 0.0,
                z: 15.4,
            },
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
            Vec3 {
                x: 0.5,
                y: 4.0,
                z: -1.0,
            },
            Vec3 {
                x: 1.5,
                y: 4.0,
                z: -1.0,
            },
            Vec3 {
                x: 1.5,
                y: 4.0,
                z: 1.0,
            },
            Vec3 {
                x: 0.5,
                y: 4.0,
                z: 1.0,
            },
        ],
        &[0, 1, 2, 0, 2, 3],
    );
    let mut value = sample();
    value.origin = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    value.velocity = Vec3 {
        x: 2.0,
        y: 10.0,
        z: 0.0,
    };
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
            Vec3 {
                x: -5.0,
                y: 4.0,
                z: -5.0,
            },
            Vec3 {
                x: 5.0,
                y: 4.0,
                z: -5.0,
            },
            Vec3 {
                x: 5.0,
                y: 4.0,
                z: 5.0,
            },
            Vec3 {
                x: -5.0,
                y: 4.0,
                z: 5.0,
            },
        ],
        &[0, 1, 2, 0, 2, 3],
    );
    let mut value = sample();
    value.origin = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    value.velocity = Vec3 {
        x: 0.0,
        y: 10.0,
        z: 0.0,
    };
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
            Vec3 {
                x: -20.0,
                y: 0.0,
                z: -20.0,
            },
            Vec3 {
                x: 20.0,
                y: 0.0,
                z: -20.0,
            },
            Vec3 {
                x: 20.0,
                y: 0.0,
                z: 20.0,
            },
            Vec3 {
                x: -20.0,
                y: 0.0,
                z: 20.0,
            },
            Vec3 {
                x: 3.0,
                y: 0.0,
                z: -2.0,
            },
            Vec3 {
                x: 3.0,
                y: 6.0,
                z: -2.0,
            },
            Vec3 {
                x: 3.0,
                y: 6.0,
                z: 2.0,
            },
            Vec3 {
                x: 3.0,
                y: 0.0,
                z: 2.0,
            },
        ],
        &[0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7],
    );
    let mut value = sample();
    value.origin = Vec3 {
        x: 0.0,
        y: 3.0,
        z: 0.0,
    };
    value.velocity = Vec3 {
        x: 6.0,
        y: 4.0,
        z: 0.0,
    };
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
    let small_result = predict(&request(sample.clone(), Some(0.001)), &geometry, 1_050)
        .expect("small radius landing");
    let large_result = predict(&request(sample, Some(10_000.0)), &geometry, 1_050)
        .expect("large radius landing");

    assert_eq!(small_result.impact, large_result.impact);
    assert_eq!(small_result.path, large_result.path);

}

#[test]
fn downward_motion_with_small_gravity_keeps_positive_horizon() {

    let mut value = sample();
    value.origin = Vec3 {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    };
    value.velocity = Vec3 {
        x: 0.0,
        y: -100_000.0,
        z: 0.0,
    };
    value.acceleration.y = -1.0e-20;
    let result = predict_sample(&value, &floor(), &world(), 1_050).expect("stable downward impact");

    assert!((result.impact.seconds - 0.000_01).abs() < 0.000_000_001);
    assert!(result.impact.seconds > 0.0);

}

#[test]
fn intersects_thin_triangle_without_world_scale_epsilon() {

    let depth = geometry(
        &[
            Vec3 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            },
            Vec3 {
                x: 1.0,
                y: 0.000_001,
                z: 0.0,
            },
            Vec3 {
                x: 1.0,
                y: 0.0,
                z: 0.000_001,
            },
        ],
        &[0, 1, 2],
    );
    let mut value = sample();
    value.origin = Vec3 {
        x: 0.0,
        y: 0.000_000_25,
        z: 0.000_000_25,
    };
    value.velocity = Vec3 {
        x: 1.0,
        y: 0.0,
        z: 0.0,
    };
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
    value.subtype = super::super::__mechanic_observer::Killer::Stalker;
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
            Vec3 {
                x: -1.0,
                y: 0.0,
                z: -1.0,
            },
            Vec3 {
                x: f32::NAN,
                y: 0.0,
                z: 1.0,
            },
            Vec3 {
                x: 1.0,
                y: 0.0,
                z: 1.0,
            },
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
    value.origin = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    value.velocity = Vec3 {
        x: 1.0,
        y: 0.0,
        z: 0.0,
    };
    value.acceleration = Vec3::default();

    assert_eq!(
        predict_sample(&value, &floor(), &world(), 1_050),
        Err(Unavailable::Geometry)
    );

}

#[test]
fn preparation_uses_an_attempt_generation_without_a_fake_projectile() {

    let mut value = sample();
    value.identity.phase = Phase::Preparing {
        attempt: 90,
        generation: 2,
        source: 91,
    };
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
        subtype: super::super::__mechanic_observer::Killer::Cure,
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
            position: Vec3 {
                x: (captured_at_ms - 1_000) as f32 / 100.0,
                y: 0.0,
                z: 0.0,
            },
            position_source: 40,
            lifecycle_source: 10,
            active: Some(true),
            captured_at_ms,
        })
        .collect::<Vec<_>>();
    let request = |observations: Vec<MotionObservation>| CalibrationRequest {
        identity,
        subtype: super::super::__mechanic_observer::Killer::Cure,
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
    worker.mailbox.result.publish((
        1,
        old,
        geometry,
        Err(Unavailable::Inputs),
    ));

    assert_eq!(worker.take(&request, geometry, 1_050), None);

    worker.mailbox.result.publish((
        1,
        request.clone(),
        geometry,
        Err(Unavailable::Inputs),
    ));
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
    worker.mailbox.result.publish((
        1,
        request.clone(),
        geometry,
        Err(Unavailable::Inputs),
    ));

    worker.cancel();

    assert_eq!(worker.take(&request, geometry, 1_050), None);

}

}

}

mod __killer_assists {
use crate::services::players::{
    PlayerKey, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
};
use crate::shared::shared_math::Vec3;

const __max_age_ms: u64 = 100;

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub(crate) struct SourceKey {
    pub(crate) address: usize,
    pub(crate) generation: u64,
}

impl SourceKey {
    fn valid(self) -> bool {

        self.address != 0 && self.generation != 0

    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Observation<T> {
    pub(crate) source: SourceKey,
    pub(crate) captured_at_ms: u64,
    pub(crate) value: T,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct IdentityEvidence {
    pub(crate) data_model: usize,
    pub(crate) local: PlayerKey,
    pub(crate) character: usize,
    pub(crate) subtype: super::__mechanic_observer::Killer,
    pub(crate) ability: SourceKey,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PhaseEvidence {
    pub(crate) ability: SourceKey,
    pub(crate) active: bool,
    pub(crate) controllable: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TargetPart {
    Head,
    UpperTorso,
    Torso,
    HumanoidRootPart,
}

impl TargetPart {
    fn name(self) -> &'static str {

        match self {
            Self::Head => "Head",
            Self::UpperTorso => "UpperTorso",
            Self::Torso => "Torso",
            Self::HumanoidRootPart => "HumanoidRootPart",
        }

    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TargetIdentity {
    pub(crate) player: PlayerKey,
    pub(crate) character: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MetricScope {
    Ability,
    Target(TargetIdentity),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MetricEvidence {
    pub(crate) ability: SourceKey,
    pub(crate) phase: SourceKey,
    pub(crate) scope: MetricScope,
    pub(crate) raw: f32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct AvailabilityEvidence {
    pub(crate) ability: SourceKey,
    pub(crate) phase: SourceKey,
    pub(crate) available: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ViewEvidence {
    pub(crate) ability: SourceKey,
    pub(crate) phase: SourceKey,
    pub(crate) origin: Vec3,
    pub(crate) forward: Vec3,
    pub(crate) max_range: f32,
    pub(crate) minimum_dot: f32,
    pub(crate) target_part: TargetPart,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DirectionEvidence {
    pub(crate) ability: SourceKey,
    pub(crate) phase: SourceKey,
    pub(crate) origin: Vec3,
    pub(crate) forward: Vec3,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LandingKind {
    Observed,
    Derived,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LandingEvidence {
    pub(crate) ability: SourceKey,
    pub(crate) phase: SourceKey,
    pub(crate) kind: LandingKind,
    pub(crate) point: Vec3,
    pub(crate) supported: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ControlState {
    pub(crate) request: SourceKey,
    pub(crate) enabled: bool,
    pub(crate) held: bool,
    pub(crate) focused: bool,
    pub(crate) input_available: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct StalkerEvidence {
    pub(crate) identity: Option<Observation<IdentityEvidence>>,
    pub(crate) phase: Option<Observation<PhaseEvidence>>,
    pub(crate) progress: Option<Observation<MetricEvidence>>,
    pub(crate) resource: Option<Observation<MetricEvidence>>,
    pub(crate) resource_available: Option<Observation<AvailabilityEvidence>>,
    pub(crate) view: Option<Observation<ViewEvidence>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct HiddenMarkEvidence {
    pub(crate) identity: Option<Observation<IdentityEvidence>>,
    pub(crate) phase: Option<Observation<PhaseEvidence>>,
    pub(crate) view: Option<Observation<ViewEvidence>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct HiddenLeapEvidence {
    pub(crate) identity: Option<Observation<IdentityEvidence>>,
    pub(crate) phase: Option<Observation<PhaseEvidence>>,
    pub(crate) view: Option<Observation<DirectionEvidence>>,
    pub(crate) landing: Option<Observation<LandingEvidence>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum HiddenEvidence {
    Mark(HiddenMarkEvidence),
    Leap(HiddenLeapEvidence),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Target {
    pub(crate) key: PlayerKey,
    pub(crate) character: usize,
    pub(crate) part: TargetPart,
    pub(crate) point: Vec3,
    pub(crate) distance: f32,
    pub(crate) facing_dot: f32,
}

impl Target {
    fn identity(self) -> TargetIdentity {

        TargetIdentity {
            player: self.key,
            character: self.character,
        }

    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AssistPath {
    Stalker,
    HiddenMark,
    HiddenLeap,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct AttemptKey {
    pub(crate) request: SourceKey,
    pub(crate) data_model: usize,
    pub(crate) local: PlayerKey,
    pub(crate) local_character: usize,
    pub(crate) identity: SourceKey,
    pub(crate) ability: SourceKey,
    pub(crate) phase: SourceKey,
    pub(crate) progress: Option<SourceKey>,
    pub(crate) resource: Option<SourceKey>,
    pub(crate) availability: Option<SourceKey>,
    pub(crate) view: Option<SourceKey>,
    pub(crate) landing: Option<SourceKey>,
    pub(crate) path: AssistPath,
    pub(crate) target: Option<TargetIdentity>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StalkerOutput {
    pub(crate) target: Target,
    pub(crate) progress: Observation<MetricEvidence>,
    pub(crate) resource: Observation<MetricEvidence>,
    pub(crate) resource_available: Observation<AvailabilityEvidence>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum HiddenOutput {
    Mark(Target),
    Leap {
        landing: Vec3,
        source: SourceKey,
        kind: LandingKind,
        captured_at_ms: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ControlOutput<T> {
    Clear {
        reason: Unavailable,
        attempt: Option<AttemptKey>,
    },
    Preview {
        attempt: AttemptKey,
        output: T,
    },
    Guide {
        attempt: AttemptKey,
        output: T,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Unavailable {
    Disabled,
    NotRequested,
    Focus,
    InputOwner,
    LocalState,
    Identity,
    Phase,
    SourceChanged,
    Progress,
    Resource,
    View,
    Roster,
    NoTarget,
    TargetChanged,
    Landing,
}

impl Unavailable {
    pub(crate) fn stalker_message(self) -> &'static str {

        match self {
            Self::Disabled => "Stalker Assist is off",
            Self::NotRequested => "Hold the configured request key for Stalker Assist",
            Self::Focus => "Stalker guidance cleared because game focus was lost",
            Self::InputOwner => "Stalker target is current, but shared camera input is unavailable",
            Self::LocalState => "Waiting for a fresh actionable local Killer state",
            Self::Identity => "Waiting for an exact current Stalker identity source",
            Self::Phase => "Waiting for a verified current Stalker phase",
            Self::SourceChanged => "Stalker source changed; prior guidance was cleared",
            Self::Progress => "Waiting for fresh Stalker progress bound to this phase",
            Self::Resource => "Waiting for fresh Stalker resource bound to this phase",
            Self::View => "Waiting for a verified current Stalker view and target region",
            Self::Roster => "Waiting for fresh Survivor state",
            Self::NoTarget => "No eligible Survivor has known visibility at the selected point",
            Self::TargetChanged => "The target-bound Stalker attempt changed or became unavailable",
            Self::Landing => "Stalker Assist does not use landing state",
        }

    }

    pub(crate) fn hidden_message(self) -> &'static str {

        match self {
            Self::Disabled => "Hidden Assist is off",
            Self::NotRequested => "Hold the configured request key for Hidden Assist",
            Self::Focus => "Hidden guidance cleared because game focus was lost",
            Self::InputOwner => "Hidden preview is current, but shared camera input is unavailable",
            Self::LocalState => "Waiting for a fresh actionable local Killer state",
            Self::Identity => "Waiting for an exact current Hidden identity source",
            Self::Phase => "Waiting for a verified current Mark or Leap phase",
            Self::SourceChanged => "Hidden mode or source changed; prior guidance was cleared",
            Self::Progress => "Hidden Assist has no inferred progress value",
            Self::Resource => "Hidden Assist has no inferred resource value",
            Self::View => "Waiting for a verified current Hidden view",
            Self::Roster => "Waiting for fresh Survivor state",
            Self::NoTarget => "No eligible Survivor has known visibility at the Mark point",
            Self::TargetChanged => "The target-bound Mark attempt changed or became unavailable",
            Self::Landing => "Waiting for a fresh source-bound supported Leap landing",
        }

    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ScopeKey {
    request: SourceKey,
    data_model: usize,
    local: PlayerKey,
    local_character: usize,
    identity: SourceKey,
    ability: SourceKey,
    phase: SourceKey,
    progress: Option<SourceKey>,
    resource: Option<SourceKey>,
    availability: Option<SourceKey>,
    view: Option<SourceKey>,
    landing: Option<SourceKey>,
    controllable: bool,
    path: AssistPath,
}

impl ScopeKey {
    fn attempt(self, target: Option<TargetIdentity>) -> AttemptKey {

        AttemptKey {
            request: self.request,
            data_model: self.data_model,
            local: self.local,
            local_character: self.local_character,
            identity: self.identity,
            ability: self.ability,
            phase: self.phase,
            progress: self.progress,
            resource: self.resource,
            availability: self.availability,
            view: self.view,
            landing: self.landing,
            path: self.path,
            target,
        }

    }

    fn same_base(self, other: Self) -> bool {

        self.request == other.request
            && self.data_model == other.data_model
            && self.local == other.local
            && self.local_character == other.local_character
            && self.identity == other.identity
            && self.ability == other.ability
            && self.phase == other.phase
            && self.controllable == other.controllable
            && self.path == other.path

    }
}

#[derive(Default)]
struct ControllerState {
    scope: Option<ScopeKey>,
    attempt: Option<AttemptKey>,
    blocked: bool,
    guiding: bool,
}

impl ControllerState {
    fn reset(&mut self) -> Option<AttemptKey> {

        let attempt = self.attempt.take();
        self.scope = None;
        self.blocked = false;
        self.guiding = false;
        attempt

    }

    fn change(&mut self, scope: ScopeKey) -> Option<Option<AttemptKey>> {

        if self.scope.is_some_and(|current| current != scope) {
            let attempt = self.attempt.take();
            self.scope = Some(scope);
            self.blocked = false;
            self.guiding = false;
            Some(attempt)
        } else {
            self.scope = Some(scope);
            None
        }

    }

    fn pause<T>(&mut self, reason: Unavailable) -> ControlOutput<T> {

        self.guiding = false;
        ControlOutput::Clear {
            reason,
            attempt: self.attempt,
        }

    }
}

#[derive(Default)]
pub(crate) struct StalkerController {
    state: ControllerState,
}

impl StalkerController {
    pub(crate) fn clear(&mut self, reason: Unavailable) -> ControlOutput<StalkerOutput> {

        ControlOutput::Clear {
            reason,
            attempt: self.state.reset(),
        }

    }

    pub(crate) fn update(
        &mut self,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        control: ControlState,
        evidence: StalkerEvidence,
        now_ms: u64,
    ) -> ControlOutput<StalkerOutput> {

        if let Some(reason) = control_reason(control) {
            return self.clear(reason);
        }
        if self
            .state
            .scope
            .is_some_and(|scope| scope.request != control.request)
        {
            return self.clear(Unavailable::SourceChanged);
        }
        if let Err(reason) = check_local(local, roster, now_ms) {
            return self.state.pause(reason);
        }
        let identity = match identity(
            evidence.identity,
            super::__mechanic_observer::Killer::Stalker,
            local,
            now_ms,
        ) {
            Ok(identity) => identity,
            Err(reason) => return self.state.pause(reason),
        };
        if phase_ended(evidence.phase, identity.value.ability, now_ms) {
            return self.clear(Unavailable::Phase);
        }
        let phase = match phase(evidence.phase, identity.value.ability, now_ms) {
            Ok(phase) => phase,
            Err(reason) => return self.state.pause(reason),
        };
        let mut scope = scope(control, identity, phase, AssistPath::Stalker);
        if self
            .state
            .scope
            .is_some_and(|current| !current.same_base(scope))
        {
            let attempt = self.state.reset();
            return ControlOutput::Clear {
                reason: Unavailable::SourceChanged,
                attempt,
            };
        }
        let progress = match metric(evidence.progress, scope, Unavailable::Progress, now_ms) {
            Ok(progress) => progress,
            Err(reason) => return self.state.pause(reason),
        };
        let resource = match metric(evidence.resource, scope, Unavailable::Resource, now_ms) {
            Ok(resource) => resource,
            Err(reason) => return self.state.pause(reason),
        };
        let resource_available = match availability(evidence.resource_available, scope, now_ms) {
            Ok(available) => available,
            Err(reason) => return self.state.pause(reason),
        };
        let view = match target_view(evidence.view, scope, now_ms) {
            Ok(view) => view,
            Err(reason) => return self.state.pause(reason),
        };
        scope.progress = Some(progress.source);
        scope.resource = Some(resource.source);
        scope.availability = Some(resource_available.source);
        scope.view = Some(view.source);
        if let Some(attempt) = self.state.change(scope) {
            return ControlOutput::Clear {
                reason: Unavailable::SourceChanged,
                attempt,
            };
        }
        let metric_target = match metric_target(progress.value.scope, resource.value.scope) {
            Ok(target) => target,
            Err(reason) => return self.block(reason),
        };
        let bound = self
            .state
            .attempt
            .and_then(|attempt| attempt.target)
            .or(metric_target);
        if self.state.blocked {
            return self.state.pause(Unavailable::TargetChanged);
        }
        let target = match select(local, roster, view.value, bound, now_ms) {
            Ok(target) => target,
            Err(_) if bound.is_some() => return self.block(Unavailable::TargetChanged),
            Err(reason) => return self.state.pause(reason),
        };
        if !metric_matches(progress.value.scope, target.identity())
            || !metric_matches(resource.value.scope, target.identity())
        {
            return self.block(Unavailable::TargetChanged);
        }
        let attempt = *self
            .state
            .attempt
            .get_or_insert_with(|| scope.attempt(Some(target.identity())));
        let output = StalkerOutput {
            target,
            progress,
            resource,
            resource_available,
        };

        finish(&mut self.state, control, phase.value.controllable, attempt, output)

    }

    fn block(&mut self, reason: Unavailable) -> ControlOutput<StalkerOutput> {

        self.state.blocked = true;
        self.state.pause(reason)

    }
}

#[derive(Default)]
pub(crate) struct HiddenController {
    state: ControllerState,
}

impl HiddenController {
    pub(crate) fn clear(&mut self, reason: Unavailable) -> ControlOutput<HiddenOutput> {

        ControlOutput::Clear {
            reason,
            attempt: self.state.reset(),
        }

    }

    pub(crate) fn update(
        &mut self,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        control: ControlState,
        evidence: Option<HiddenEvidence>,
        now_ms: u64,
    ) -> ControlOutput<HiddenOutput> {

        if let Some(reason) = control_reason(control) {
            return self.clear(reason);
        }
        if self
            .state
            .scope
            .is_some_and(|scope| scope.request != control.request)
        {
            return self.clear(Unavailable::SourceChanged);
        }
        if let Err(reason) = check_local(local, roster, now_ms) {
            return self.state.pause(reason);
        }
        match evidence {
            Some(HiddenEvidence::Mark(evidence)) => {
                self.update_mark(local, roster, control, evidence, now_ms)
            }
            Some(HiddenEvidence::Leap(evidence)) => {
                self.update_leap(local, control, evidence, now_ms)
            }
            None => self.state.pause(Unavailable::Identity),
        }

    }

    fn update_mark(
        &mut self,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        control: ControlState,
        evidence: HiddenMarkEvidence,
        now_ms: u64,
    ) -> ControlOutput<HiddenOutput> {

        let identity = match identity(
            evidence.identity,
            super::__mechanic_observer::Killer::Hidden,
            local,
            now_ms,
        ) {
            Ok(identity) => identity,
            Err(reason) => return self.state.pause(reason),
        };
        if phase_ended(evidence.phase, identity.value.ability, now_ms) {
            return self.clear(Unavailable::Phase);
        }
        let phase = match phase(evidence.phase, identity.value.ability, now_ms) {
            Ok(phase) => phase,
            Err(reason) => return self.state.pause(reason),
        };
        let mut scope = scope(control, identity, phase, AssistPath::HiddenMark);
        if self
            .state
            .scope
            .is_some_and(|current| !current.same_base(scope))
        {
            let attempt = self.state.reset();
            return ControlOutput::Clear {
                reason: Unavailable::SourceChanged,
                attempt,
            };
        }
        let view = match target_view(evidence.view, scope, now_ms) {
            Ok(view) => view,
            Err(reason) => return self.state.pause(reason),
        };
        scope.view = Some(view.source);
        if let Some(attempt) = self.state.change(scope) {
            return ControlOutput::Clear {
                reason: Unavailable::SourceChanged,
                attempt,
            };
        }
        if self.state.blocked {
            return self.state.pause(Unavailable::TargetChanged);
        }
        let bound = self.state.attempt.and_then(|attempt| attempt.target);
        let target = match select(local, roster, view.value, bound, now_ms) {
            Ok(target) => target,
            Err(reason) => {
                self.state.blocked = self.state.attempt.is_some();
                return self.state.pause(if self.state.blocked {
                    Unavailable::TargetChanged
                } else {
                    reason
                });
            }
        };
        let attempt = *self
            .state
            .attempt
            .get_or_insert_with(|| scope.attempt(Some(target.identity())));
        finish(
            &mut self.state,
            control,
            phase.value.controllable,
            attempt,
            HiddenOutput::Mark(target),
        )

    }

    fn update_leap(
        &mut self,
        local: &PlayerSnapshot,
        control: ControlState,
        evidence: HiddenLeapEvidence,
        now_ms: u64,
    ) -> ControlOutput<HiddenOutput> {

        let identity = match identity(
            evidence.identity,
            super::__mechanic_observer::Killer::Hidden,
            local,
            now_ms,
        ) {
            Ok(identity) => identity,
            Err(reason) => return self.state.pause(reason),
        };
        if phase_ended(evidence.phase, identity.value.ability, now_ms) {
            return self.clear(Unavailable::Phase);
        }
        let phase = match phase(evidence.phase, identity.value.ability, now_ms) {
            Ok(phase) => phase,
            Err(reason) => return self.state.pause(reason),
        };
        let mut scope = scope(control, identity, phase, AssistPath::HiddenLeap);
        if self
            .state
            .scope
            .is_some_and(|current| !current.same_base(scope))
        {
            let attempt = self.state.reset();
            return ControlOutput::Clear {
                reason: Unavailable::SourceChanged,
                attempt,
            };
        }
        let view = match direction(evidence.view, scope, now_ms) {
            Ok(view) => view,
            Err(reason) => return self.state.pause(reason),
        };
        let landing = match landing(evidence.landing, scope, now_ms) {
            Ok(landing) => landing,
            Err(reason) => return self.state.pause(reason),
        };
        scope.view = Some(view.source);
        scope.landing = Some(landing.source);
        if let Some(attempt) = self.state.change(scope) {
            return ControlOutput::Clear {
                reason: Unavailable::SourceChanged,
                attempt,
            };
        }
        let attempt = *self
            .state
            .attempt
            .get_or_insert_with(|| scope.attempt(None));
        let output = HiddenOutput::Leap {
            landing: landing.value.point,
            source: landing.source,
            kind: landing.value.kind,
            captured_at_ms: landing.captured_at_ms,
        };
        self.state.guiding = false;
        ControlOutput::Preview { attempt, output }

    }
}

fn finish<T: Copy>(
    state: &mut ControllerState,
    control: ControlState,
    controllable: bool,
    attempt: AttemptKey,
    output: T,
) -> ControlOutput<T> {

    if controllable && control.input_available {
        state.guiding = true;
        ControlOutput::Guide { attempt, output }
    } else if state.guiding {
        state.guiding = false;
        ControlOutput::Clear {
            reason: if controllable {
                Unavailable::InputOwner
            } else {
                Unavailable::Phase
            },
            attempt: Some(attempt),
        }
    } else {
        ControlOutput::Preview { attempt, output }
    }

}

fn control_reason(control: ControlState) -> Option<Unavailable> {

    if !control.enabled {
        Some(Unavailable::Disabled)
    } else if !control.held || !control.request.valid() {
        Some(Unavailable::NotRequested)
    } else if !control.focused {
        Some(Unavailable::Focus)
    } else {
        None
    }

}

fn check_local(
    local: &PlayerSnapshot,
    roster: &PlayerRosterSnapshot,
    now_ms: u64,
) -> Result<(), Unavailable> {

    if !player_fresh(local, now_ms)
        || super::player_role::detect_player_role(local)
            != super::player_role::ViolenceDistrictRole::Killer
        || !super::player_role::can_act(local)
        || !roster_fresh(roster, now_ms)
        || !roster.players.iter().any(|player| {
            player.key == local.key
                && player.character_address == local.character_address
                && roster_player_fresh(roster, player)
                && super::player_role::detect_player_role(player)
                    == super::player_role::ViolenceDistrictRole::Killer
                && super::player_role::can_act(player)
        })
    {
        return Err(Unavailable::LocalState);
    }
    Ok(())

}

fn identity(
    evidence: Option<Observation<IdentityEvidence>>,
    expected: super::__mechanic_observer::Killer,
    local: &PlayerSnapshot,
    now_ms: u64,
) -> Result<Observation<IdentityEvidence>, Unavailable> {

    let evidence = evidence.ok_or(Unavailable::Identity)?;
    if !observation_fresh(evidence.source, evidence.captured_at_ms, now_ms)
        || evidence.value.data_model == 0
        || evidence.value.local != local.key
        || evidence.value.character != local.character_address
        || evidence.value.subtype != expected
        || !evidence.value.ability.valid()
    {
        return Err(Unavailable::Identity);
    }
    Ok(evidence)

}

fn phase(
    evidence: Option<Observation<PhaseEvidence>>,
    ability: SourceKey,
    now_ms: u64,
) -> Result<Observation<PhaseEvidence>, Unavailable> {

    let evidence = evidence.ok_or(Unavailable::Phase)?;
    if !observation_fresh(evidence.source, evidence.captured_at_ms, now_ms)
        || evidence.value.ability != ability
        || !evidence.value.active
    {
        return Err(Unavailable::Phase);
    }
    Ok(evidence)

}

fn phase_ended(
    evidence: Option<Observation<PhaseEvidence>>,
    ability: SourceKey,
    now_ms: u64,
) -> bool {

    evidence.is_some_and(|evidence| {
        observation_fresh(evidence.source, evidence.captured_at_ms, now_ms)
            && evidence.value.ability == ability
            && !evidence.value.active
    })

}

fn scope(
    control: ControlState,
    identity: Observation<IdentityEvidence>,
    phase: Observation<PhaseEvidence>,
    path: AssistPath,
) -> ScopeKey {

    ScopeKey {
        request: control.request,
        data_model: identity.value.data_model,
        local: identity.value.local,
        local_character: identity.value.character,
        identity: identity.source,
        ability: identity.value.ability,
        phase: phase.source,
        progress: None,
        resource: None,
        availability: None,
        view: None,
        landing: None,
        controllable: phase.value.controllable,
        path,
    }

}

fn metric(
    evidence: Option<Observation<MetricEvidence>>,
    scope: ScopeKey,
    unavailable: Unavailable,
    now_ms: u64,
) -> Result<Observation<MetricEvidence>, Unavailable> {

    let evidence = evidence.ok_or(unavailable)?;
    let target_valid = match evidence.value.scope {
        MetricScope::Ability => true,
        MetricScope::Target(target) => {
            target.player.player_address != 0
                && target.player.generation != 0
                && target.character != 0
        }
    };
    if !observation_fresh(evidence.source, evidence.captured_at_ms, now_ms)
        || evidence.value.ability != scope.ability
        || evidence.value.phase != scope.phase
        || !evidence.value.raw.is_finite()
        || !target_valid
    {
        return Err(unavailable);
    }
    Ok(evidence)

}

fn metric_target(
    progress: MetricScope,
    resource: MetricScope,
) -> Result<Option<TargetIdentity>, Unavailable> {

    match (progress, resource) {
        (MetricScope::Ability, MetricScope::Ability) => Ok(None),
        (MetricScope::Target(target), MetricScope::Ability)
        | (MetricScope::Ability, MetricScope::Target(target)) => Ok(Some(target)),
        (MetricScope::Target(left), MetricScope::Target(right)) if left == right => Ok(Some(left)),
        _ => Err(Unavailable::TargetChanged),
    }

}

fn availability(
    evidence: Option<Observation<AvailabilityEvidence>>,
    scope: ScopeKey,
    now_ms: u64,
) -> Result<Observation<AvailabilityEvidence>, Unavailable> {

    let evidence = evidence.ok_or(Unavailable::Resource)?;
    if !observation_fresh(evidence.source, evidence.captured_at_ms, now_ms)
        || evidence.value.ability != scope.ability
        || evidence.value.phase != scope.phase
        || !evidence.value.available
    {
        return Err(Unavailable::Resource);
    }
    Ok(evidence)

}

fn metric_matches(scope: MetricScope, target: TargetIdentity) -> bool {

    matches!(scope, MetricScope::Ability)
        || matches!(scope, MetricScope::Target(bound) if bound == target)

}

fn target_view(
    evidence: Option<Observation<ViewEvidence>>,
    scope: ScopeKey,
    now_ms: u64,
) -> Result<Observation<ViewEvidence>, Unavailable> {

    let evidence = evidence.ok_or(Unavailable::View)?;
    if !observation_fresh(evidence.source, evidence.captured_at_ms, now_ms)
        || evidence.value.ability != scope.ability
        || evidence.value.phase != scope.phase
        || !finite(evidence.value.origin)
        || normalize(evidence.value.forward).is_none()
        || !evidence.value.max_range.is_finite()
        || evidence.value.max_range <= 0.0
        || !evidence.value.minimum_dot.is_finite()
        || !(-1.0..=1.0).contains(&evidence.value.minimum_dot)
    {
        return Err(Unavailable::View);
    }
    Ok(evidence)

}

fn direction(
    evidence: Option<Observation<DirectionEvidence>>,
    scope: ScopeKey,
    now_ms: u64,
) -> Result<Observation<DirectionEvidence>, Unavailable> {

    let evidence = evidence.ok_or(Unavailable::View)?;
    if !observation_fresh(evidence.source, evidence.captured_at_ms, now_ms)
        || evidence.value.ability != scope.ability
        || evidence.value.phase != scope.phase
        || !finite(evidence.value.origin)
        || normalize(evidence.value.forward).is_none()
    {
        return Err(Unavailable::View);
    }
    Ok(evidence)

}

fn landing(
    evidence: Option<Observation<LandingEvidence>>,
    scope: ScopeKey,
    now_ms: u64,
) -> Result<Observation<LandingEvidence>, Unavailable> {

    let evidence = evidence.ok_or(Unavailable::Landing)?;
    if !observation_fresh(evidence.source, evidence.captured_at_ms, now_ms)
        || evidence.value.ability != scope.ability
        || evidence.value.phase != scope.phase
        || !finite(evidence.value.point)
        || !evidence.value.supported
    {
        return Err(Unavailable::Landing);
    }
    Ok(evidence)

}

fn select(
    local: &PlayerSnapshot,
    roster: &PlayerRosterSnapshot,
    view: ViewEvidence,
    bound: Option<TargetIdentity>,
    now_ms: u64,
) -> Result<Target, Unavailable> {

    if !roster_fresh(roster, now_ms) {
        return Err(Unavailable::Roster);
    }
    let forward = normalize(view.forward).ok_or(Unavailable::View)?;
    roster
        .players
        .iter()
        .filter(|player| {
            player.key != local.key
                && roster_player_fresh(roster, player)
                && super::player_role::detect_player_role(player)
                    == super::player_role::ViolenceDistrictRole::Survivor
                && super::player_role::can_act(player)
                && bound.is_none_or(|bound| {
                    bound.player == player.key && bound.character == player.character_address
                })
        })
        .filter_map(|player| {
            let name = view.target_part.name();
            if player.part_visibility.get(name) != Some(&true) {
                return None;
            }
            let point = player.parts.get(name).copied().filter(|point| finite(*point))?;
            let delta = subtract(point, view.origin);
            let distance = length(delta);
            if !distance.is_finite() || distance <= 0.0 || distance > view.max_range {
                return None;
            }
            let facing_dot = dot(forward, scale(delta, distance.recip()));
            (facing_dot.is_finite() && facing_dot >= view.minimum_dot).then_some(Target {
                key: player.key,
                character: player.character_address,
                part: view.target_part,
                point,
                distance,
                facing_dot,
            })
        })
        .max_by(|left, right| {
            left.facing_dot
                .total_cmp(&right.facing_dot)
                .then_with(|| right.distance.total_cmp(&left.distance))
                .then_with(|| right.key.player_address.cmp(&left.key.player_address))
        })
        .ok_or(Unavailable::NoTarget)

}

fn observation_fresh(source: SourceKey, captured_at_ms: u64, now_ms: u64) -> bool {

    source.valid()
        && captured_at_ms != 0
        && captured_at_ms <= now_ms
        && now_ms - captured_at_ms <= __max_age_ms

}

fn roster_fresh(roster: &PlayerRosterSnapshot, now_ms: u64) -> bool {

    roster.status == PlayerRosterStatus::Ready
        && roster.sequence != 0
        && roster.updated_at_ms != 0
        && roster.updated_at_ms <= now_ms
        && now_ms - roster.updated_at_ms <= __max_age_ms

}

fn roster_player_fresh(roster: &PlayerRosterSnapshot, player: &PlayerSnapshot) -> bool {

    player.sequence == roster.sequence
        && player.updated_at_ms == roster.updated_at_ms
        && player.key.player_address != 0
        && player.key.generation != 0
        && player.character_address != 0

}

fn player_fresh(player: &PlayerSnapshot, now_ms: u64) -> bool {

    player.updated_at_ms != 0
        && player.updated_at_ms <= now_ms
        && now_ms - player.updated_at_ms <= __max_age_ms
        && player.key.player_address != 0
        && player.key.generation != 0
        && player.character_address != 0

}

fn normalize(vector: Vec3) -> Option<Vec3> {

    let length = length(vector);

    (length.is_finite() && length > 0.0001).then(|| scale(vector, length.recip()))

}

fn length(vector: Vec3) -> f32 {

    vector.x.hypot(vector.y).hypot(vector.z)

}

fn subtract(left: Vec3, right: Vec3) -> Vec3 {

    Vec3 {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }

}

fn scale(vector: Vec3, amount: f32) -> Vec3 {

    Vec3 {
        x: vector.x * amount,
        y: vector.y * amount,
        z: vector.z * amount,
    }

}

fn dot(left: Vec3, right: Vec3) -> f32 {

    left.x * right.x + left.y * right.y + left.z * right.z

}

fn finite(point: Vec3) -> bool {

    point.x.is_finite()
        && point.y.is_finite()
        && point.z.is_finite()
        && point.x.abs() <= 100_000.0
        && point.y.abs() <= 100_000.0
        && point.z.abs() <= 100_000.0

}

#[cfg(test)]
mod tests {
use super::*;
use std::collections::HashMap;
use std::sync::Arc;

use crate::services::players::PlayerLifeState;

const __now: u64 = 10_000;

fn source(address: usize, generation: u64) -> SourceKey {

    SourceKey {
        address,
        generation,
    }

}

fn observed<T>(address: usize, value: T) -> Observation<T> {

    Observation {
        source: source(address, 1),
        captured_at_ms: __now,
        value,
    }

}

fn point(x: f32, z: f32) -> Vec3 {

    Vec3 { x, y: 0.0, z }

}

fn player(address: usize, team: &str, head: Vec3) -> PlayerSnapshot {

    PlayerSnapshot {
        key: PlayerKey {
            player_address: address,
            generation: 1,
        },
        address,
        character_address: address + 1,
        team_name: Some(team.to_string()),
        health: 100.0,
        max_health: 100.0,
        life_state: PlayerLifeState::Alive,
        visible: Some(true),
        part_visibility: HashMap::from([
            ("Head".to_string(), true),
            ("UpperTorso".to_string(), true),
        ]),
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
    subtype: super::super::__mechanic_observer::Killer,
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

    observed(
        120,
        PhaseEvidence {
            ability: source(110, 1),
            active: true,
            controllable,
        },
    )

}

fn view_for(part: TargetPart) -> Observation<ViewEvidence> {

    observed(
        130,
        ViewEvidence {
            ability: source(110, 1),
            phase: source(120, 1),
            origin: Vec3::default(),
            forward: Vec3 {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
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

    observed(
        155,
        AvailabilityEvidence {
            ability: source(110, 1),
            phase: source(120, 1),
            available,
        },
    )

}

fn stalker(local: &PlayerSnapshot) -> StalkerEvidence {

    StalkerEvidence {
        identity: Some(identity_for(
            local,
            super::super::__mechanic_observer::Killer::Stalker,
        )),
        phase: Some(phase_for(true)),
        progress: Some(metric_for(140, 0.5)),
        resource: Some(metric_for(150, 1.0)),
        resource_available: Some(resource_available(true)),
        view: Some(view_for(TargetPart::Head)),
    }

}

fn hidden_mark(local: &PlayerSnapshot) -> HiddenMarkEvidence {

    HiddenMarkEvidence {
        identity: Some(identity_for(
            local,
            super::super::__mechanic_observer::Killer::Hidden,
        )),
        phase: Some(phase_for(true)),
        view: Some(view_for(TargetPart::Head)),
    }

}

fn hidden_leap(local: &PlayerSnapshot) -> HiddenLeapEvidence {

    HiddenLeapEvidence {
        identity: Some(identity_for(
            local,
            super::super::__mechanic_observer::Killer::Hidden,
        )),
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
    evidence.identity.as_mut().unwrap().value.subtype =
        super::super::__mechanic_observer::Killer::Hidden;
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
    let ControlOutput::Guide { attempt, .. } =
        controller.update(&local, &roster, control(), stalker(&local), __now)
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
    evidence
        .resource_available
        .as_mut()
        .unwrap()
        .value
        .phase
        .generation = 2;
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

}

}
