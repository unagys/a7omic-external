use super::motion::MotionSample;
use super::*;

pub(super) fn replication_interval(samples: &VecDeque<MotionSample>) -> f32 {
    let mut newer = None;
    let mut maximum = 0.0_f32;
    let mut count = 0;
    for sample in samples.iter().rev().copied() {
        if !sample.ball_update {
            continue;
        }
        let Some(newer_sample) = newer else {
            newer = Some(sample);
            continue;
        };
        let Some(elapsed) = newer_sample.at.checked_duration_since(sample.at) else {
            newer = Some(sample);
            continue;
        };
        newer = Some(sample);
        if elapsed < __MIN_SEGMENT || elapsed > Duration::from_millis(200) {
            continue;
        }
        maximum = maximum.max(elapsed.as_secs_f32() * 1_000.0);
        count += 1;
        if count == 6 {
            break;
        }
    }
    maximum
}

pub(super) fn latest_ball_velocity(samples: &VecDeque<MotionSample>) -> Option<Vec3> {
    let mut updates = samples.iter().rev().filter(|sample| sample.ball_update);
    let newer = updates.next()?;
    let older = updates.next()?;
    let elapsed = newer.at.checked_duration_since(older.at)?;
    if elapsed < __MIN_SEGMENT || elapsed > Duration::from_millis(200) {
        return None;
    }
    let velocity = scale(
        sub(newer.ball_position, older.ball_position),
        1.0 / elapsed.as_secs_f32(),
    );
    valid_vec(velocity).then_some(velocity)
}

pub(super) fn paced_velocity(samples: &VecDeque<MotionSample>) -> Option<Vec3> {
    let latest = *samples.back()?;
    for older in samples.iter().rev().skip(1) {
        let elapsed = latest.at.checked_duration_since(older.at)?;
        if elapsed < __PACED_MIN_WINDOW {
            continue;
        }
        if elapsed > __PACED_MAX_WINDOW {
            break;
        }
        let velocity = scale(
            sub(latest.relative(), older.relative()),
            1.0 / elapsed.as_secs_f32(),
        );
        if valid_vec(velocity) && length(velocity) >= __MIN_SPEED {
            return Some(velocity);
        }
    }
    None
}
