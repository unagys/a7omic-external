#[cfg(test)]
pub fn speed_divisor_multiplier(accuracy: f32) -> f32 {
    0.7 + (finite(accuracy) - 0.8) * (0.35 / 99.0)
}

pub fn legacy_accuracy_percent(multiplier: f32) -> u8 {
    (((finite(multiplier) - 0.7) / (0.35 / 99.0)) + 0.8)
        .round()
        .clamp(0.0, 100.0) as u8
}

pub fn parry_distance(speed: f32, ping_ms: Option<f32>, accuracy_multiplier: f32) -> f32 {
    let speed = finite(speed).max(0.0);
    let ping = finite(ping_ms.unwrap_or_default()).max(0.0) / 10.0;
    let ping_threshold = (ping / 10.0).clamp(5.0, 17.0);
    let capped_speed = (speed - 9.5).clamp(0.0, 650.0);
    let divisor = (2.4 + capped_speed * 0.002) * distance_accuracy(accuracy_multiplier);
    ping_threshold + (speed / divisor.max(0.001)).max(9.5)
}

pub fn external2_parry_distance(speed: f32, ping_ms: Option<f32>, accuracy_multiplier: f32) -> f32 {
    let speed = finite(speed).max(0.0);
    let ping = finite(ping_ms.unwrap_or_default()).max(0.0);
    let accuracy_multiplier = distance_accuracy(accuracy_multiplier);
    let capped_speed = (speed - 9.5).clamp(0.0, 820.0);
    let speed_divisor = (2.4 + capped_speed * 0.002) * accuracy_multiplier;
    let speed_distance = (speed / speed_divisor.max(0.001)).max(9.5);
    let minimum = if speed > 50.0 { 25.0 } else { 20.0 };
    (speed_distance + ping / 10.0).max(minimum)
}

fn distance_accuracy(value: f32) -> f32 {
    let value = finite(value).clamp(0.0, 2.0);
    if value <= f32::EPSILON { 1.0 } else { value }
}

pub fn auto_spam_target_check(speed: f32, ping_ms: Option<f32>) -> f32 {
    let speed = finite(speed).max(0.0);
    if ping_ms.is_none() {
        return (speed / 5.0).floor().max(30.3).clamp(30.3, 70.0);
    }
    let ping = finite(ping_ms.unwrap_or_default()).max(0.0) / 10.0;
    let ping_factor = ping / 500.0;
    if ping > 0.0 && ping < 130.0 {
        return (speed / 5.0 + ping_factor)
            .floor()
            .max(26.0)
            .clamp(26.0, 70.0);
    }
    if ping > 131.0 && ping < 160.0 {
        return (speed / 4.65 + ping_factor)
            .floor()
            .max(27.25)
            .clamp(27.25, 70.0);
    }
    if ping > 161.0 && ping < 225.0 {
        return (speed / 4.25 + ping_factor)
            .floor()
            .max(29.5)
            .clamp(29.5, 70.0);
    }
    if ping > 226.0 && ping < 500.0 {
        return (speed / 4.0 + ping_factor)
            .floor()
            .max(32.5)
            .clamp(32.5, 80.0);
    }
    30.3
}

fn finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}
