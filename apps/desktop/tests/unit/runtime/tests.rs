use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{
    FeatureKeys, RecorderKey, RuntimeCadence, cached_settings, capture_ready, combat_error_key, combat_poll_interval,
    combat_update_due, combat_wake_interval, player_samples_needed, recording_activity, runtime_sleep_interval,
    sample_fps, update_focus_gate, worker_panic_reason,
};
use crate::games::bladeball::combat::CombatActivity;
use crate::games::runtime::GameCapabilities;
use crate::settings::AppSettings;
use crate::state::{AffinityStatus, SharedState};

#[test]
fn diagnostic_delete_requires_a_fresh_press_in_the_target_window() {

    let mut key = RecorderKey::default();
    assert!(!key.sample_delete(true, true));
    assert!(!key.sample_delete(true, true));
    assert!(!key.sample_delete(false, true));
    assert!(key.sample_delete(true, true));
    assert!(!key.sample_delete(true, true));
    assert!(!key.sample_delete(false, true));
    assert!(!key.sample_delete(true, false));
    assert!(!key.sample_delete(true, true));
    assert!(!key.sample_delete(false, true));
    assert!(key.sample_delete(true, true));

}
use super::gameplay::combat_input_ready;

#[test]
fn a_stalled_target_revokes_combat_input_until_frames_resume() {

    assert!(combat_input_ready(Some(300.0), false));
    assert!(!combat_input_ready(Some(0.0), false));
    assert!(!combat_input_ready(Some(0.0), false));
    assert!(combat_input_ready(Some(2.5), false));
    assert!(combat_input_ready(Some(480.0), false));

}

#[test]
fn missing_frame_telemetry_is_not_a_zero_or_an_input_frame_cap() {

    assert!(combat_input_ready(None, false));
    for fps in [0.01, 1.0, 30.0, 60.0, 120.0, 480.0] {
        assert!(combat_input_ready(Some(fps), false));
    }
    for fps in [f32::NAN, f32::INFINITY, -1.0] {
        assert!(!combat_input_ready(Some(fps), false));
    }

}

#[test]
fn opening_the_menu_revokes_combat_input_without_waiting_for_focus_loss() {

    for fps in [None, Some(0.0), Some(300.0), Some(480.0)] {
        assert!(!combat_input_ready(fps, true));
    }
    assert!(combat_input_ready(Some(300.0), false));
    assert!(!combat_input_ready(Some(0.0), false));

}

#[test]
fn fps_and_ping_do_not_request_players_or_inactive_hold_features() {

    let capabilities = GameCapabilities {
        combat: true,
        recorder: true,
        ranked: true,
        ..Default::default()
    };
    let mut settings = AppSettings::default();
    settings.application.preferences.behavior.display_fps = true;
    settings.application.preferences.behavior.display_ping = true;
    settings.auto_parry.enabled = true;
    settings.esp.ability_esp = true;

    assert!(!player_samples_needed(capabilities, &settings, false, false, false, false));
    assert!(player_samples_needed(capabilities, &settings, true, false, false, false));
    assert!(player_samples_needed(capabilities, &settings, false, true, false, false));
    assert!(player_samples_needed(capabilities, &settings, false, false, true, false));
    assert!(player_samples_needed(capabilities, &settings, false, false, false, true));
    assert!(!player_samples_needed(GameCapabilities::default(), &settings, true, true, true, true));

}

#[test]
fn player_consumers_keep_sampling_and_universal_keeps_its_shared_pipeline() {

    let capabilities = GameCapabilities {
        combat: true,
        recorder: true,
        ranked: true,
        ..Default::default()
    };
    let consumers: [fn(&mut AppSettings); 11] = [
        |settings| settings.esp.enabled = true,
        |settings| settings.ball_stats.debug_target = true,
        |settings| settings.ball_stats.parry_visualizer = true,
        |settings| settings.ball_stats.targeting = true,
        |settings| settings.ball_stats.speed = true,
        |settings| settings.ball_stats.peak_speed = true,
        |settings| settings.ball_stats.distance = true,
        |settings| settings.ball_stats.dot = true,
        |settings| settings.ball_stats.curve_check = true,
        |settings| settings.ranked_tracker.enabled = true,
        |settings| settings.application.preferences.behavior.staff_detection = true,
    ];
    for enable in consumers {

        let mut settings = AppSettings::default();
        enable(&mut settings);
        assert!(player_samples_needed(capabilities, &settings, false, false, false, false));

    }
    let universal = GameCapabilities { universal_tools: true, ..Default::default() };
    assert!(player_samples_needed(universal, &AppSettings::default(), false, false, false, false));

}

