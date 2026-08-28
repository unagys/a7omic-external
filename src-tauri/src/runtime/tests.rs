use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{
    FeatureKeys, RuntimeCadence, cached_settings, capture_ready, combat_error_key,
    combat_poll_interval, recording_activity, runtime_sleep_interval, sample_fps, ui_toggle_active,
    update_focus_gate, worker_panic_reason,
};
use crate::games::bladeball::combat::CombatActivity;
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
        &mut focus_lost_at,
    ));
    assert!(update_focus_gate(
        true,
        false,
        now,
        &mut armed,
        &mut focus_lost_at,
    ));
    assert!(update_focus_gate(
        false,
        false,
        now,
        &mut armed,
        &mut focus_lost_at,
    ));
    assert!(update_focus_gate(
        false,
        true,
        now + Duration::from_millis(25),
        &mut armed,
        &mut focus_lost_at,
    ));
    assert!(update_focus_gate(
        false,
        false,
        now + Duration::from_millis(50),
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
    assert!(!update_focus_gate(
        false,
        true,
        now + Duration::from_millis(225),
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
fn active_runtime_only_uses_sub_millisecond_polling_for_an_imminent_ball() {
    let cadence = RuntimeCadence::for_refresh_hz(479.0);

    assert_eq!(
        combat_poll_interval(cadence, true, true, true, Some(20.0)),
        Duration::from_micros(500)
    );
    assert_eq!(
        combat_poll_interval(cadence, true, true, true, Some(80.0)),
        Duration::from_millis(2)
    );
    assert_eq!(
        combat_poll_interval(cadence, true, false, false, None),
        Duration::from_millis(4)
    );
    assert_eq!(
        combat_poll_interval(cadence, false, false, false, None),
        Duration::from_millis(16)
    );
    assert_eq!(
        runtime_sleep_interval(cadence, true, false, false, Some(20.0)),
        Duration::from_micros(500)
    );
    assert_eq!(
        runtime_sleep_interval(cadence, false, true, false, None),
        cadence.render_interval() / 2
    );
}

#[test]
fn runtime_refreshes_cadence_from_the_fastest_display() {
    let runtime = include_str!("run.rs");

    assert!(runtime.contains("RuntimeCadence::for_system()"));
    assert!(runtime.contains("__CADENCE_REFRESH_INTERVAL"));
    assert!(!runtime.contains("RuntimeCadence::for_window"));
}

#[test]
fn recorder_keeps_live_combat_and_shadows_only_when_everything_is_off() {
    let requested = CombatActivity {
        auto_parry: false,
        triggerbot: true,
        ability_triggerbot: true,
        auto_spam: true,
        manual_spam: true,
        humanizer: true,
        auto_curve: true,
    };
    let (live, recording_input) = recording_activity(requested, true);

    assert_eq!(live, requested);
    assert!(recording_input);

    let (shadow, recording_input) = recording_activity(
        CombatActivity {
            humanizer: true,
            auto_curve: true,
            ..Default::default()
        },
        true,
    );
    assert!(shadow.auto_parry);
    assert!(shadow.humanizer);
    assert!(!shadow.auto_curve);
    assert!(!shadow.triggerbot);
    assert!(!shadow.auto_spam);
    assert!(!shadow.manual_spam);
    assert!(!recording_input);

    let (live, recording_input) = recording_activity(
        CombatActivity {
            auto_parry: true,
            auto_curve: true,
            ..requested
        },
        true,
    );
    assert!(live.auto_parry);
    assert!(live.auto_curve);
    assert!(recording_input);
}

#[test]
fn successful_pulses_do_not_look_like_immediate_errors() {
    assert_eq!(combat_error_key(Some("sent 1/1")), None);
    assert_eq!(
        combat_error_key(Some("batch 7 sent 8/8 pulses (16/16 events) in 0.10 ms")),
        None
    );
    assert_eq!(
        combat_error_key(Some("SendInput transferred 0/16 spam events")),
        Some("SendInput transferred 0/16 spam events".to_string())
    );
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
    state.replace_settings(next);
    let third = cached_settings(&state, &mut keys);

    assert!(!Arc::ptr_eq(&first, &third));
}

#[test]
fn ability_esp_ignores_legacy_hidden_key_state() {
    let mut previous_down = true;

    assert!(ui_toggle_active(true, &mut previous_down));
    assert!(!previous_down);
    assert!(!ui_toggle_active(false, &mut previous_down));
    assert!(!previous_down);
}
