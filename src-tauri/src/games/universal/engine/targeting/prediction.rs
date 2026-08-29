use super::*;

const __MAX_SNAPSHOT_EXTRAPOLATION_MS: u64 = 20;

pub(in crate::games::universal::engine) fn prediction_age_ms(
    updated_at_ms: u64,
    observed_at_ms: u64,
) -> u64 {
    if updated_at_ms == 0 || observed_at_ms <= updated_at_ms {
        return 0;
    }
    observed_at_ms
        .saturating_sub(updated_at_ms)
        .min(__MAX_SNAPSHOT_EXTRAPOLATION_MS)
}

pub(in crate::games::universal::engine) fn predict_silent_position(
    position: Vec3,
    velocity: Option<Vec3>,
    settings: &UniversalSilentAimSettings,
    age_ms: u64,
) -> Vec3 {
    if !settings.prediction_enabled {
        return position;
    }
    let velocity = prediction_velocity(velocity);
    let (horizontal, vertical) = aged_prediction_factors(
        settings.prediction_time_x,
        settings.prediction_time_y,
        settings.prediction_type,
        settings.prediction_math_mode,
        age_ms,
    );
    Vec3 {
        x: position.x + velocity.x * horizontal,
        y: position.y + velocity.y * vertical,
        z: position.z + velocity.z * horizontal,
    }
}

pub(in crate::games::universal::engine) fn predict_aim_position(
    position: Vec3,
    velocity: Option<Vec3>,
    settings: &UniversalAimbotSettings,
    age_ms: u64,
) -> Vec3 {
    if !settings.prediction_enabled {
        return position;
    }
    let velocity = prediction_velocity(velocity);
    let (horizontal, vertical) = aged_prediction_factors(
        settings.prediction_time_x,
        settings.prediction_time_y,
        settings.prediction_type,
        settings.prediction_math_mode,
        age_ms,
    );
    let mut predicted = Vec3 {
        x: position.x + velocity.x * horizontal,
        y: position.y + velocity.y * vertical,
        z: position.z + velocity.z * horizontal,
    };
    if velocity.y < -5.0 {
        if settings.fall_multiplier_enabled {
            predicted.y += settings.fall_multiplier_value * velocity.y * 0.1;
        }
        if settings.invert_fall {
            predicted.y += -velocity.y * settings.invert_fall_multiplier * 0.1;
        }
        if settings.dampen_fall && settings.dampen_fall_multiplier.abs() > f32::EPSILON {
            predicted.y += (velocity.y / settings.dampen_fall_multiplier) * 0.1;
        }
    }
    predicted
}

pub(in crate::games::universal::engine) fn predict_trigger_position(
    position: Vec3,
    velocity: Option<Vec3>,
    settings: &UniversalTriggerbotSettings,
    age_ms: u64,
) -> Vec3 {
    if !settings.prediction_enabled {
        return position;
    }
    let velocity = prediction_velocity(velocity);
    let (horizontal, vertical) = aged_prediction_factors(
        settings.prediction_time_x,
        settings.prediction_time_y,
        settings.prediction_type,
        settings.prediction_math_mode,
        age_ms,
    );
    Vec3 {
        x: position.x + velocity.x * horizontal,
        y: position.y + velocity.y * vertical,
        z: position.z + velocity.z * horizontal,
    }
}

fn aged_prediction_factors(
    horizontal: f32,
    vertical: f32,
    prediction_type: UniversalPredictionType,
    mode: UniversalPredictionMathMode,
    age_ms: u64,
) -> (f32, f32) {
    let (horizontal, vertical) = prediction_factors(horizontal, vertical, prediction_type, mode);
    let age = age_ms.min(__MAX_SNAPSHOT_EXTRAPOLATION_MS) as f32 / 1_000.0;
    (horizontal + age, vertical + age)
}

fn prediction_velocity(velocity: Option<Vec3>) -> Vec3 {
    let velocity = velocity.unwrap_or_default();
    if [velocity.x, velocity.y, velocity.z]
        .into_iter()
        .all(f32::is_finite)
    {
        velocity
    } else {
        Vec3::default()
    }
}

pub(in crate::games::universal::engine) fn prediction_factors(
    horizontal: f32,
    vertical: f32,
    prediction_type: UniversalPredictionType,
    mode: UniversalPredictionMathMode,
) -> (f32, f32) {
    let mut horizontal = horizontal / 100.0;
    let mut vertical = vertical / 100.0;
    if mode == UniversalPredictionMathMode::Divide {
        horizontal = if horizontal > 0.0 {
            horizontal.recip()
        } else {
            0.0
        };
        vertical = if vertical > 0.0 {
            vertical.recip()
        } else {
            0.0
        };
    }
    if prediction_type == UniversalPredictionType::Exponential {
        horizontal = horizontal.powi(2);
        vertical = vertical.powi(2);
    }
    (horizontal, vertical)
}