#[test]
fn capture_gate_fails_closed() {

    let pending = AffinityStatus::default();
    assert!(!capture_ready(true, &pending));

    let applied = AffinityStatus { requested: true, applied: true, affinity: 0x11, error: None };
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
    let fps = sample_fps(&mut last_rendered_at, &mut smoothed_fps, start + Duration::from_millis(16)).unwrap();

    assert!((62.0..=63.0).contains(&fps));

}

#[test]
fn active_runtime_only_uses_sub_millisecond_polling_for_an_imminent_ball() {

    let cadence = RuntimeCadence::for_refresh_hz(479.0);

    assert_eq!(
        combat_poll_interval(cadence, true, true, true, Some(20.0), false, None),
        Duration::from_micros(500)
    );
    assert_eq!(
        combat_poll_interval(cadence, true, true, true, Some(80.0), false, None),
        Duration::from_millis(2)
    );
    assert_eq!(
        combat_poll_interval(cadence, true, false, false, None, false, None),
        Duration::from_millis(4)
    );
    assert_eq!(
        combat_poll_interval(cadence, false, false, false, None, false, None),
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
fn spam_slot_runs_before_ball_poll_interval() {

    let start = Instant::now();
    let period = Duration::from_micros(2_000);
    let ball_interval = Duration::from_millis(4);

    let due = Some(start + period);
    assert!(!combat_update_due(start, start + Duration::from_millis(1), ball_interval, due));
    assert!(combat_update_due(start, start + period, ball_interval, due));
    assert!(!combat_update_due(start, start + period, ball_interval, None));
    assert!(combat_update_due(start, start + ball_interval, ball_interval, None));

}

#[test]
fn spam_deadline_keeps_work_time_out_of_the_next_wait() {

    let start = Instant::now();
    let period = Duration::from_millis(2);
    let due = Some(start + period);

    assert_eq!(combat_wake_interval(period, due, start + Duration::from_micros(750)), Duration::from_micros(1_250));
    assert_eq!(combat_wake_interval(period, due, start + Duration::from_millis(3)), Duration::ZERO);
    assert_eq!(combat_wake_interval(period, None, start), period);
    assert_eq!(combat_wake_interval(Duration::from_micros(500), due, start), Duration::from_micros(500));

}

#[test]
fn trigger_target_shortens_control_poll_without_speeding_other_targets() {

    let cadence = RuntimeCadence::for_refresh_hz(240.0);
    assert_eq!(
        combat_poll_interval(cadence, true, true, true, Some(300.0), true, None),
        Duration::from_millis(2)
    );
    assert_eq!(
        combat_poll_interval(cadence, true, true, true, Some(300.0), true, Some(3)),
        Duration::from_micros(500)
    );
    assert_eq!(
        combat_poll_interval(cadence, true, true, false, Some(300.0), true, Some(3)),
        Duration::from_millis(4)
    );

}

#[test]
fn runtime_refreshes_cadence_from_the_fastest_display() {

    let runtime = include_str!("../../../src/runtime/run/worker.rs");

    assert!(runtime.contains("RuntimeCadence::for_system()"));
    assert!(runtime.contains("cadence_refresh_interval"));
    assert!(!runtime.contains("RuntimeCadence::for_window"));

}

#[test]
fn recorder_keeps_live_combat_and_shadows_only_when_everything_is_off() {

    let requested = CombatActivity {
        assist: false,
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

    let (shadow, recording_input) =
        recording_activity(CombatActivity { humanizer: true, auto_curve: true, ..Default::default() }, true);
    assert!(shadow.auto_parry);
    assert!(shadow.humanizer);
    assert!(!shadow.auto_curve);
    assert!(!shadow.triggerbot);
    assert!(!shadow.auto_spam);
    assert!(!shadow.manual_spam);
    assert!(!recording_input);

    let (live, recording_input) =
        recording_activity(CombatActivity { auto_parry: true, auto_curve: true, ..requested }, true);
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
    next.application.preferences.behavior.fast_loading = !next.application.preferences.behavior.fast_loading;
    state.replace_settings(next);
    let third = cached_settings(&state, &mut keys);

    assert!(!Arc::ptr_eq(&first, &third));

}
