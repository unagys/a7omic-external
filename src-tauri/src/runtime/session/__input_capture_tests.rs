use super::*;

fn capture() -> Capture {
    Capture {
        mailbox: Arc::new(Mailbox::default()),
        running: Arc::new(AtomicBool::new(false)),
        thread: None,
        source: None,
        sample: None,
        epoch: 0,
    }
}

fn publish(capture: &Capture, source: Source, started: Instant, reason: Option<&'static str>) {
    capture.mailbox.result.publish(Sample {
        source,
        started,
        reason: Ok(reason),
    });
}

#[test]
fn closed_menu_needs_a_fresh_observation_and_new_requests_do_not_starve_it() {
    let now = Instant::now();
    let mut capture = capture();
    assert!(capture.refresh(1, 2, now).is_some());
    let source = capture.source.unwrap();
    publish(&capture, source, now, None);
    for _ in 0..100 {
        assert_eq!(capture.refresh(1, 2, now), None);
    }
    assert!(
        capture
            .refresh(1, 2, now + __max_age + Duration::from_nanos(1))
            .is_some()
    );
}

#[test]
fn menu_open_and_unreadable_state_block_until_a_new_closed_sample() {
    let now = Instant::now();
    let mut capture = capture();
    capture.refresh(1, 2, now);
    let source = capture.source.unwrap();
    publish(&capture, source, now, Some("Roblox menu is active"));
    assert_eq!(
        capture.refresh(1, 2, now).as_deref(),
        Some("Roblox menu is active")
    );
    capture.mailbox.result.publish(Sample {
        source,
        started: now,
        reason: Err("read failed".into()),
    });
    assert_eq!(capture.refresh(1, 2, now).as_deref(), Some("read failed"));
    publish(&capture, source, now, None);
    assert_eq!(capture.refresh(1, 2, now), None);
}

#[test]
fn focus_loss_rejects_an_in_flight_closed_result_from_the_previous_focus() {
    let now = Instant::now();
    let mut capture = capture();
    capture.refresh(1, 2, now);
    let old_source = capture.source.unwrap();
    publish(&capture, old_source, now, None);
    assert_eq!(capture.refresh(1, 2, now), None);
    capture.pause();
    let epoch = capture.epoch;
    capture.pause();
    assert_eq!(capture.epoch, epoch);
    publish(&capture, old_source, now, None);
    assert!(capture.refresh(1, 2, now).is_some());
    publish(
        &capture,
        capture.source.unwrap(),
        now,
        Some("Roblox menu is active"),
    );
    assert_eq!(
        capture.refresh(1, 2, now).as_deref(),
        Some("Roblox menu is active")
    );
}

#[test]
fn changed_process_sources_and_future_timestamps_never_reuse_input_permission() {
    let now = Instant::now();
    let mut capture = capture();
    capture.refresh(1, 2, now);
    let old_source = capture.source.unwrap();
    for (data_model, service) in [(3, 2), (3, 4)] {
        publish(&capture, old_source, now, None);
        assert!(capture.refresh(data_model, service, now).is_some());
    }
    publish(
        &capture,
        capture.source.unwrap(),
        now + Duration::from_secs(1),
        None,
    );
    assert!(capture.refresh(3, 4, now).is_some());
}
