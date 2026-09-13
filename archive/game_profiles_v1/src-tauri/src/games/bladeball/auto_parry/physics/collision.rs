#[derive(Clone, Copy, Debug)]
pub enum CollisionGeometry {
    Sphere { radius: f32 },
    Obb { axes: [Vec3; 3], half: Vec3 },
}

impl CollisionGeometry {
    pub fn sphere(radius: f32) -> Self {
        Self::Sphere {
            radius: radius.clamp(0.1, 64.0),
        }
    }

    pub fn obb(rotation: Mat3, size: Vec3, ball_radius: f32, margin: f32) -> Option<Self> {
        if !valid_rotation(rotation) || !valid_size(size) {
            return None;
        }
        let axes = [
            normalized(Vec3 {
                x: rotation.data[0],
                y: rotation.data[3],
                z: rotation.data[6],
            }),
            normalized(Vec3 {
                x: rotation.data[1],
                y: rotation.data[4],
                z: rotation.data[7],
            }),
            normalized(Vec3 {
                x: rotation.data[2],
                y: rotation.data[5],
                z: rotation.data[8],
            }),
        ];
        let expansion = ball_radius.clamp(0.1, 20.0) + margin.clamp(0.0, 4.0);
        Some(Self::Obb {
            axes,
            half: Vec3 {
                x: size.x * 0.5 + expansion,
                y: size.y * 0.5 + expansion,
                z: size.z * 0.5 + expansion,
            },
        })
    }

    pub fn bounding_radius(self) -> f32 {
        match self {
            Self::Sphere { radius } => radius,
            Self::Obb { half, .. } => length(half),
        }
    }

    pub fn distance_outside(self, relative: Vec3) -> f32 {
        match self {
            Self::Sphere { radius } => (length(relative) - radius).max(0.0),
            Self::Obb { axes, half } => {
                let local = to_local(relative, axes);
                length(Vec3 {
                    x: (local.x.abs() - half.x).max(0.0),
                    y: (local.y.abs() - half.y).max(0.0),
                    z: (local.z.abs() - half.z).max(0.0),
                })
            }
        }
    }

    pub fn contains(self, relative: Vec3) -> bool {
        self.distance_outside(relative) <= f32::EPSILON
    }

    pub fn ray_toi(self, relative: Vec3, velocity: Vec3, horizon: f32) -> Option<f32> {
        match self {
            Self::Sphere { radius } => sphere_toi(relative, velocity, radius, horizon),
            Self::Obb { axes, half } => slab_toi(
                to_local(relative, axes),
                to_local(velocity, axes),
                half,
                horizon,
            ),
        }
    }

