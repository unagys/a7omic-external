use super::*;
use std::sync::mpsc;

#[test]
fn dropping_the_observer_does_not_wait_for_an_in_flight_scan() {
    let (release, wait) = mpsc::channel();
    let (finished, completion) = mpsc::channel();
    let scan = thread::spawn(move || {
        wait.recv().unwrap();
        finished.send(()).unwrap();
    });
    let running = Arc::new(AtomicBool::new(true));
    let observer = WorldObserver {
        mailbox: Arc::new(WorldMailbox::default()),
        running: Arc::clone(&running),
        thread: Some(scan),
        last_request: None,
        workspace: 0,
    };
    let (entered, entry) = mpsc::channel();
    let (dropped, drop_result) = mpsc::channel();
    let dropping = thread::spawn(move || {
        entered.send(()).unwrap();
        drop(observer);
        dropped.send(()).unwrap();
    });
    entry.recv().unwrap();
    let returned = drop_result.recv_timeout(Duration::from_secs(1));
    let cancelled = !running.load(Ordering::Acquire);
    release.send(()).unwrap();
    completion.recv_timeout(Duration::from_secs(1)).unwrap();
    dropping.join().unwrap();
    assert!(
        returned.is_ok(),
        "profile cleanup must not join the scanner on the control thread"
    );
    assert!(cancelled);
}

struct WorldHost {
    workspace: usize,
}

impl ProcessIo for WorldHost {
    fn read_bytes(
        &self,
        address: usize,
        buffer: &mut [u8],
    ) -> Result<(), crate::process::ProcessError> {
        Err(crate::process::ProcessError::PartialTransfer {
            address,
            actual: 0,
            expected: buffer.len(),
        })
    }
}

impl crate::process::ProcessWrite for WorldHost {
    fn write_bytes(
        &self,
        _address: usize,
        _buffer: &[u8],
    ) -> Result<(), crate::process::ProcessError> {
        Err(crate::process::ProcessError::WriteUnavailable)
    }
}

impl GameModifierHost for WorldHost {
    fn process(&self) -> &dyn crate::process::ProcessMemory {
        self
    }

    fn data_model(&self) -> usize {
        0
    }

    fn workspace(&self) -> usize {
        self.workspace
    }

    fn clone_reader(&self) -> Result<TargetProcess, String> {
        Err("the world mailbox fixture has no process reader".into())
    }

    fn refresh_world_depth(
        &mut self,
        _ignored: Arc<[usize]>,
        _now: Instant,
    ) -> Result<Arc<[crate::shared::frame::DepthMesh]>, String> {
        Ok(Arc::from([]))
    }
}

#[test]
fn old_workspace_results_and_errors_cannot_enter_the_current_world() {
    let mailbox = Arc::new(WorldMailbox::default());
    let mut observer = WorldObserver {
        mailbox: Arc::clone(&mailbox),
        running: Arc::new(AtomicBool::new(true)),
        thread: None,
        last_request: None,
        workspace: 0,
    };
    let host = WorldHost { workspace: 0x20000 };
    for result in [
        Ok(WorldObservation::default()),
        Err("old map read failed".into()),
    ] {
        mailbox.result.publish((0x10000, result));
        assert!(observer.refresh(&host, Instant::now()).is_none());
    }
    assert_eq!(mailbox.request.take().unwrap().workspace, host.workspace);
    let observation = WorldObservation {
        updated_at_ms: 1_000,
        ..Default::default()
    };
    mailbox
        .result
        .publish((host.workspace, Ok(observation.clone())));
    assert_eq!(
        observer.refresh(&host, Instant::now()).unwrap().unwrap(),
        observation
    );
}

#[test]
fn current_workspace_failure_is_not_silenced_by_the_mailbox() {
    let mailbox = Arc::new(WorldMailbox::default());
    let mut observer = WorldObserver {
        mailbox: Arc::clone(&mailbox),
        running: Arc::new(AtomicBool::new(true)),
        thread: None,
        last_request: None,
        workspace: 0,
    };
    let host = WorldHost { workspace: 0x20000 };
    mailbox
        .result
        .publish((host.workspace, Err("current map read failed".into())));
    assert_eq!(
        observer
            .refresh(&host, Instant::now())
            .unwrap()
            .unwrap_err(),
        "current map read failed"
    );
}

#[test]
fn workspace_change_does_not_wait_for_the_previous_scan_interval() {
    let now = Instant::now();
    let mailbox = Arc::new(WorldMailbox::default());
    let mut observer = WorldObserver {
        mailbox: Arc::clone(&mailbox),
        running: Arc::new(AtomicBool::new(true)),
        thread: None,
        last_request: Some(now),
        workspace: 0x10000,
    };
    let host = WorldHost { workspace: 0x20000 };
    assert!(observer.refresh(&host, now).is_none());
    assert_eq!(mailbox.request.take().unwrap().workspace, host.workspace);
    assert_eq!(observer.workspace, host.workspace);
}
