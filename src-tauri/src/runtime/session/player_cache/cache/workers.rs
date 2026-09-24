use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) struct MotionSelection {
    pub(super) locked: Option<(PlayerKey, &'static [&'static str])>,
    pub(super) full: bool,
}

#[derive(Debug)]
pub(super) struct MotionScanRequest {
    pub(super) local_position: crate::shared::math::Vec3,
    pub(super) local_root_address: usize,
    pub(super) players: PlayerRosterSnapshot,
    pub(super) selection: MotionSelection,
}

#[derive(Debug)]
pub(super) struct MotionScan {
    pub(super) local_position: crate::shared::math::Vec3,
    pub(super) samples: Vec<PlayerMotionSample>,
}

#[derive(Debug, Default)]
pub(super) struct MotionPrimitiveCache {
    pub(super) local: Option<(usize, usize)>,
    pub(super) parts: HashMap<(PlayerKey, usize), usize>,
}

#[derive(Clone, Copy, Debug, Pod, Zeroable)]
#[repr(C)]
pub(super) struct PrimitiveMotion {
    pub(super) position: crate::shared::math::Vec3,
    pub(super) velocity: crate::shared::math::Vec3,
}

#[derive(Debug, Default)]
struct MotionMailboxState {
    request: Option<MotionScanRequest>,
    result: Option<MotionScan>,
}

#[derive(Debug, Default)]
struct MotionMailbox {
    state: Mutex<MotionMailboxState>,
    ready: Condvar,
}

pub(crate) struct MotionWorker {
    mailbox: Arc<MotionMailbox>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Debug)]
struct RosterScanRequest {
    addresses: ResolvedAddresses,
    settings: AppSettings,
}

#[derive(Debug)]
pub(super) struct RosterScan {
    pub(super) local_position: crate::shared::math::Vec3,
    pub(super) local_root_address: usize,
    pub(super) local_team: usize,
    pub(super) players: Vec<PlayerData>,
}

#[derive(Debug, Default)]
struct RosterMailboxState {
    request: Option<RosterScanRequest>,
    result: Option<Result<RosterScan, String>>,
}

#[derive(Debug, Default)]
struct RosterMailbox {
    state: Mutex<RosterMailboxState>,
    ready: Condvar,
}

pub(crate) struct RosterWorker {
    mailbox: Arc<RosterMailbox>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl RosterWorker {
    pub(crate) fn spawn(process: TargetProcess) -> Result<Self, String> {
        let mailbox = Arc::new(RosterMailbox::default());
        let worker_mailbox = mailbox.clone();
        let running = Arc::new(AtomicBool::new(true));
        let worker_running = running.clone();
        let thread = thread::Builder::new()
            .name("fatomic-roster".to_string())
            .spawn(move || {
                while worker_running.load(Ordering::Acquire) {
                    let request = {
                        let mut state = worker_mailbox.state.lock();
                        if state.request.is_none() && worker_running.load(Ordering::Acquire) {
                            worker_mailbox
                                .ready
                                .wait_for(&mut state, Duration::from_millis(50));
                        }
                        state.request.take()
                    };
                    let Some(request) = request else {
                        continue;
                    };
                    let result = scan_players(&process, &request.addresses, &request.settings);
                    worker_mailbox.state.lock().result = Some(result);
                }
            })
            .map_err(|error| format!("roster worker could not start: {error}"))?;
        Ok(Self {
            mailbox,
            running,
            thread: Some(thread),
        })
    }

    pub(super) fn request(&self, addresses: ResolvedAddresses, settings: AppSettings) {
        self.mailbox.state.lock().request = Some(RosterScanRequest {
            addresses,
            settings,
        });
        self.mailbox.ready.notify_one();
    }

    pub(super) fn poll(&self) -> Option<Result<RosterScan, String>> {
        self.mailbox.state.lock().result.take()
    }
}

impl Drop for RosterWorker {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.mailbox.ready.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl MotionWorker {
    pub(crate) fn spawn(process: TargetProcess) -> Result<Self, String> {
        let mailbox = Arc::new(MotionMailbox::default());
        let worker_mailbox = mailbox.clone();
        let running = Arc::new(AtomicBool::new(true));
        let worker_running = running.clone();
        let thread = thread::Builder::new()
            .name("fatomic-motion".to_string())
            .spawn(move || {
                let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
                let mut primitive_cache = MotionPrimitiveCache::default();
                while worker_running.load(Ordering::Acquire) {
                    let request = {
                        let mut state = worker_mailbox.state.lock();
                        if state.request.is_none() && worker_running.load(Ordering::Acquire) {
                            worker_mailbox
                                .ready
                                .wait_for(&mut state, Duration::from_millis(50));
                        }
                        state.request.take()
                    };
                    let Some(request) = request else {
                        continue;
                    };
                    let result = scan_motion(&process, request, &mut primitive_cache);
                    worker_mailbox.state.lock().result = Some(result);
                }
            })
            .map_err(|error| format!("motion worker could not start: {error}"))?;
        Ok(Self {
            mailbox,
            running,
            thread: Some(thread),
        })
    }

    pub(super) fn request(&self, request: MotionScanRequest) {
        self.mailbox.state.lock().request = Some(request);
        self.mailbox.ready.notify_one();
    }

    pub(super) fn poll(&self) -> Option<MotionScan> {
        self.mailbox.state.lock().result.take()
    }

    pub(crate) fn clear(&self) {
        let mut state = self.mailbox.state.lock();
        state.request = None;
        state.result = None;
    }
}

impl Drop for MotionWorker {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.mailbox.ready.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
