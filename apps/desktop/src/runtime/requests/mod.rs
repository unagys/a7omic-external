use super::*;

pub(crate) fn combat_update_due(
    last_update: Instant,
    now: Instant,
    interval: Duration,
    input_at: Option<Instant>,
) -> bool {

    now.saturating_duration_since(last_update) >= interval || input_at.is_some_and(|at| now >= at)

}

pub(crate) fn combat_wake_interval(interval: Duration, input_at: Option<Instant>, now: Instant) -> Duration {

    input_at.map_or(interval, |at| interval.min(at.saturating_duration_since(now)))

}

pub(crate) fn combat_poll_interval(
    cadence: RuntimeCadence,
    combat_active: bool,
    real_ball: bool,
    local_target: bool,
    ball_tti_ms: Option<f32>,
    trigger_target: bool,
    trigger_pending_ms: Option<u64>,
) -> Duration {

    if !combat_active {
        return Duration::from_millis(16);
    }

    let ball_tti_ms = (real_ball || local_target).then_some(ball_tti_ms).flatten();
    let interval = cadence.control_interval(true, false, false, ball_tti_ms);

    if trigger_target && real_ball && local_target {

        let trigger_interval = if trigger_pending_ms.is_some_and(|pending| pending <= 4) {
            Duration::from_micros(500)
        } else {
            Duration::from_millis(2)
        };
        interval.min(trigger_interval)

    } else {
        interval
    }

}

pub(crate) fn runtime_sleep_interval(
    cadence: RuntimeCadence,
    combat_active: bool,
    universal_busy: bool,
    recording: bool,
    ball_tti_ms: Option<f32>,
) -> Duration {

    (cadence.render_interval() / 2).min(cadence.control_interval(combat_active, universal_busy, recording, ball_tti_ms))

}

mod dispatch;
mod profile_lifecycle;
mod target;
pub(crate) use dispatch::handle_requests;
pub(crate) use profile_lifecycle::{cleanup_profile, disconnect_runtime};
pub(super) use target::{require_session_target, require_target, restore_universal_input};
