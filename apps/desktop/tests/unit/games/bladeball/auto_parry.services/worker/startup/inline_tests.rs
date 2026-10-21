use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::*;

#[test]
fn slow_preparation_polls_without_waiting_and_is_cancelled_on_drop() {

    let (release, wait) = mpsc::channel();
    let (finished, result) = mpsc::channel();
    let mut startup = Startup::default();
    let cancelled = startup.cancelled.clone();
    startup.thread = Some(thread::spawn(move || {

        wait.recv_timeout(Duration::from_secs(1)).unwrap();
        finished.send(cancelled.load(Ordering::Acquire)).unwrap();
        Ok(Readers::default())

    }));
    assert!(startup.poll().unwrap().is_none());
    drop(startup);
    release.send(()).unwrap();
    assert!(result.recv_timeout(Duration::from_secs(1)).unwrap());

}

#[test]
fn failed_preparation_keeps_its_error() {

    let mut startup = Startup {
        thread: Some(thread::spawn(|| Err("target identity changed".to_string()))),
        cancelled: Arc::default(),
        error: None,
    };
    let deadline = Instant::now() + Duration::from_secs(1);
    while !startup.thread.as_ref().unwrap().is_finished() {

        assert!(Instant::now() < deadline);
        thread::yield_now();

    }
    assert_eq!(
        startup.poll().err().as_deref(),
        Some("target identity changed")
    );
    assert_eq!(
        startup.poll().err().as_deref(),
        Some("target identity changed")
    );
    assert!(startup.thread.is_none());

}
