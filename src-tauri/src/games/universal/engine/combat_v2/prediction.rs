use super::*;

pub(super) fn predict_target(
    base: Vec3,
    estimate: MotionEstimate,
    frame: &CombatFrame,
    targeting: &UniversalTargetingSettings,
    dispatch_latency_ms: f32,
) -> Result<(Vec3, PredictionTiming, [Option<Vec2>; 17]), CombatDropReason> {
    let settings = &targeting.prediction;
    let capture_age_ms = duration_ms(
        frame
            .timestamp_qpc
            .saturating_sub(frame.world_timestamp_qpc),
    );
    let dispatch_ms = dispatch_latency_ms.max(0.0);
    if !settings.enabled || settings.motion_model == UniversalMotionModel::Current {
        return Ok((
            base,
            PredictionTiming {
                capture_age_ms,
                dispatch_ms,
                ..Default::default()
            },
            [None; 17],
        ));
    }
    if estimate.resolved_velocity.is_none() {
        return Ok((
            base,
            PredictionTiming {
                capture_age_ms,
                dispatch_ms,
                ..Default::default()
            },
            [None; 17],
        ));
    }
    let ping_available = frame
        .ping_timestamp_qpc
        .filter(|timestamp| {
            frame.timestamp_qpc.saturating_sub(*timestamp) <= Duration::from_secs(1)
        })
        .and(frame.ping_ms)
        .filter(|value| value.is_finite() && *value >= 0.0);
    let network_ratio = match settings.network_model {
        UniversalNetworkModel::Unknown | UniversalNetworkModel::ServerRewind => 0.0,
        UniversalNetworkModel::ClientEvaluated => 0.5,
        UniversalNetworkModel::Manual => settings.network_ratio.clamp(0.0, 0.5),
    };
    let network_ms = ping_available.unwrap_or_default() * network_ratio;
    let (horizontal_ms, vertical_ms, effective_lead_ms) = match settings.lead_mode {
        UniversalLeadMode::SnapshotOnly => (0.0, 0.0, 0.0),
        UniversalLeadMode::ManualTime => {
            let horizontal = (capture_age_ms + dispatch_ms + settings.manual_horizontal_ms)
                .clamp(0.0, settings.max_effective_ms);
            let vertical = (capture_age_ms + dispatch_ms + settings.manual_vertical_ms)
                .clamp(0.0, settings.max_effective_ms);
            (horizontal, vertical, horizontal.max(vertical))
        }
        UniversalLeadMode::AutoLatency => {
            let effective = (capture_age_ms + dispatch_ms + network_ms + settings.user_bias_ms)
                .clamp(0.0, settings.max_effective_ms);
            let capped = if estimate.confidence < targeting.motion.history_confidence
                && targeting.motion.source == UniversalMotionSource::AutoResolver
            {
                effective.min(50.0)
            } else {
                effective
            };
            (capped, capped, capped)
        }
    };
    let velocity = estimate.resolved_velocity.unwrap_or_default();
    let horizontal_seconds = horizontal_ms / 1_000.0;
    let vertical_seconds = vertical_ms / 1_000.0;
    let mut predicted = Vec3 {
        x: base.x + velocity.x * horizontal_seconds,
        y: base.y + velocity.y * vertical_seconds,
        z: base.z + velocity.z * horizontal_seconds,
    };
    let mut trajectory_screen = [None; 17];
    match settings.motion_model {
        UniversalMotionModel::Current | UniversalMotionModel::ConstantVelocity => {}
        UniversalMotionModel::ConstantAcceleration => {
            if estimate.confidence >= targeting.motion.acceleration_confidence
                && let Some(acceleration) = estimate.acceleration
            {
                predicted.x += 0.5 * acceleration.x * horizontal_seconds.powi(2);
                predicted.y += 0.5 * acceleration.y * vertical_seconds.powi(2);
                predicted.z += 0.5 * acceleration.z * horizontal_seconds.powi(2);
            }
        }
        UniversalMotionModel::Projectile => {
            if !settings.projectile.available || settings.projectile.launch_speed <= 0.0 {
                return Err(CombatDropReason::ProjectileUnavailable);
            }
            if targeting.wallcheck && !frame.capabilities.trajectory {
                return Err(CombatDropReason::TrajectoryUnverified);
            }
            let dispatch_target = Vec3 {
                x: base.x + velocity.x * horizontal_seconds,
                y: base.y + velocity.y * vertical_seconds,
                z: base.z + velocity.z * horizontal_seconds,
            };
            let (aim_point, flight_time) =
                solve_projectile(frame.camera_position, dispatch_target, velocity, settings)
                    .ok_or(CombatDropReason::ProjectileNoSolution)?;
            predicted = aim_point;
            trajectory_screen = projectile_path_screen(
                frame.camera_position,
                aim_point,
                flight_time,
                settings,
                frame,
            );
        }
    }
    if !finite_vec3(predicted) {
        return Err(CombatDropReason::InvalidPrediction);
    }
    Ok((
        predicted,
        PredictionTiming {
            capture_age_ms,
            dispatch_ms,
            network_ms,
            effective_lead_ms,
        },
        trajectory_screen,
    ))
}

