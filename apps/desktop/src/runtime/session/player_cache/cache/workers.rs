use super::*;
use crate::games::universal::avatar_visuals::HeadCache;

#[derive(Clone, Debug)]
pub(super) struct MotionSelection {
    pub(super) locked: Option<(PlayerKey, &'static [&'static str])>,
    pub(super) full: bool,
    pub(super) full_target: Option<(PlayerKey, usize)>,
    pub(super) full_marked: Vec<(PlayerKey, usize)>,
}

#[derive(Debug)]
pub(super) struct MotionScanRequest {
    pub(super) local_player_address: usize,
    pub(super) local_character_address: usize,
    pub(super) local_root_address: usize,
    pub(super) local_generation: u64,
    pub(super) players: PlayerMotionRoster,
    pub(super) selection: MotionSelection,
}

#[derive(Debug)]
pub(super) struct MotionScan {
    pub(super) sample_time: SampleTime,
    pub(super) local_root_address: usize,
    pub(super) local_generation: u64,
    pub(super) local_position: Option<crate::shared::math::Vec3>,
    pub(super) samples: Vec<PlayerMotionSample>,
}

#[derive(Clone, Copy, Debug, Pod, Zeroable)]
#[repr(C)]
pub(super) struct PrimitiveMotion {
    pub(super) position: crate::shared::math::Vec3,
    pub(super) velocity: crate::shared::math::Vec3,
}

struct ScanState<Request, Output> {
    epoch: u64,
    running: bool,
    active: bool,
    request: Option<Request>,
    result: Option<Output>,
}

struct ScanMailbox<Request, Output> {
    state: Mutex<ScanState<Request, Output>>,
    ready: Condvar,
}

impl<Request, Output> ScanMailbox<Request, Output> {
    fn new() -> Self {

        let state = ScanState {
            epoch: 0,
            running: true,
            active: true,
            request: None,
            result: None,
        };
        Self { state: Mutex::new(state), ready: Condvar::new() }

    }

    fn request(&self, request: Request) {

        let retired = {

            let mut state = self.state.lock();
            if state.running && state.active {

                let retired = state.request.replace(request);
                self.ready.notify_one();
                retired

            } else {
                Some(request)
            }

        };
        // payload destruction can free every player map; keep it outside the shared lock.
        drop(retired);

    }

    fn poll(&self) -> Option<Output> {

        self.state.lock().result.take()

    }

    fn clear(&self) {

        let retired = {

            let mut state = self.state.lock();
            state.epoch = state.epoch.wrapping_add(1);
            (state.request.take(), state.result.take())

        };
        drop(retired);

    }

    fn set_active(&self, active: bool) -> bool {

        let retired = {

            let mut state = self.state.lock();
            if state.active == active {
                return false;
            }
            state.active = active;
            state.epoch = state.epoch.wrapping_add(1);
            (state.request.take(), state.result.take())

        };
        drop(retired);
        true

    }

    fn stop(&self) {

        let retired = {

            let mut state = self.state.lock();
            state.running = false;
            let retired = (state.request.take(), state.result.take());
            self.ready.notify_one();
            retired

        };
        drop(retired);

    }
}

fn run_scans<Request, Output, Cache, Scan>(mailbox: &ScanMailbox<Request, Output>, mut scan: Scan)
where
    Cache: Default,
    Scan: FnMut(Request, &mut Cache) -> Output,
{

    let mut cache = Cache::default();
    let mut cache_epoch = 0;

    loop {

        let (epoch, request) = {

            let mut state = mailbox.state.lock();
            while state.running && state.request.is_none() {
                mailbox.ready.wait(&mut state);
            }
            if !state.running {
                return;
            }
            (state.epoch, state.request.take())

        };
        let Some(request) = request else {
            continue;
        };
        if cache_epoch != epoch {

            cache = Cache::default();
            cache_epoch = epoch;

        }

        let result = scan(request, &mut cache);
        let retired = {

            let mut state = mailbox.state.lock();
            // reset and publication share the lock so an old scan cannot repopulate a cleared mailbox.
            if state.running && state.active && state.epoch == epoch {
                state.result.replace(result)
            } else {
                Some(result)
            }

        };
        drop(retired);

    }

}

