use super::*;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct FittedMotion {
    pub(super) velocity: Vec3,
    pub(super) acceleration: Vec3,
    pub(super) acceleration_ready: bool,
    pub(super) confidence: f32,
    pub(super) valid: bool,
}

pub(super) fn fit_motion(
    history: &MotionHistory,
    frame: &CombatFrame,
    settings: &UniversalMotionSettings,
) -> FittedMotion {
    if history.samples.len() < 4 {
        return FittedMotion::default();
    }
    let first = history.samples.front().copied().unwrap();
    let last = history.samples.back().copied().unwrap();
    let span = last.timestamp.saturating_sub(first.timestamp);
    if span < Duration::from_millis(24) {
        return FittedMotion::default();
    }
    let times = history
        .samples
        .iter()
        .map(|sample| {
            -(last
                .timestamp
                .saturating_sub(sample.timestamp)
                .as_secs_f32())
        })
        .collect::<Vec<_>>();
    let points = history
        .samples
        .iter()
        .map(|sample| sample.position)
        .collect::<Vec<_>>();
    let mut weights = times
        .iter()
        .map(|time| 0.5_f32.powf((-*time * 1_000.0) / settings.recent_half_life_ms.max(1.0)))
        .collect::<Vec<_>>();
    let mut linear = LinearFit::default();
    for _ in 0..2 {
        let Some(next) = weighted_linear_fit(&times, &points, &weights) else {
            return FittedMotion::default();
        };
        linear = next;
        for (index, point) in points.iter().enumerate() {
            let expected = add_vec3(linear.position, scale_vec3(linear.velocity, times[index]));
            let residual = point.distance(expected);
            let huber = if residual <= settings.residual_threshold_studs {
                1.0
            } else {
                settings.residual_threshold_studs / residual.max(f32::EPSILON)
            };
            let recency =
                0.5_f32.powf((-times[index] * 1_000.0) / settings.recent_half_life_ms.max(1.0));
            weights[index] = recency * huber;
        }
    }
    let residual_rms = weighted_residual_rms(&times, &points, &weights, linear);
    let sample_factor = (history.samples.len() as f32 / 8.0).min(1.0);
    let span_factor = (duration_ms(span) / 80.0).min(1.0);
    let freshness_ms = duration_ms(frame.timestamp_qpc.saturating_sub(last.timestamp));
    let freshness_factor = (1.0 - freshness_ms / 50.0).clamp(0.0, 1.0);
    let residual_factor =
        (1.0 - residual_rms / settings.residual_threshold_studs.max(0.01)).clamp(0.0, 1.0);
    let confidence = sample_factor
        .min(span_factor)
        .min(freshness_factor)
        .min(residual_factor);
    let acceleration = (history.samples.len() >= 8 && span >= Duration::from_millis(80))
        .then(|| weighted_quadratic_acceleration(&times, &points, &weights))
        .flatten();
    FittedMotion {
        velocity: linear.velocity,
        acceleration: acceleration.unwrap_or_default(),
        acceleration_ready: acceleration.is_some(),
        confidence,
        valid: true,
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct LinearFit {
    position: Vec3,
    velocity: Vec3,
}

fn weighted_linear_fit(times: &[f32], points: &[Vec3], weights: &[f32]) -> Option<LinearFit> {
    if times.len() != points.len() || points.len() != weights.len() || times.len() < 2 {
        return None;
    }
    let sum_w = weights.iter().sum::<f32>();
    if !sum_w.is_finite() || sum_w <= f32::EPSILON {
        return None;
    }
    let mean_t = times
        .iter()
        .zip(weights)
        .map(|(time, weight)| time * weight)
        .sum::<f32>()
        / sum_w;
    let mean = points
        .iter()
        .zip(weights)
        .fold(Vec3::default(), |total, (point, weight)| {
            add_vec3(total, scale_vec3(*point, *weight))
        });
    let mean = scale_vec3(mean, sum_w.recip());
    let denominator = times
        .iter()
        .zip(weights)
        .map(|(time, weight)| weight * (*time - mean_t).powi(2))
        .sum::<f32>();
    if !denominator.is_finite() || denominator <= f32::EPSILON {
        return None;
    }
    let numerator = times.iter().zip(points).zip(weights).fold(
        Vec3::default(),
        |total, ((time, point), weight)| {
            add_vec3(
                total,
                scale_vec3(sub_vec3(*point, mean), weight * (*time - mean_t)),
            )
        },
    );
    let velocity = scale_vec3(numerator, denominator.recip());
    let position = sub_vec3(mean, scale_vec3(velocity, mean_t));
    (finite_vec3(position) && finite_vec3(velocity)).then_some(LinearFit { position, velocity })
}

fn weighted_residual_rms(times: &[f32], points: &[Vec3], weights: &[f32], fit: LinearFit) -> f32 {
    let sum_w = weights.iter().sum::<f32>();
    if sum_w <= f32::EPSILON {
        return f32::INFINITY;
    }
    let squared = times
        .iter()
        .zip(points)
        .zip(weights)
        .map(|((time, point), weight)| {
            let expected = add_vec3(fit.position, scale_vec3(fit.velocity, *time));
            let residual = point.distance(expected);
            weight * residual * residual
        })
        .sum::<f32>();
    (squared / sum_w).sqrt()
}

fn weighted_quadratic_acceleration(
    times: &[f32],
    points: &[Vec3],
    weights: &[f32],
) -> Option<Vec3> {
    let mut matrix = [[0.0_f32; 3]; 3];
    for (time, weight) in times.iter().zip(weights) {
        let basis = [1.0, *time, time * time];
        for row in 0..3 {
            for column in 0..3 {
                matrix[row][column] += weight * basis[row] * basis[column];
            }
        }
    }
    let solve_axis = |axis: fn(Vec3) -> f32| {
        let mut right = [0.0_f32; 3];
        for ((time, point), weight) in times.iter().zip(points).zip(weights) {
            let basis = [1.0, *time, time * time];
            for row in 0..3 {
                right[row] += weight * basis[row] * axis(*point);
            }
        }
        solve_three(matrix, right).map(|value| value[2] * 2.0)
    };
    let result = Vec3 {
        x: solve_axis(|value| value.x)?,
        y: solve_axis(|value| value.y)?,
        z: solve_axis(|value| value.z)?,
    };
    finite_vec3(result).then_some(result)
}

fn solve_three(mut matrix: [[f32; 3]; 3], mut right: [f32; 3]) -> Option<[f32; 3]> {
    for pivot in 0..3 {
        let best = (pivot..3).max_by(|left, right_row| {
            matrix[*left][pivot]
                .abs()
                .total_cmp(&matrix[*right_row][pivot].abs())
        })?;
        if matrix[best][pivot].abs() <= 1.0e-8 {
            return None;
        }
        if best != pivot {
            matrix.swap(best, pivot);
            right.swap(best, pivot);
        }
        let divisor = matrix[pivot][pivot];
        for value in matrix[pivot].iter_mut().skip(pivot) {
            *value /= divisor;
        }
        right[pivot] /= divisor;
        let pivot_row = matrix[pivot];
        for row in 0..3 {
            if row == pivot {
                continue;
            }
            let factor = matrix[row][pivot];
            for (column, pivot_value) in pivot_row.iter().enumerate().skip(pivot) {
                matrix[row][column] -= factor * pivot_value;
            }
            right[row] -= factor * right[pivot];
        }
    }
    right.iter().all(|value| value.is_finite()).then_some(right)
}
