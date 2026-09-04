use std::collections::HashMap;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use crate::offsets;
use crate::process::{ProcessError, TargetProcess, read_value};
use crate::sdk::Instance;
use crate::shared::latest_slot::LatestSlot;

use super::reader::{ReaderRequest, blade_ball_loaded};

const __SIGNAL_REFRESH: Duration = Duration::from_millis(100);
const __AERODYNAMIC_CACHE: Duration = Duration::from_millis(100);
const __AERODYNAMIC_EXTRA_SECONDS: f64 = 0.314_159;
const __AERODYNAMIC_ACTIVE_LIMIT: Duration = Duration::from_nanos(1_000_999_999);
const __AERODYNAMIC_REENTRY: Duration = Duration::from_millis(2_500);

#[derive(Clone, Copy, Debug)]
enum AbilityCommand {
    Scan(ReaderRequest),
    Suspend,
    Stop,
}

#[derive(Debug, Default)]
struct AbilityMailbox {
    command: LatestSlot<AbilityCommand>,
    result: LatestSlot<Option<AbilitySignals>>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct AbilitySignals {
    data_model: usize,
    workspace: usize,
    pub(super) singularity_active: Option<bool>,
    pub(super) tornado: Option<usize>,
}

impl AbilitySignals {
    fn matches(self, request: ReaderRequest) -> bool {
        self.data_model == request.data_model && self.workspace == request.workspace
    }
}

#[derive(Debug, Default)]
struct AbilityCache {
    data_model: usize,
    workspace: usize,
    checked_at: Option<Instant>,
    signals: Option<AbilitySignals>,
}

impl AbilityCache {
    fn scan(
        &mut self,
        process: &TargetProcess,
        request: ReaderRequest,
        now: Instant,
    ) -> Option<AbilitySignals> {
        if self.data_model != request.data_model || self.workspace != request.workspace {
            *self = Self {
                data_model: request.data_model,
                workspace: request.workspace,
                ..Self::default()
            };
        }
        if self
            .checked_at
            .is_some_and(|checked| now.saturating_duration_since(checked) < __SIGNAL_REFRESH)
        {
            return self.signals;
        }
        self.checked_at = Some(now);
        self.signals = read_signals(process, request);
        self.signals
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

pub(super) struct AbilitySignalWorker {
    mailbox: Arc<AbilityMailbox>,
    latest: Mutex<Option<AbilitySignals>>,
    thread: Option<JoinHandle<()>>,
}

impl AbilitySignalWorker {
    pub(super) fn spawn(process: TargetProcess) -> Result<Self, String> {
        let mailbox = Arc::new(AbilityMailbox::default());
        let worker_mailbox = Arc::clone(&mailbox);
        let thread = thread::Builder::new()
            .name("a7omic-bladeball-ability".to_string())
            .spawn(move || run_worker(process, worker_mailbox))
            .map_err(|error| format!("Blade Ball ability worker could not start: {error}"))?;
        Ok(Self {
            mailbox,
            latest: Mutex::new(None),
            thread: Some(thread),
        })
    }

    pub(super) fn request(&self, request: ReaderRequest) {
        self.mailbox.command.publish(AbilityCommand::Scan(request));
    }

    pub(super) fn poll(&self, request: ReaderRequest) -> Option<AbilitySignals> {
        if let Some(signals) = self.mailbox.result.take() {
            *self.latest.lock() = signals;
        }
        self.latest
            .lock()
            .as_ref()
            .copied()
            .filter(|signals| signals.matches(request))
    }

    pub(super) fn suspend(&self) {
        self.mailbox.result.take();
        self.latest.lock().take();
        self.mailbox.command.publish(AbilityCommand::Suspend);
    }
}

impl Drop for AbilitySignalWorker {
    fn drop(&mut self) {
        self.mailbox.command.publish(AbilityCommand::Stop);
        if let Some(thread) = self.thread.take().filter(JoinHandle::is_finished) {
            let _ = thread.join();
        }
    }
}

fn run_worker(process: TargetProcess, mailbox: Arc<AbilityMailbox>) {
    let mut cache = AbilityCache::default();
    loop {
        match mailbox.command.wait_blocking() {
            AbilityCommand::Scan(request) => {
                mailbox
                    .result
                    .publish(cache.scan(&process, request, Instant::now()));
            }
            AbilityCommand::Suspend => {
                cache.reset();
                mailbox.result.take();
            }
            AbilityCommand::Stop => break,
        }
    }
}

fn read_signals(process: &TargetProcess, request: ReaderRequest) -> Option<AbilitySignals> {
    if request.workspace == 0 || !blade_ball_loaded(process, request.data_model) {
        return None;
    }
    let singularity_active = match read_local_root(process, request.data_model).ok()? {
        Some(root) => Instance::new(process, root)
            .find_child("SingularityCape")
            .ok()
            .map(|cape| cape.is_some()),
        None => None,
    };
    let runtime = Instance::new(process, request.workspace)
        .find_child("Runtime")
        .ok()?;
    let tornado = match runtime {
        Some(runtime) => runtime
            .find_child("Tornado")
            .ok()?
            .map(|tornado| tornado.address),
        None => None,
    };
    Some(AbilitySignals {
        data_model: request.data_model,
        workspace: request.workspace,
        singularity_active,
        tornado,
    })
}

fn read_local_root(
    process: &TargetProcess,
    data_model: usize,
) -> Result<Option<usize>, ProcessError> {
    let Some(players) = Instance::new(process, data_model).find_class("Players")? else {
        return Ok(None);
    };
    let local_player = read_value(process, players.address + offsets::player::LOCAL_PLAYER)?;
    if local_player == 0 {
        return Ok(None);
    }
    let Some(character) = Instance::new(process, local_player).model()? else {
        return Ok(None);
    };
    character
        .find_child("HumanoidRootPart")
        .map(|root| root.map(|root| root.address))
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct AerodynamicDecision {
    pub(super) active: Option<bool>,
    pub(super) protected: bool,
}

#[derive(Debug, Default)]
struct AerodynamicDetector {
    ball: usize,
    checked_at: Option<Instant>,
    active: Option<bool>,
    last_vfx_at: Option<Instant>,
}

impl AerodynamicDetector {
    fn detect(
        &mut self,
        process: &TargetProcess,
        ball: usize,
        tornado: Option<usize>,
        now: Instant,
    ) -> Option<bool> {
        if self.ball == ball
            && self
                .checked_at
                .is_some_and(|checked| now.saturating_duration_since(checked) < __AERODYNAMIC_CACHE)
        {
            return self.active;
        }
        self.ball = ball;
        self.checked_at = Some(now);
        self.last_vfx_at.get_or_insert(now);
        let vfx = Instance::new(process, ball)
            .find_child("AeroDynamicSlashVFX")
            .ok()?;
        if vfx.is_some() {
            self.last_vfx_at = Some(now);
        }
        let Some(tornado) = tornado else {
            self.active = Some(false);
            return self.active;
        };
        let mut tornado_time = Instance::new(process, tornado)
            .attribute_number("TornadoTime")
            .ok()
            .flatten()
            .unwrap_or(1.0);
        if tornado_time == 0.0 {
            tornado_time = 1.0;
        }
        let elapsed = now
            .saturating_duration_since(self.last_vfx_at.unwrap_or(now))
            .as_secs_f64();
        self.active = Some(elapsed < tornado_time + __AERODYNAMIC_EXTRA_SECONDS);
        self.active
    }
}

#[derive(Debug, Default)]
struct AerodynamicBallState {
    active: bool,
    started_at: Option<Instant>,
    seen_generation: u64,
}

#[derive(Debug, Default)]
struct AerodynamicProtection {
    balls: HashMap<usize, AerodynamicBallState>,
    generation: u64,
    global_clear_at: Option<Instant>,
}

impl AerodynamicProtection {
    fn begin_generation(&mut self) {
        self.generation = self.generation.wrapping_add(1).max(1);
    }

    fn finish_generation(&mut self) {
        let generation = self.generation;
        self.balls
            .retain(|_, state| state.seen_generation == generation);
    }

    fn update(&mut self, ball: usize, detector_active: bool, now: Instant) -> bool {
        let state = self.balls.entry(ball).or_default();
        state.seen_generation = self.generation;
        if self
            .global_clear_at
            .is_some_and(|cleared| now.saturating_duration_since(cleared) < __AERODYNAMIC_REENTRY)
        {
            return false;
        }
        if state.active {
            let expired = state.started_at.is_some_and(|started| {
                now.saturating_duration_since(started) > __AERODYNAMIC_ACTIVE_LIMIT
            });
            if expired || !detector_active {
                state.active = false;
                state.started_at = None;
                self.global_clear_at = Some(now);
                return false;
            }
            return true;
        }
        if detector_active {
            state.active = true;
            state.started_at = Some(now);
        }
        state.active
    }
}

#[derive(Debug, Default)]
pub(super) struct AerodynamicRuntime {
    data_model: usize,
    workspace: usize,
    detector: AerodynamicDetector,
    protection: AerodynamicProtection,
}

impl AerodynamicRuntime {
    pub(super) fn refresh_scope(&mut self, request: ReaderRequest) {
        if self.data_model == request.data_model && self.workspace == request.workspace {
            return;
        }
        *self = Self {
            data_model: request.data_model,
            workspace: request.workspace,
            ..Self::default()
        };
    }

    pub(super) fn begin_generation(&mut self) {
        self.protection.begin_generation();
    }

    pub(super) fn finish_generation(&mut self) {
        self.protection.finish_generation();
    }

    pub(super) fn evaluate(
        &mut self,
        process: &TargetProcess,
        ball: usize,
        tornado: Option<usize>,
        now: Instant,
    ) -> AerodynamicDecision {
        let active = self.detector.detect(process, ball, tornado, now);
        let protected = active
            .map(|active| self.protection.update(ball, active, now))
            .unwrap_or(true);
        AerodynamicDecision { active, protected }
    }

    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aerodynamic_reentry_window_keeps_candidate_evaluable() {
        let start = Instant::now();
        let mut protection = AerodynamicProtection::default();
        protection.begin_generation();

        assert!(protection.update(0xA7, true, start));
        let cleared_at = start + Duration::from_nanos(1_001_000_000);
        assert!(!protection.update(0xA7, true, cleared_at));
        assert!(!protection.update(0xA7, true, cleared_at + Duration::from_millis(2_499),));
        assert!(protection.update(0xA7, true, cleared_at + Duration::from_millis(2_500),));
    }
}