pub(super) fn solve_projectile(
    origin: Vec3,
    target: Vec3,
    velocity: Vec3,
    settings: &UniversalPredictionSettings,
) -> Option<(Vec3, f32)> {
    let projectile = settings.projectile;
    let minimum = 0.010_f32.max(projectile.launch_delay_ms / 1_000.0);
    let maximum = (projectile.max_flight_ms / 1_000.0).clamp(minimum, 2.0);
    let gravity = Vec3 {
        x: 0.0,
        y: -projectile.gravity,
        z: 0.0,
    };
    let error = |time: f32| {
        let flight = (time - projectile.launch_delay_ms / 1_000.0).max(0.0);
        let future = add_vec3(target, scale_vec3(velocity, time));
        let displacement = sub_vec3(
            sub_vec3(future, origin),
            scale_vec3(gravity, 0.5 * flight * flight),
        );
        vec3_length(displacement) - projectile.launch_speed * flight - projectile.radius.max(0.0)
    };
    let aim_point = |time: f32| {
        let flight = (time - projectile.launch_delay_ms / 1_000.0).max(0.0);
        let future = add_vec3(target, scale_vec3(velocity, time));
        sub_vec3(future, scale_vec3(gravity, 0.5 * flight * flight))
    };
    let mut left = minimum;
    let mut left_error = error(left);
    if left_error.is_finite() && left_error <= 0.0 {
        return Some((aim_point(left), left));
    }
    let mut time = minimum + 0.005;
    while time <= maximum + f32::EPSILON {
        let right_error = error(time);
        if left_error.is_finite()
            && right_error.is_finite()
            && left_error.signum() != right_error.signum()
        {
            let mut right = time;
            for _ in 0..24 {
                let middle = (left + right) * 0.5;
                let middle_error = error(middle);
                if middle_error.signum() == left_error.signum() {
                    left = middle;
                    left_error = middle_error;
                } else {
                    right = middle;
                }
            }
            let intercept = (left + right) * 0.5;
            return Some((aim_point(intercept), intercept));
        }
        left = time;
        left_error = right_error;
        time += 0.005;
    }
    None
}

pub(super) fn projectile_path_screen(
    origin: Vec3,
    aim_point: Vec3,
    total_time: f32,
    settings: &UniversalPredictionSettings,
    frame: &CombatFrame,
) -> [Option<Vec2>; 17] {
    let mut points = [None; 17];
    let flight_time = (total_time - settings.projectile.launch_delay_ms / 1_000.0).max(0.0);
    let Some(direction) = normalize(sub_vec3(aim_point, origin)) else {
        return points;
    };
    let launch_velocity = scale_vec3(direction, settings.projectile.launch_speed);
    let gravity = Vec3 {
        x: 0.0,
        y: -settings.projectile.gravity,
        z: 0.0,
    };
    for (index, point) in points.iter_mut().enumerate() {
        let elapsed = flight_time * index as f32 / 16.0;
        let world = add_vec3(
            add_vec3(origin, scale_vec3(launch_velocity, elapsed)),
            scale_vec3(gravity, 0.5 * elapsed * elapsed),
        );
        *point = world_to_screen(
            world,
            frame.matrix,
            frame.bounds.width as f32,
            frame.bounds.height as f32,
        );
    }
    points
}
