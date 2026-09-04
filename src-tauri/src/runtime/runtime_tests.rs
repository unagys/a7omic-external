use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{
    FeatureKeys, RuntimeCadence, cached_settings, capture_ready, sample_fps, update_focus_gate,
    worker_panic_reason,
};
use crate::settings::AppSettings;
use crate::state::{AffinityStatus, SharedState};

#[test]
fn capture_gate_fails_closed() {
    let pending = AffinityStatus::default();
    assert!(!capture_ready(true, &pending));
    let applied = AffinityStatus {
        requested: true,
        applied: true,
        affinity: 0x11,
        error: None,
    };
    assert!(capture_ready(true, &applied));
    assert!(capture_ready(false, &pending));
}

#[test]
fn focus_gate_requires_the_target_first() {
    let mut armed = false;
    let mut focus_lost_at = None;
    let now = Instant::now();
    assert!(!update_focus_gate(
        false,
        true,
        now,
        &mut armed,
        &mut focus_lost_at
    ));
    assert!(update_focus_gate(
        true,
        false,
        now,
        &mut armed,
        &mut focus_lost_at
    ));
    assert!(update_focus_gate(
        false,
        false,
        now,
        &mut armed,
        &mut focus_lost_at,
    ));
    assert!(!update_focus_gate(
        false,
        false,
        now + Duration::from_millis(200),
        &mut armed,
        &mut focus_lost_at,
    ));
}

#[test]
fn samples_fps_from_consecutive_rendered_frames() {
    let start = Instant::now();
    let mut last_rendered_at = None;
    let mut smoothed_fps = None;
    assert_eq!(
        sample_fps(&mut last_rendered_at, &mut smoothed_fps, start),
        None
    );
    let fps = sample_fps(
        &mut last_rendered_at,
        &mut smoothed_fps,
        start + Duration::from_millis(16),
    )
    .unwrap();
    assert!((62.0..=63.0).contains(&fps));
}

#[test]
fn runtime_refreshes_cadence_from_the_fastest_display() {
    let runtime = include_str!("run.rs");
    assert!(runtime.contains("RuntimeCadence::for_system()"));
    assert!(runtime.contains("__CADENCE_REFRESH_INTERVAL"));
}

#[test]
fn universal_control_never_runs_slower_than_the_display() {
    let cadence = RuntimeCadence::for_refresh_hz(479.0);
    assert!(cadence.control_interval(false, true, false, false, None) <= cadence.render_interval());
}

#[test]
fn worker_panic_reason_keeps_the_original_message() {
    let payload = Box::new("visibility overflow") as Box<dyn std::any::Any + Send>;
    assert_eq!(worker_panic_reason(payload.as_ref()), "visibility overflow");
}

#[test]
fn hot_settings_are_cloned_only_when_the_revision_changes() {
    let state = SharedState::with_settings(AppSettings::default());
    let mut keys = FeatureKeys::default();
    let first = cached_settings(&state, &mut keys);
    let second = cached_settings(&state, &mut keys);
    assert!(Arc::ptr_eq(&first, &second));
    let mut next = (*first).clone();
    next.application.preferences.behavior.fast_loading =
        !next.application.preferences.behavior.fast_loading;
    state
        .commit_settings_with(None, |_| Ok((next, ())), |_| Ok(()))
        .unwrap();
    let third = cached_settings(&state, &mut keys);
    assert!(!Arc::ptr_eq(&first, &third));
}