pub(crate) struct MotionWorker {
    mailbox: Arc<ScanMailbox<MotionScanRequest, Result<MotionScan, String>>>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Debug)]
struct RosterScanRequest {
    addresses: ResolvedAddresses,
    options: RosterScanOptions,
}

#[derive(Debug)]
pub(super) struct RosterScan {
    pub(super) sample_time: SampleTime,
    pub(super) player_names: Option<Vec<String>>,
    pub(super) local_head: Option<crate::games::universal::avatar_visuals::HeadTarget>,
    pub(super) head_error: Option<String>,
    pub(super) local_position: Option<crate::shared::math::Vec3>,
    pub(super) local_root_address: usize,
    pub(super) local_character_address: usize,
    pub(super) local_team: usize,
    pub(super) players: Vec<PlayerData>,
}

pub(crate) struct RosterWorker {
    mailbox: Arc<ScanMailbox<RosterScanRequest, Result<RosterScan, String>>>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct RosterCache {
    head: HeadCache,
    avatar: super::roster::AvatarCache,
}

impl RosterWorker {
    pub(crate) fn spawn(process: TargetProcess) -> Result<Self, String> {

        Self::start(move |request, cache| {

            let mut result = scan_players(&process, &request.addresses, request.options, &mut cache.avatar);
            if let Ok(scan) = &mut result {
                match cache.head.resolve(
                    &process,
                    request.addresses.local_player,
                    request.addresses.workspace,
                    request.options.headless,
                    std::time::Instant::now(),
                ) {

                    Ok(target) => scan.local_head = target,
                    Err(error) => scan.head_error = Some(error),

                }
            }
            result

        })

    }

    fn start<Scan>(scan: Scan) -> Result<Self, String>
    where
        Scan: FnMut(RosterScanRequest, &mut RosterCache) -> Result<RosterScan, String> + Send + 'static,
    {

        let mailbox = Arc::new(ScanMailbox::new());
        let worker_mailbox = mailbox.clone();
        let thread = thread::Builder::new()
            .name("fatomic-roster".to_string())
            .spawn(move || run_scans(&worker_mailbox, scan))
            .map_err(|error| format!("roster worker could not start: {error}"))?;
        Ok(Self { mailbox, thread: Some(thread) })

    }

    pub(super) fn request(&self, addresses: ResolvedAddresses, options: RosterScanOptions) {

        self.mailbox.request(RosterScanRequest { addresses, options });

    }

    pub(super) fn poll(&self) -> Option<Result<RosterScan, String>> {

        self.mailbox.poll()

    }

    pub(crate) fn clear(&self) {

        self.mailbox.clear();

    }

    pub(super) fn set_active(&self, active: bool) -> bool {

        self.mailbox.set_active(active)

    }
}

impl Drop for RosterWorker {
    fn drop(&mut self) {

        self.mailbox.stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }

    }
}

impl MotionWorker {
    pub(crate) fn spawn(process: TargetProcess) -> Result<Self, String> {

        Self::start(move |request| scan_motion(&process, request))

    }

    fn start<Scan>(mut scan: Scan) -> Result<Self, String>
    where
        Scan: FnMut(MotionScanRequest) -> Result<MotionScan, String> + Send + 'static,
    {

        let mailbox = Arc::new(ScanMailbox::new());
        let worker_mailbox = mailbox.clone();
        let thread = thread::Builder::new()
            .name("fatomic-motion".to_string())
            .spawn(move || {

                let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
                run_scans::<_, _, (), _>(&worker_mailbox, move |request, _| scan(request));

            })
            .map_err(|error| format!("motion worker could not start: {error}"))?;
        Ok(Self { mailbox, thread: Some(thread) })

    }

    pub(super) fn request(&self, request: MotionScanRequest) {

        self.mailbox.request(request);

    }

    pub(super) fn poll(&self) -> Option<Result<MotionScan, String>> {

        self.mailbox.poll()

    }

    pub(crate) fn clear(&self) {

        self.mailbox.clear();

    }

    pub(super) fn set_active(&self, active: bool) -> bool {

        self.mailbox.set_active(active)

    }
}

impl Drop for MotionWorker {
    fn drop(&mut self) {

        self.mailbox.stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }

    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/runtime/session/player_cache/workers.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../../tests/unit/runtime/session/player_cache/worker_retirement.rs"]
mod retirement_tests;
