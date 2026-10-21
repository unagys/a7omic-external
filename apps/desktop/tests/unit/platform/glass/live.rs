use super::*;

#[test]
fn live_crop_preserves_padding_and_negative_monitor_origins() {

    let bounds = RECT { left: -1920, top: -1080, right: 0, bottom: 0 };
    assert_eq!(live_crop(bounds, (-1820, -1030), (20, 10), 2).unwrap(), [98, 48, 122, 62]);

}

#[test]
fn live_crop_rejects_unsigned_sizes_and_coordinate_overflow() {

    let bounds = RECT::default();
    for (position, size, padding) in [
        ((0, 0), (u32::MAX, 1), 0),
        ((0, 0), (1, u32::MAX), 0),
        ((0, 0), (1, 1), -1),
        ((0, 0), (1, 1), i32::MAX),
        ((i32::MIN, 0), (1, 1), 1),
        ((i32::MAX, 0), (1, 1), 0),
        ((0, 0), (0, 1), 0),
        ((0, 0), (1, 1), 1),
    ] {
        assert!(live_crop(bounds, position, size, padding).is_err());
    }
    let extreme_origin = RECT { left: i32::MIN, ..Default::default() };
    assert!(live_crop(extreme_origin, (i32::MAX, 0), (1, 1), 0).is_err());

}

#[test]
fn failed_live_startup_revokes_the_capture_owner() {

    let active = Arc::new(AtomicBool::new(true));
    let (sender, receiver) = mpsc::sync_channel(1);
    sender.send(Err("capture startup failed".to_string())).unwrap();
    assert_eq!(wait_ready(backdrop_owner(active.clone()), receiver).err().unwrap(), "capture startup failed");
    assert!(!active.load(Ordering::Relaxed));

}

#[test]
fn immediate_post_start_failure_revokes_the_capture_owner() {

    let active = Arc::new(AtomicBool::new(true));
    let (cleanup, completed) = start_cleanup().unwrap();
    let (error_sender, error) = mpsc::sync_channel(1);
    error_sender.send("capture lost".to_string()).unwrap();
    let worker = thread::spawn(|| {});
    let owner = LiveBackdrop { active: active.clone(), worker: Some(worker), cleanup, error };
    let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
    ready_sender.send(Ok(())).unwrap();

    assert_eq!(wait_ready(owner, ready_receiver).err().unwrap(), "capture lost");
    assert!(!active.load(Ordering::Relaxed));
    assert!(completed.recv_timeout(Duration::from_secs(1)).is_ok());

}

#[test]
fn disconnected_live_startup_revokes_the_capture_owner() {

    let active = Arc::new(AtomicBool::new(true));
    let (sender, receiver) = mpsc::sync_channel(1);
    drop(sender);
    assert!(wait_ready(backdrop_owner(active.clone()), receiver).is_err());
    assert!(!active.load(Ordering::Relaxed));

}

#[test]
fn timed_out_live_startup_revokes_the_capture_owner() {

    let active = Arc::new(AtomicBool::new(true));
    let (cleanup, completed) = start_cleanup().unwrap();
    let (_error_sender, error) = mpsc::sync_channel(1);
    let (release, released) = mpsc::sync_channel::<()>(0);
    let worker = thread::spawn(move || {
        released.recv().unwrap();
    });
    let owner = LiveBackdrop { active: active.clone(), worker: Some(worker), cleanup, error };
    let (sender, receiver) = mpsc::sync_channel(1);
    let (result_sender, result_receiver) = mpsc::sync_channel(1);
    let startup = thread::spawn(move || {
        result_sender.send(wait_ready(owner, receiver).is_err()).unwrap();
    });

    let returned_before_worker = result_receiver.recv_timeout(Duration::from_secs(2));
    release.send(()).unwrap();
    startup.join().unwrap();

    assert!(matches!(returned_before_worker, Ok(true)));
    assert!(!active.load(Ordering::Relaxed));
    assert!(sender.send(Ok(())).is_err());
    assert!(completed.recv_timeout(Duration::from_secs(1)).is_ok());

}

#[test]
fn successful_live_startup_retains_the_capture_owner() {

    let active = Arc::new(AtomicBool::new(true));
    let (sender, receiver) = mpsc::sync_channel(1);
    sender.send(Ok(())).unwrap();
    let owner = wait_ready(backdrop_owner(active.clone()), receiver).unwrap();
    assert!(active.load(Ordering::Relaxed));
    assert!(owner.take_error().is_none());
    drop(owner);
    assert!(!active.load(Ordering::Relaxed));

}

#[test]
fn post_start_failure_is_reported_once_without_blocking_cleanup() {

    let active = Arc::new(AtomicBool::new(true));
    let (cleanup, completed) = start_cleanup().unwrap();
    let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
    let (error_sender, error) = mpsc::sync_channel(1);
    let (release, released) = mpsc::sync_channel::<()>(0);
    let (sent, delivered) = mpsc::sync_channel(0);
    let worker = thread::spawn(move || {

        ready_sender.send(Ok(())).unwrap();
        released.recv().unwrap();
        error_sender.try_send("capture lost".to_string()).unwrap();
        sent.send(()).unwrap();

    });
    let owner = wait_ready(LiveBackdrop { active, worker: Some(worker), cleanup, error }, ready_receiver).unwrap();

    assert!(owner.take_error().is_none());
    release.send(()).unwrap();
    delivered.recv_timeout(Duration::from_secs(1)).unwrap();
    assert_eq!(owner.take_error().as_deref(), Some("capture lost"));
    assert!(owner.take_error().is_none());

    drop(owner);
    assert!(completed.recv_timeout(Duration::from_secs(1)).is_ok());

}

fn backdrop_owner(active: Arc<AtomicBool>) -> LiveBackdrop {

    let (cleanup, _completed) = start_cleanup().unwrap();
    let (_error_sender, error) = mpsc::sync_channel(1);
    let worker = thread::spawn(|| {});
    LiveBackdrop { active, worker: Some(worker), cleanup, error }

}
