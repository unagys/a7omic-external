use super::*;

#[test]
fn bad_abi_keeps_runtime_stopped() {

    let mut runtime = Runtime::new();
    assert_eq!(runtime.start(0).code, protocol::bad_abi);
    assert!(!runtime.running);
    assert_eq!(runtime.session, 0);

}

#[test]
fn duplicate_start_preserves_session() {

    let mut runtime = Runtime::new();
    let first = runtime.start(protocol::abi_version);
    assert_eq!(first.code, protocol::ok);
    assert_eq!(runtime.start(protocol::abi_version).code, protocol::busy);
    assert_eq!(runtime.session, first.session);

}

#[test]
fn stale_stop_does_not_stop_new_session() {

    let mut runtime = Runtime::new();
    let first = runtime.start(protocol::abi_version);
    assert_eq!(runtime.stop(first.session), protocol::ok);
    let second = runtime.start(protocol::abi_version);
    assert!(second.session > first.session);
    assert_eq!(runtime.stop(first.session), protocol::stale_session);
    assert!(runtime.running);

}

#[test]
fn stop_is_idempotent_for_current_session() {

    let mut runtime = Runtime::new();
    assert_eq!(runtime.stop(0), protocol::stale_session);
    let started = runtime.start(protocol::abi_version);
    assert_eq!(runtime.stop(started.session), protocol::ok);
    assert_eq!(runtime.stop(started.session), protocol::ok);
    assert!(!runtime.running);

}

#[test]
fn exhausted_session_does_not_wrap() {

    let mut runtime = Runtime { running: false, session: u64::MAX };
    assert_eq!(runtime.start(protocol::abi_version).code, protocol::failed);
    assert!(!runtime.running);

}

#[test]
fn concurrent_starts_have_one_owner() {

    let runtime = Mutex::new(Runtime::new());
    let replies = std::thread::scope(|scope| {

        let threads: Vec<_> =
            (0..16).map(|_| scope.spawn(|| runtime.lock().unwrap().start(protocol::abi_version))).collect();
        threads.into_iter().map(|thread| thread.join().unwrap()).collect::<Vec<_>>()

    });
    assert_eq!(replies.iter().filter(|reply| reply.code == protocol::ok).count(), 1);
    assert_eq!(replies.iter().filter(|reply| reply.code == protocol::busy).count(), 15);

}