    pub fn segment_toi(self, start: Vec3, end: Vec3, duration: f32) -> Option<f32> {
        if duration <= 0.0 {
            return self.contains(end).then_some(0.0);
        }
        self.ray_toi(start, scale(sub(end, start), 1.0 / duration), duration)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PhysicsPrediction {
    pub time_to_impact: Option<f32>,
    pub predicted_miss: f32,
    pub approach_dot: f32,
    pub curve_score: f32,
    pub swept_contact: bool,
    pub inside: bool,
    pub safe_curve_hold: bool,
    pub hard_distance: f32,
}

pub fn predict(
    estimate: MotionEstimate,
    geometry: CollisionGeometry,
    required_lead: f32,
) -> PhysicsPrediction {
    let candidates = [Some(estimate.paced_velocity), estimate.raw_velocity];

    let mut time_to_impact: Option<f32> = None;
    let mut predicted_miss = f32::INFINITY;
    for velocity in candidates.into_iter().flatten() {
        if !valid_vec(velocity) || length(velocity) < __MIN_SPEED {
            continue;
        }
        if let Some(toi) = geometry.ray_toi(estimate.relative, velocity, __LINEAR_HORIZON) {
            let adjusted = acceleration_adjusted_toi(
                toi,
                length(velocity),
                estimate.closing_acceleration_high,
            );
            time_to_impact = Some(time_to_impact.map_or(adjusted, |current| current.min(adjusted)));
        }
        predicted_miss = predicted_miss.min(sampled_miss(
            estimate.relative,
            velocity,
            Vec3::default(),
            geometry,
        ));
    }

    for velocity in [estimate.latest_velocity, estimate.fast_velocity]
        .map(|velocity| bounded_recent_velocity(estimate.paced_velocity, velocity))
    {
        if !valid_vec(velocity) || length(velocity) < __MIN_SPEED {
            continue;
        }
        if let Some(toi) = geometry.ray_toi(estimate.relative, velocity, __LINEAR_HORIZON) {
            time_to_impact = Some(time_to_impact.map_or(toi, |current| current.min(toi)));
        }
        predicted_miss = predicted_miss.min(sampled_miss(
            estimate.relative,
            velocity,
            Vec3::default(),
            geometry,
        ));
    }

    let curve_toi = curved_toi(estimate, geometry);
    if let Some(value) = curve_toi.time {
        time_to_impact = Some(time_to_impact.map_or(value, |current| current.min(value)));
    }
    predicted_miss = predicted_miss.min(curve_toi.miss);
    let inside = geometry.contains(estimate.relative);
    let swept_contact = estimate
        .previous_relative
        .and_then(|previous| geometry.segment_toi(previous, estimate.relative, 1.0))
        .is_some();
    if inside || swept_contact {
        time_to_impact = Some(0.0);
    }
    let required_lead = required_lead.clamp(0.0, 0.250);
    let safe_curve_hold = estimate.distinct_segments >= 3
        && estimate.span_ms >= 24.0
        && !inside
        && !swept_contact
        && predicted_miss > 1.0
        && time_to_impact.is_none_or(|time| time > required_lead + 0.012);
    let hard_distance = geometry.bounding_radius()
        + accelerated_travel(
            estimate.closing_high.max(0.0),
            estimate.closing_acceleration_high,
            required_lead,
        );

    PhysicsPrediction {
        time_to_impact,
        predicted_miss,
        approach_dot: estimate.closing_speed / estimate.relative_speed.max(1.0),
        curve_score: length(estimate.lateral_acceleration) / estimate.relative_speed.max(1.0),
        swept_contact,
        inside,
        safe_curve_hold,
        hard_distance,
    }
}

pub fn bounded_recent_velocity(paced: Vec3, candidate: Vec3) -> Vec3 {
    let speed = length(candidate);
    let limit = length(paced) * __RECENT_SPEED_RATIO + __RECENT_SPEED_MARGIN;
    if !speed.is_finite() || speed <= limit || speed <= f32::EPSILON {
        candidate
    } else {
        scale(candidate, limit / speed)
    }
}

pub fn valid_rotation(rotation: Mat3) -> bool {
    if !rotation.data.iter().all(|value| value.is_finite()) {
        return false;
    }
    let axes = [
        Vec3 {
            x: rotation.data[0],
            y: rotation.data[3],
            z: rotation.data[6],
        },
        Vec3 {
            x: rotation.data[1],
            y: rotation.data[4],
            z: rotation.data[7],
        },
        Vec3 {
            x: rotation.data[2],
            y: rotation.data[5],
            z: rotation.data[8],
        },
    ];
    if axes
        .iter()
        .any(|axis| !(0.85..=1.15).contains(&length(*axis)))
    {
        return false;
    }
    if dot(axes[0], axes[1]).abs() >= 0.15
        || dot(axes[0], axes[2]).abs() >= 0.15
        || dot(axes[1], axes[2]).abs() >= 0.15
    {
        return false;
    }
    let determinant = dot(axes[0], cross(axes[1], axes[2])).abs();
    (0.75..=1.25).contains(&determinant)
}
use super::*;
