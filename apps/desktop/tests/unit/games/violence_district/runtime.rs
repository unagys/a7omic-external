use super::*;
use std::cell::Cell;

fn frame(sampled_at: &[Option<Instant>]) -> InputFrame<'_> {

    let max_age = Duration::from_millis(100);
    InputFrame { allowed: true, sampled_at, max_age }

}

#[test]
fn stale_world_with_fresh_local_does_not_call_input_sink() {

    let now = Instant::now();
    let samples = [Some(now - Duration::from_millis(101)), Some(now)];
    let input = frame(&samples);
    let calls = Cell::new(0);

    let result = input.run_if_fresh(now, || {

        calls.set(calls.get() + 1);
        "sent"

    });

    assert_eq!((calls.get(), result), (0, None));

}

#[test]
fn fresh_world_with_stale_local_does_not_call_input_sink() {

    let now = Instant::now();
    let samples = [Some(now), Some(now - Duration::from_millis(101))];
    let input = frame(&samples);
    let calls = Cell::new(0);

    let result = input.run_if_fresh(now, || {

        calls.set(calls.get() + 1);
        "sent"

    });

    assert_eq!((calls.get(), result), (0, None));

}

#[test]
fn missing_world_capture_does_not_call_input_sink() {

    let now = Instant::now();
    let samples = [None, Some(now)];
    let input = frame(&samples);
    let calls = Cell::new(0);

    let result = input.run_if_fresh(now, || {

        calls.set(calls.get() + 1);
        "sent"

    });

    assert_eq!((calls.get(), result), (0, None));

}

#[test]
fn missing_local_capture_does_not_call_input_sink() {

    let now = Instant::now();
    let samples = [Some(now), None];
    let input = frame(&samples);
    let calls = Cell::new(0);

    let result = input.run_if_fresh(now, || {

        calls.set(calls.get() + 1);
        "sent"

    });

    assert_eq!((calls.get(), result), (0, None));

}

#[test]
fn future_capture_does_not_call_input_sink() {

    let now = Instant::now();
    for world in [false, true] {

        let future = Some(now + Duration::from_nanos(1));
        let samples = if world {
            [future, Some(now)]
        } else {
            [Some(now), future]
        };
        let input = frame(&samples);
        let calls = Cell::new(0);
        let result = input.run_if_fresh(now, || {

            calls.set(calls.get() + 1);
            "sent"

        });

        assert_eq!((calls.get(), result), (0, None));

    }

}

#[test]
fn closed_external_gate_does_not_call_input_sink_for_fresh_data() {

    let now = Instant::now();
    let samples = [Some(now), Some(now)];
    let mut input = frame(&samples);
    input.allowed = false;
    let calls = Cell::new(0);

    let result = input.run_if_fresh(now, || {

        calls.set(calls.get() + 1);
        "sent"

    });

    assert_eq!((calls.get(), result), (0, None));

}

#[test]
fn capture_at_age_limit_calls_input_sink_once_and_returns_receipt() {

    let now = Instant::now();
    let samples = [Some(now), Some(now)];
    let input = frame(&samples);
    let calls = Cell::new(0);

    let result = input.run_if_fresh(now + input.max_age, || {

        calls.set(calls.get() + 1);
        "sent"

    });

    assert_eq!((calls.get(), result), (1, Some("sent")));

}

#[test]
fn data_expiring_after_frame_entry_does_not_call_input_sink() {

    let now = Instant::now();
    let samples = [Some(now), Some(now)];
    let input = frame(&samples);
    let calls = Cell::new(0);
    assert!(input.is_fresh(now));

    let result = input.run_if_fresh(now + input.max_age + Duration::from_nanos(1), || {

        calls.set(calls.get() + 1);
        "sent"

    });

    assert_eq!((calls.get(), result), (0, None));

}

#[test]
fn fresh_dispatch_preserves_input_sink_error() {

    let now = Instant::now();
    let samples = [Some(now), Some(now)];
    let input = frame(&samples);
    let calls = Cell::new(0);

    let result = input.run_if_fresh(now, || {

        calls.set(calls.get() + 1);
        Err::<(), _>("input failed")

    });

    assert_eq!((calls.get(), result), (1, Some(Err("input failed"))));

}

#[test]
fn local_only_input_does_not_require_a_player_roster_capture() {

    let now = Instant::now();
    let samples = [Some(now)];
    let input = frame(&samples);
    let calls = Cell::new(0);

    let result = input.run_if_fresh(now, || {

        calls.set(calls.get() + 1);
        "sent"

    });

    assert_eq!((calls.get(), result), (1, Some("sent")));

}

#[test]
fn empty_capture_set_does_not_call_input_sink() {

    let now = Instant::now();
    let input = frame(&[]);
    let calls = Cell::new(0);

    let result = input.run_if_fresh(now, || {

        calls.set(calls.get() + 1);
        "sent"

    });

    assert_eq!((calls.get(), result), (0, None));

}

#[test]
fn stale_player_frame_blocks_each_runtime_binding_without_replacing_previous_receipt() {

    let auth = AuthService::new(crate::auth_services::AuthControl::default());
    let mut runtime = RuntimeEngine::new(auth);
    runtime.state.last_action = Some("previous".to_string());
    runtime.state.last_action_reason = "previous receipt".to_string();
    runtime.state.input_dispatched = true;
    let now = Instant::now();
    let samples = [Some(now - Duration::from_millis(101)), Some(now)];
    let input = frame(&samples);

    for key in [1, 2, 65] {

        assert!(!runtime.dispatch_binding("new attempt", key, &input));
        assert_eq!(runtime.state.runtime_status, "input_blocked");
        assert_eq!(runtime.state.last_action.as_deref(), Some("previous"));
        assert_eq!(runtime.state.last_action_reason, "previous receipt");
        assert!(runtime.state.input_dispatched);

    }

}

#[test]
fn current_failed_dispatch_does_not_reuse_previous_success() {

    let auth = AuthService::new(crate::auth_services::AuthControl::default());
    let mut runtime = RuntimeEngine::new(auth);
    runtime.state.input_dispatched = true;

    let dispatched = runtime.finish_dispatch("new attempt", Some(Err("input failed".to_string())));

    assert!(!dispatched);
    assert!(!runtime.state.input_dispatched);
    assert_eq!(runtime.state.runtime_status, "input_dispatch_failed");
    assert_eq!(runtime.state.last_action.as_deref(), Some("new attempt"));

}
