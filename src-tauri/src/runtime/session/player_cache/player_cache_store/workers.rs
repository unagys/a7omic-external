use super::*;
use crate::games::game_runtime::PlayerEnrichment;

#[derive(Clone, Copy, Debug)]
pub(super) struct MotionSelection {
    pub(super) locked: Option<(PlayerKey, &'static [&'static str])>,
    pub(super) full: bool,
}

#[derive(Debug)]
pub(super) struct MotionScanRequest {
    pub(super) local_root_address: usize,
    pub(super) local_player: Option<Arc<PlayerData>>,
    pub(super) players: PlayerRosterSnapshot,
    pub(super) selection: MotionSelection,
}

#[derive(Debug)]
pub(super) struct MotionScan {
    pub(super) local_position: Option<crate::shared::shared_math::Vec3>,
    pub(super) local_key: Option<PlayerKey>,
    pub(super) updated_at_ms: u64,
    pub(super) samples: Vec<PlayerMotionSample>,
}

#[derive(Debug, Default)]
pub(super) struct MotionPrimitiveCache {
    pub(super) local: Option<(usize, usize)>,
    pub(super) parts: HashMap<(PlayerKey, usize), usize>,
}

#[derive(Debug, Default)]
struct MotionMailbox {
    request: LatestSlot<MotionScanRequest>,
    result: LatestSlot<MotionScan>,
}

pub(crate) struct MotionWorker {
    mailbox: Arc<MotionMailbox>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Debug)]
struct RosterScanRequest {
    addresses: ResolvedAddresses,
    enrichment: Option<PlayerEnrichment>,
    profile: Option<crate::state::GameProfile>,
    settings: AppSettings,
}

#[derive(Debug)]
pub(super) struct RosterScan {
    pub(super) sampled_at_ms: u64,
    pub(super) local_user_id: Option<u64>,
    pub(super) local_preview: Option<PlayerData>,
    pub(super) local_position: Option<crate::shared::shared_math::Vec3>,
    pub(super) local_root_address: usize,
    pub(super) local_team: usize,
    pub(super) players: Vec<PlayerData>,
}

#[derive(Debug, Default)]
struct RosterMailbox {
    request: LatestSlot<RosterScanRequest>,
    result: LatestSlot<Result<RosterScan, String>>,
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
            .name("a7omic-roster".to_string())
            .spawn(move || {
                while worker_running.load(Ordering::Acquire) {
                    let request = worker_mailbox.request.wait(Duration::from_millis(50));
                    let Some(request) = request else {
                        continue;
                    };
                    let result = scan_players(
                        &process,
                        &request.addresses,
                        &request.settings,
                        request.profile,
                        request.enrichment,
                    );
                    worker_mailbox.result.publish(result);
                }
            })
            .map_err(|error| format!("roster worker could not start: {error}"))?;
        Ok(Self {
            mailbox,
            running,
            thread: Some(thread),
        })
    }

    pub(super) fn request(
        &self,
        addresses: ResolvedAddresses,
        settings: AppSettings,
        profile: Option<crate::state::GameProfile>,
        enrichment: Option<PlayerEnrichment>,
    ) {
        self.mailbox.request.publish(RosterScanRequest {
            addresses,
            enrichment,
            profile,
            settings,
        });
    }

    pub(super) fn poll(&self) -> Option<Result<RosterScan, String>> {
        self.mailbox.result.take()
    }
}

impl Drop for RosterWorker {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.mailbox.request.wake();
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
            .name("a7omic-motion".to_string())
            .spawn(move || {
                let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
                let mut primitive_cache = MotionPrimitiveCache::default();
                while worker_running.load(Ordering::Acquire) {
                    let request = worker_mailbox.request.wait(Duration::from_millis(50));
                    let Some(request) = request else {
                        continue;
                    };
                    let result = scan_motion(&process, request, &mut primitive_cache);
                    worker_mailbox.result.publish(result);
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
        self.mailbox.request.publish(request);
    }

    pub(super) fn poll(&self) -> Option<MotionScan> {
        self.mailbox.result.take()
    }

    pub(crate) fn clear(&self) {
        self.mailbox.request.take();
        self.mailbox.result.take();
    }
}

impl Drop for MotionWorker {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.mailbox.request.wake();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
