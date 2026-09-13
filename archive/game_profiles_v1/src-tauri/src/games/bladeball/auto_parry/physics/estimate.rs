pub(crate) fn robust_velocity(
    segments: &[Segment],
    now: Instant,
    select: impl Fn(&Segment) -> Vec3,
) -> Vec3 {
    let start = segments.len().saturating_sub(12);
    let values = &segments[start..];
    let mut xs = [0.0; 12];
    let mut ys = [0.0; 12];
    let mut zs = [0.0; 12];
    for (index, segment) in values.iter().enumerate() {
        let value = select(segment);
        xs[index] = value.x;
        ys[index] = value.y;
        zs[index] = value.z;
    }
    let initial = Vec3 {
        x: median(&mut xs[..values.len()]),
        y: median(&mut ys[..values.len()]),
        z: median(&mut zs[..values.len()]),
    };
    let mut residuals = [0.0; 12];
    for (index, segment) in values.iter().enumerate() {
        residuals[index] = length(sub(select(segment), initial));
    }
    let residual_median = median(&mut residuals[..values.len()]);
    let mut deviations = [0.0; 12];
    for (index, residual) in residuals[..values.len()].iter().enumerate() {
        deviations[index] = (*residual - residual_median).abs();
    }
    let scale_value = (1.4826 * median(&mut deviations[..values.len()])).max(1.0);
    let cutoff = 1.5 * scale_value;
    let mut total = Vec3::default();
    let mut total_weight = 0.0;
    for segment in values {
        let value = select(segment);
        let residual = length(sub(value, initial));
        let huber = if residual <= cutoff {
            1.0
        } else {
            cutoff / residual.max(0.001)
        };
        let age = segment
            .at
            .and_then(|at| now.checked_duration_since(at))
            .unwrap_or_default()
            .as_secs_f32();
        let weight = huber * (-age / 0.032).exp();
        total = add(total, scale(value, weight));
        total_weight += weight;
    }
    if total_weight <= f32::EPSILON {
        initial
    } else {
        scale(total, 1.0 / total_weight)
    }
}

pub(crate) fn velocity_sigma(segments: &[Segment], estimate: Vec3) -> f32 {
    let start = segments.len().saturating_sub(12);
    let mut residuals = [0.0; 12];
    let values = &segments[start..];
    for (index, segment) in values.iter().enumerate() {
        residuals[index] = length(sub(segment.relative_velocity, estimate));
    }
    let center = median(&mut residuals[..values.len()]);
    let mut deviations = [0.0; 12];
    for (index, residual) in residuals[..values.len()].iter().enumerate() {
        deviations[index] = (*residual - center).abs();
    }
    1.4826 * median(&mut deviations[..values.len()])
}

pub(crate) fn acceleration(segments: &[Segment], relative: Vec3, velocity: Vec3) -> (Vec3, f32) {
    if segments.len() < 2 {
        return (Vec3::default(), 0.0);
    }
    let start = segments.len().saturating_sub(12);
    let recent = &segments[start..];
    let mut accelerations = [Vec3::default(); 4];
    let mut closing_accelerations = [0.0; 4];
    let mut count = 0;
    for newer_index in (1..recent.len()).rev() {
        let Some(newer_at) = recent[newer_index].at else {
            continue;
        };
        for older_index in (0..newer_index).rev() {
            let Some(older_at) = recent[older_index].at else {
                continue;
            };
            let Some(elapsed) = newer_at.checked_duration_since(older_at) else {
                continue;
            };
            if elapsed < __ACCELERATION_MIN_WINDOW {
                continue;
            }
            if elapsed > __ACCELERATION_MAX_WINDOW {
                break;
            }
            let dt = elapsed.as_secs_f32();
            accelerations[count] = scale(
                sub(
                    recent[newer_index].relative_velocity,
                    recent[older_index].relative_velocity,
                ),
                1.0 / dt,
            );
            closing_accelerations[count] =
                ((recent[newer_index].closing - recent[older_index].closing) / dt).max(0.0);
            count += 1;
            break;
        }
        if count == accelerations.len() {
            break;
        }
    }
    if count == 0 {
        return (Vec3::default(), 0.0);
    }
    let mut xs = [0.0; 4];
    let mut ys = [0.0; 4];
    let mut zs = [0.0; 4];
    for (index, value) in accelerations[..count].iter().enumerate() {
        xs[index] = value.x;
        ys[index] = value.y;
        zs[index] = value.z;
    }
    let raw = Vec3 {
        x: median(&mut xs[..count]),
        y: median(&mut ys[..count]),
        z: median(&mut zs[..count]),
    };
    let direction = normalized(velocity);
    let mut lateral = sub(raw, scale(direction, dot(raw, direction)));
    let lateral_limit = length(velocity).max(1.0) * 15.0;
    let lateral_length = length(lateral);
    if lateral_length > lateral_limit {
        lateral = scale(lateral, lateral_limit / lateral_length);
    }
    let acceleration_limit = length(velocity).max(1.0) * 15.0;
    let closing_high = closing_accelerations[..count]
        .iter()
        .copied()
        .fold(0.0, f32::max)
        .min(acceleration_limit);
    let radial = normalized(relative);
    if dot(lateral, radial).abs() > lateral_limit {
        lateral = scale(lateral, lateral_limit / dot(lateral, radial).abs());
    }
    (lateral, closing_high)
}
use super::*;
