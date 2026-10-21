use super::*;

#[test]
fn a_stale_cancel_preserves_the_current_operation() {

    let control = NativeControl::default();
    control.inner.revision.store(41, Ordering::Release);
    {

        let mut mailbox = control.inner.mailbox.lock().unwrap();
        mailbox.state.revision = "41".into();
        mailbox.state.status = "applied".into();

    }
    assert!(control.cancel("40").is_err());
    assert_eq!(control.inner.revision.load(Ordering::Acquire), 41);
    assert!(current(&control.inner, 41).is_ok());
    let state = control.cancel("41").unwrap();
    assert_eq!(state.revision, "42");
    assert_eq!(state.status, "restoring");
    assert!(current(&control.inner, 41).is_err());

}

#[test]
fn cancelling_idle_or_an_unstarted_request_does_not_leave_restoration_pending() {

    let control = NativeControl::default();
    assert_eq!(control.state().unwrap().status, "idle");
    assert_eq!(control.cancel("0").unwrap().revision, "0");
    control.inner.revision.store(1, Ordering::Release);
    {

        let mut mailbox = control.inner.mailbox.lock().unwrap();
        mailbox.state.revision = "1".into();
        mailbox.state.status = "queued".into();

    }
    assert_eq!(control.cancel("1").unwrap().status, "restoring");
    acknowledge_idle(&control.inner);
    let state = control.state().unwrap();
    assert_eq!(state.status, "idle");
    assert_eq!(state.revision, "2");
    assert!(state.assets.is_empty());

}

#[test]
fn camera_refresh_waits_for_visibility_then_restores_the_observed_distance() {

    let mut zoom = Zoom::new(8.0);
    for distance in [8.0, 8.0, 5.0, 0.5] {

        assert_eq!(zoom.key(false, distance), Some(u16::from(b'I')));
        assert_eq!(zoom.stage, 0);

    }
    assert_eq!(zoom.key(true, 0.5), Some(u16::from(b'O')));
    assert_eq!(zoom.key(false, 5.0), Some(u16::from(b'O')));
    assert_eq!(zoom.key(false, 8.1), None);
    assert_eq!(zoom.key(false, 7.8), None);
    assert_eq!(zoom.stage, 2);

}

#[test]
fn camera_refresh_leaves_first_person_before_waiting_for_the_renderer() {

    let mut zoom = Zoom::new(0.5);
    assert_eq!(zoom.key(true, 0.5), Some(u16::from(b'O')));
    assert_eq!(zoom.key(false, 1.0), Some(u16::from(b'O')));
    assert_eq!(zoom.key(false, 2.0), None);

}

#[test]
fn camera_refresh_accepts_float_drift_at_the_original_zoom_limit() {

    let mut zoom = Zoom::new(37.590_656);
    assert_eq!(zoom.key(true, 0.5), Some(u16::from(b'O')));
    assert_eq!(zoom.key(false, 37.58), Some(u16::from(b'O')));
    assert_eq!(zoom.key(false, 37.590_637), None);
    assert_eq!(zoom.stage, 2);

}

#[test]
fn shutdown_revokes_writes_even_when_the_revision_matches() {

    let inner = Inner::default();
    inner.revision.store(9, Ordering::Release);
    assert!(current(&inner, 9).is_ok());
    inner.closing.store(true, Ordering::Release);
    assert!(current(&inner, 9).is_err());

}
