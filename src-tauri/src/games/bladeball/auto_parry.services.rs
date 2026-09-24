mod ability {
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use parking_lot::Mutex;

    use crate::offsets;
    use crate::process::{ProcessError, ProcessIo, TargetProcess, read_value};
    use crate::sdk::Instance;
    use crate::shared::latest_slot::LatestSlot;

    use super::reader::{ReaderRequest, blade_ball_loaded};

    const __signal_refresh: Duration = Duration::from_millis(100);
    const __aerodynamic_cache: Duration = Duration::from_millis(100);
    const __aerodynamic_extra_seconds: f64 = 0.314_159;
    const __aerodynamic_active_limit: Duration = Duration::from_nanos(1_000_999_999);
    const __aerodynamic_reentry: Duration = Duration::from_millis(2_500);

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
    pub(in crate::games::bladeball::auto_parry) struct AbilitySignals {
        data_model: usize,
        workspace: usize,
        pub(in crate::games::bladeball::auto_parry) singularity_active: Option<bool>,
        pub(in crate::games::bladeball::auto_parry) tornado: Option<usize>,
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
                .is_some_and(|checked| now.saturating_duration_since(checked) < __signal_refresh)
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

    pub(in crate::games::bladeball::auto_parry) struct AbilitySignalWorker {
        mailbox: Arc<AbilityMailbox>,
        latest: Mutex<Option<AbilitySignals>>,
        thread: Option<JoinHandle<()>>,
    }

    impl AbilitySignalWorker {
        pub(in crate::games::bladeball::auto_parry) fn spawn(
            process: TargetProcess,
        ) -> Result<Self, String> {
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

        pub(in crate::games::bladeball::auto_parry) fn request(&self, request: ReaderRequest) {
            self.mailbox.command.publish(AbilityCommand::Scan(request));
        }

        pub(in crate::games::bladeball::auto_parry) fn poll(
            &self,
            request: ReaderRequest,
        ) -> Option<AbilitySignals> {
            if let Some(signals) = self.mailbox.result.take() {
                *self.latest.lock() = signals;
            }
            self.latest
                .lock()
                .as_ref()
                .copied()
                .filter(|signals| signals.matches(request))
        }

        pub(in crate::games::bladeball::auto_parry) fn suspend(&self) {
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
        let local_player = read_value(process, players.address + offsets::player::__local_player)?;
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
    pub(in crate::games::bladeball::auto_parry) struct AerodynamicDecision {
        pub(in crate::games::bladeball::auto_parry) active: Option<bool>,
        pub(in crate::games::bladeball::auto_parry) protected: bool,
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
            process: &impl ProcessIo,
            ball: usize,
            tornado: Option<usize>,
            now: Instant,
        ) -> Option<bool> {
            if self.ball == ball
                && self.checked_at.is_some_and(|checked| {
                    now.saturating_duration_since(checked) < __aerodynamic_cache
                })
            {
                return self.active;
            }
            self.ball = ball;
            self.checked_at = Some(now);
            self.active = None;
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
                .ok()?
                .unwrap_or(1.0);
            if !tornado_time.is_finite() {
                return None;
            }
            if tornado_time == 0.0 {
                tornado_time = 1.0;
            }
            let elapsed = now
                .saturating_duration_since(self.last_vfx_at.unwrap_or(now))
                .as_millis() as f32
                / 1_000.0;
            self.active = Some(f64::from(elapsed) < tornado_time + __aerodynamic_extra_seconds);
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
            if self.global_clear_at.is_some_and(|cleared| {
                now.saturating_duration_since(cleared) < __aerodynamic_reentry
            }) {
                return false;
            }
            if state.active {
                let expired = state.started_at.is_some_and(|started| {
                    now.saturating_duration_since(started) > __aerodynamic_active_limit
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
    pub(in crate::games::bladeball::auto_parry) struct AerodynamicRuntime {
        data_model: usize,
        workspace: usize,
        detector: AerodynamicDetector,
        protection: AerodynamicProtection,
    }

    impl AerodynamicRuntime {
        pub(in crate::games::bladeball::auto_parry) fn refresh_scope(
            &mut self,
            request: ReaderRequest,
        ) {
            if self.data_model == request.data_model && self.workspace == request.workspace {
                return;
            }
            *self = Self {
                data_model: request.data_model,
                workspace: request.workspace,
                ..Self::default()
            };
        }

        pub(in crate::games::bladeball::auto_parry) fn begin_generation(&mut self) {
            self.protection.begin_generation();
        }

        pub(in crate::games::bladeball::auto_parry) fn finish_generation(&mut self) {
            self.protection.finish_generation();
        }

        pub(in crate::games::bladeball::auto_parry) fn evaluate(
            &mut self,
            process: &impl ProcessIo,
            ball: usize,
            tornado: Option<usize>,
            enabled: bool,
            now: Instant,
        ) -> AerodynamicDecision {
            let active = if enabled {
                self.detector.detect(process, ball, tornado, now)
            } else {
                Some(false)
            };
            let protected = active
                .map(|active| self.protection.update(ball, active, now))
                .unwrap_or(true);
            AerodynamicDecision { active, protected }
        }

        pub(in crate::games::bladeball::auto_parry) fn reset(&mut self) {
            *self = Self::default();
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[derive(Default)]
        struct Unavailable {
            reads: std::sync::atomic::AtomicUsize,
        }

        impl ProcessIo for Unavailable {
            fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
                self.reads
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                Err(ProcessError::PartialTransfer {
                    address,
                    actual: 0,
                    expected: buffer.len(),
                })
            }
        }

        #[test]
        fn disabling_aerodynamic_releases_protection_without_reading_memory() {
            let process = Unavailable::default();
            let now = Instant::now();
            let mut runtime = AerodynamicRuntime::default();
            assert!(runtime.protection.update(7, true, now));
            let decision = runtime.evaluate(&process, 7, None, false, now);
            assert_eq!(decision.active, Some(false));
            assert!(!decision.protected);
            assert_eq!(process.reads.load(std::sync::atomic::Ordering::Relaxed), 0);
            assert!(!runtime.protection.balls[&7].active);
        }

        #[test]
        fn failed_aerodynamic_refresh_cannot_reuse_an_old_clear_signal() {
            let process = Unavailable::default();
            let now = Instant::now();
            let mut runtime = AerodynamicRuntime::default();
            runtime.detector.ball = 7;
            runtime.detector.checked_at = Some(now - Duration::from_millis(100));
            runtime.detector.active = Some(false);
            let decision = runtime.evaluate(&process, 7, None, true, now);
            assert_eq!(decision.active, None);
            assert!(decision.protected);
            let reads = process.reads.load(std::sync::atomic::Ordering::Relaxed);
            assert!(reads > 0);

            let cached = runtime.evaluate(&process, 7, None, true, now + Duration::from_millis(1));
            assert_eq!(cached.active, None);
            assert!(cached.protected);
            assert_eq!(
                process.reads.load(std::sync::atomic::Ordering::Relaxed),
                reads
            );
        }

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
}
mod anti_phantom {
    use super::{reader, worker};

    pub(in crate::games::bladeball::auto_parry) mod action {

        use std::time::Instant;

        use crate::offsets;
        use crate::platform::platform_input::{InputSink, WindowsInput};
        use crate::process::{ProcessMemory, TargetProcess, read_value, write_value};
        use crate::sdk::Instance;
        use crate::settings::BladeBallAntiPhantomProtection;
        use crate::shared::shared_math::{Mat3, Vec3};

        use super::anti_phantom_reader::detect;
        use super::reader::{BallReader, ReaderRequest, ReaderSignals, validate_candidate};
        use super::worker::dispatch_key;

        const __teleport_distance: f32 = 1.5;

        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub(in crate::games::bladeball::auto_parry) enum ActionFailure {
            Unavailable,
            NoValidBall,
            Input,
            Write,
            Readback,
        }

        #[derive(Debug, Default)]
        pub(in crate::games::bladeball::auto_parry) struct ActionOutcome {
            pub(in crate::games::bladeball::auto_parry) ball: Option<usize>,
            pub(in crate::games::bladeball::auto_parry) real_ball: Option<bool>,
            pub(in crate::games::bladeball::auto_parry) local_target: bool,
            pub(in crate::games::bladeball::auto_parry) teleport_written: bool,
            pub(in crate::games::bladeball::auto_parry) teleport_read_back: bool,
            pub(in crate::games::bladeball::auto_parry) input_submitted: bool,
            pub(in crate::games::bladeball::auto_parry) failure: Option<ActionFailure>,
            pub(in crate::games::bladeball::auto_parry) error: Option<String>,
        }

        pub(in crate::games::bladeball::auto_parry) fn execute(
            reader: &TargetProcess,
            ball_reader: &mut BallReader,
            input: &mut WindowsInput,
            request: ReaderRequest,
            protection: BladeBallAntiPhantomProtection,
            mut allowed: impl FnMut() -> bool,
        ) -> ActionOutcome {
            let mut outcome = ActionOutcome::default();
            if let Err((failure, error)) = execute_inner(
                reader,
                ball_reader,
                input,
                request,
                protection,
                &mut allowed,
                &mut outcome,
            ) {
                outcome.failure = Some(failure);
                outcome.error = Some(error);
            }
            outcome
        }

        fn execute_inner(
            reader: &TargetProcess,
            ball_reader: &mut BallReader,
            input: &mut WindowsInput,
            request: ReaderRequest,
            protection: BladeBallAntiPhantomProtection,
            allowed: &mut dyn FnMut() -> bool,
            outcome: &mut ActionOutcome,
        ) -> Result<(), (ActionFailure, String)> {
            if !allowed() {
                return Err(unavailable_text(
                    "Blade Ball Anti Phantom dispatch is no longer active",
                ));
            }
            if !reader.is_alive() {
                return Err((
                    ActionFailure::Unavailable,
                    "Blade Ball Anti Phantom target identity changed".to_string(),
                ));
            }
            match detect(reader, request) {
                Ok(Some(_)) => {}
                Ok(None) => {
                    return Err((
                        ActionFailure::Unavailable,
                        "Blade Ball Anti Phantom marker cleared before dispatch".to_string(),
                    ));
                }
                Err(error) => return Err((ActionFailure::Unavailable, error)),
            }

            let generation = ball_reader
                .scan(reader, request, ReaderSignals::default(), Instant::now())
                .ok_or_else(|| {
                    (
                        ActionFailure::NoValidBall,
                        "Blade Ball Anti Phantom current ball generation is unavailable"
                            .to_string(),
                    )
                })?;
            let candidate = generation.balls.first().ok_or_else(|| {
                (
                    ActionFailure::NoValidBall,
                    "Blade Ball Anti Phantom found no real ball targeting the local player"
                        .to_string(),
                )
            })?;
            let local_player = generation.local_player.clone();
            let current = validate_candidate(reader, request.workspace, candidate, &local_player)
                .ok_or_else(|| {
                (
                    ActionFailure::NoValidBall,
                    "Blade Ball Anti Phantom ball changed before dispatch".to_string(),
                )
            })?;
            outcome.ball = Some(current.ball);
            outcome.real_ball = Some(current.real_ball);
            outcome.local_target = current.real_ball && current.target == local_player;
            if !outcome.local_target {
                return Err((
                    ActionFailure::NoValidBall,
                    "Blade Ball Anti Phantom rejected a non-local ball target".to_string(),
                ));
            }

            match protection {
                BladeBallAntiPhantomProtection::Teleport => {
                    let (root_primitive, local_position) =
                        local_root(reader, request.data_model, &local_player)?;
                    let destination = teleport_destination(current.ball_position, local_position)
                        .ok_or_else(|| {
                        (
                            ActionFailure::Unavailable,
                            "Blade Ball Anti Phantom teleport vector is invalid".to_string(),
                        )
                    })?;
                    apply_teleport(reader, root_primitive, destination, allowed, outcome)
                }
                BladeBallAntiPhantomProtection::UseAbility => {
                    if !allowed() {
                        return Err(unavailable_text(
                            "Blade Ball Anti Phantom dispatch is no longer active",
                        ));
                    }
                    if let Some(error) = input.take_error() {
                        return Err((ActionFailure::Input, error));
                    }
                    match dispatch_key(input, reader, 0x51) {
                        Ok(true) => outcome.input_submitted = true,
                        Ok(false) => {
                            return Err((
                                ActionFailure::Input,
                                "Blade Ball Anti Phantom key pulse was not completed".to_string(),
                            ));
                        }
                        Err(error) => return Err((ActionFailure::Input, error)),
                    }
                    if let Some(error) = input.take_error() {
                        input.release_keyboard();
                        return Err((ActionFailure::Input, error));
                    }
                    Ok(())
                }
            }
        }

        fn local_root(
            process: &TargetProcess,
            data_model: usize,
            expected_name: &str,
        ) -> Result<(usize, Vec3), (ActionFailure, String)> {
            let data_model = Instance::new(process, data_model);
            let players = data_model
                .find_class("Players")
                .map_err(unavailable)?
                .ok_or_else(|| unavailable_text("Blade Ball Players is unavailable"))?;
            let local_player = read_value::<usize>(
                process,
                players
                    .address
                    .checked_add(offsets::player::__local_player)
                    .ok_or_else(|| unavailable_text("Blade Ball local player address overflow"))?,
            )
            .map_err(unavailable)?;
            let player = Instance::new(process, local_player);
            if player.name().map_err(unavailable)? != expected_name {
                return Err(unavailable_text(
                    "Blade Ball local player changed before Anti Phantom dispatch",
                ));
            }
            let character = player
                .model()
                .map_err(unavailable)?
                .ok_or_else(|| unavailable_text("Blade Ball local character is unavailable"))?;
            let root = character
                .find_child("HumanoidRootPart")
                .map_err(unavailable)?
                .ok_or_else(|| unavailable_text("Blade Ball local root is unavailable"))?;
            let primitive = root.primitive().map_err(unavailable)?.ok_or_else(|| {
                unavailable_text("Blade Ball local root primitive is unavailable")
            })?;
            let position = read_value::<Vec3>(
                process,
                primitive
                    .checked_add(offsets::primitive::__position)
                    .ok_or_else(|| unavailable_text("Blade Ball root position address overflow"))?,
            )
            .map_err(unavailable)?;
            Ok((primitive, position))
        }

        pub(in crate::games::bladeball::auto_parry) fn apply_teleport(
            process: &dyn ProcessMemory,
            primitive: usize,
            destination: Vec3,
            allowed: &mut dyn FnMut() -> bool,
            outcome: &mut ActionOutcome,
        ) -> Result<(), (ActionFailure, String)> {
            let position_address = primitive
                .checked_add(offsets::primitive::__position)
                .ok_or_else(|| unavailable_text("Blade Ball teleport position address overflow"))?;
            let rotation_address = primitive
                .checked_add(offsets::primitive::__rotation)
                .ok_or_else(|| unavailable_text("Blade Ball teleport rotation address overflow"))?;
            let rotation = read_value::<Mat3>(process, rotation_address).map_err(unavailable)?;
            if !allowed() {
                return Err(unavailable_text(
                    "Blade Ball Anti Phantom dispatch is no longer active",
                ));
            }
            write_value(process, position_address, &destination)
                .map_err(|error| (ActionFailure::Write, error.to_string()))?;
            outcome.teleport_written = true;
            let read_back = read_value::<Vec3>(process, position_address)
                .map_err(|error| (ActionFailure::Readback, error.to_string()))?;
            let preserved_rotation = read_value::<Mat3>(process, rotation_address)
                .map_err(|error| (ActionFailure::Readback, error.to_string()))?;
            if read_back != destination || preserved_rotation != rotation {
                return Err((
            ActionFailure::Readback,
            "Blade Ball Anti Phantom teleport read-back did not preserve the requested transform"
                .to_string(),
        ));
            }
            outcome.teleport_read_back = true;
            Ok(())
        }

        pub(in crate::games::bladeball::auto_parry) fn teleport_destination(
            ball: Vec3,
            local: Vec3,
        ) -> Option<Vec3> {
            let delta = Vec3 {
                x: local.x - ball.x,
                y: local.y - ball.y,
                z: local.z - ball.z,
            };
            let length = (delta.x * delta.x + delta.y * delta.y + delta.z * delta.z).sqrt();
            if !length.is_finite() || length <= f32::EPSILON {
                return None;
            }
            let scale = __teleport_distance / length;
            let destination = Vec3 {
                x: ball.x + delta.x * scale,
                y: ball.y + delta.y * scale,
                z: ball.z + delta.z * scale,
            };
            (destination.x.is_finite() && destination.y.is_finite() && destination.z.is_finite())
                .then_some(destination)
        }

        fn unavailable(error: impl ToString) -> (ActionFailure, String) {
            (ActionFailure::Unavailable, error.to_string())
        }

        fn unavailable_text(error: &str) -> (ActionFailure, String) {
            (ActionFailure::Unavailable, error.to_string())
        }
    }

    pub(in crate::games::bladeball::auto_parry) use action as anti_phantom_action;

    pub(in crate::games::bladeball::auto_parry) mod phantom_reader {

        use crate::offsets;
        use crate::process::{ProcessIo, read_value};
        use crate::sdk::Instance;

        use super::reader::ReaderRequest;

        const __max_direct_children: usize = 4096;
        const __child_stride: usize = 0x10;

        #[derive(Debug)]
        pub(in crate::games::bladeball::auto_parry) struct DetectorNode {
            pub(in crate::games::bladeball::auto_parry) address: usize,
            pub(in crate::games::bladeball::auto_parry) name: String,
            pub(in crate::games::bladeball::auto_parry) direct_children: Vec<String>,
        }

        pub(in crate::games::bladeball::auto_parry) fn detect(
            process: &dyn ProcessIo,
            request: ReaderRequest,
        ) -> Result<Option<usize>, String> {
            if request.workspace == 0 || !blade_ball_loaded_io(process, request.data_model)? {
                return Err("Blade Ball Anti Phantom scope is unavailable".to_string());
            }
            let workspace_children = direct_children(process, request.workspace)?;
            let mut runtimes = Vec::new();
            for child in workspace_children {
                if child.name().map_err(|error| error.to_string())? == "Runtime" {
                    runtimes.push(child);
                }
            }
            let [runtime] = runtimes.as_slice() else {
                return match runtimes.len() {
                    0 => Ok(None),
                    _ => Err("Blade Ball Anti Phantom Runtime is ambiguous".to_string()),
                };
            };

            let mut nodes = Vec::new();
            for child in direct_children(process, runtime.address)? {
                let name = child.name().map_err(|error| error.to_string())?;
                if !matches!(name.as_str(), "maxTransmission" | "transmissionpart") {
                    continue;
                }
                let direct_children = direct_children(process, child.address)?
                    .into_iter()
                    .map(|nested| nested.name().map_err(|error| error.to_string()))
                    .collect::<Result<Vec<_>, _>>()?;
                nodes.push(DetectorNode {
                    address: child.address,
                    name,
                    direct_children,
                });
            }
            Ok(classify_nodes(&nodes))
        }

        pub(in crate::games::bladeball::auto_parry) fn classify_nodes(
            nodes: &[DetectorNode],
        ) -> Option<usize> {
            nodes
                .iter()
                .find(|node| {
                    matches!(node.name.as_str(), "maxTransmission" | "transmissionpart")
                        && node
                            .direct_children
                            .iter()
                            .any(|name| name == "WeldConstraint")
                })
                .map(|node| node.address)
        }

        pub(in crate::games::bladeball::auto_parry) fn checked_child_count(
            start: usize,
            end: usize,
        ) -> Result<usize, &'static str> {
            if start == 0 && end == 0 {
                return Ok(0);
            }
            let span = end
                .checked_sub(start)
                .ok_or("direct child list end precedes start")?;
            if start == 0 || span % __child_stride != 0 {
                return Err("direct child list is malformed");
            }
            let count = span / __child_stride;
            if count > __max_direct_children {
                return Err("direct child list exceeds 4096 entries");
            }
            Ok(count)
        }

        fn direct_children<'a>(
            process: &'a dyn ProcessIo,
            parent: usize,
        ) -> Result<Vec<Instance<'a>>, String> {
            let list = read_value::<usize>(
                process,
                parent
                    .checked_add(offsets::instance::__children_start)
                    .ok_or("direct child list address overflow")?,
            )
            .map_err(|error| error.to_string())?;
            if list == 0 {
                return Ok(Vec::new());
            }
            let start = read_value::<usize>(process, list).map_err(|error| error.to_string())?;
            let end = read_value::<usize>(
                process,
                list.checked_add(offsets::instance::__children_end)
                    .ok_or("direct child list end address overflow")?,
            )
            .map_err(|error| error.to_string())?;
            let count = checked_child_count(start, end).map_err(str::to_string)?;
            let mut children = Vec::with_capacity(count);
            for index in 0..count {
                let address = read_value::<usize>(
                    process,
                    start
                        .checked_add(index * __child_stride)
                        .ok_or("direct child entry address overflow")?,
                )
                .map_err(|error| error.to_string())?;
                if address == 0 {
                    return Err("direct child list contains a null entry".to_string());
                }
                children.push(Instance::new(process, address));
            }
            Ok(children)
        }

        fn blade_ball_loaded_io(
            process: &dyn ProcessIo,
            data_model: usize,
        ) -> Result<bool, String> {
            if data_model == 0 {
                return Ok(false);
            }
            read_value::<u64>(
                process,
                data_model
                    .checked_add(offsets::data_model::__game_id)
                    .ok_or("Blade Ball game identity address overflow")?,
            )
            .map(|game_id| game_id == 4_777_817_887)
            .map_err(|error| error.to_string())
        }
    }

    pub(in crate::games::bladeball::auto_parry) use phantom_reader as anti_phantom_reader;

    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use serde::Serialize;

    use crate::platform::platform_input::WindowsInput;
    use crate::process::TargetProcess;
    use crate::settings::{BladeBallAntiPhantomProtection, BladeBallAntiPhantomSettings};
    use crate::shared::latest_slot::LatestSlot;

    use self::anti_phantom_action::{ActionFailure, execute};
    use self::anti_phantom_reader::detect;
    use super::input_state::{DispatchGate, InputLifecycleReceipt, InputState};
    use super::publish_anti_phantom;
    use super::reader::{BallReader, ReaderRequest, blade_ball_loaded};
    use super::worker::{BindingGate, target_foreground};

    const __scan_interval: Duration = Duration::from_millis(50);

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub(in crate::games::bladeball::auto_parry) enum AntiPhantomStatus {
        #[default]
        Disabled,
        Suspended,
        Scanning,
        BindingInactive,
        NotForeground,
        Inactive,
        Unavailable,
        NoValidBall,
        InputRejected,
        WriteRejected,
        ReadbackRejected,
        TeleportApplied,
        KeyPulseSubmitted,
    }

    #[derive(Clone, Debug, Default, Serialize)]
    pub(crate) struct AntiPhantomReceipt {
        pub(in crate::games::bladeball::auto_parry) input_lifecycle: InputLifecycleReceipt,
        pub(in crate::games::bladeball::auto_parry) sequence: u64,
        pub(in crate::games::bladeball::auto_parry) status: AntiPhantomStatus,
        pub(in crate::games::bladeball::auto_parry) enabled: bool,
        pub(in crate::games::bladeball::auto_parry) activation_active: bool,
        pub(in crate::games::bladeball::auto_parry) detector_active: Option<bool>,
        pub(in crate::games::bladeball::auto_parry) marker: Option<usize>,
        pub(in crate::games::bladeball::auto_parry) ball: Option<usize>,
        pub(in crate::games::bladeball::auto_parry) real_ball: Option<bool>,
        pub(in crate::games::bladeball::auto_parry) local_target: bool,
        pub(in crate::games::bladeball::auto_parry) protection_type:
            Option<BladeBallAntiPhantomProtection>,
        pub(in crate::games::bladeball::auto_parry) teleport_written: bool,
        pub(in crate::games::bladeball::auto_parry) teleport_read_back: bool,
        pub(in crate::games::bladeball::auto_parry) input_submitted: bool,
        pub(in crate::games::bladeball::auto_parry) error: Option<String>,
    }

    #[derive(Clone, Debug)]
    enum DetectorCommand {
        Scan {
            request: ReaderRequest,
            settings: BladeBallAntiPhantomSettings,
            input_sequence: u64,
            revision: u64,
        },
        Suspend(u64, AntiPhantomStatus),
        Stop(u64),
    }

    #[derive(Debug, Default)]
    struct DetectorMailbox {
        command: LatestSlot<DetectorCommand>,
    }

    pub(in crate::games::bladeball::auto_parry) struct AntiPhantomRuntime {
        mailbox: Arc<DetectorMailbox>,
        armed: Arc<AtomicBool>,
        revision: Arc<AtomicU64>,
        input_state: Arc<InputState>,
        settings: Option<BladeBallAntiPhantomSettings>,
        scope: Option<(usize, usize)>,
        thread: Option<JoinHandle<()>>,
    }

    impl AntiPhantomRuntime {
        pub(in crate::games::bladeball::auto_parry) fn spawn(
            process: TargetProcess,
        ) -> Result<Self, String> {
            let mailbox = Arc::new(DetectorMailbox::default());
            let worker_mailbox = Arc::clone(&mailbox);
            let armed = Arc::new(AtomicBool::new(false));
            let worker_armed = armed.clone();
            let revision = Arc::new(AtomicU64::new(0));
            let worker_revision = revision.clone();
            let input_state = Arc::new(InputState::default());
            let worker_state = input_state.clone();
            let thread = thread::Builder::new()
                .name("a7omic-bladeball-anti-phantom".to_string())
                .spawn(move || {
                    run_detector(
                        process,
                        worker_mailbox,
                        worker_armed,
                        worker_revision,
                        worker_state,
                    )
                })
                .map_err(|error| {
                    format!("Blade Ball Anti Phantom worker could not start: {error}")
                })?;
            Ok(Self {
                mailbox,
                armed,
                revision,
                input_state,
                settings: None,
                scope: None,
                thread: Some(thread),
            })
        }

        pub(in crate::games::bladeball::auto_parry) fn update(
            &mut self,
            request: ReaderRequest,
            settings: &BladeBallAntiPhantomSettings,
        ) {
            let scope = (request.data_model, request.workspace);
            if self.settings.as_ref() != Some(settings) || self.scope != Some(scope) {
                self.armed.store(false, Ordering::Release);
                self.revision.fetch_add(1, Ordering::AcqRel);
                self.input_state.request(false);
                self.settings = Some(settings.clone());
                self.scope = Some(scope);
            }
            let (input_sequence, armed) = self.input_state.request(settings.binding.enabled);
            self.armed.store(armed, Ordering::Release);
            self.mailbox.command.publish(DetectorCommand::Scan {
                request,
                settings: settings.clone(),
                input_sequence,
                revision: self.revision.load(Ordering::Acquire),
            });
        }

        pub(in crate::games::bladeball::auto_parry) fn disable(&mut self) {
            self.stop(AntiPhantomStatus::Disabled);
        }

        pub(in crate::games::bladeball::auto_parry) fn suspend(&mut self) {
            self.stop(AntiPhantomStatus::Suspended);
        }

        pub(in crate::games::bladeball::auto_parry) fn input_receipt(
            &self,
        ) -> InputLifecycleReceipt {
            self.input_state.receipt()
        }

        fn stop(&mut self, status: AntiPhantomStatus) {
            self.armed.store(false, Ordering::Release);
            self.revision.fetch_add(1, Ordering::AcqRel);
            let (sequence, _) = self.input_state.request(false);
            self.mailbox
                .command
                .publish(DetectorCommand::Suspend(sequence, status));
        }
    }

    impl Drop for AntiPhantomRuntime {
        fn drop(&mut self) {
            self.armed.store(false, Ordering::Release);
            self.revision.fetch_add(1, Ordering::AcqRel);
            let (sequence, _) = self.input_state.request(false);
            self.mailbox
                .command
                .publish(DetectorCommand::Stop(sequence));
            if let Some(thread) = self.thread.take().filter(JoinHandle::is_finished) {
                let _ = thread.join();
            }
        }
    }

    fn run_detector(
        process: TargetProcess,
        mailbox: Arc<DetectorMailbox>,
        armed: Arc<AtomicBool>,
        revision: Arc<AtomicU64>,
        input_state: Arc<InputState>,
    ) {
        let mut input = WindowsInput::with_auth(process.auth());
        let mut ball_reader = BallReader::default();
        let mut binding = BindingGate::default();
        let mut scope = None;
        let mut checked_at = None;
        let mut sequence = 0_u64;
        loop {
            let command = mailbox.command.wait_blocking();
            let stopping = matches!(&command, DetectorCommand::Stop(_));
            match command {
                DetectorCommand::Scan {
                    request,
                    settings,
                    input_sequence,
                    revision: expected,
                } => {
                    let gate = DispatchGate {
                        armed: &armed,
                        revision: &revision,
                        expected,
                    };
                    let activation_active = binding.active_bound(&settings.binding);
                    let mut receipt = AntiPhantomReceipt {
                        sequence: sequence.wrapping_add(1).max(1),
                        enabled: settings.binding.enabled,
                        activation_active,
                        protection_type: Some(settings.protection_type),
                        ..Default::default()
                    };
                    sequence = receipt.sequence;
                    receipt.error = input.quiesce_owned().err();
                    if !gate.active() {
                        input_state
                            .complete(input_sequence, receipt.error.clone().map_or(Ok(()), Err));
                        receipt.status = AntiPhantomStatus::Suspended;
                    } else if !activation_active {
                        receipt.status = AntiPhantomStatus::BindingInactive;
                    } else if !target_foreground(&process) {
                        receipt.status = AntiPhantomStatus::NotForeground;
                    } else if !process.is_alive()
                        || !blade_ball_loaded(&process, request.data_model)
                    {
                        receipt.status = AntiPhantomStatus::Unavailable;
                    } else {
                        receipt.status = AntiPhantomStatus::Scanning;
                    }
                    if receipt.error.is_some() {
                        receipt.status = AntiPhantomStatus::InputRejected;
                    }
                    if receipt.status != AntiPhantomStatus::Scanning {
                        let Some(lifecycle) = input_state.receipt_for(input_sequence) else {
                            continue;
                        };
                        receipt.input_lifecycle = lifecycle;
                        publish_anti_phantom(receipt);
                        continue;
                    }
                    let next_scope = (request.data_model, request.workspace);
                    if scope != Some(next_scope) {
                        scope = Some(next_scope);
                        checked_at = None;
                        ball_reader.reset();
                    }
                    let now = Instant::now();
                    if checked_at.is_some_and(|checked: Instant| {
                        now.saturating_duration_since(checked) < __scan_interval
                    }) {
                        continue;
                    }
                    checked_at = Some(now);
                    match detect(&process, request) {
                        Ok(marker) => {
                            receipt.detector_active = Some(marker.is_some());
                            receipt.marker = marker;
                            if marker.is_none() {
                                receipt.status = AntiPhantomStatus::Inactive;
                            } else {
                                let outcome = execute(
                                    &process,
                                    &mut ball_reader,
                                    &mut input,
                                    request,
                                    settings.protection_type,
                                    || {
                                        gate.active()
                                            && target_foreground(&process)
                                            && binding.active_bound(&settings.binding)
                                    },
                                );
                                receipt.ball = outcome.ball;
                                receipt.real_ball = outcome.real_ball;
                                receipt.local_target = outcome.local_target;
                                receipt.teleport_written = outcome.teleport_written;
                                receipt.teleport_read_back = outcome.teleport_read_back;
                                receipt.input_submitted = outcome.input_submitted;
                                receipt.error = outcome.error;
                                receipt.status = match outcome.failure {
                                    Some(ActionFailure::Unavailable) => {
                                        AntiPhantomStatus::Unavailable
                                    }
                                    Some(ActionFailure::NoValidBall) => {
                                        AntiPhantomStatus::NoValidBall
                                    }
                                    Some(ActionFailure::Input) => AntiPhantomStatus::InputRejected,
                                    Some(ActionFailure::Write) => AntiPhantomStatus::WriteRejected,
                                    Some(ActionFailure::Readback) => {
                                        AntiPhantomStatus::ReadbackRejected
                                    }
                                    None if outcome.input_submitted => {
                                        AntiPhantomStatus::KeyPulseSubmitted
                                    }
                                    None => AntiPhantomStatus::TeleportApplied,
                                };
                            }
                        }
                        Err(error) => {
                            receipt.status = AntiPhantomStatus::Unavailable;
                            receipt.error = Some(error);
                        }
                    }
                    let Some(lifecycle) = input_state.receipt_for(input_sequence) else {
                        continue;
                    };
                    receipt.input_lifecycle = lifecycle;
                    publish_anti_phantom(receipt);
                }
                DetectorCommand::Suspend(input_sequence, _)
                | DetectorCommand::Stop(input_sequence) => {
                    let status = match command {
                        DetectorCommand::Suspend(_, status) => status,
                        _ => AntiPhantomStatus::Suspended,
                    };
                    scope = None;
                    checked_at = None;
                    ball_reader.reset();
                    binding = BindingGate::default();
                    input_state.complete(input_sequence, input.quiesce_owned());
                    let Some(lifecycle) = input_state.receipt_for(input_sequence) else {
                        if stopping {
                            break;
                        }
                        continue;
                    };
                    sequence = sequence.wrapping_add(1).max(1);
                    publish_anti_phantom(AntiPhantomReceipt {
                        sequence,
                        status: if lifecycle.error.is_some() {
                            AntiPhantomStatus::InputRejected
                        } else {
                            status
                        },
                        error: lifecycle.error.clone(),
                        input_lifecycle: lifecycle,
                        ..Default::default()
                    });
                    if stopping {
                        break;
                    }
                }
            }
        }
    }
}
mod ball_stats {
    use serde::Serialize;

    use crate::settings::{BladeBallBallStatSettings, BladeBallBallStatsSettings};
    use crate::shared::frame::{DrawCommand, RenderFrame, TextFont, TextSegment};
    use crate::shared::render::parse_color;
    use crate::shared::shared_math::Vec2;

    use super::reader::{BallGeneration, ReaderRequest};
    use super::{AutoParryDecisionReceipt, publish_ball_stats};

    const __text_size: f32 = 14.0;
    const __line_height: f32 = 18.0;

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub(crate) enum BallStatsStatus {
        #[default]
        Disabled,
        Ready,
        Unavailable,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub(crate) enum BallStatsUnavailableCode {
        GenerationUnavailable,
        IdentityMismatch,
        MetricsInvalid,
        ObserverActive,
        SequenceMismatch,
        Suspended,
        WorkerStopped,
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize)]
    pub(crate) struct BallStatsReceipt {
        pub(crate) status: BallStatsStatus,
        pub(crate) source_sequence: u64,
        pub(crate) ball: Option<usize>,
        pub(crate) targeting: Option<bool>,
        pub(crate) speed: Option<i32>,
        pub(crate) peak_speed: Option<i32>,
        pub(crate) distance: Option<i32>,
        pub(crate) dot: Option<f32>,
        pub(crate) curved: Option<bool>,
        pub(crate) unavailable: Option<BallStatsUnavailableCode>,
    }

    impl BallStatsReceipt {
        fn unavailable(sequence: u64, code: BallStatsUnavailableCode) -> Self {
            Self {
                status: BallStatsStatus::Unavailable,
                source_sequence: sequence,
                unavailable: Some(code),
                ..Default::default()
            }
        }
    }

    type BallIdentity = (usize, usize, usize, String);

    #[derive(Debug, Default)]
    pub(in crate::games::bladeball::auto_parry) struct BallStatsTracker {
        pub(in crate::games::bladeball::auto_parry) owner: u64,
        identity: Option<BallIdentity>,
        peak_speed: Option<f32>,
        last_sequence: u64,
    }

    impl BallStatsTracker {
        pub(in crate::games::bladeball::auto_parry) fn with_owner(owner: u64) -> Self {
            Self {
                owner,
                identity: None,
                peak_speed: None,
                last_sequence: 0,
            }
        }

        pub(in crate::games::bladeball::auto_parry) fn observe(
            &mut self,
            request: ReaderRequest,
            generation: Option<&BallGeneration>,
            decision: &AutoParryDecisionReceipt,
            settings: &BladeBallBallStatsSettings,
        ) -> BallStatsReceipt {
            if !settings.any_enabled() {
                self.identity = None;
                self.peak_speed = None;
                self.last_sequence = 0;
                return BallStatsReceipt {
                    source_sequence: decision.sequence,
                    ..Default::default()
                };
            }
            if decision.sequence == 0
                || (self.last_sequence != 0 && decision.sequence <= self.last_sequence)
            {
                return self.fail(
                    decision.sequence,
                    BallStatsUnavailableCode::SequenceMismatch,
                );
            }
            self.last_sequence = decision.sequence;
            let Some(generation) = generation else {
                return self.fail(
                    decision.sequence,
                    BallStatsUnavailableCode::GenerationUnavailable,
                );
            };
            let strict_candidates = generation
                .balls
                .iter()
                .filter(|ball| ball.real_ball && ball.target == generation.local_player)
                .count();
            if strict_candidates == 0 {
                self.clear_peak();
                return BallStatsReceipt {
                    status: BallStatsStatus::Ready,
                    source_sequence: decision.sequence,
                    targeting: Some(false),
                    ..Default::default()
                };
            }
            let Some(ball) = decision.ball else {
                return self.fail(
                    decision.sequence,
                    BallStatsUnavailableCode::IdentityMismatch,
                );
            };
            let selected = generation.balls.iter().find(|candidate| {
                candidate.ball == ball
                    && candidate.real_ball
                    && candidate.target == generation.local_player
            });
            if selected.is_none()
                || decision.real_ball != Some(true)
                || !decision.local_target
                || decision.local_player.as_deref() != Some(generation.local_player.as_str())
            {
                return self.fail(
                    decision.sequence,
                    BallStatsUnavailableCode::IdentityMismatch,
                );
            }
            let identity = (
                request.data_model,
                request.workspace,
                ball,
                generation.local_player.clone(),
            );
            if self.identity.as_ref() != Some(&identity) {
                self.identity = Some(identity);
                self.peak_speed = None;
            }
            let mut receipt = BallStatsReceipt {
                status: BallStatsStatus::Ready,
                source_sequence: decision.sequence,
                ball: Some(ball),
                targeting: Some(true),
                ..Default::default()
            };
            match (decision.speed, decision.distance, decision.approach_dot) {
                (None, None, None) => {}
                (Some(speed), Some(distance), Some(dot)) => {
                    let Some(speed_value) = checked_nonnegative(speed) else {
                        return self
                            .fail(decision.sequence, BallStatsUnavailableCode::MetricsInvalid);
                    };
                    let Some(distance_value) = checked_nonnegative(distance) else {
                        return self
                            .fail(decision.sequence, BallStatsUnavailableCode::MetricsInvalid);
                    };
                    if !dot.is_finite() {
                        return self
                            .fail(decision.sequence, BallStatsUnavailableCode::MetricsInvalid);
                    }
                    self.peak_speed = Some(self.peak_speed.unwrap_or(speed).max(speed));
                    receipt.speed = Some(speed_value);
                    receipt.peak_speed = self.peak_speed.and_then(checked_nonnegative);
                    receipt.distance = Some(distance_value);
                    receipt.dot = Some(dot);
                    receipt.curved = Some(decision.curve_rejected);
                }
                _ => {
                    return self.fail(decision.sequence, BallStatsUnavailableCode::MetricsInvalid);
                }
            }
            if !settings.peak_speed.enabled {
                self.peak_speed = None;
                receipt.peak_speed = None;
            }
            receipt
        }

        pub(in crate::games::bladeball::auto_parry) fn unavailable(
            &mut self,
            sequence: u64,
            code: BallStatsUnavailableCode,
        ) -> BallStatsReceipt {
            self.last_sequence = sequence;
            self.clear_peak();
            BallStatsReceipt::unavailable(sequence, code)
        }

        fn fail(&mut self, sequence: u64, code: BallStatsUnavailableCode) -> BallStatsReceipt {
            self.clear_peak();
            BallStatsReceipt::unavailable(sequence, code)
        }

        fn clear_peak(&mut self) {
            self.identity = None;
            self.peak_speed = None;
        }
    }

    impl Drop for BallStatsTracker {
        fn drop(&mut self) {
            let receipt = BallStatsReceipt::unavailable(
                self.last_sequence,
                BallStatsUnavailableCode::WorkerStopped,
            );
            publish_ball_stats(self.owner, receipt);
        }
    }

    pub(in crate::games::bladeball::auto_parry) fn draw_frame(
        frame: &mut RenderFrame,
        receipt: &BallStatsReceipt,
        settings: &BladeBallBallStatsSettings,
    ) {
        if !settings.any_enabled() {
            return;
        }
        let mut line = 0_u32;
        let dot = receipt
            .dot
            .filter(|value| value.is_finite())
            .map(|value| format!("{value:.4}"))
            .unwrap_or_else(|| "N/A".to_string());
        let mut draw = |label, value, setting| {
            draw_value(frame, &mut line, label, value, setting);
        };
        draw("Targeting", yes_no(receipt.targeting), &settings.targeting);
        draw("Ball Speed", number(receipt.speed), &settings.speed);
        draw(
            "Peak Speed",
            number(receipt.peak_speed),
            &settings.peak_speed,
        );
        draw(
            "Ball Distance",
            number(receipt.distance),
            &settings.distance,
        );
        draw("Ball Dot", dot, &settings.dot);
        draw("Ball Curved", yes_no(receipt.curved), &settings.curve_check);
    }

    fn checked_nonnegative(value: f32) -> Option<i32> {
        let value = f64::from(value);
        (value.is_finite() && value >= 0.0 && value <= f64::from(i32::MAX))
            .then(|| value.trunc() as i32)
    }

    fn yes_no(value: Option<bool>) -> String {
        match value {
            Some(true) => "Yes".to_string(),
            Some(false) => "No".to_string(),
            None => "N/A".to_string(),
        }
    }

    fn number(value: Option<i32>) -> String {
        value.map_or_else(|| "N/A".to_string(), |value| value.to_string())
    }

    fn draw_value(
        frame: &mut RenderFrame,
        line: &mut u32,
        label: &str,
        value: String,
        settings: &BladeBallBallStatSettings,
    ) {
        if !settings.enabled {
            return;
        }
        frame.commands.push(DrawCommand::TextLine {
            position: Vec2 {
                x: 12.0,
                y: 12.0 + *line as f32 * __line_height,
            },
            segments: vec![TextSegment {
                text: format!("{label}: {value}"),
                color: parse_color(&settings.color),
            }],
            size: __text_size,
            font: TextFont::InterMedium,
            centered: false,
            outline: true,
        });
        *line += 1;
    }

    #[cfg(test)]
    mod tests {
        use crate::shared::shared_math::Vec3;

        use super::super::reader::BallSnapshot;
        use super::*;

        const __request: ReaderRequest = ReaderRequest {
            data_model: 1,
            workspace: 2,
        };

        fn enabled_settings() -> BladeBallBallStatsSettings {
            let mut settings = BladeBallBallStatsSettings::default();
            settings.targeting.enabled = true;
            settings.speed.enabled = true;
            settings.peak_speed.enabled = true;
            settings.distance.enabled = true;
            settings.dot.enabled = true;
            settings.curve_check.enabled = true;
            settings
        }

        fn generation(ball: usize) -> BallGeneration {
            BallGeneration {
                balls: vec![BallSnapshot {
                    ball,
                    real_ball: true,
                    target: "local".to_string(),
                    ball_position: Vec3::default(),
                    ball_velocity: Vec3::default(),
                    ..Default::default()
                }],
                local_player: "local".to_string(),
                ..Default::default()
            }
        }

        fn decision(sequence: u64, ball: usize, speed: f32) -> AutoParryDecisionReceipt {
            AutoParryDecisionReceipt {
                sequence,
                ball: Some(ball),
                real_ball: Some(true),
                local_player: Some("local".to_string()),
                local_target: true,
                speed: Some(speed),
                distance: Some(47.9),
                approach_dot: Some(-0.12345),
                curve_rejected: true,
                ..Default::default()
            }
        }

        fn observe(
            tracker: &mut BallStatsTracker,
            generation: Option<&BallGeneration>,
            sequence: u64,
            speed: f32,
            settings: &BladeBallBallStatsSettings,
        ) -> BallStatsReceipt {
            tracker.observe(
                __request,
                generation,
                &decision(sequence, 3, speed),
                settings,
            )
        }

        #[test]
        fn publishes_strict_values_and_tracks_peak_for_one_identity() {
            let generation = generation(3);
            let settings = enabled_settings();
            let mut tracker = BallStatsTracker::default();

            let _ = observe(&mut tracker, Some(&generation), 1, 30.9, &settings);
            let second = observe(&mut tracker, Some(&generation), 2, 20.8, &settings);
            let mut frame = RenderFrame::default();
            draw_frame(&mut frame, &second, &settings);

            assert_eq!((second.speed, second.peak_speed), (Some(20), Some(30)));
            assert_eq!(
                (second.distance, second.targeting, second.curved),
                (Some(47), Some(true), Some(true))
            );
            let DrawCommand::TextLine { segments, .. } = &frame.commands[4] else {
                panic!("Ball Dot did not render as text");
            };
            assert_eq!(segments[0].text, "Ball Dot: -0.1235");
        }

        #[test]
        fn unavailable_identity_and_disabled_settings_clear_peak() {
            let generation = generation(3);
            let settings = enabled_settings();
            let mut tracker = BallStatsTracker::default();
            let _ = observe(&mut tracker, Some(&generation), 1, 30.0, &settings);

            let unavailable = observe(&mut tracker, None, 2, 40.0, &settings);
            let off = BladeBallBallStatsSettings::default();
            let disabled = observe(&mut tracker, Some(&generation), 3, 40.0, &off);
            let restarted = observe(&mut tracker, Some(&generation), 4, 10.0, &settings);

            assert_eq!(unavailable.status, BallStatsStatus::Unavailable);
            assert_eq!(disabled.status, BallStatsStatus::Disabled);
            assert_eq!(restarted.peak_speed, Some(10));
        }
    }
}
mod capture {
    mod writer {

        use std::fs::{self, File, OpenOptions};
        use std::io::{BufWriter, Read, Write};
        use std::path::Path;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
        use std::thread::{self, JoinHandle};
        use std::time::Duration;

        use parking_lot::Mutex;
        use serde::Serialize;
        use sha2::{Digest, Sha256};

        use crate::games::game_observer::{GameObserverProvenance, GameObserverStart};

        use super::CaptureCounters;

        const __schema_version: u16 = 1;

        pub(in crate::games::bladeball::auto_parry) struct CaptureWriter {
            stop: Sender<bool>,
            thread: Option<JoinHandle<WriterResult>>,
            result: Arc<Mutex<Option<WriterResult>>>,
            ready: Arc<AtomicBool>,
        }

        impl CaptureWriter {
            pub(in crate::games::bladeball::auto_parry) fn start(
                start: &GameObserverStart,
                records: Receiver<Vec<u8>>,
                counters: Arc<CaptureCounters>,
                accepting: Arc<AtomicBool>,
            ) -> Result<(Self, String), String> {
                Self::start_with(start, records, counters, accepting, |_| {})
            }

            #[cfg(test)]
            pub(in crate::games::bladeball::auto_parry) fn start_paused(
                start: &GameObserverStart,
                records: Receiver<Vec<u8>>,
                counters: Arc<CaptureCounters>,
                accepting: Arc<AtomicBool>,
                before_start: bool,
            ) -> Result<(Self, String, Sender<()>), String> {
                let (resume, pause) = channel();
                let (writer, relative) =
                    Self::start_with(start, records, counters, accepting, move |ready| {
                        if ready != before_start {
                            let _ = pause.recv();
                        }
                    })?;
                Ok((writer, relative, resume))
            }

            fn start_with(
                start: &GameObserverStart,
                records: Receiver<Vec<u8>>,
                counters: Arc<CaptureCounters>,
                accepting: Arc<AtomicBool>,
                mut at_stage: impl FnMut(bool) + Send + 'static,
            ) -> Result<(Self, String), String> {
                let start = start.clone();
                let relative = format!("work/bladeball_observer/{}", start.request.run_id);
                let artifact = start.workspace_root.join(&relative);
                let (stop, stop_rx) = channel();
                let result = Arc::new(Mutex::new(None));
                let worker_result = result.clone();
                let ready = Arc::new(AtomicBool::new(false));
                let worker_ready = ready.clone();
                let thread = thread::Builder::new()
                    .name("a7omic-blade-observer-writer".to_string())
                    .spawn(move || {
                        at_stage(false);
                        let result = match open_artifact(&start, &artifact) {
                            Ok(data) => {
                                worker_ready.store(true, Ordering::Release);
                                at_stage(true);
                                run_writer(
                                    &artifact,
                                    data,
                                    records,
                                    stop_rx,
                                    counters.clone(),
                                    accepting.clone(),
                                )
                            }
                            Err(error) => {
                                counters.writer_error(&error);
                                WriterResult {
                                    complete: false,
                                    publication_sha256: None,
                                    error: Some(error),
                                }
                            }
                        };
                        accepting.store(false, Ordering::SeqCst);
                        worker_ready.store(false, Ordering::Release);
                        *worker_result.lock() = Some(result.clone());
                        result
                    })
                    .map_err(|_| "observer writer could not start".to_string())?;
                Ok((
                    Self {
                        stop,
                        thread: Some(thread),
                        result,
                        ready,
                    },
                    relative,
                ))
            }

            pub(in crate::games::bladeball::auto_parry) fn request_stop(&self, explicit: bool) {
                let _ = self.stop.send(explicit);
            }

            pub(in crate::games::bladeball::auto_parry) fn ready(&self) -> bool {
                self.ready.load(Ordering::Acquire)
            }

            pub(in crate::games::bladeball::auto_parry) fn result(&self) -> Option<WriterResult> {
                self.result.lock().clone().or_else(|| {
                    self.thread
                        .as_ref()
                        .is_some_and(JoinHandle::is_finished)
                        .then(|| WriterResult {
                            complete: false,
                            publication_sha256: None,
                            error: Some("capture_writer_panicked".to_string()),
                        })
                })
            }
        }

        impl Drop for CaptureWriter {
            fn drop(&mut self) {
                self.request_stop(false);
                if let Some(thread) = self.thread.take().filter(JoinHandle::is_finished) {
                    let _ = thread.join();
                }
            }
        }

        #[derive(Clone)]
        pub(in crate::games::bladeball::auto_parry) struct WriterResult {
            pub(in crate::games::bladeball::auto_parry) complete: bool,
            pub(in crate::games::bladeball::auto_parry) publication_sha256: Option<String>,
            pub(in crate::games::bladeball::auto_parry) error: Option<String>,
        }

        fn open_artifact(start: &GameObserverStart, artifact: &Path) -> Result<File, String> {
            let sha256 = file_sha256(&start.target_path)?;
            if !sha256.eq_ignore_ascii_case(&start.provenance.target_sha256) {
                return Err(
                    "game observer target SHA-256 changed during provenance capture".to_string(),
                );
            }
            validate_workspace(&start.workspace_root)?;
            let parent = artifact
                .parent()
                .ok_or_else(|| "observer artifact parent is unavailable".to_string())?;
            fs::create_dir_all(parent)
                .map_err(|_| "observer artifact parent could not be created")?;
            fs::create_dir(artifact).map_err(|error| match error.kind() {
                std::io::ErrorKind::AlreadyExists => "observer run already exists",
                _ => "observer artifact could not be created",
            })?;
            if let Err(error) = write_json_create_new(
                &artifact.join("manifest.start.json"),
                &StartManifest {
                    schema_version: __schema_version,
                    run_id: &start.request.run_id,
                    started_at_unix_ms: crate::shared::time::unix_ms(),
                    provenance: &start.provenance,
                },
            ) {
                let _ = fs::remove_dir_all(artifact);
                return Err(error);
            }
            match OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(artifact.join("publications.v1.jsonl"))
            {
                Ok(data) => Ok(data),
                Err(_) => {
                    let _ = fs::remove_dir_all(artifact);
                    Err("observer publication file could not be created".to_string())
                }
            }
        }

        fn file_sha256(path: &Path) -> Result<String, String> {
            let mut file = File::open(path)
                .map_err(|_| "game observer target executable could not be opened".to_string())?;
            let mut hash = Sha256::new();
            let mut buffer = [0_u8; 64 * 1024];
            loop {
                let read = file
                    .read(&mut buffer)
                    .map_err(|_| "game observer target executable could not be read".to_string())?;
                if read == 0 {
                    break;
                }
                hash.update(&buffer[..read]);
            }
            Ok(format!("{:x}", hash.finalize()))
        }

        fn run_writer(
            artifact: &Path,
            data: File,
            records: Receiver<Vec<u8>>,
            stop: Receiver<bool>,
            counters: Arc<CaptureCounters>,
            accepting: Arc<AtomicBool>,
        ) -> WriterResult {
            let mut output = BufWriter::new(data);
            let mut hash = Sha256::new();
            let mut explicit_stop = false;
            let mut closing = false;
            let mut error = None;
            loop {
                if let Ok(explicit) = stop.try_recv() {
                    if !closing {
                        explicit_stop = explicit;
                        closing = true;
                    }
                }
                if closing && !counters.publishing() {
                    break;
                }
                match records.recv_timeout(Duration::from_millis(10)) {
                    Ok(bytes) => {
                        if write_record(&mut output, &mut hash, &bytes).is_err() {
                            counters.writer_error("publication_write_failed");
                            accepting.store(false, Ordering::Release);
                            error = Some("publication_write_failed".to_string());
                            break;
                        }
                        counters.wrote();
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
            if error.is_none() {
                while let Ok(bytes) = records.try_recv() {
                    if write_record(&mut output, &mut hash, &bytes).is_err() {
                        counters.writer_error("publication_write_failed");
                        error = Some("publication_write_failed".to_string());
                        break;
                    }
                    counters.wrote();
                }
            }
            if error.is_none() && (output.flush().is_err() || output.get_ref().sync_all().is_err())
            {
                counters.writer_error("publication_sync_failed");
                error = Some("publication_sync_failed".to_string());
            }
            let publication_sha256 = (error.is_none()).then(|| format!("{:x}", hash.finalize()));
            let status = counters.status(false, None, None);
            let complete = explicit_stop
                && error.is_none()
                && status.attempted == status.enqueued
                && status.enqueued == status.written
                && status.dropped == 0
                && status.oversize == 0
                && status.writer_errors == 0;
            let end = EndManifest {
                schema_version: __schema_version,
                ended_at_unix_ms: crate::shared::time::unix_ms(),
                explicit_stop,
                complete,
                attempted: status.attempted,
                enqueued: status.enqueued,
                written: status.written,
                dropped: status.dropped,
                oversize: status.oversize,
                writer_errors: status.writer_errors,
                publication_sha256: publication_sha256.as_deref(),
                error: error.as_deref().or(status.last_error.as_deref()),
            };
            if write_json_create_new(&artifact.join("manifest.end.json"), &end).is_err() {
                counters.writer_error("end_manifest_write_failed");
                return WriterResult {
                    complete: false,
                    publication_sha256,
                    error: Some("end_manifest_write_failed".to_string()),
                };
            }
            WriterResult {
                complete,
                publication_sha256,
                error,
            }
        }

        fn write_record(
            output: &mut BufWriter<File>,
            hash: &mut Sha256,
            bytes: &[u8],
        ) -> std::io::Result<()> {
            output.write_all(bytes)?;
            output.write_all(b"\n")?;
            hash.update(bytes);
            hash.update(b"\n");
            Ok(())
        }

        fn write_json_create_new(path: &Path, value: &impl Serialize) -> Result<(), String> {
            let mut file = OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(path)
                .map_err(|_| "observer manifest could not be created".to_string())?;
            serde_json::to_writer_pretty(&mut file, value)
                .map_err(|_| "observer manifest could not be serialized".to_string())?;
            file.write_all(b"\n")
                .map_err(|_| "observer manifest could not be written".to_string())?;
            file.flush()
                .and_then(|_| file.sync_all())
                .map_err(|_| "observer manifest could not be synced".to_string())
        }

        fn validate_workspace(root: &Path) -> Result<(), String> {
            root.join("src-tauri")
                .join("Cargo.toml")
                .is_file()
                .then_some(())
                .ok_or_else(|| "observer workspace root is invalid".to_string())
        }

        #[derive(Serialize)]
        struct StartManifest<'a> {
            schema_version: u16,
            run_id: &'a str,
            started_at_unix_ms: u64,
            provenance: &'a GameObserverProvenance,
        }

        #[derive(Serialize)]
        struct EndManifest<'a> {
            schema_version: u16,
            ended_at_unix_ms: u64,
            explicit_stop: bool,
            complete: bool,
            attempted: u64,
            enqueued: u64,
            written: u64,
            dropped: u64,
            oversize: u64,
            writer_errors: u64,
            publication_sha256: Option<&'a str>,
            error: Option<&'a str>,
        }
    }

    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};

    #[cfg(test)]
    use std::sync::mpsc::Sender;

    use parking_lot::Mutex;

    use crate::games::game_observer::{GameObserverStart, GameObserverStatusDto};

    use self::writer::{CaptureWriter, WriterResult};
    use super::AutoParryDecisionReceipt;
    use super::capture_schema::CaptureRecord;
    use super::reader::BallGeneration;

    const __capacity: usize = 512;
    const __max_record_bytes: usize = 64 * 1024;

    #[derive(Default)]
    pub(in crate::games::bladeball::auto_parry) struct CaptureRuntime {
        session: Option<CaptureSession>,
        last_status: GameObserverStatusDto,
    }

    impl CaptureRuntime {
        pub(in crate::games::bladeball::auto_parry) fn start(
            &mut self,
            start: GameObserverStart,
        ) -> Result<GameObserverStatusDto, String> {
            self.poll();
            if self.session.is_some() {
                return Err("game observer is already active".to_string());
            }
            validate_run_id(&start.request.run_id)?;
            let counters = Arc::new(CaptureCounters::default());
            let accepting = Arc::new(AtomicBool::new(true));
            let (sender, receiver) = sync_channel(__capacity);
            let (writer, artifact_path) =
                CaptureWriter::start(&start, receiver, counters.clone(), accepting.clone())?;
            self.session = Some(CaptureSession {
                run_id: start.request.run_id,
                artifact_path,
                publisher: CapturePublisher {
                    sender,
                    counters,
                    accepting,
                },
                writer,
                stopping: false,
            });
            Ok(self.status())
        }

        #[cfg(test)]
        pub(in crate::games::bladeball::auto_parry) fn start_paused(
            &mut self,
            start: GameObserverStart,
            capacity: usize,
            before_start: bool,
        ) -> Result<Sender<()>, String> {
            self.poll();
            if self.session.is_some() {
                return Err("game observer is already active".to_string());
            }
            validate_run_id(&start.request.run_id)?;
            let counters = Arc::new(CaptureCounters::default());
            let accepting = Arc::new(AtomicBool::new(true));
            let (sender, receiver) = sync_channel(capacity);
            let (writer, artifact_path, resume) = CaptureWriter::start_paused(
                &start,
                receiver,
                counters.clone(),
                accepting.clone(),
                before_start,
            )?;
            self.session = Some(CaptureSession {
                run_id: start.request.run_id,
                artifact_path,
                publisher: CapturePublisher {
                    sender,
                    counters,
                    accepting,
                },
                writer,
                stopping: false,
            });
            Ok(resume)
        }

        pub(in crate::games::bladeball::auto_parry) fn publisher(
            &self,
        ) -> Option<CapturePublisher> {
            self.session
                .as_ref()
                .filter(|session| !session.stopping && session.writer.ready())
                .map(|session| session.publisher.clone())
        }

        pub(in crate::games::bladeball::auto_parry) fn is_active(&self) -> bool {
            self.session.is_some()
        }

        pub(in crate::games::bladeball::auto_parry) fn stop(
            &mut self,
            explicit: bool,
        ) -> Result<GameObserverStatusDto, String> {
            let Some(session) = self.session.as_mut() else {
                return Err("game observer is not active".to_string());
            };
            if !session.stopping {
                session.publisher.accepting.store(false, Ordering::SeqCst);
                session.stopping = true;
                session.writer.request_stop(explicit);
            }
            self.poll();
            Ok(self.status())
        }

        pub(in crate::games::bladeball::auto_parry) fn poll(&mut self) {
            if self
                .session
                .as_ref()
                .is_some_and(|session| session.stopping && session.writer.result().is_some())
            {
                self.last_status = self
                    .session
                    .take()
                    .expect("completed observer session")
                    .status();
            }
        }

        pub(in crate::games::bladeball::auto_parry) fn status(&self) -> GameObserverStatusDto {
            self.session
                .as_ref()
                .map(CaptureSession::status)
                .unwrap_or_else(|| self.last_status.clone())
        }
    }

    impl Drop for CaptureRuntime {
        fn drop(&mut self) {
            if self.session.is_some() {
                let _ = self.stop(false);
            }
        }
    }

    struct CaptureSession {
        run_id: String,
        artifact_path: String,
        publisher: CapturePublisher,
        writer: CaptureWriter,
        stopping: bool,
    }

    impl CaptureSession {
        fn status(&self) -> GameObserverStatusDto {
            let mut status = self.publisher.counters.status(
                !self.stopping,
                Some(self.run_id.clone()),
                Some(self.artifact_path.clone()),
            );
            let ready = self.writer.ready();
            status.starting = !self.stopping && !ready;
            status.accepting =
                !self.stopping && ready && self.publisher.accepting.load(Ordering::Acquire);
            status.stopping = self.stopping;
            if let Some(result) = self.writer.result() {
                apply_writer_result(&mut status, result);
                status.active = !self.stopping;
            }
            status
        }
    }

    #[derive(Clone, Debug)]
    pub(in crate::games::bladeball::auto_parry) struct CapturePublisher {
        sender: SyncSender<Vec<u8>>,
        counters: Arc<CaptureCounters>,
        accepting: Arc<AtomicBool>,
    }

    impl CapturePublisher {
        pub(in crate::games::bladeball::auto_parry) fn publish(
            &self,
            generation: Option<&BallGeneration>,
            receipt: &AutoParryDecisionReceipt,
        ) {
            if !self.accepting.load(Ordering::SeqCst) {
                return;
            }
            self.counters.publishing.fetch_add(1, Ordering::SeqCst);
            let _publishing = PublicationGuard(&self.counters);
            if !self.accepting.load(Ordering::SeqCst) {
                return;
            }
            let sequence = self.counters.attempted.fetch_add(1, Ordering::Relaxed) + 1;
            let record = CaptureRecord::new(sequence, generation, receipt);
            let bytes = match serde_json::to_vec(&record) {
                Ok(bytes) => bytes,
                Err(_) => {
                    self.counters.writer_error("record_serialization_failed");
                    self.accepting.store(false, Ordering::Release);
                    return;
                }
            };
            if bytes.len() > __max_record_bytes {
                self.counters.oversize.fetch_add(1, Ordering::Relaxed);
                self.counters.set_error("record_oversize");
                self.accepting.store(false, Ordering::Release);
                return;
            }
            match self.sender.try_send(bytes) {
                Ok(()) => {
                    self.counters.enqueued.fetch_add(1, Ordering::Relaxed);
                }
                Err(TrySendError::Full(_)) => {
                    self.counters.dropped.fetch_add(1, Ordering::Relaxed);
                    self.counters.set_error("capture_queue_full");
                    self.accepting.store(false, Ordering::Release);
                }
                Err(TrySendError::Disconnected(_)) => {
                    self.counters.writer_error("capture_writer_unavailable");
                    self.accepting.store(false, Ordering::Release);
                }
            }
        }
    }

    #[derive(Debug, Default)]
    pub(in crate::games::bladeball::auto_parry) struct CaptureCounters {
        publishing: AtomicU64,
        attempted: AtomicU64,
        enqueued: AtomicU64,
        written: AtomicU64,
        dropped: AtomicU64,
        oversize: AtomicU64,
        writer_errors: AtomicU64,
        last_error: Mutex<Option<String>>,
    }

    impl CaptureCounters {
        pub(in crate::games::bladeball::auto_parry) fn publishing(&self) -> bool {
            self.publishing.load(Ordering::SeqCst) != 0
        }

        pub(in crate::games::bladeball::auto_parry) fn wrote(&self) {
            self.written.fetch_add(1, Ordering::Relaxed);
        }

        pub(in crate::games::bladeball::auto_parry) fn writer_error(&self, error: &str) {
            self.writer_errors.fetch_add(1, Ordering::Relaxed);
            self.set_error(error);
        }

        fn set_error(&self, error: &str) {
            *self.last_error.lock() = Some(error.to_string());
        }

        pub(in crate::games::bladeball::auto_parry) fn status(
            &self,
            active: bool,
            run_id: Option<String>,
            artifact_path: Option<String>,
        ) -> GameObserverStatusDto {
            GameObserverStatusDto {
                active,
                run_id,
                artifact_path,
                attempted: self.attempted.load(Ordering::Relaxed),
                enqueued: self.enqueued.load(Ordering::Relaxed),
                written: self.written.load(Ordering::Relaxed),
                dropped: self.dropped.load(Ordering::Relaxed),
                oversize: self.oversize.load(Ordering::Relaxed),
                writer_errors: self.writer_errors.load(Ordering::Relaxed),
                last_error: self.last_error.lock().clone(),
                ..Default::default()
            }
        }
    }

    struct PublicationGuard<'a>(&'a CaptureCounters);

    impl Drop for PublicationGuard<'_> {
        fn drop(&mut self) {
            self.0.publishing.fetch_sub(1, Ordering::SeqCst);
        }
    }

    fn apply_writer_result(status: &mut GameObserverStatusDto, result: WriterResult) {
        status.active = false;
        status.starting = false;
        status.accepting = false;
        status.stopping = false;
        status.complete = result.complete;
        status.publication_sha256 = result.publication_sha256;
        if result.error.is_some() {
            status.last_error = result.error;
        }
    }

    fn validate_run_id(run_id: &str) -> Result<(), String> {
        let valid = !run_id.is_empty()
            && run_id.len() <= 64
            && run_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
        valid
            .then_some(())
            .ok_or_else(|| "observer run id is invalid".to_string())
    }
}
mod capture_schema {
    use super::anti_phantom;

    mod anti_phantom_record {

        use serde::Serialize;

        use crate::settings::BladeBallAntiPhantomProtection;

        use super::anti_phantom::{AntiPhantomReceipt, AntiPhantomStatus};
        use super::capture_error::error_code;

        #[derive(Serialize)]
        pub(in crate::games::bladeball::auto_parry) struct AntiPhantomRecord {
            sequence: u64,
            status: AntiPhantomStatus,
            enabled: bool,
            activation_active: bool,
            detector_active: Option<bool>,
            marker: Option<usize>,
            ball: Option<usize>,
            real_ball: Option<bool>,
            local_target: bool,
            protection_type: Option<BladeBallAntiPhantomProtection>,
            teleport_written: bool,
            teleport_read_back: bool,
            input_submitted: bool,
            error_present: bool,
            error_code: Option<&'static str>,
        }

        impl From<&AntiPhantomReceipt> for AntiPhantomRecord {
            fn from(receipt: &AntiPhantomReceipt) -> Self {
                Self {
                    sequence: receipt.sequence,
                    status: receipt.status,
                    enabled: receipt.enabled,
                    activation_active: receipt.activation_active,
                    detector_active: receipt.detector_active,
                    marker: receipt.marker,
                    ball: receipt.ball,
                    real_ball: receipt.real_ball,
                    local_target: receipt.local_target,
                    protection_type: receipt.protection_type,
                    teleport_written: receipt.teleport_written,
                    teleport_read_back: receipt.teleport_read_back,
                    input_submitted: receipt.input_submitted,
                    error_present: receipt.error.is_some(),
                    error_code: error_code(receipt.error.as_deref()),
                }
            }
        }
    }

    use anti_phantom_record as anti_phantom_capture;

    mod error {

        pub(in crate::games::bladeball::auto_parry) fn error_code(
            error: Option<&str>,
        ) -> Option<&'static str> {
            Some(match error? {
                "ability signal cache is unavailable" => "ability_cache_unavailable",
                "singularity signal is unavailable" => "singularity_unavailable",
                "aerodynamic signal is unavailable" => "aerodynamic_unavailable",
                "cooldown signal is unavailable" => "cooldown_unavailable",
                "nearest_alive_signal_unavailable" => "nearest_alive_signal_unavailable",
                "normal_balls_unavailable" => "normal_balls_unavailable",
                "spam_motion_unavailable" => "spam_motion_unavailable",
                "selected ball changed before decision receipt" => "ball_changed_before_receipt",
                "selected ball changed before input" => "ball_changed_before_input",
                "selected ball changed during curve wait" => "ball_changed_during_curve",
                "selected ball motion changed before decision receipt" => {
                    "motion_changed_before_receipt"
                }
                "selected ball motion changed before input" => "motion_changed_before_input",
                "selected ball motion changed during curve wait" => "motion_changed_during_curve",
                "aerodynamic signal changed before decision receipt" => {
                    "aerodynamic_changed_before_receipt"
                }
                "aerodynamic signal changed before input" => "aerodynamic_changed_before_input",
                "aerodynamic signal changed during curve wait" => {
                    "aerodynamic_changed_during_curve"
                }
                "input is paused while focus or text input is captured" => "input_paused",
                "input down event was not accepted" => "input_down_rejected",
                "input pulse was not completed" => "pulse_incomplete",
                "manual pulse was not completed" => "manual_pulse_incomplete",
                "owned input release is not complete" => "input_release_incomplete",
                "input release is still pending" => "input_release_pending",
                "input release worker is unavailable" => "input_release_worker_unavailable",
                "SendInput transferred 0/1 release events" => "input_release_rejected",
                "SendInput transferred 0/1 keyboard release events" => "key_release_rejected",
                "keyboard release could not be scheduled" => "key_release_schedule_failed",
                "mouse release could not be scheduled" => "mouse_release_schedule_failed",
                "authentication is required" => "input_auth_required",
                "authenticated core is unavailable" => "input_core_unavailable",
                "authentication expired before core dispatch" => "input_auth_expired_before_core",
                "decrypted A7MC core rejected the dispatch" => "input_core_rejected",
                "decrypted A7MC core denied the dispatch" => "input_core_denied",
                "authentication expired during core dispatch" => "input_auth_expired_during_core",
                "authentication expired before input dispatch" => "input_auth_expired",
                "keyboard input target is unavailable" => "key_target_unavailable",
                "keyboard input target is not foreground" => "key_target_unfocused",
                "keyboard input key is already physically pressed" => "key_already_pressed",
                "keyboard scan code could not be mapped" => "key_mapping_unavailable",
                "keyboard release worker is unavailable" => "key_release_worker_unavailable",
                "keyboard release state is unavailable" => "key_release_state_unavailable",
                "keyboard release ownership changed before scheduling" => {
                    "key_release_owner_changed"
                }
                "mouse input target is unavailable" => "mouse_target_unavailable",
                "mouse input target is not foreground" => "mouse_target_unfocused",
                "mouse input button is already physically pressed" => "mouse_already_pressed",
                "mouse input target is not foreground or button is already pressed" => {
                    "mouse_target_or_button_rejected"
                }
                "mouse input target changed before dispatch" => "mouse_target_changed",
                "SendInput transferred 0/1 mouse events" => "mouse_move_rejected",
                "SendInput transferred 0/2 key pulse events" => "key_pulse_rejected",
                "SendInput transferred 0/2 mouse pulse events" => "mouse_pulse_rejected",
                "SendInput transferred 1/2 key pulse events; emergency key-up completed" => {
                    "key_pulse_partial_released"
                }
                "SendInput transferred 1/2 key pulse events; emergency key-up failed" => {
                    "key_pulse_partial_held"
                }
                "SendInput transferred 1/2 key pulse events; emergency key-up failed; keyboard release could not be scheduled" => {
                    "key_pulse_partial_held_unscheduled"
                }
                "SendInput transferred 1/2 mouse pulse events; emergency mouse-up completed" => {
                    "mouse_pulse_partial_released"
                }
                "SendInput transferred 1/2 mouse pulse events; emergency mouse-up failed" => {
                    "mouse_pulse_partial_held"
                }
                "unexpected input dispatch receipt" => "input_receipt_mismatch",
                "unexpected cooldown input dispatch receipt" => "cooldown_receipt_mismatch",
                "input dispatcher returned the wrong curve receipt" => "curve_receipt_mismatch",
                "curve restore fault is latched" => "curve_restore_latched",
                "curve parry receipt lost its candidate" => "curve_candidate_lost",
                "curve inverse exceeds the input range" => "curve_inverse_range_invalid",
                "curve camera sensitivity is invalid" => "curve_sensitivity_invalid",
                "curve movement exceeds the input range" => "curve_input_range_invalid",
                "curve random range is invalid" => "curve_random_range_invalid",
                "curve random sample exceeds the input range" => "curve_random_sample_invalid",
                "Blade Ball Anti Phantom scope is unavailable" => "anti_phantom_scope_unavailable",
                "Blade Ball Anti Phantom Runtime is ambiguous" => "anti_phantom_runtime_ambiguous",
                "Blade Ball Anti Phantom dispatch is no longer active" => "anti_phantom_inactive",
                "Blade Ball Anti Phantom target identity changed" => "anti_phantom_target_changed",
                "Blade Ball Anti Phantom marker cleared before dispatch" => {
                    "anti_phantom_marker_cleared"
                }
                "Blade Ball Anti Phantom current ball generation is unavailable" => {
                    "anti_phantom_ball_generation_unavailable"
                }
                "Blade Ball Anti Phantom found no real ball targeting the local player" => {
                    "anti_phantom_no_local_ball"
                }
                "Blade Ball Anti Phantom ball changed before dispatch" => {
                    "anti_phantom_ball_changed"
                }
                "Blade Ball Anti Phantom rejected a non-local ball target" => {
                    "anti_phantom_non_local_target"
                }
                "Blade Ball Anti Phantom teleport vector is invalid" => {
                    "anti_phantom_teleport_invalid"
                }
                "Blade Ball Anti Phantom key pulse was not completed" => {
                    "anti_phantom_pulse_incomplete"
                }
                "Blade Ball Anti Phantom teleport read-back did not preserve the requested transform" => {
                    "anti_phantom_teleport_readback_mismatch"
                }
                "Blade Ball Players is unavailable" => "anti_phantom_players_unavailable",
                "Blade Ball local player address overflow" => {
                    "anti_phantom_local_player_address_overflow"
                }
                "Blade Ball local player changed before Anti Phantom dispatch" => {
                    "anti_phantom_local_player_changed"
                }
                "Blade Ball local character is unavailable" => {
                    "anti_phantom_local_character_unavailable"
                }
                "Blade Ball local root is unavailable" => "anti_phantom_local_root_unavailable",
                "Blade Ball local root primitive is unavailable" => {
                    "anti_phantom_local_primitive_unavailable"
                }
                "Blade Ball root position address overflow" => {
                    "anti_phantom_root_position_address_overflow"
                }
                "Blade Ball teleport position address overflow" => {
                    "anti_phantom_teleport_position_address_overflow"
                }
                "Blade Ball teleport rotation address overflow" => {
                    "anti_phantom_teleport_rotation_address_overflow"
                }
                "Blade Ball game identity address overflow" => {
                    "blade_ball_identity_address_overflow"
                }
                "direct child list address overflow" => "direct_children_address_overflow",
                "direct child list end address overflow" => "direct_children_end_address_overflow",
                "direct child list end precedes start" => "direct_children_reversed",
                "direct child list is malformed" => "direct_children_malformed",
                "direct child list exceeds 4096 entries" => "direct_children_oversize",
                "direct child entry address overflow" => "direct_child_address_overflow",
                "direct child list contains a null entry" => "direct_child_null",
                _ => "unclassified_error",
            })
        }

        #[cfg(test)]
        mod tests {
            use super::*;

            #[test]
            fn current_input_failures_have_stable_codes() {
                for (error, code) in [
                    (
                        "input is paused while focus or text input is captured",
                        "input_paused",
                    ),
                    ("input release is still pending", "input_release_pending"),
                    (
                        "input release worker is unavailable",
                        "input_release_worker_unavailable",
                    ),
                    (
                        "SendInput transferred 0/1 keyboard release events",
                        "key_release_rejected",
                    ),
                    (
                        "keyboard release could not be scheduled",
                        "key_release_schedule_failed",
                    ),
                    (
                        "mouse release could not be scheduled",
                        "mouse_release_schedule_failed",
                    ),
                    ("authentication is required", "input_auth_required"),
                    (
                        "authenticated core is unavailable",
                        "input_core_unavailable",
                    ),
                    (
                        "authentication expired before core dispatch",
                        "input_auth_expired_before_core",
                    ),
                    (
                        "decrypted A7MC core rejected the dispatch",
                        "input_core_rejected",
                    ),
                    (
                        "decrypted A7MC core denied the dispatch",
                        "input_core_denied",
                    ),
                    (
                        "authentication expired during core dispatch",
                        "input_auth_expired_during_core",
                    ),
                    (
                        "SendInput transferred 1/2 key pulse events; emergency key-up failed; keyboard release could not be scheduled",
                        "key_pulse_partial_held_unscheduled",
                    ),
                    (
                        "mouse input target is not foreground or button is already pressed",
                        "mouse_target_or_button_rejected",
                    ),
                    (
                        "mouse input target changed before dispatch",
                        "mouse_target_changed",
                    ),
                    (
                        "SendInput transferred 0/1 mouse events",
                        "mouse_move_rejected",
                    ),
                ] {
                    assert_eq!(error_code(Some(error)), Some(code));
                }
                assert_eq!(
                    error_code(Some("private dynamic failure")),
                    Some("unclassified_error")
                );
                assert_eq!(error_code(None), None);
            }

            #[test]
            fn anti_phantom_failures_have_stable_codes() {
                for (error, code) in [
                    (
                        "Blade Ball Anti Phantom scope is unavailable",
                        "anti_phantom_scope_unavailable",
                    ),
                    (
                        "Blade Ball Anti Phantom Runtime is ambiguous",
                        "anti_phantom_runtime_ambiguous",
                    ),
                    (
                        "Blade Ball Anti Phantom dispatch is no longer active",
                        "anti_phantom_inactive",
                    ),
                    (
                        "Blade Ball Anti Phantom target identity changed",
                        "anti_phantom_target_changed",
                    ),
                    (
                        "Blade Ball Anti Phantom marker cleared before dispatch",
                        "anti_phantom_marker_cleared",
                    ),
                    (
                        "Blade Ball Anti Phantom current ball generation is unavailable",
                        "anti_phantom_ball_generation_unavailable",
                    ),
                    (
                        "Blade Ball Anti Phantom found no real ball targeting the local player",
                        "anti_phantom_no_local_ball",
                    ),
                    (
                        "Blade Ball Anti Phantom ball changed before dispatch",
                        "anti_phantom_ball_changed",
                    ),
                    (
                        "Blade Ball Anti Phantom rejected a non-local ball target",
                        "anti_phantom_non_local_target",
                    ),
                    (
                        "Blade Ball Anti Phantom teleport vector is invalid",
                        "anti_phantom_teleport_invalid",
                    ),
                    (
                        "Blade Ball Anti Phantom key pulse was not completed",
                        "anti_phantom_pulse_incomplete",
                    ),
                    (
                        "Blade Ball Anti Phantom teleport read-back did not preserve the requested transform",
                        "anti_phantom_teleport_readback_mismatch",
                    ),
                    (
                        "Blade Ball Players is unavailable",
                        "anti_phantom_players_unavailable",
                    ),
                    (
                        "Blade Ball local player address overflow",
                        "anti_phantom_local_player_address_overflow",
                    ),
                    (
                        "Blade Ball local player changed before Anti Phantom dispatch",
                        "anti_phantom_local_player_changed",
                    ),
                    (
                        "Blade Ball local character is unavailable",
                        "anti_phantom_local_character_unavailable",
                    ),
                    (
                        "Blade Ball local root is unavailable",
                        "anti_phantom_local_root_unavailable",
                    ),
                    (
                        "Blade Ball local root primitive is unavailable",
                        "anti_phantom_local_primitive_unavailable",
                    ),
                    (
                        "Blade Ball root position address overflow",
                        "anti_phantom_root_position_address_overflow",
                    ),
                    (
                        "Blade Ball teleport position address overflow",
                        "anti_phantom_teleport_position_address_overflow",
                    ),
                    (
                        "Blade Ball teleport rotation address overflow",
                        "anti_phantom_teleport_rotation_address_overflow",
                    ),
                    (
                        "Blade Ball game identity address overflow",
                        "blade_ball_identity_address_overflow",
                    ),
                    (
                        "direct child list address overflow",
                        "direct_children_address_overflow",
                    ),
                    (
                        "direct child list end address overflow",
                        "direct_children_end_address_overflow",
                    ),
                    (
                        "direct child list end precedes start",
                        "direct_children_reversed",
                    ),
                    (
                        "direct child list is malformed",
                        "direct_children_malformed",
                    ),
                    (
                        "direct child list exceeds 4096 entries",
                        "direct_children_oversize",
                    ),
                    (
                        "direct child entry address overflow",
                        "direct_child_address_overflow",
                    ),
                    (
                        "direct child list contains a null entry",
                        "direct_child_null",
                    ),
                ] {
                    assert_eq!(error_code(Some(error)), Some(code));
                }
            }
        }
    }

    use error as capture_error;

    use serde::Serialize;

    use crate::settings::BladeBallAutoCurveMode;

    use self::anti_phantom_capture::AntiPhantomRecord;
    use self::capture_error::error_code;
    use super::combat_types::{CombatReceipt, CombatStatus};
    use super::input_state::{InputLifecycleReceipt, InputPhase};
    use super::reader::{BallGeneration, BallSnapshot, BallSource};
    use super::{AutoParryDecisionReceipt, AutoParryDecisionStatus};

    #[derive(Serialize)]
    pub(in crate::games::bladeball::auto_parry) struct CaptureRecord {
        capture_sequence: u64,
        captured_at_unix_ms: u64,
        reader: Option<ReaderRecord>,
        decision: DecisionRecord,
    }

    impl CaptureRecord {
        pub(in crate::games::bladeball::auto_parry) fn new(
            capture_sequence: u64,
            generation: Option<&BallGeneration>,
            receipt: &AutoParryDecisionReceipt,
        ) -> Self {
            Self {
                capture_sequence,
                captured_at_unix_ms: crate::shared::time::unix_ms(),
                reader: generation.map(ReaderRecord::from),
                decision: DecisionRecord::from(receipt),
            }
        }
    }

    #[derive(Serialize)]
    struct ReaderRecord {
        balls: Vec<ReaderBallRecord>,
        normal_children: Option<Vec<usize>>,
        normal_local_balls: Vec<usize>,
        spam_ball: Option<ReaderBallRecord>,
        trigger_ball: Option<ReaderBallRecord>,
        nearest_character: Option<usize>,
        nearest_root: Option<usize>,
        nearest_position_bits: Option<[u32; 3]>,
        nearest_pulsed: Option<bool>,
        nearest_error_present: bool,
        nearest_error_code: Option<&'static str>,
        singularity_active: Option<bool>,
        player_position_bits: [u32; 3],
        ping_ms_bits: u32,
        cooldown_active: Option<bool>,
    }

    impl From<&BallGeneration> for ReaderRecord {
        fn from(generation: &BallGeneration) -> Self {
            Self {
                balls: generation
                    .balls
                    .iter()
                    .map(|ball| ReaderBallRecord::new(ball, &generation.local_player))
                    .collect(),
                normal_children: generation.normal_children.clone(),
                normal_local_balls: generation.normal_local_balls.clone(),
                spam_ball: generation
                    .spam_ball
                    .as_ref()
                    .map(|ball| ReaderBallRecord::new(ball, &generation.local_player)),
                trigger_ball: generation
                    .trigger_ball
                    .as_ref()
                    .map(|ball| ReaderBallRecord::new(ball, &generation.local_player)),
                nearest_character: generation.nearest.map(|nearest| nearest.character),
                nearest_root: generation.nearest.map(|nearest| nearest.root),
                nearest_position_bits: generation.nearest.map(|nearest| vec_bits(nearest.position)),
                nearest_pulsed: generation.nearest.map(|nearest| nearest.pulsed),
                nearest_error_present: generation.nearest_error.is_some(),
                nearest_error_code: error_code(generation.nearest_error.as_deref()),
                singularity_active: generation.singularity_active,
                player_position_bits: vec_bits(generation.player_position),
                ping_ms_bits: generation.ping_ms.to_bits(),
                cooldown_active: generation.cooldown_active,
            }
        }
    }

    #[derive(Serialize)]
    struct ReaderBallRecord {
        ball: usize,
        source: BallSource,
        container: usize,
        real_ball: bool,
        local_target: bool,
        position_bits: [u32; 3],
        velocity_bits: [u32; 3],
    }

    impl ReaderBallRecord {
        fn new(ball: &BallSnapshot, local_player: &str) -> Self {
            Self {
                ball: ball.ball,
                source: ball.source,
                container: ball.container,
                real_ball: ball.real_ball,
                local_target: ball.target == local_player,
                position_bits: vec_bits(ball.ball_position),
                velocity_bits: vec_bits(ball.ball_velocity),
            }
        }
    }

    #[derive(Serialize)]
    pub(in crate::games::bladeball::auto_parry) struct DecisionRecord {
        sequence: u64,
        target_pid: Option<u32>,
        published_at_unix_ms: u64,
        status: AutoParryDecisionStatus,
        enabled: bool,
        activation_active: bool,
        foreground: bool,
        candidate_count: usize,
        ball: Option<usize>,
        ball_source: Option<BallSource>,
        ball_container: Option<usize>,
        real_ball: Option<bool>,
        local_target: bool,
        singularity_check_active: bool,
        singularity_active: Option<bool>,
        ability_cache_ready: bool,
        tornado_present: bool,
        aerodynamic_detection_active: bool,
        aerodynamic_active: Option<bool>,
        aerodynamic_protected: bool,
        cooldown_protection_active: bool,
        cooldown_active: Option<bool>,
        dot_protection: bool,
        stationary_ball_protection: bool,
        stationary_ball_bypass: bool,
        randomized_curve_multiplier: bool,
        auto_curve_active: bool,
        effective_curve_mode: Option<BladeBallAutoCurveMode>,
        curve_x: Option<i32>,
        curve_y: Option<i32>,
        curve_moved: bool,
        curve_wait_ns: Option<u64>,
        curve_restored: bool,
        curve_error_present: bool,
        curve_error_code: Option<&'static str>,
        speed_bits: Option<u32>,
        distance_bits: Option<u32>,
        approach_dot_bits: Option<u32>,
        curve_multiplier_bits: Option<u32>,
        trigger_distance_bits: Option<u32>,
        curve_rejected: bool,
        valid_decision: bool,
        input_kind: Option<String>,
        input_dispatched: bool,
        error_present: bool,
        error_code: Option<&'static str>,
        anti_phantom: AntiPhantomRecord,
        auto_spam: CombatRecord,
        manual_spam: CombatRecord,
        triggerbot: CombatRecord,
        ability_triggerbot: CombatRecord,
        input_lifecycle: InputRecord,
        manual_input_lifecycle: InputRecord,
        anti_phantom_input_lifecycle: InputRecord,
    }

    impl From<&AutoParryDecisionReceipt> for DecisionRecord {
        fn from(receipt: &AutoParryDecisionReceipt) -> Self {
            Self {
                sequence: receipt.sequence,
                target_pid: receipt.target_pid,
                published_at_unix_ms: receipt.published_at_unix_ms,
                status: receipt.status,
                enabled: receipt.enabled,
                activation_active: receipt.activation_active,
                foreground: receipt.foreground,
                candidate_count: receipt.candidate_count,
                ball: receipt.ball,
                ball_source: receipt.ball_source,
                ball_container: receipt.ball_container,
                real_ball: receipt.real_ball,
                local_target: receipt.local_target,
                singularity_check_active: receipt.singularity_check_active,
                singularity_active: receipt.singularity_active,
                ability_cache_ready: receipt.ability_cache_ready,
                tornado_present: receipt.tornado_present,
                aerodynamic_detection_active: receipt.aerodynamic_detection_active,
                aerodynamic_active: receipt.aerodynamic_active,
                aerodynamic_protected: receipt.aerodynamic_protected,
                cooldown_protection_active: receipt.cooldown_protection_active,
                cooldown_active: receipt.cooldown_active,
                dot_protection: receipt.dot_protection,
                stationary_ball_protection: receipt.stationary_ball_protection,
                stationary_ball_bypass: receipt.stationary_ball_bypass,
                randomized_curve_multiplier: receipt.randomized_curve_multiplier,
                auto_curve_active: receipt.auto_curve_active,
                effective_curve_mode: receipt.effective_curve_mode,
                curve_x: receipt.curve_x,
                curve_y: receipt.curve_y,
                curve_moved: receipt.curve_moved,
                curve_wait_ns: receipt.curve_wait_ns,
                curve_restored: receipt.curve_restored,
                curve_error_present: receipt.curve_error.is_some(),
                curve_error_code: error_code(receipt.curve_error.as_deref()),
                speed_bits: receipt.speed.map(f32::to_bits),
                distance_bits: receipt.distance.map(f32::to_bits),
                approach_dot_bits: receipt.approach_dot.map(f32::to_bits),
                curve_multiplier_bits: receipt.curve_multiplier.map(f32::to_bits),
                trigger_distance_bits: receipt.trigger_distance.map(f32::to_bits),
                curve_rejected: receipt.curve_rejected,
                valid_decision: receipt.valid_decision,
                input_kind: receipt.input_kind.clone(),
                input_dispatched: receipt.input_dispatched,
                error_present: receipt.error.is_some(),
                error_code: error_code(receipt.error.as_deref()),
                anti_phantom: AntiPhantomRecord::from(&receipt.anti_phantom),
                auto_spam: CombatRecord::from(&receipt.auto_spam),
                manual_spam: CombatRecord::from(&receipt.manual_spam),
                triggerbot: CombatRecord::from(&receipt.triggerbot),
                ability_triggerbot: CombatRecord::from(&receipt.ability_triggerbot),
                input_lifecycle: InputRecord::from(&receipt.input_lifecycle),
                manual_input_lifecycle: InputRecord::from(&receipt.manual_input_lifecycle),
                anti_phantom_input_lifecycle: InputRecord::from(
                    &receipt.anti_phantom.input_lifecycle,
                ),
            }
        }
    }

    #[derive(Serialize)]
    struct CombatRecord {
        sequence: u64,
        target_pid: Option<u32>,
        published_at_unix_ms: u64,
        status: CombatStatus,
        enabled: bool,
        activation_active: bool,
        ball: Option<usize>,
        source: Option<BallSource>,
        container: Option<usize>,
        local_target: bool,
        nearest_character: Option<usize>,
        nearest_root: Option<usize>,
        pulsed: Option<bool>,
        singularity_active: Option<bool>,
        ball_distance_bits: Option<u32>,
        nearest_distance_bits: Option<u32>,
        speed_bits: Option<u32>,
        approach_dot_bits: Option<u32>,
        dynamic_distance_bits: Option<u32>,
        counter: Option<i32>,
        counter_after: Option<i32>,
        delay_ms: Option<u32>,
        target_cps_bits: Option<u32>,
        period_us: Option<u64>,
        input_kind: Option<&'static str>,
        input_submitted: bool,
        error_present: bool,
        error_code: Option<&'static str>,
    }

    impl From<&CombatReceipt> for CombatRecord {
        fn from(receipt: &CombatReceipt) -> Self {
            Self {
                sequence: receipt.sequence,
                target_pid: receipt.target_pid,
                published_at_unix_ms: receipt.published_at_unix_ms,
                status: receipt.status,
                enabled: receipt.enabled,
                activation_active: receipt.activation_active,
                ball: receipt.ball,
                source: receipt.source,
                container: receipt.container,
                local_target: receipt.local_target,
                nearest_character: receipt.nearest_character,
                nearest_root: receipt.nearest_root,
                pulsed: receipt.pulsed,
                singularity_active: receipt.singularity_active,
                ball_distance_bits: receipt.ball_distance.map(f32::to_bits),
                nearest_distance_bits: receipt.nearest_distance.map(f32::to_bits),
                speed_bits: receipt.speed.map(f32::to_bits),
                approach_dot_bits: receipt.approach_dot.map(f32::to_bits),
                dynamic_distance_bits: receipt.dynamic_distance.map(f32::to_bits),
                counter: receipt.counter,
                counter_after: receipt.counter_after,
                delay_ms: receipt.delay_ms,
                target_cps_bits: receipt.target_cps.map(f32::to_bits),
                period_us: receipt.period_us,
                input_kind: receipt.input_kind,
                input_submitted: receipt.input_submitted,
                error_present: receipt.error.is_some(),
                error_code: error_code(receipt.error.as_deref()),
            }
        }
    }

    #[derive(Serialize)]
    struct InputRecord {
        owner: u64,
        sequence: u64,
        phase: InputPhase,
        error_present: bool,
        error_code: Option<&'static str>,
    }

    impl From<&InputLifecycleReceipt> for InputRecord {
        fn from(receipt: &InputLifecycleReceipt) -> Self {
            Self {
                owner: receipt.owner,
                sequence: receipt.sequence,
                phase: receipt.phase,
                error_present: receipt.error.is_some(),
                error_code: error_code(receipt.error.as_deref()),
            }
        }
    }

    fn vec_bits(value: crate::shared::shared_math::Vec3) -> [u32; 3] {
        [value.x.to_bits(), value.y.to_bits(), value.z.to_bits()]
    }
}
mod combat {
    pub(in crate::games::bladeball::auto_parry) mod combat_types {

        use serde::Serialize;

        use crate::games::bladeball::auto_parry::reader::BallSource;

        #[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
        #[serde(rename_all = "snake_case")]
        pub(crate) enum CombatStatus {
            #[default]
            Disabled,
            Suspended,
            BindingInactive,
            SignalUnavailable,
            NoValidBall,
            NoNearestPlayer,
            SingularityBlocked,
            PulsedBlocked,
            Tracking,
            Threshold,
            Latched,
            Waiting,
            Ready,
            ReadyDisarmed,
            NotForeground,
            InputRejected,
            Submitted,
        }

        #[derive(Clone, Debug, Default, Serialize)]
        pub(crate) struct CombatReceipt {
            pub(in crate::games::bladeball::auto_parry) sequence: u64,
            pub(in crate::games::bladeball::auto_parry) target_pid: Option<u32>,
            pub(in crate::games::bladeball::auto_parry) published_at_unix_ms: u64,
            pub(in crate::games::bladeball::auto_parry) status: CombatStatus,
            pub(in crate::games::bladeball::auto_parry) enabled: bool,
            pub(in crate::games::bladeball::auto_parry) activation_active: bool,
            pub(in crate::games::bladeball::auto_parry) ball: Option<usize>,
            pub(in crate::games::bladeball::auto_parry) source: Option<BallSource>,
            pub(in crate::games::bladeball::auto_parry) container: Option<usize>,
            pub(in crate::games::bladeball::auto_parry) local_target: bool,
            pub(in crate::games::bladeball::auto_parry) nearest_character: Option<usize>,
            pub(in crate::games::bladeball::auto_parry) nearest_root: Option<usize>,
            pub(in crate::games::bladeball::auto_parry) pulsed: Option<bool>,
            pub(in crate::games::bladeball::auto_parry) singularity_active: Option<bool>,
            pub(in crate::games::bladeball::auto_parry) ball_distance: Option<f32>,
            pub(in crate::games::bladeball::auto_parry) nearest_distance: Option<f32>,
            pub(in crate::games::bladeball::auto_parry) speed: Option<f32>,
            pub(in crate::games::bladeball::auto_parry) approach_dot: Option<f32>,
            pub(in crate::games::bladeball::auto_parry) dynamic_distance: Option<f32>,
            pub(in crate::games::bladeball::auto_parry) counter: Option<i32>,
            pub(in crate::games::bladeball::auto_parry) counter_after: Option<i32>,
            pub(in crate::games::bladeball::auto_parry) delay_ms: Option<u32>,
            pub(in crate::games::bladeball::auto_parry) target_cps: Option<f32>,
            pub(in crate::games::bladeball::auto_parry) period_us: Option<u64>,
            pub(in crate::games::bladeball::auto_parry) input_kind: Option<&'static str>,
            pub(in crate::games::bladeball::auto_parry) input_submitted: bool,
            pub(in crate::games::bladeball::auto_parry) error: Option<String>,
        }
    }

    pub(in crate::games::bladeball::auto_parry) mod spam {

        use std::time::{Duration, Instant};

        use crate::settings::BladeBallAutoSpamSettings;
        use crate::shared::shared_math::Vec3;

        use super::combat_types::{CombatReceipt, CombatStatus};
        use crate::games::bladeball::auto_parry::reader::BallGeneration;

        #[derive(Debug)]
        pub(in crate::games::bladeball::auto_parry) struct SpamCounter {
            previous: Vec<usize>,
            last_decay: Instant,
            pub(in crate::games::bladeball::auto_parry) value: i32,
        }

        impl Default for SpamCounter {
            fn default() -> Self {
                Self {
                    previous: Vec::new(),
                    last_decay: crate::shared::time::started(),
                    value: 0,
                }
            }
        }

        impl SpamCounter {
            pub(in crate::games::bladeball::auto_parry) fn observe(
                &mut self,
                children: &[usize],
                local_balls: &[usize],
                now: Instant,
            ) {
                if children != self.previous {
                    self.value = 0;
                }
                for ball in local_balls {
                    if !self.previous.contains(ball) {
                        self.increment();
                    }
                }
                if now.saturating_duration_since(self.last_decay) >= Duration::from_millis(500) {
                    if self.value > 0 {
                        self.value -= 1;
                    }
                    self.last_decay = now;
                }
                self.previous.clear();
                self.previous.extend_from_slice(children);
            }

            pub(in crate::games::bladeball::auto_parry) fn increment(&mut self) {
                self.value = self.value.wrapping_add(1);
            }
        }

        pub(in crate::games::bladeball::auto_parry) fn evaluate(
            generation: &BallGeneration,
            settings: &BladeBallAutoSpamSettings,
            counter: &mut SpamCounter,
            now: Instant,
        ) -> CombatReceipt {
            let mut receipt = CombatReceipt {
                status: CombatStatus::SignalUnavailable,
                singularity_active: generation.singularity_active,
                ..Default::default()
            };
            if settings.singularity_check && generation.singularity_active == Some(true) {
                receipt.status = CombatStatus::SingularityBlocked;
                return receipt;
            }
            let Some(children) = generation.normal_children.as_deref() else {
                receipt.error = Some("normal_balls_unavailable".to_string());
                return receipt;
            };
            counter.observe(children, &generation.normal_local_balls, now);
            receipt.counter = Some(counter.value);
            let Some(ball) = generation.spam_ball.as_ref() else {
                receipt.status = CombatStatus::NoValidBall;
                return receipt;
            };
            receipt.ball = Some(ball.ball);
            receipt.source = Some(ball.source);
            receipt.container = Some(ball.container);
            receipt.local_target = ball.target == generation.local_player;
            let Some(nearest) = generation.nearest else {
                receipt.status = if generation.nearest_error.is_some() {
                    CombatStatus::SignalUnavailable
                } else {
                    CombatStatus::NoNearestPlayer
                };
                receipt.error = generation.nearest_error.clone();
                return receipt;
            };
            receipt.nearest_character = Some(nearest.character);
            receipt.nearest_root = Some(nearest.root);
            receipt.pulsed = Some(nearest.pulsed);
            let speed = ball.ball_velocity.distance(Vec3::default());
            let distance = generation.player_position.distance(ball.ball_position);
            let peer_distance = generation.player_position.distance(nearest.position);
            let dot = if speed == 0.0 || distance == 0.0 {
                0.0
            } else {
                ((generation.player_position.x - ball.ball_position.x) / distance)
                    * (ball.ball_velocity.x / speed)
                    + ((generation.player_position.y - ball.ball_position.y) / distance)
                        * (ball.ball_velocity.y / speed)
                    + ((generation.player_position.z - ball.ball_position.z) / distance)
                        * (ball.ball_velocity.z / speed)
            };
            if !speed.is_finite()
                || !distance.is_finite()
                || !peer_distance.is_finite()
                || !dot.is_finite()
            {
                receipt.error = Some("spam_motion_unavailable".to_string());
                return receipt;
            }
            let dynamic = dynamic_distance(
                speed,
                distance,
                peer_distance,
                dot,
                generation.ping_ms,
                settings,
            );
            receipt.speed = Some(speed);
            receipt.ball_distance = Some(distance);
            receipt.nearest_distance = Some(peer_distance);
            receipt.approach_dot = Some(dot);
            receipt.dynamic_distance = Some(dynamic);
            if ball.target.is_empty() || distance > dynamic || peer_distance > dynamic {
                receipt.status = CombatStatus::Tracking;
            } else if nearest.pulsed {
                receipt.status = CombatStatus::PulsedBlocked;
            } else if generation.singularity_active != Some(false) {
                receipt.status = if generation.singularity_active == Some(true) {
                    CombatStatus::SingularityBlocked
                } else {
                    CombatStatus::SignalUnavailable
                };
            } else if receipt.local_target
                && distance > settings.max_spam_distance
                && peer_distance > settings.max_spam_distance
            {
                receipt.status = CombatStatus::Tracking;
            } else if counter.value < settings.spam_threshold.trunc() as i32 {
                receipt.status = CombatStatus::Threshold;
            } else {
                receipt.status = CombatStatus::Ready;
            }
            receipt
        }

        fn dynamic_distance(
            speed: f32,
            ball: f32,
            peer: f32,
            dot: f32,
            ping: f32,
            settings: &BladeBallAutoSpamSettings,
        ) -> f32 {
            let speed_distance = speed / settings.min_spam_distance_speed_divisor;
            let speed_distance = if settings.min_spam_distance <= speed_distance {
                settings.min_spam_distance
            } else {
                speed_distance
            };
            let base = speed_distance + (ping / 10.0).clamp(1.0, 16.0);
            if !(peer <= base && ball <= base) {
                return 0.0;
            }
            let speed_scale = speed / settings.max_speed_divisor;
            let speed_scale = if 5.0 <= speed_scale { 5.0 } else { speed_scale };
            let dot = if dot <= -1.0 {
                -1.0
            } else if 0.0 <= dot {
                0.0
            } else {
                dot
            };
            base - (5.0 - speed_scale) * dot
        }

        #[cfg(test)]
        mod tests {
            use super::*;
            use crate::games::bladeball::auto_parry::reader::{
                BallSnapshot, reader_types::NearestPlayer,
            };

            fn ready_generation(target: &str) -> BallGeneration {
                BallGeneration {
                    normal_children: Some(vec![7]),
                    spam_ball: Some(BallSnapshot {
                        ball: 7,
                        real_ball: true,
                        target: target.to_string(),
                        ball_position: Vec3 {
                            x: 1.0,
                            ..Default::default()
                        },
                        ball_velocity: Vec3 {
                            x: 6.0,
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                    nearest: Some(NearestPlayer {
                        character: 8,
                        root: 9,
                        position: Vec3 {
                            x: 1.0,
                            ..Default::default()
                        },
                        pulsed: false,
                    }),
                    local_player: "local".to_string(),
                    singularity_active: Some(false),
                    ..Default::default()
                }
            }

            fn ready_counter(now: Instant) -> SpamCounter {
                SpamCounter {
                    previous: vec![7],
                    last_decay: now,
                    value: 2,
                }
            }

            #[test]
            fn ready_path_preserves_the_source_local_target_distance_gate() {
                let now = Instant::now();
                let settings = BladeBallAutoSpamSettings::default();
                let mut generation = ready_generation("local");
                let mut counter = ready_counter(now);

                assert_eq!(
                    evaluate(&generation, &settings, &mut counter, now).status,
                    CombatStatus::Ready
                );

                generation.spam_ball.as_mut().unwrap().ball_position.x = 40.0;
                generation.spam_ball.as_mut().unwrap().ball_velocity.x = 600.0;
                generation.nearest.as_mut().unwrap().position.x = 40.0;
                assert_eq!(
                    evaluate(&generation, &settings, &mut counter, now).status,
                    CombatStatus::Tracking
                );

                generation.spam_ball.as_mut().unwrap().target = "peer".to_string();
                assert_eq!(
                    evaluate(&generation, &settings, &mut counter, now).status,
                    CombatStatus::Ready
                );
            }

            #[test]
            fn pulsed_and_singularity_gates_fail_closed_before_ready() {
                let now = Instant::now();
                let settings = BladeBallAutoSpamSettings::default();
                let mut generation = ready_generation("local");
                let mut counter = ready_counter(now);
                generation.nearest.as_mut().unwrap().pulsed = true;

                assert_eq!(
                    evaluate(&generation, &settings, &mut counter, now).status,
                    CombatStatus::PulsedBlocked
                );

                generation.nearest.as_mut().unwrap().pulsed = false;
                generation.singularity_active = None;
                assert_eq!(
                    evaluate(&generation, &settings, &mut counter, now).status,
                    CombatStatus::SignalUnavailable
                );
            }

            #[test]
            fn source_distance_gates_precede_dot_and_counter_uses_full_child_order() {
                let settings = BladeBallAutoSpamSettings::default();
                assert_eq!(dynamic_distance(6.0, 3.0, 1.0, -1.0, 0.0, &settings), 0.0);
                assert!(
                    (dynamic_distance(6.0, 1.0, 1.0, -1.0, 0.0, &settings) - 5.8).abs() < 0.00001
                );
                assert_eq!(settings.spam_threshold.trunc() as i32, 2);
                let now = Instant::now();
                let mut counter = SpamCounter {
                    last_decay: now,
                    ..Default::default()
                };
                counter.observe(&[1, 0, 2], &[1], now);
                assert_eq!(counter.value, 1);
                counter.increment();
                counter.increment();
                counter.observe(&[1, 0, 2], &[1, 2], now + Duration::from_millis(499));
                assert_eq!(counter.value, 3);
                counter.observe(&[1, 0, 2], &[1, 2], now + Duration::from_millis(500));
                assert_eq!(counter.value, 2);
                counter.observe(&[2, 0, 1], &[1, 2], now + Duration::from_millis(501));
                assert_eq!(counter.value, 0);
            }

            #[test]
            fn zero_divisors_keep_the_source_unordered_fallthrough() {
                let mut settings = BladeBallAutoSpamSettings {
                    min_spam_distance_speed_divisor: 0.0,
                    ..Default::default()
                };

                assert_eq!(dynamic_distance(0.0, 0.0, 0.0, 0.0, 0.0, &settings), 0.0);

                settings.min_spam_distance_speed_divisor = 6.0;
                settings.max_speed_divisor = 0.0;
                assert!(dynamic_distance(0.0, 0.0, 0.0, 0.0, 0.0, &settings).is_nan());
            }
        }
    }

    use super::input_state::DispatchGate;
    use std::time::Instant;

    use crate::platform::platform_input::{InputSink, WindowsInput};
    use crate::process::TargetProcess;
    use crate::settings::{BladeBallParryType, BladeBallSettings, BoundFeatureSettings};

    use self::combat_types::{CombatReceipt, CombatStatus};
    use self::spam::SpamCounter;
    use super::AutoParryDecisionReceipt;
    use super::curve::system_random_u32;
    use super::reader::{BallGeneration, ReaderRequest, blade_ball_loaded};
    use super::trigger::TriggerState;
    use super::worker::{BindingGate, dispatch_pulse, target_foreground};

    #[derive(Default)]
    pub(in crate::games::bladeball::auto_parry) struct CombatRuntime {
        pub(in crate::games::bladeball::auto_parry) counter: SpamCounter,
        auto_spam: BindingGate,
        trigger_binding: BindingGate,
        ability_binding: BindingGate,
        trigger: TriggerState,
        ability: TriggerState,
    }

    impl CombatRuntime {
        pub(in crate::games::bladeball::auto_parry) fn suspend(&mut self) {
            *self = Self::default();
        }

        #[allow(clippy::too_many_arguments)]
        pub(in crate::games::bladeball::auto_parry) fn update(
            &mut self,
            process: &TargetProcess,
            input: &mut WindowsInput,
            generation: Option<&BallGeneration>,
            request: ReaderRequest,
            settings: &BladeBallSettings,
            armed: &DispatchGate<'_>,
            receipt: &mut AutoParryDecisionReceipt,
        ) {
            if receipt.input_dispatched {
                self.counter.increment();
            }
            let blocked = if !armed.active() {
                Some(CombatStatus::ReadyDisarmed)
            } else if !process.is_alive() || !blade_ball_loaded(process, request.data_model) {
                Some(CombatStatus::SignalUnavailable)
            } else if !target_foreground(process) {
                Some(CombatStatus::NotForeground)
            } else {
                None
            };
            for (state, binding, config, ability, target) in [
                (
                    &mut self.trigger,
                    &mut self.trigger_binding,
                    &settings.triggerbot,
                    false,
                    &mut receipt.triggerbot,
                ),
                (
                    &mut self.ability,
                    &mut self.ability_binding,
                    &settings.ability_triggerbot,
                    true,
                    &mut receipt.ability_triggerbot,
                ),
            ] {
                let active = binding.active_bound(&config.binding);
                let mut result = if !config.binding.enabled {
                    state.cancel();
                    CombatReceipt::default()
                } else if !active || blocked.is_some() {
                    state.cancel();
                    CombatReceipt {
                        status: blocked.unwrap_or(CombatStatus::BindingInactive),
                        ..Default::default()
                    }
                } else {
                    state.evaluate(
                        generation,
                        config,
                        settings.trigger_singularity_check,
                        Instant::now(),
                        || system_random_u32().map(|value| (value & 0x7fff) as u16),
                    )
                };
                result.counter = Some(self.counter.value);
                result.enabled = config.binding.enabled;
                result.activation_active = active;
                result.sequence = receipt.sequence;
                send_ready(
                    &mut result,
                    input,
                    process,
                    armed,
                    binding,
                    &config.binding,
                    if ability {
                        BladeBallParryType::Keyboard
                    } else {
                        config.parry_type
                    },
                    if ability { 0x51 } else { 0x46 },
                );
                if result.input_submitted {
                    self.counter.increment();
                }
                result.counter_after = Some(self.counter.value);
                *target = result;
            }
            let config = &settings.auto_spam;
            let active = self.auto_spam.active_bound(&config.binding);
            let mut result = if !config.binding.enabled {
                CombatReceipt::default()
            } else if !active || blocked.is_some() {
                CombatReceipt {
                    status: blocked.unwrap_or(CombatStatus::BindingInactive),
                    ..Default::default()
                }
            } else if let Some(generation) = generation {
                spam::evaluate(generation, config, &mut self.counter, Instant::now())
            } else {
                CombatReceipt {
                    status: CombatStatus::SignalUnavailable,
                    ..Default::default()
                }
            };
            result.enabled = config.binding.enabled;
            result.activation_active = active;
            result.sequence = receipt.sequence;
            send_ready(
                &mut result,
                input,
                process,
                armed,
                &mut self.auto_spam,
                &config.binding,
                config.parry_type,
                0x46,
            );
            if result.input_submitted {
                self.counter.increment();
            }
            result.counter_after = Some(self.counter.value);
            receipt.auto_spam = result;
        }
    }

    #[cfg(test)]
    mod tests {
        use super::super::reader::BallSnapshot;
        use super::*;
        use crate::settings::BladeBallTriggerSettings;

        #[test]
        fn suspend_clears_counter_and_trigger_latches() {
            let now = Instant::now();
            let settings = BladeBallTriggerSettings::default();
            let generation = BallGeneration {
                trigger_ball: Some(BallSnapshot {
                    ball: 7,
                    real_ball: true,
                    target: "local".into(),
                    ..Default::default()
                }),
                singularity_active: Some(false),
                ..Default::default()
            };
            let mut runtime = CombatRuntime::default();
            runtime.counter.increment();

            assert_eq!(
                runtime
                    .trigger
                    .evaluate(Some(&generation), &settings, false, now, || Ok(0))
                    .status,
                CombatStatus::Ready
            );
            assert_eq!(
                runtime
                    .trigger
                    .evaluate(Some(&generation), &settings, false, now, || Ok(0))
                    .status,
                CombatStatus::Latched
            );

            runtime.suspend();

            assert_eq!(runtime.counter.value, 0);
            assert_eq!(
                runtime
                    .trigger
                    .evaluate(Some(&generation), &settings, false, now, || Ok(0))
                    .status,
                CombatStatus::Ready
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn send_ready(
        receipt: &mut CombatReceipt,
        input: &mut WindowsInput,
        process: &TargetProcess,
        armed: &DispatchGate<'_>,
        binding: &mut BindingGate,
        settings: &BoundFeatureSettings,
        parry_type: BladeBallParryType,
        key: u16,
    ) {
        if receipt.status != CombatStatus::Ready {
            return;
        }
        if !armed.active() {
            receipt.status = CombatStatus::ReadyDisarmed;
            return;
        }
        if !binding.active_bound(settings) {
            receipt.status = CombatStatus::BindingInactive;
            return;
        }
        if !target_foreground(process) {
            receipt.status = CombatStatus::NotForeground;
            return;
        }
        receipt.input_kind = Some(match parry_type {
            BladeBallParryType::Mouse => "left_mouse_pulse",
            BladeBallParryType::Keyboard if key == 0x51 => "q_key_pulse",
            BladeBallParryType::Keyboard => "f_key_pulse",
        });
        let result = input
            .take_error()
            .map_or_else(|| dispatch_pulse(input, process, parry_type, key), Err);
        match result {
            Ok(true) => {
                receipt.input_submitted = true;
                receipt.status = CombatStatus::Submitted;
            }
            Ok(false) => {
                receipt.status = CombatStatus::InputRejected;
                receipt.error = Some("input pulse was not completed".to_string());
            }
            Err(error) => {
                receipt.status = CombatStatus::InputRejected;
                receipt.error = Some(error);
            }
        }
    }
}
mod random {

    use super::curve::system_random_u32;

    #[derive(Debug)]
    pub(super) struct Random {
        state: [u32; 624],
        index: usize,
    }

    impl Default for Random {
        fn default() -> Self {
            Self {
                state: [0; 624],
                index: usize::MAX,
            }
        }
    }

    impl Random {
        #[cfg(test)]
        pub(super) fn seeded(seed: u32) -> Self {
            let mut random = Self::default();
            random.seed(seed);
            random
        }

        fn seed(&mut self, seed: u32) {
            self.state[0] = seed;
            for index in 1..624 {
                let previous = self.state[index - 1];
                self.state[index] = (previous ^ (previous >> 30))
                    .wrapping_mul(0x6c07_8965)
                    .wrapping_add(index as u32);
            }
            self.index = 624;
        }

        pub(super) fn next(&mut self) -> Result<u32, String> {
            if self.index == usize::MAX {
                self.seed(system_random_u32()?);
            }
            if self.index == 624 {
                for index in 0..624 {
                    let bits = (self.state[index] & 0x8000_0000)
                        | (self.state[(index + 1) % 624] & 0x7fff_ffff);
                    self.state[index] = self.state[(index + 397) % 624]
                        ^ (bits >> 1)
                        ^ if bits & 1 != 0 { 0x9908_b0df } else { 0 };
                }
                self.index = 0;
            }
            let mut value = self.state[self.index];
            self.index += 1;
            value ^= value >> 11;
            value ^= (value << 7) & 0x9d2c_5680;
            value ^= (value << 15) & 0xefc6_0000;
            Ok(value ^ (value >> 18))
        }

        pub(super) fn unit(&mut self) -> Result<f32, String> {
            Ok((self.next()? >> 8) as f32 * f32::from_bits(0x3380_0000))
        }

        pub(super) fn between(&mut self, min: i32, max: i32) -> Result<i32, String> {
            let width = u64::try_from(i64::from(max) - i64::from(min) + 1)
                .map_err(|_| "curve random range is invalid".to_string())?;
            if width == 0 || width > 1_u64 << 32 {
                return Err("curve random range is invalid".to_string());
            }
            let threshold = ((1_u64 << 32) % width) as u32;
            loop {
                let product = u64::from(self.next()?) * width;
                if product as u32 >= threshold {
                    return i32::try_from(i64::from(min) + (product >> 32) as i64)
                        .map_err(|_| "curve random sample exceeds the input range".to_string());
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {

        use super::*;

        #[test]
        fn recovered_engine_matches_mt19937_across_state_rollovers() {
            let mut random = Random::seeded(5489);
            let expected = [
                (0, 3_499_211_612),
                (1, 581_869_302),
                (226, 3_922_754_098),
                (227, 2_397_746_050),
                (622, 2_227_348_307),
                (623, 4_020_325_887),
                (624, 4_178_893_912),
                (625, 610_818_241),
                (1246, 2_862_235_859),
                (1247, 2_538_210_759),
                (1248, 358_555_951),
                (1249, 2_442_940_989),
            ];
            let mut expected = expected.into_iter().peekable();
            for index in 0..1250 {
                let value = random.next().unwrap();
                if expected.peek().is_some_and(|entry| entry.0 == index) {
                    assert_eq!(value, expected.next().unwrap().1, "sample {index}");
                }
            }
            assert!(expected.next().is_none());
        }

        #[test]
        fn curve_coordinates_use_the_recovered_product_mapping() {
            let mut random = Random::seeded(5489);
            for (x, y) in [(1259, -365), (1624, 335), (-1492, 469), (1654, -279)] {
                assert_eq!(random.between(-2000, 2000).unwrap(), x);
                assert_eq!(random.between(-500, 500).unwrap(), y);
            }
            assert!(random.between(1, -1).is_err());
            assert_eq!(random.between(7, 7).unwrap(), 7);
        }

        #[test]
        fn multiplier_uses_the_high_24_bits_and_excludes_one() {
            let mut random = Random::seeded(5489);
            assert_eq!(random.unit().unwrap().to_bits(), 0x3f50_91bb);
            for _ in 0..1250 {
                assert!((0.0..1.0).contains(&random.unit().unwrap()));
            }
        }
    }
}

mod core {
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    use crate::shared::shared_math::Vec3;

    #[derive(Clone, Copy, Debug)]
    pub(in crate::games::bladeball::auto_parry) struct BallObservation<'a> {
        pub(in crate::games::bladeball::auto_parry) ball: usize,
        pub(in crate::games::bladeball::auto_parry) real_ball: bool,
        pub(in crate::games::bladeball::auto_parry) target: &'a str,
        pub(in crate::games::bladeball::auto_parry) local_player: &'a str,
        pub(in crate::games::bladeball::auto_parry) ball_position: Vec3,
        pub(in crate::games::bladeball::auto_parry) ball_velocity: Vec3,
        pub(in crate::games::bladeball::auto_parry) player_position: Vec3,
        pub(in crate::games::bladeball::auto_parry) ping_ms: f32,
    }

    #[derive(Clone, Copy, Debug)]
    pub(in crate::games::bladeball::auto_parry) struct CoreSettings {
        pub(in crate::games::bladeball::auto_parry) curve_multiplier: f32,
        pub(in crate::games::bladeball::auto_parry) dot_protection: bool,
        pub(in crate::games::bladeball::auto_parry) stationary_ball_protection: bool,
        pub(in crate::games::bladeball::auto_parry) randomized_curve_multiplier: bool,
        pub(in crate::games::bladeball::auto_parry) min_curve_multiplier: f32,
        pub(in crate::games::bladeball::auto_parry) max_curve_multiplier: f32,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub(in crate::games::bladeball::auto_parry) enum CoreDecisionStatus {
        #[default]
        InvalidObservation,
        Latched,
        Outbound,
        CurveHold,
        Tracking,
        Ready,
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub(in crate::games::bladeball::auto_parry) struct CoreDecision {
        pub(in crate::games::bladeball::auto_parry) status: CoreDecisionStatus,
        pub(in crate::games::bladeball::auto_parry) speed: Option<f32>,
        pub(in crate::games::bladeball::auto_parry) distance: Option<f32>,
        pub(in crate::games::bladeball::auto_parry) approach_dot: Option<f32>,
        pub(in crate::games::bladeball::auto_parry) curve_multiplier: Option<f32>,
        pub(in crate::games::bladeball::auto_parry) trigger_distance: Option<f32>,
        pub(in crate::games::bladeball::auto_parry) curve_rejected: bool,
        pub(in crate::games::bladeball::auto_parry) stationary_ball_bypass: bool,
        pub(in crate::games::bladeball::auto_parry) preparry: bool,
        pub(in crate::games::bladeball::auto_parry) closing_speed: Option<f32>,
        pub(in crate::games::bladeball::auto_parry) sample_interval_ms: Option<f32>,
    }

    #[derive(Clone, Copy, Debug)]
    struct MotionSample {
        distance: f32,
        approach_dot: f32,
        at: Instant,
    }

    #[derive(Debug, Default)]
    struct CurveRuntime {
        smoothed_angle: f32,
        last_low_angle: Option<Instant>,
        other_warp_event: Option<Instant>,
    }

    #[derive(Debug, Default)]
    struct BallRuntime {
        target: String,
        dispatched_at: Option<Instant>,
        seen_generation: u64,
        sample: Option<MotionSample>,
        interval: Duration,
        closing_speed: f32,
        outward_samples: u8,
        inward_samples: u8,
        multiplier: Option<(f32, f32, f32)>,
    }

    #[derive(Debug)]
    pub(in crate::games::bladeball::auto_parry) struct AutoParryCore {
        balls: HashMap<usize, BallRuntime>,
        character: usize,
        generation: u64,
        curve: CurveRuntime,
        random: super::random::Random,
    }

    impl Default for AutoParryCore {
        fn default() -> Self {
            Self {
                balls: HashMap::new(),
                character: 0,
                generation: 0,
                curve: CurveRuntime::default(),
                random: super::random::Random::default(),
            }
        }
    }

    impl AutoParryCore {
        pub(in crate::games::bladeball::auto_parry) fn observe_player(&mut self, character: usize) {
            if self.character != character {
                self.reset();
                self.character = character;
            }
        }

        #[cfg(test)]
        pub(in crate::games::bladeball::auto_parry) fn evaluate(
            &mut self,
            observation: BallObservation<'_>,
            settings: CoreSettings,
            now: Instant,
        ) -> CoreDecision {
            self.observe_motion(observation, now);
            self.recheck(observation, settings, now)
        }

        pub(in crate::games::bladeball::auto_parry) fn recheck(
            &mut self,
            observation: BallObservation<'_>,
            settings: CoreSettings,
            now: Instant,
        ) -> CoreDecision {
            let mut decision = CoreDecision::default();
            if !observation.real_ball
                || observation.local_player.is_empty()
                || observation.target != observation.local_player
                || !valid_vec(observation.ball_position)
                || !valid_vec(observation.ball_velocity)
                || !valid_vec(observation.player_position)
                || !observation.ping_ms.is_finite()
            {
                return decision;
            }

            let latched = self
                .balls
                .get(&observation.ball)
                .is_some_and(|state| state.dispatched_at.is_some());

            let speed = length(observation.ball_velocity);
            let distance = observation
                .ball_position
                .distance(observation.player_position);
            let approach_dot = dot(
                normalized(observation.ball_velocity),
                normalized(sub(observation.player_position, observation.ball_position)),
            );
            decision.speed = speed.is_finite().then_some(speed);
            decision.distance = distance.is_finite().then_some(distance);
            decision.approach_dot = approach_dot.is_finite().then_some(approach_dot);
            if latched {
                decision.status = CoreDecisionStatus::Latched;
                return decision;
            }
            let stationary_ball_bypass = settings.stationary_ball_protection && speed == 0.0;
            decision.stationary_ball_bypass = stationary_ball_bypass;
            if !speed.is_finite() || !distance.is_finite() || !approach_dot.is_finite() {
                return decision;
            }

            if speed > 0.0 && approach_dot <= 0.0 {
                decision.status = CoreDecisionStatus::Outbound;
                return decision;
            }
            if speed == 0.0 && !stationary_ball_bypass {
                decision.status = CoreDecisionStatus::Tracking;
                return decision;
            }
            let Some(multiplier) = self.choose_multiplier(observation.ball, settings) else {
                return decision;
            };
            let trigger_distance = parry_distance(speed, observation.ping_ms, multiplier);
            if !trigger_distance.is_finite() {
                return decision;
            }
            let curve_rejected = !stationary_ball_bypass
                && self.curve_rejected(
                    observation,
                    settings.dot_protection,
                    speed,
                    distance,
                    approach_dot,
                    now,
                );
            decision.curve_multiplier = Some(multiplier);
            decision.trigger_distance = Some(trigger_distance);
            decision.curve_rejected = curve_rejected;
            let mut predicted = false;
            if let Some(state) = self.balls.get(&observation.ball) {
                let interval = state.interval.as_secs_f32();
                decision.closing_speed = Some(state.closing_speed);
                decision.sample_interval_ms = Some(interval * 1_000.0);
                if let Some(sample) = state.sample {
                    let age = now.saturating_duration_since(sample.at).as_secs_f32();
                    let remaining = (interval - age).max(0.0);
                    let closing = state.closing_speed.min(speed * approach_dot.max(0.0));
                    predicted = state.inward_samples >= 2
                        && approach_dot > 0.82
                        && sample.approach_dot > 0.82
                        && interval > 0.0
                        && interval * speed <= trigger_distance
                        && remaining > 0.0
                        && distance > trigger_distance
                        && distance - closing * remaining <= trigger_distance;
                }
            }
            decision.preparry = predicted && !curve_rejected;
            if curve_rejected {
                decision.status = CoreDecisionStatus::CurveHold;
            } else if distance <= trigger_distance || predicted {
                decision.status = CoreDecisionStatus::Ready;
            } else {
                decision.status = CoreDecisionStatus::Tracking;
            }
            decision
        }

        pub(in crate::games::bladeball::auto_parry) fn observe_motion(
            &mut self,
            observation: BallObservation<'_>,
            now: Instant,
        ) {
            if !observation.real_ball
                || !valid_vec(observation.ball_position)
                || !valid_vec(observation.ball_velocity)
                || !valid_vec(observation.player_position)
            {
                return;
            }
            let distance = observation
                .ball_position
                .distance(observation.player_position);
            let approach_dot = dot(
                normalized(observation.ball_velocity),
                normalized(sub(observation.player_position, observation.ball_position)),
            );
            if !distance.is_finite() || !approach_dot.is_finite() {
                return;
            }
            self.observe_ball(
                observation.ball,
                observation.target,
                observation.local_player,
                now,
            );
            let state = self
                .balls
                .get_mut(&observation.ball)
                .expect("observed ball");
            if let Some(previous) = state.sample {
                if now <= previous.at || distance == previous.distance {
                    return;
                }
                state.interval = now.saturating_duration_since(previous.at);
                let delta = previous.distance - distance;
                state.closing_speed = finite(delta / state.interval.as_secs_f32()).max(0.0);
                if delta < 0.0 && approach_dot < 0.0 {
                    state.outward_samples = state.outward_samples.saturating_add(1);
                    state.inward_samples = 0;
                } else if delta > 0.0 && approach_dot > 0.0 {
                    if state.outward_samples >= 2 {
                        state.dispatched_at = None;
                        state.multiplier = None;
                    }
                    state.outward_samples = 0;
                    state.inward_samples = if previous.approach_dot > 0.0 {
                        state.inward_samples.saturating_add(1)
                    } else {
                        1
                    };
                } else {
                    state.outward_samples = 0;
                    state.inward_samples = 0;
                }
            }
            state.sample = Some(MotionSample {
                distance,
                approach_dot,
                at: now,
            });
        }

        pub(in crate::games::bladeball::auto_parry) fn retain_present(
            &mut self,
            addresses: &[usize],
        ) {
            for address in addresses {
                if let Some(state) = self.balls.get_mut(address) {
                    state.seen_generation = self.generation;
                }
            }
        }

        pub(in crate::games::bladeball::auto_parry) fn invalidate_motion(&mut self) {
            for state in self.balls.values_mut() {
                state.sample = None;
                state.interval = Duration::ZERO;
                state.closing_speed = 0.0;
                state.inward_samples = 0;
                state.outward_samples = 0;
            }
        }

        pub(in crate::games::bladeball::auto_parry) fn begin_generation(&mut self) {
            self.generation = self.generation.wrapping_add(1).max(1);
        }

        pub(in crate::games::bladeball::auto_parry) fn finish_generation(&mut self) {
            let generation = self.generation;
            self.balls
                .retain(|_, state| state.seen_generation == generation);
        }

        #[cfg(test)]
        pub(in crate::games::bladeball::auto_parry) fn should_parry(
            &mut self,
            observation: BallObservation<'_>,
            curve_multiplier: f32,
            now: Instant,
        ) -> bool {
            self.evaluate(
                observation,
                CoreSettings {
                    curve_multiplier,
                    dot_protection: false,
                    stationary_ball_protection: false,
                    randomized_curve_multiplier: false,
                    min_curve_multiplier: curve_multiplier,
                    max_curve_multiplier: curve_multiplier,
                },
                now,
            )
            .status
                == CoreDecisionStatus::Ready
        }

        pub(in crate::games::bladeball::auto_parry) fn mark_dispatched(
            &mut self,
            observation: BallObservation<'_>,
            now: Instant,
        ) {
            self.observe_ball(
                observation.ball,
                observation.target,
                observation.local_player,
                now,
            );
            if let Some(state) = self.balls.get_mut(&observation.ball) {
                state.dispatched_at = Some(now);
                state.outward_samples = 0;
            }
        }

        pub(in crate::games::bladeball::auto_parry) fn reset(&mut self) {
            let random = std::mem::take(&mut self.random);
            *self = Self {
                random,
                ..Self::default()
            };
        }

        fn observe_ball(&mut self, ball: usize, target: &str, local_player: &str, now: Instant) {
            let state = self.balls.entry(ball).or_default();
            state.seen_generation = self.generation;
            if state.target != target {
                state.target.clear();
                state.target.push_str(target);
                if target == local_player {
                    self.curve.last_low_angle = Some(now);
                    self.curve.other_warp_event = Some(now);
                }
            }
        }

        fn choose_multiplier(&mut self, ball: usize, settings: CoreSettings) -> Option<f32> {
            if !settings.randomized_curve_multiplier {
                return valid_multiplier(settings.curve_multiplier);
            }
            let left = valid_multiplier(settings.min_curve_multiplier)?;
            let right = valid_multiplier(settings.max_curve_multiplier)?;
            let minimum = left.min(right);
            let maximum = left.max(right);
            let state = self.balls.get_mut(&ball)?;
            if let Some((low, high, value)) = state.multiplier
                && low == minimum
                && high == maximum
            {
                return Some(value);
            }
            let value = self.random.unit().ok()? * (maximum - minimum) + minimum;
            state.multiplier = Some((minimum, maximum, value));
            Some(value)
        }

        fn curve_rejected(
            &mut self,
            observation: BallObservation<'_>,
            dot_protection: bool,
            speed: f32,
            distance: f32,
            ball_dot: f32,
            now: Instant,
        ) -> bool {
            if dot_protection && speed > 100.0 && ball_dot > 0.82 && distance < 30.0 {
                return false;
            }

            let ping_seconds = observation.ping_ms.max(0.0) / 1_000.0;
            let time_to_reach = distance / speed - ping_seconds;
            let mut distance_gate = 15.0 - (distance / 1_000.0).min(15.0)
                + ball_dot.max(0.0) * 7.0
                + (speed / 100.0).min(40.0);
            let velocity_direction = normalized(observation.ball_velocity);
            let direction_to_player =
                normalized(sub(observation.player_position, observation.ball_position));
            let velocity_delta_direction =
                normalized(sub(velocity_direction, observation.ball_velocity));
            let dot_delta =
                (ball_dot - dot(velocity_delta_direction, direction_to_player)).clamp(-1.0, 1.0);
            let dot_threshold = 0.5 - ping_seconds;
            if observation.ping_ms / 10.0 < time_to_reach {
                distance_gate = (distance_gate - 15.0).max(15.0);
            }
            if distance < distance_gate {
                return false;
            }

            let mut curved = true;
            if dot_delta >= dot_threshold {
                let angle = ball_dot.clamp(-1.0, 1.0).asin();
                self.curve.smoothed_angle += (angle - self.curve.smoothed_angle) * 0.8;
                if self.curve.smoothed_angle < 0.018 {
                    self.curve.last_low_angle = Some(now);
                }
                let warp_window = time_to_reach / 1.5;
                let since_low_angle = elapsed_seconds(now, self.curve.last_low_angle);
                let since_other = elapsed_seconds(now, self.curve.other_warp_event);
                if warp_window <= since_low_angle && warp_window <= since_other {
                    curved = ball_dot < dot_threshold;
                }
            }
            curved && ball_dot < dot_delta
        }
    }

    pub(in crate::games::bladeball::auto_parry) fn parry_distance(
        speed: f32,
        ping_ms: f32,
        curve_multiplier: f32,
    ) -> f32 {
        let speed = finite(speed).max(0.0);
        let ping_ms = finite(ping_ms).max(0.0);
        let curve_multiplier = finite(curve_multiplier).max(0.0);
        let capped_speed = (speed - 9.5).clamp(0.0, 820.0);
        let speed_distance = (speed / (2.4 + capped_speed * 0.002)).max(9.5);
        let minimum = if speed > 50.0 { 25.0 } else { 20.0 };
        ((speed_distance + ping_ms / 10.0) * curve_multiplier).max(minimum)
    }

    fn finite(value: f32) -> f32 {
        if value.is_finite() { value } else { 0.0 }
    }

    fn length(value: Vec3) -> f32 {
        (value.x * value.x + value.y * value.y + value.z * value.z).sqrt()
    }

    fn sub(left: Vec3, right: Vec3) -> Vec3 {
        Vec3 {
            x: left.x - right.x,
            y: left.y - right.y,
            z: left.z - right.z,
        }
    }

    fn dot(left: Vec3, right: Vec3) -> f32 {
        left.x * right.x + left.y * right.y + left.z * right.z
    }

    fn normalized(value: Vec3) -> Vec3 {
        let magnitude = length(value);
        if !magnitude.is_finite() || magnitude <= 0.0 {
            return Vec3::default();
        }
        Vec3 {
            x: value.x / magnitude,
            y: value.y / magnitude,
            z: value.z / magnitude,
        }
    }

    fn valid_multiplier(value: f32) -> Option<f32> {
        value
            .is_finite()
            .then_some(value)
            .filter(|value| *value > 0.0)
    }

    fn elapsed_seconds(now: Instant, then: Option<Instant>) -> f32 {
        then.map(|then| now.saturating_duration_since(then).as_millis() as f32 / 1_000.0)
            .unwrap_or_default()
    }

    fn valid_vec(value: Vec3) -> bool {
        value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
    }

    #[cfg(test)]
    mod core_tests {
        use std::time::{Duration, Instant};

        use super::*;

        fn observation<'a>(target: &'a str, local_player: &'a str) -> BallObservation<'a> {
            BallObservation {
                ball: 0xB411,
                real_ball: true,
                target,
                local_player,
                ball_position: Vec3 {
                    x: 20.0,
                    y: 0.0,
                    z: 0.0,
                },
                ball_velocity: Vec3 {
                    x: -100.0,
                    y: 0.0,
                    z: 0.0,
                },
                player_position: Vec3::default(),
                ping_ms: 50.0,
            }
        }

        #[test]
        fn strict_real_ball_and_local_target_enter_the_recovered_distance_window() {
            let now = Instant::now();
            let mut core = AutoParryCore::default();

            assert!((parry_distance(100.0, 50.0, 1.0) - 43.744_67).abs() < 0.001);
            assert!(core.should_parry(observation("local", "local"), 1.0, now));

            let mut fake = observation("local", "local");
            fake.real_ball = false;
            assert!(!core.should_parry(fake, 1.0, now));
            assert!(!core.should_parry(observation("other", "local"), 1.0, now));

            let mut outbound = observation("local", "local");
            outbound.ball_velocity.x = 100.0;
            assert!(!core.should_parry(outbound, 1.0, now));
        }

        #[test]
        fn elapsed_time_does_not_repeat_a_parry_without_a_new_pass() {
            let now = Instant::now();
            let mut core = AutoParryCore::default();
            let sample = observation("local", "local");

            assert!(core.should_parry(sample, 1.0, now));
            core.mark_dispatched(sample, now);
            assert!(!core.should_parry(sample, 1.0, now + Duration::from_millis(999)));
            assert!(!core.should_parry(sample, 1.0, now + Duration::from_secs(1)));
        }

        #[test]
        fn direct_approach_is_not_held_by_an_unclamped_dot_delta() {
            let now = Instant::now();
            let mut core = AutoParryCore::default();
            let mut sample = observation("local", "local");
            sample.ball_position.x = 30.0;
            assert!(core.should_parry(sample, 1.0, now));

            sample.ball_position.x = 50.0;
            assert!(!core.should_parry(sample, 1.0, now));
        }

        #[test]
        fn curve_timestamps_use_complete_milliseconds() {
            let start = Instant::now();
            assert_eq!(
                elapsed_seconds(start + Duration::from_nanos(999_999), Some(start)),
                0.0
            );
            assert_eq!(
                elapsed_seconds(start + Duration::from_nanos(1_999_999), Some(start)),
                0.001
            );
        }

        #[test]
        fn resetting_tracking_does_not_restart_the_random_sequence() {
            let mut core = AutoParryCore::default();
            core.random = super::super::random::Random::seeded(5489);
            assert_eq!(core.random.next().unwrap(), 3_499_211_612);
            core.reset();
            assert_eq!(core.random.next().unwrap(), 581_869_302);
        }

        #[test]
        fn randomized_multiplier_stays_stable_until_a_new_pass() {
            let now = Instant::now();
            let mut core = AutoParryCore::default();
            core.random = super::super::random::Random::seeded(5489);
            let settings = CoreSettings {
                curve_multiplier: 1.0,
                dot_protection: false,
                stationary_ball_protection: false,
                randomized_curve_multiplier: true,
                min_curve_multiplier: 0.8,
                max_curve_multiplier: 1.2,
            };
            let sample = observation("local", "local");

            let first = core
                .evaluate(sample, settings, now)
                .curve_multiplier
                .expect("valid randomized multiplier");
            let second = core
                .evaluate(sample, settings, now + Duration::from_millis(1))
                .curve_multiplier
                .expect("next randomized multiplier");
            assert_eq!(first.to_bits(), second.to_bits());
            assert!((0.8..=1.2).contains(&first));
            assert!((0.8..=1.2).contains(&second));

            let mut next_ball = sample;
            next_ball.ball += 1;
            let next = core
                .evaluate(next_ball, settings, now + Duration::from_millis(2))
                .curve_multiplier
                .expect("next generation multiplier");
            assert!((0.8..=1.2).contains(&next));
            assert_ne!(first.to_bits(), next.to_bits());
        }

        #[test]
        fn fast_return_rearms_after_two_outward_samples() {
            let now = Instant::now();
            let mut core = AutoParryCore::default();
            let mut sample = observation("local", "local");
            assert!(core.should_parry(sample, 1.0, now));
            core.mark_dispatched(sample, now);
            sample.ball_velocity.x = 100.0;
            sample.ball_position.x = 25.0;
            assert!(!core.should_parry(sample, 1.0, now + Duration::from_millis(50)));
            sample.ball_position.x = 30.0;
            assert!(!core.should_parry(sample, 1.0, now + Duration::from_millis(100)));
            sample.ball_velocity.x = -100.0;
            sample.ball_position.x = 25.0;
            assert!(core.should_parry(sample, 1.0, now + Duration::from_millis(150)));
        }

        #[test]
        fn preparry_anticipates_the_next_observed_step_without_poll_jitter() {
            let now = Instant::now();
            let mut core = AutoParryCore::default();
            let mut sample = observation("local", "local");
            sample.ball_position.x = 48.0;
            assert!(!core.should_parry(sample, 1.0, now));
            sample.ball_position.x = 46.0;
            assert!(!core.should_parry(sample, 1.0, now + Duration::from_millis(20)));
            sample.ball_position.x = 44.0;
            assert!(core.should_parry(sample, 1.0, now + Duration::from_millis(40)));
        }

        fn settings() -> CoreSettings {
            CoreSettings {
                curve_multiplier: 1.0,
                dot_protection: false,
                stationary_ball_protection: false,
                randomized_curve_multiplier: false,
                min_curve_multiplier: 0.8,
                max_curve_multiplier: 1.2,
            }
        }

        #[test]
        fn preparry_rechecks_preserve_cadence_and_reject_stale_or_outbound_motion() {
            let now = Instant::now();
            let mut core = AutoParryCore::default();
            let mut sample = observation("local", "local");
            for (index, distance) in [48.0, 46.0, 44.0].into_iter().enumerate() {
                sample.ball_position.x = distance;
                core.evaluate(
                    sample,
                    settings(),
                    now + Duration::from_millis(index as u64 * 20),
                );
            }
            sample.ball_position.x = 43.9;
            let decision = core.recheck(sample, settings(), now + Duration::from_millis(41));
            assert_eq!(decision.status, CoreDecisionStatus::Ready);
            assert!(decision.preparry);
            assert_eq!(decision.sample_interval_ms, Some(20.0));
            assert_eq!(core.balls[&sample.ball].sample.unwrap().distance, 44.0);
            assert_eq!(
                core.recheck(sample, settings(), now + Duration::from_millis(61))
                    .status,
                CoreDecisionStatus::Tracking
            );
            sample.ball_velocity.x = 100.0;
            assert_eq!(
                core.recheck(sample, settings(), now + Duration::from_millis(42))
                    .status,
                CoreDecisionStatus::Outbound
            );
            sample.target = "other";
            assert_eq!(
                core.recheck(sample, settings(), now + Duration::from_millis(42))
                    .status,
                CoreDecisionStatus::InvalidObservation
            );
        }

        #[test]
        fn a_target_flicker_or_single_outward_sample_cannot_repeat_input() {
            let now = Instant::now();
            let mut core = AutoParryCore::default();
            let mut sample = observation("local", "local");
            core.evaluate(sample, settings(), now);
            core.mark_dispatched(sample, now);
            sample.target = "other";
            sample.ball_position.x = 19.0;
            core.evaluate(sample, settings(), now + Duration::from_millis(10));
            sample.target = "local";
            sample.ball_position.x = 18.0;
            assert_eq!(
                core.evaluate(sample, settings(), now + Duration::from_millis(20))
                    .status,
                CoreDecisionStatus::Latched
            );
            sample.ball_velocity.x = 100.0;
            sample.ball_position.x = 19.0;
            core.evaluate(sample, settings(), now + Duration::from_millis(30));
            sample.ball_velocity.x = -100.0;
            sample.ball_position.x = 18.0;
            assert_eq!(
                core.evaluate(sample, settings(), now + Duration::from_millis(40))
                    .status,
                CoreDecisionStatus::Latched
            );
        }

        #[test]
        fn another_target_preserves_the_pass_until_a_physical_return() {
            let now = Instant::now();
            let mut core = AutoParryCore::default();
            core.random = super::super::random::Random::seeded(5489);
            let mut config = settings();
            config.randomized_curve_multiplier = true;
            let mut sample = observation("local", "local");
            let first = core.evaluate(sample, config, now).curve_multiplier;
            core.mark_dispatched(sample, now);
            sample.target = "other";
            sample.ball_velocity.x = 100.0;
            for (index, distance) in [25.0, 30.0].into_iter().enumerate() {
                core.begin_generation();
                sample.ball_position.x = distance;
                core.observe_motion(sample, now + Duration::from_millis((index as u64 + 1) * 50));
                core.finish_generation();
                assert!(core.balls[&sample.ball].dispatched_at.is_some());
            }
            core.begin_generation();
            core.retain_present(&[sample.ball]);
            core.finish_generation();
            assert!(core.balls[&sample.ball].dispatched_at.is_some());
            sample.target = "local";
            sample.ball_velocity.x = -100.0;
            sample.ball_position.x = 25.0;
            let returned = core.evaluate(sample, config, now + Duration::from_millis(150));
            assert_eq!(returned.status, CoreDecisionStatus::Ready);
            assert_ne!(returned.curve_multiplier, first);
        }

        #[test]
        fn preparry_does_not_extrapolate_a_long_gap_or_one_position_jump() {
            let now = Instant::now();
            let mut core = AutoParryCore::default();
            let mut sample = observation("local", "local");
            sample.ball_position.x = 300.0;
            core.evaluate(sample, settings(), now);
            sample.ball_position.x = 44.0;
            assert_eq!(
                core.evaluate(sample, settings(), now + Duration::from_secs(1))
                    .status,
                CoreDecisionStatus::Tracking
            );
            sample.ball_position.x = 43.9;
            assert_eq!(
                core.evaluate(sample, settings(), now + Duration::from_secs(2))
                    .status,
                CoreDecisionStatus::Tracking
            );
        }

        #[test]
        fn unavailable_signals_discard_prediction_without_forgetting_a_sent_input() {
            let now = Instant::now();
            let mut core = AutoParryCore::default();
            core.observe_player(0xC411);
            let sample = observation("local", "local");
            core.evaluate(sample, settings(), now);
            core.mark_dispatched(sample, now);
            core.invalidate_motion();
            assert!(core.balls[&sample.ball].sample.is_none());
            assert_eq!(
                core.evaluate(sample, settings(), now + Duration::from_secs(2))
                    .status,
                CoreDecisionStatus::Latched
            );
            core.observe_player(0xC411);
            assert!(core.balls[&sample.ball].dispatched_at.is_some());
            core.observe_player(0xC412);
            assert_eq!(
                core.evaluate(sample, settings(), now + Duration::from_secs(3))
                    .status,
                CoreDecisionStatus::Ready
            );
        }

        #[test]
        fn stationary_protection_bypasses_curve_checks_only_at_exact_zero_speed() {
            let now = Instant::now();
            let mut core = AutoParryCore::default();
            let mut sample = observation("local", "local");
            sample.ball_velocity = Vec3::default();
            let mut settings = CoreSettings {
                curve_multiplier: 1.0,
                dot_protection: false,
                stationary_ball_protection: false,
                randomized_curve_multiplier: false,
                min_curve_multiplier: 1.0,
                max_curve_multiplier: 1.0,
            };

            let disabled = core.evaluate(sample, settings, now);
            assert_eq!(disabled.status, CoreDecisionStatus::Tracking);
            assert!(!disabled.stationary_ball_bypass);

            settings.stationary_ball_protection = true;
            let enabled = core.evaluate(sample, settings, now + Duration::from_millis(1));
            assert_eq!(enabled.status, CoreDecisionStatus::Ready);
            assert!(enabled.stationary_ball_bypass);
            assert!(!enabled.curve_rejected);
        }

        #[test]
        fn nonzero_sub_epsilon_speed_does_not_use_stationary_ball_protection() {
            let now = Instant::now();
            let mut core = AutoParryCore::default();
            let mut sample = observation("local", "local");
            sample.ball_velocity.x = -0.000_000_5;
            let settings = CoreSettings {
                curve_multiplier: 1.0,
                dot_protection: false,
                stationary_ball_protection: true,
                randomized_curve_multiplier: false,
                min_curve_multiplier: 1.0,
                max_curve_multiplier: 1.0,
            };

            let decision = core.evaluate(sample, settings, now);
            assert_eq!(decision.status, CoreDecisionStatus::Ready);
            assert!(!decision.stationary_ball_bypass);
        }

        #[test]
        fn target_change_keeps_the_shared_smoothed_curve_history() {
            let now = Instant::now();
            let mut core = AutoParryCore::default();
            core.curve.smoothed_angle = 0.42;

            core.begin_generation();
            core.observe_ball(0xB411, "local", "local", now);

            assert_eq!(core.curve.smoothed_angle, 0.42);
            assert_eq!(core.curve.last_low_angle, Some(now));
            assert_eq!(core.curve.other_warp_event, Some(now));
            core.observe_ball(0xB412, "other", "local", now + Duration::from_millis(10));
            assert_eq!(core.curve.last_low_angle, Some(now));
            assert_eq!(core.curve.other_warp_event, Some(now));
        }

        #[test]
        fn dispatch_latch_and_pruning_stay_scoped_to_each_ball() {
            let now = Instant::now();
            let mut core = AutoParryCore::default();
            let first = observation("local", "local");
            let mut second = first;
            second.ball += 1;

            core.begin_generation();
            assert!(core.should_parry(first, 1.0, now));
            assert!(core.should_parry(second, 1.0, now));
            core.finish_generation();

            core.mark_dispatched(first, now);
            assert!(!core.should_parry(first, 1.0, now));
            assert!(core.should_parry(second, 1.0, now));

            core.begin_generation();
            assert!(core.should_parry(second, 1.0, now));
            core.finish_generation();
            assert!(!core.balls.contains_key(&first.ball));
            assert!(core.balls.contains_key(&second.ball));
        }
    }
}
mod decision {
    pub(in crate::games::bladeball::auto_parry) mod decision_status {

        use serde::Serialize;

        #[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
        #[serde(rename_all = "snake_case")]
        pub(crate) enum AutoParryDecisionStatus {
            #[default]
            Disabled,
            Suspended,
            BindingInactive,
            NoValidBall,
            SignalUnavailable,
            SingularityBlocked,
            AerodynamicBlocked,
            InvalidObservation,
            Latched,
            Outbound,
            CurveHold,
            Tracking,
            ReadyDisabled,
            ReadyDisarmed,
            NotForeground,
            InputRejected,
            CooldownQSent,
            ParrySent,
            CurveRestoreFailed,
        }
    }

    pub(crate) use decision_status::AutoParryDecisionStatus;

    use super::{ability, core, reader, worker};

    pub(in crate::games::bladeball::auto_parry) mod recheck {

        use std::time::Instant;

        use crate::process::TargetProcess;

        use super::super::ability::AerodynamicRuntime;
        use super::super::core::{AutoParryCore, CoreDecisionStatus, CoreSettings};
        use super::super::reader::{
            BallGeneration, BallSnapshot, ReaderRequest, validate_candidate,
        };
        use super::super::worker::{observation, record_aerodynamic, record_decision};
        use super::{AutoParryDecisionReceipt, AutoParryDecisionStatus};

        type RecheckError = (AutoParryDecisionStatus, Option<String>);

        #[allow(clippy::too_many_arguments)]
        pub(in crate::games::bladeball::auto_parry) fn recheck_candidate(
            process: &TargetProcess,
            request: ReaderRequest,
            selected: &BallSnapshot,
            generation: &BallGeneration,
            tornado: Option<usize>,
            aerodynamic: &mut AerodynamicRuntime,
            core: &mut AutoParryCore,
            settings: CoreSettings,
            receipt: &mut AutoParryDecisionReceipt,
            stage: &str,
        ) -> Result<BallSnapshot, RecheckError> {
            let snapshot = validate_candidate(
                process,
                request.workspace,
                selected,
                &generation.local_player,
            )
            .ok_or_else(|| {
                (
                    AutoParryDecisionStatus::InvalidObservation,
                    Some(format!("selected ball changed {stage}")),
                )
            })?;
            let now = Instant::now();
            let aerodynamic_decision = aerodynamic.evaluate(
                process,
                snapshot.ball,
                tornado,
                receipt.aerodynamic_detection_active,
                now,
            );
            record_aerodynamic(receipt, aerodynamic_decision);
            if aerodynamic_decision.active.is_none() {
                return Err((
                    AutoParryDecisionStatus::SignalUnavailable,
                    Some(format!("aerodynamic signal changed {stage}")),
                ));
            }
            if aerodynamic_decision.protected {
                return Err((AutoParryDecisionStatus::AerodynamicBlocked, None));
            }
            let settings = if settings.randomized_curve_multiplier {
                CoreSettings {
                    curve_multiplier: receipt
                        .curve_multiplier
                        .ok_or((AutoParryDecisionStatus::InvalidObservation, None))?,
                    randomized_curve_multiplier: false,
                    ..settings
                }
            } else {
                settings
            };
            let decision = core.recheck(observation(&snapshot, generation), settings, now);
            record_decision(
                receipt,
                &snapshot,
                generation,
                decision,
                aerodynamic_decision,
            );
            if decision.status != CoreDecisionStatus::Ready {
                return Err((
                    receipt.status,
                    Some(format!("selected ball motion changed {stage}")),
                ));
            }
            Ok(snapshot)
        }
    }

    use super::input_state::DispatchGate;
    use std::time::Instant;

    use crate::platform::platform_input::{InputSink, WindowsInput};
    use crate::process::TargetProcess;
    use crate::settings::BladeBallAutoParrySettings;

    use super::AutoParryDecisionReceipt;
    use super::ability::{AbilitySignalWorker, AerodynamicRuntime};
    use super::core::{AutoParryCore, CoreDecisionStatus, CoreSettings};
    use super::curve::CurveRuntime;
    use super::reader::{BallReader, ReaderRequest, ReaderSignals};
    use super::recheck::recheck_candidate;
    use super::worker::{
        BindingSet, decision_precedes, dispatch, dispatch_key, observation, record_aerodynamic,
        record_candidate, record_decision, target_foreground,
    };

    #[allow(clippy::too_many_arguments)]
    pub(in crate::games::bladeball::auto_parry) fn scan_and_dispatch(
        process: &TargetProcess,
        ability: &AbilitySignalWorker,
        aerodynamic: &mut AerodynamicRuntime,
        reader: &mut BallReader,
        core: &mut AutoParryCore,
        curve: &mut CurveRuntime,
        input: &mut WindowsInput,
        bindings: &mut BindingSet,
        request: ReaderRequest,
        settings: &BladeBallAutoParrySettings,
        auto_spam: bool,
        armed: &DispatchGate<'_>,
        sequence: u64,
    ) -> AutoParryDecisionReceipt {
        let now = Instant::now();
        let activation_active =
            bindings
                .auto_parry
                .active(settings.enabled, settings.keybind, settings.mode);
        let singularity_check_active = bindings
            .singularity
            .active_bound(&settings.singularity_check);
        let cooldown_protection_active = bindings
            .cooldown
            .active_bound(&settings.cooldown_protection);
        let randomized_curve_multiplier = bindings
            .randomized_curve
            .active_bound(&settings.randomized_curve_multiplier);
        let auto_curve_active = bindings
            .auto_curve
            .active_bound(&settings.auto_curve.binding);
        curve.observe_active(auto_curve_active);
        let input_armed = armed.active();
        if !input_armed || !activation_active {
            input.release_keyboard();
            input.release_mouse();
        }
        let mut receipt = AutoParryDecisionReceipt {
            sequence,
            enabled: settings.enabled,
            activation_active,
            foreground: target_foreground(process),
            singularity_check_active,
            aerodynamic_detection_active: settings.aerodynamic_slash_detection,
            cooldown_protection_active,
            dot_protection: settings.dot_protection,
            stationary_ball_protection: settings.stationary_ball_protection,
            randomized_curve_multiplier,
            auto_curve_active,
            ..Default::default()
        };
        if let Some(error) = input.take_error() {
            input.release_keyboard();
            input.release_mouse();
            core.reset();
            aerodynamic.reset();
            receipt.status = AutoParryDecisionStatus::InputRejected;
            receipt.error = Some(error);
            return receipt;
        }
        aerodynamic.refresh_scope(request);
        ability.request(request);
        let Some(generation) = reader.scan(
            process,
            request,
            ReaderSignals {
                cooldown: cooldown_protection_active,
                auto_spam,
            },
            now,
        ) else {
            core.invalidate_motion();
            aerodynamic.reset();
            receipt.status = AutoParryDecisionStatus::NoValidBall;
            return receipt;
        };
        receipt.candidate_count = generation.balls.len();
        receipt.local_player = Some(generation.local_player.clone());
        receipt.cooldown_active = generation.cooldown_active;
        core.observe_player(generation.local_character);
        core.begin_generation();
        core.retain_present(&generation.ball_addresses);
        let sampled_at = Instant::now();
        for snapshot in generation.balls.iter().chain(&generation.other_balls) {
            core.observe_motion(observation(snapshot, generation), sampled_at);
        }
        core.finish_generation();
        let ability_signals = ability.poll(request);
        if ability_signals.is_none()
            && (singularity_check_active || settings.aerodynamic_slash_detection)
        {
            core.invalidate_motion();
            receipt.status = AutoParryDecisionStatus::SignalUnavailable;
            receipt.error = Some("ability signal cache is unavailable".to_string());
            return receipt;
        }
        receipt.ability_cache_ready = ability_signals.is_some();
        receipt.singularity_active = ability_signals.and_then(|signals| signals.singularity_active);
        let tornado = ability_signals.and_then(|signals| signals.tornado);
        receipt.tornado_present = tornado.is_some();
        if singularity_check_active {
            match receipt.singularity_active {
                None => {
                    receipt.status = AutoParryDecisionStatus::SignalUnavailable;
                    receipt.error = Some("singularity signal is unavailable".to_string());
                    return receipt;
                }
                Some(true) => {
                    receipt.status = AutoParryDecisionStatus::SingularityBlocked;
                    return receipt;
                }
                Some(false) => {}
            }
        }

        let core_settings = CoreSettings {
            curve_multiplier: settings.curve_multiplier,
            dot_protection: settings.dot_protection,
            stationary_ball_protection: settings.stationary_ball_protection,
            randomized_curve_multiplier,
            min_curve_multiplier: settings.min_curve_multiplier,
            max_curve_multiplier: settings.max_curve_multiplier,
        };
        aerodynamic.begin_generation();
        let mut selected = None;
        let mut aerodynamic_blocked = None;
        let mut aerodynamic_unavailable = None;
        for snapshot in &generation.balls {
            let aerodynamic_decision = aerodynamic.evaluate(
                process,
                snapshot.ball,
                tornado,
                settings.aerodynamic_slash_detection,
                now,
            );
            if aerodynamic_decision.active.is_none() {
                aerodynamic_unavailable.get_or_insert((snapshot, aerodynamic_decision));
                continue;
            }
            if aerodynamic_decision.protected {
                aerodynamic_blocked.get_or_insert((snapshot, aerodynamic_decision));
                continue;
            }
            let decision = core.recheck(
                observation(snapshot, generation),
                core_settings,
                Instant::now(),
            );
            let replace = match selected.as_ref() {
                None => true,
                Some((_, current, _)) => decision_precedes(&decision, current),
            };
            if replace {
                selected = Some((snapshot, decision, aerodynamic_decision));
            }
        }
        aerodynamic.finish_generation();
        if let Some((snapshot, aerodynamic_decision)) = aerodynamic_unavailable {
            record_candidate(&mut receipt, snapshot, generation);
            record_aerodynamic(&mut receipt, aerodynamic_decision);
            receipt.status = AutoParryDecisionStatus::SignalUnavailable;
            receipt.error = Some("aerodynamic signal is unavailable".to_string());
            return receipt;
        }
        let Some((snapshot, decision, aerodynamic_decision)) = selected else {
            if let Some((snapshot, aerodynamic_decision)) = aerodynamic_blocked {
                record_candidate(&mut receipt, snapshot, generation);
                record_aerodynamic(&mut receipt, aerodynamic_decision);
                receipt.status = AutoParryDecisionStatus::AerodynamicBlocked;
                return receipt;
            }
            receipt.status = AutoParryDecisionStatus::NoValidBall;
            return receipt;
        };

        record_decision(
            &mut receipt,
            snapshot,
            generation,
            decision,
            aerodynamic_decision,
        );
        if decision.status != CoreDecisionStatus::Ready {
            return receipt;
        }
        if cooldown_protection_active && generation.cooldown_active.is_none() {
            receipt.status = AutoParryDecisionStatus::SignalUnavailable;
            receipt.error = Some("cooldown signal is unavailable".to_string());
            return receipt;
        }
        if let Err((status, error)) = recheck_candidate(
            process,
            request,
            snapshot,
            generation,
            tornado,
            aerodynamic,
            core,
            core_settings,
            &mut receipt,
            "before decision receipt",
        ) {
            receipt.status = status;
            receipt.error = error;
            return receipt;
        }
        receipt.valid_decision = true;
        if !settings.enabled {
            receipt.status = AutoParryDecisionStatus::ReadyDisabled;
            return receipt;
        }
        if !activation_active {
            receipt.status = AutoParryDecisionStatus::BindingInactive;
            return receipt;
        }
        if !input_armed || !armed.active() {
            receipt.status = AutoParryDecisionStatus::ReadyDisarmed;
            return receipt;
        }
        let input_snapshot = match recheck_candidate(
            process,
            request,
            snapshot,
            generation,
            tornado,
            aerodynamic,
            core,
            core_settings,
            &mut receipt,
            "before input",
        ) {
            Ok(snapshot) => snapshot,
            Err((status, error)) => {
                receipt.valid_decision = false;
                receipt.status = status;
                receipt.error = error;
                return receipt;
            }
        };
        let input_now = Instant::now();
        let activation_active =
            bindings
                .auto_parry
                .active(settings.enabled, settings.keybind, settings.mode);
        receipt.activation_active = activation_active;
        if !activation_active {
            input.release_keyboard();
            input.release_mouse();
            receipt.status = AutoParryDecisionStatus::BindingInactive;
            return receipt;
        }
        if !armed.active() {
            input.release_keyboard();
            input.release_mouse();
            receipt.status = AutoParryDecisionStatus::ReadyDisarmed;
            return receipt;
        }
        receipt.foreground = target_foreground(process);
        if !receipt.foreground {
            input.release_keyboard();
            input.release_mouse();
            receipt.status = AutoParryDecisionStatus::NotForeground;
            return receipt;
        }
        if let Some(error) = input.take_error() {
            input.release_keyboard();
            input.release_mouse();
            core.reset();
            receipt.valid_decision = false;
            receipt.status = AutoParryDecisionStatus::InputRejected;
            receipt.error = Some(error);
            return receipt;
        }

        let current_observation = observation(&input_snapshot, generation);
        let cooldown_q = cooldown_protection_active && generation.cooldown_active == Some(true);
        receipt.input_kind = Some(
            if cooldown_q {
                "cooldown_q"
            } else if auto_curve_active {
                "curve_parry"
            } else {
                "parry"
            }
            .to_string(),
        );
        let dispatched = if cooldown_q {
            dispatch_key(input, process, 0x51)
        } else if !auto_curve_active {
            dispatch(input, process, settings)
        } else {
            let outcome = curve.execute(
                input,
                &settings.auto_curve,
                |input| {
                    let activation = bindings.auto_parry.active(
                        settings.enabled,
                        settings.keybind,
                        settings.mode,
                    );
                    let curve_active = bindings
                        .auto_curve
                        .active_bound(&settings.auto_curve.binding);
                    receipt.activation_active = activation;
                    receipt.auto_curve_active = curve_active;
                    if !activation || !curve_active {
                        return Err((AutoParryDecisionStatus::BindingInactive, None));
                    }
                    if !armed.active() {
                        return Err((AutoParryDecisionStatus::ReadyDisarmed, None));
                    }
                    receipt.foreground = target_foreground(process);
                    if !receipt.foreground {
                        return Err((AutoParryDecisionStatus::NotForeground, None));
                    }
                    if let Some(error) = input.take_error() {
                        core.reset();
                        return Err((AutoParryDecisionStatus::InputRejected, Some(error)));
                    }
                    recheck_candidate(
                        process,
                        request,
                        &input_snapshot,
                        generation,
                        tornado,
                        aerodynamic,
                        core,
                        core_settings,
                        &mut receipt,
                        "during curve wait",
                    )
                },
                |input| dispatch(input, process, settings),
            );
            if let Some(plan) = outcome.plan {
                receipt.effective_curve_mode = Some(plan.mode);
                receipt.curve_x = Some(plan.x);
                receipt.curve_y = Some(plan.y);
            }
            receipt.curve_moved = outcome.moved;
            receipt.curve_wait_ns = outcome.wait_ns;
            receipt.curve_restored = outcome.restored;
            receipt.curve_error = outcome.error();
            if let Some(status) = outcome.blocked {
                receipt.status = status;
                receipt.error = outcome.error();
                return receipt;
            }
            if outcome.parry_accepted {
                receipt.input_dispatched = true;
                let Some(snapshot) = outcome.revalidated.as_ref() else {
                    receipt.status = AutoParryDecisionStatus::InputRejected;
                    receipt.error = Some("curve parry receipt lost its candidate".to_string());
                    return receipt;
                };
                core.mark_dispatched(observation(snapshot, generation), Instant::now());
                receipt.status = if outcome.restored {
                    AutoParryDecisionStatus::ParrySent
                } else {
                    AutoParryDecisionStatus::CurveRestoreFailed
                };
                receipt.error = outcome.error();
            } else {
                receipt.status = AutoParryDecisionStatus::InputRejected;
                receipt.error = outcome.error();
            }
            return receipt;
        };
        match dispatched {
            Ok(true) => {
                receipt.input_dispatched = true;
                if cooldown_q {
                    receipt.status = AutoParryDecisionStatus::CooldownQSent;
                } else {
                    core.mark_dispatched(current_observation, input_now);
                    receipt.status = AutoParryDecisionStatus::ParrySent;
                }
            }
            Ok(false) => {
                receipt.status = AutoParryDecisionStatus::InputRejected;
                receipt.error = Some("input down event was not accepted".to_string());
            }
            Err(error) => {
                receipt.status = AutoParryDecisionStatus::InputRejected;
                receipt.error = Some(error);
            }
        }
        receipt
    }
}
mod input_state {
    use super::{combat_types, reader, worker};

    pub(in crate::games::bladeball::auto_parry) mod curve {

        use std::thread;
        use std::time::{Duration, Instant};

        use windows::Win32::Foundation::{CloseHandle, HANDLE};
        use windows::Win32::Security::Cryptography::{
            BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
        };
        use windows::Win32::System::Threading::{
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, INFINITE,
            SetWaitableTimer, TIMER_ALL_ACCESS, WaitForSingleObject,
        };

        use crate::platform::platform_input::{InputDispatchReceipt, InputRequest, InputSink};
        use crate::settings::{BladeBallAutoCurveMode, BladeBallAutoCurveSettings};

        const __curve_wait: Duration = Duration::from_millis(10);

        #[derive(Clone, Copy, Debug)]
        pub(in crate::games::bladeball::auto_parry) struct CurvePlan {
            pub(in crate::games::bladeball::auto_parry) mode: BladeBallAutoCurveMode,
            pub(in crate::games::bladeball::auto_parry) x: i32,
            pub(in crate::games::bladeball::auto_parry) y: i32,
        }

        pub(in crate::games::bladeball::auto_parry) struct CurveOutcome<S, V> {
            pub(in crate::games::bladeball::auto_parry) plan: Option<CurvePlan>,
            pub(in crate::games::bladeball::auto_parry) moved: bool,
            pub(in crate::games::bladeball::auto_parry) wait_ns: Option<u64>,
            pub(in crate::games::bladeball::auto_parry) blocked: Option<S>,
            pub(in crate::games::bladeball::auto_parry) revalidated: Option<V>,
            pub(in crate::games::bladeball::auto_parry) parry_accepted: bool,
            pub(in crate::games::bladeball::auto_parry) restored: bool,
            error: Option<String>,
            restore_error: Option<String>,
        }

        impl<S, V> CurveOutcome<S, V> {
            fn empty() -> Self {
                Self {
                    plan: None,
                    moved: false,
                    wait_ns: None,
                    blocked: None,
                    revalidated: None,
                    parry_accepted: false,
                    restored: false,
                    error: None,
                    restore_error: None,
                }
            }

            pub(in crate::games::bladeball::auto_parry) fn error(&self) -> Option<String> {
                match (&self.error, &self.restore_error) {
                    (Some(error), Some(restore)) => {
                        Some(format!("{error}; restore failed: {restore}"))
                    }
                    (Some(error), None) => Some(error.clone()),
                    (None, Some(restore)) => Some(format!("curve restore failed: {restore}")),
                    (None, None) => None,
                }
            }
        }

        pub(in crate::games::bladeball::auto_parry) struct CurveRuntime {
            timer: Option<HighResolutionTimer>,
            restore_fault: bool,
            random: crate::games::bladeball::auto_parry::random::Random,
        }

        impl Default for CurveRuntime {
            fn default() -> Self {
                Self {
                    timer: HighResolutionTimer::new(),
                    restore_fault: false,
                    random: crate::games::bladeball::auto_parry::random::Random::default(),
                }
            }
        }

        impl CurveRuntime {
            pub(in crate::games::bladeball::auto_parry) fn reset(&mut self) {
                self.restore_fault = false;
            }

            pub(in crate::games::bladeball::auto_parry) fn observe_active(&mut self, active: bool) {
                if !active {
                    self.reset();
                }
            }

            pub(in crate::games::bladeball::auto_parry) fn execute<I, R, P, S, V>(
                &mut self,
                input: &mut I,
                settings: &BladeBallAutoCurveSettings,
                revalidate: R,
                parry: P,
            ) -> CurveOutcome<S, V>
            where
                I: InputSink,
                R: FnOnce(&mut I) -> Result<V, (S, Option<String>)>,
                P: FnOnce(&mut I) -> Result<bool, String>,
            {
                let mut outcome = CurveOutcome::empty();
                if self.restore_fault {
                    outcome.error = Some("curve restore fault is latched".to_string());
                    return outcome;
                }
                let plan = match curve_plan(settings, &mut self.random) {
                    Ok(plan) => plan,
                    Err(error) => {
                        outcome.error = Some(error);
                        return outcome;
                    }
                };
                outcome.plan = Some(plan);
                if let Err(error) = move_mouse(input, plan.x, plan.y) {
                    outcome.error = Some(error);
                    return outcome;
                }
                outcome.moved = true;
                outcome.wait_ns = Some(self.wait());

                match revalidate(input) {
                    Ok(value) => {
                        match parry(input) {
                            Ok(true) => outcome.parry_accepted = true,
                            Ok(false) => {
                                outcome.error =
                                    Some("input down event was not accepted".to_string())
                            }
                            Err(error) => outcome.error = Some(error),
                        }
                        outcome.revalidated = Some(value);
                    }
                    Err((status, error)) => {
                        outcome.blocked = Some(status);
                        outcome.error = error;
                    }
                }

                let restore = plan
                    .x
                    .checked_neg()
                    .zip(plan.y.checked_neg())
                    .ok_or_else(|| "curve inverse exceeds the input range".to_string())
                    .and_then(|(x, y)| move_mouse(input, x, y));
                match restore {
                    Ok(()) => outcome.restored = true,
                    Err(error) => {
                        self.restore_fault = true;
                        outcome.restore_error = Some(error);
                    }
                }
                outcome
            }

            fn wait(&self) -> u64 {
                let started = Instant::now();
                let waited = self
                    .timer
                    .as_ref()
                    .is_some_and(|timer| timer.wait(__curve_wait));
                if !waited {
                    thread::sleep(__curve_wait);
                }
                let elapsed = started.elapsed();
                if elapsed < __curve_wait {
                    thread::sleep(__curve_wait - elapsed);
                }
                u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX)
            }
        }

        struct HighResolutionTimer {
            handle: HANDLE,
        }

        impl HighResolutionTimer {
            fn new() -> Option<Self> {
                unsafe {
                    CreateWaitableTimerExW(
                        None,
                        windows::core::PCWSTR::null(),
                        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                        TIMER_ALL_ACCESS.0,
                    )
                    .ok()
                    .map(|handle| Self { handle })
                }
            }

            fn wait(&self, duration: Duration) -> bool {
                let hundred_nanoseconds =
                    (duration.as_nanos() / 100).max(1).min(i64::MAX as u128) as i64;
                let due_time = -hundred_nanoseconds;
                if unsafe { SetWaitableTimer(self.handle, &due_time, 0, None, None, false) }
                    .is_err()
                {
                    return false;
                }
                unsafe {
                    WaitForSingleObject(self.handle, INFINITE);
                }
                true
            }
        }

        impl Drop for HighResolutionTimer {
            fn drop(&mut self) {
                unsafe {
                    let _ = CloseHandle(self.handle);
                }
            }
        }

        fn curve_plan(
            settings: &BladeBallAutoCurveSettings,
            random: &mut crate::games::bladeball::auto_parry::random::Random,
        ) -> Result<CurvePlan, String> {
            let sensitivity = settings.camera_sensitivity;
            if !sensitivity.is_finite() || sensitivity <= 0.0 {
                return Err("curve camera sensitivity is invalid".to_string());
            }
            let scale = 0.2_f32 / sensitivity;
            let (x, y) = match settings.mode {
                BladeBallAutoCurveMode::Backwards => {
                    let y = if settings.customize_angle {
                        settings.backwards_y
                    } else {
                        350.0
                    };
                    (checked_delta(1800.0, scale)?, checked_delta(-y, scale)?)
                }
                BladeBallAutoCurveMode::Randomized => (
                    checked_delta(random.between(-2000, 2000)? as f32, scale)?,
                    checked_delta(random.between(-500, 500)? as f32, scale)?,
                ),
                BladeBallAutoCurveMode::Accelerated => {
                    let y = if settings.customize_angle {
                        settings.accelerated_y
                    } else {
                        450.0
                    };
                    (0, checked_delta(-y, scale)?)
                }
            };
            Ok(CurvePlan {
                mode: settings.mode,
                x,
                y,
            })
        }

        fn checked_delta(value: f32, scale: f32) -> Result<i32, String> {
            let scaled = value * scale;
            let scaled_f64 = f64::from(scaled);
            if !scaled.is_finite()
                || scaled_f64 < f64::from(i32::MIN)
                || scaled_f64 > f64::from(i32::MAX)
            {
                return Err("curve movement exceeds the input range".to_string());
            }
            Ok(scaled.trunc() as i32)
        }

        pub(in crate::games::bladeball::auto_parry) fn system_random_u32() -> Result<u32, String> {
            let mut bytes = [0_u8; 4];
            let status =
                unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
            if status.0 < 0 {
                return Err(format!(
                    "curve system random failed: 0x{:08x}",
                    status.0 as u32
                ));
            }
            Ok(u32::from_le_bytes(bytes))
        }

        fn move_mouse(input: &mut impl InputSink, x: i32, y: i32) -> Result<(), String> {
            match input.send_input(InputRequest::MoveMouse { x, y })? {
                InputDispatchReceipt::MouseMoved => Ok(()),
                _ => Err("input dispatcher returned the wrong curve receipt".to_string()),
            }
        }

        #[cfg(test)]
        mod tests {
            use super::*;

            #[derive(Default)]
            struct FakeInput {
                events: Vec<String>,
            }

            impl InputSink for FakeInput {
                fn send_input(
                    &mut self,
                    request: InputRequest,
                ) -> Result<InputDispatchReceipt, String> {
                    let InputRequest::MoveMouse { x, y } = request else {
                        return Err("unexpected fake input request".to_string());
                    };
                    self.events.push(format!("move:{x},{y}"));
                    Ok(InputDispatchReceipt::MouseMoved)
                }
            }

            fn accelerated_settings() -> BladeBallAutoCurveSettings {
                BladeBallAutoCurveSettings {
                    mode: BladeBallAutoCurveMode::Accelerated,
                    customize_angle: true,
                    accelerated_y: 100.0,
                    camera_sensitivity: 0.2,
                    ..Default::default()
                }
            }

            #[test]
            fn curve_moves_parries_and_restores_in_order() {
                let mut runtime = CurveRuntime::default();
                let mut input = FakeInput::default();
                let outcome = runtime.execute(
                    &mut input,
                    &accelerated_settings(),
                    |_| Ok::<(), ((), Option<String>)>(()),
                    |input| {
                        input.events.push("parry".to_string());
                        Ok(true)
                    },
                );

                assert_eq!(input.events, ["move:0,-100", "parry", "move:0,100"]);
                assert!(outcome.parry_accepted);
                assert!(outcome.restored);
                assert!(outcome.wait_ns.is_some_and(|elapsed| elapsed >= 10_000_000));
            }

            #[test]
            fn curve_restores_after_parry_rejection() {
                let mut runtime = CurveRuntime::default();
                let mut input = FakeInput::default();
                let outcome = runtime.execute(
                    &mut input,
                    &accelerated_settings(),
                    |_| Ok::<(), ((), Option<String>)>(()),
                    |input| {
                        input.events.push("parry".to_string());
                        Err("parry rejected".to_string())
                    },
                );

                assert_eq!(input.events, ["move:0,-100", "parry", "move:0,100"]);
                assert!(!outcome.parry_accepted);
                assert!(outcome.restored);
                assert_eq!(outcome.error().as_deref(), Some("parry rejected"));
            }
        }
    }

    pub(in crate::games::bladeball::auto_parry) mod manual {

        use parking_lot::Mutex;
        use std::os::windows::io::AsRawHandle;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
        use std::thread::{self, JoinHandle};
        use std::time::{Duration, Instant};

        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::Threading::{SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};

        use crate::platform::platform_input::{InputSink, WindowsInput};
        use crate::process::TargetProcess;
        use crate::settings::{BladeBallManualSpamSettings, BladeBallParryType};
        use crate::shared::latest_slot::LatestSlot;

        use super::combat_types::{CombatReceipt, CombatStatus};
        use super::reader::{ReaderRequest, blade_ball_loaded};
        use super::worker::{BindingGate, dispatch_pulse, target_foreground};
        use super::{DispatchGate, InputLifecycleReceipt, InputState};

        enum Command {
            Scan {
                request: ReaderRequest,
                settings: BladeBallManualSpamSettings,
                input_sequence: u64,
                revision: u64,
            },
            Suspend(u64),
            Stop(u64),
        }

        pub(in crate::games::bladeball::auto_parry) struct ManualWorker {
            command: Arc<LatestSlot<Command>>,
            armed: Arc<AtomicBool>,
            input_state: Arc<InputState>,
            revision: Arc<AtomicU64>,
            last_request: Mutex<Option<(ReaderRequest, BladeBallManualSpamSettings)>>,
            thread: Option<JoinHandle<()>>,
        }

        impl ManualWorker {
            pub(in crate::games::bladeball::auto_parry) fn spawn(
                process: TargetProcess,
                target_cps: f32,
            ) -> Result<Self, String> {
                let command = Arc::new(LatestSlot::default());
                let armed = Arc::new(AtomicBool::new(false));
                let input_state = Arc::new(InputState::default());
                let revision = Arc::new(AtomicU64::new(0));
                let worker_command = command.clone();
                let worker_armed = armed.clone();
                let worker_state = input_state.clone();
                let worker_revision = revision.clone();
                let thread = thread::Builder::new()
                    .name("a7omic-manual-spam".to_string())
                    .spawn(move || {
                        run(
                            process,
                            worker_command,
                            worker_armed,
                            worker_state,
                            worker_revision,
                            target_cps,
                        );
                    })
                    .map_err(|error| format!("Manual Spam worker could not start: {error}"))?;
                // thread owns this handle; no scan is published before setup succeeds.
                if let Err(error) = unsafe {
                    SetThreadPriority(
                        HANDLE(thread.as_raw_handle()),
                        THREAD_PRIORITY_TIME_CRITICAL,
                    )
                } {
                    let (sequence, _) = input_state.request(false);
                    command.publish(Command::Stop(sequence));
                    return Err(format!("Manual Spam worker priority failed: {error}"));
                }
                Ok(Self {
                    command,
                    armed,
                    input_state,
                    revision,
                    last_request: Mutex::new(None),
                    thread: Some(thread),
                })
            }

            pub(in crate::games::bladeball::auto_parry) fn request(
                &self,
                request: ReaderRequest,
                settings: BladeBallManualSpamSettings,
                armed: bool,
            ) {
                let mut previous = self.last_request.lock();
                if previous
                    .as_ref()
                    .is_none_or(|(last_request, last_settings)| {
                        *last_request != request || last_settings != &settings
                    })
                {
                    self.armed.store(false, Ordering::Release);
                    self.revision.fetch_add(1, Ordering::AcqRel);
                    self.input_state.request(false);
                    *previous = Some((request, settings.clone()));
                }
                drop(previous);
                let (input_sequence, armed) =
                    self.input_state.request(armed && settings.binding.enabled);
                self.armed.store(armed, Ordering::Release);
                self.command.publish(Command::Scan {
                    request,
                    settings,
                    input_sequence,
                    revision: self.revision.load(Ordering::Acquire),
                });
            }

            pub(in crate::games::bladeball::auto_parry) fn suspend(&self) {
                self.armed.store(false, Ordering::Release);
                self.revision.fetch_add(1, Ordering::AcqRel);
                let (sequence, _) = self.input_state.request(false);
                self.command.publish(Command::Suspend(sequence));
            }

            pub(in crate::games::bladeball::auto_parry) fn input_receipt(
                &self,
            ) -> InputLifecycleReceipt {
                self.input_state.receipt()
            }
        }

        impl Drop for ManualWorker {
            fn drop(&mut self) {
                self.armed.store(false, Ordering::Release);
                self.revision.fetch_add(1, Ordering::AcqRel);
                let (sequence, _) = self.input_state.request(false);
                self.command.publish(Command::Stop(sequence));
                if let Some(thread) = self.thread.take().filter(JoinHandle::is_finished) {
                    let _ = thread.join();
                }
            }
        }

        fn interval(target_cps: f32) -> Option<Duration> {
            if !target_cps.is_finite() || !(20.0..=1000.0).contains(&target_cps) {
                return None;
            }
            Some(Duration::from_micros(
                (1_000_000.0_f32 / target_cps.trunc()).trunc() as u64,
            ))
        }

        fn refresh_interval(
            period: &mut Option<Duration>,
            checked_at: &mut Option<Instant>,
            target_cps: f32,
            now: Instant,
        ) {
            if checked_at.is_none_or(|checked| {
                now.saturating_duration_since(checked) >= Duration::from_millis(500)
            }) {
                *period = interval(target_cps);
                *checked_at = Some(now);
            }
        }

        fn run(
            process: TargetProcess,
            command: Arc<LatestSlot<Command>>,
            armed: Arc<AtomicBool>,
            input_state: Arc<InputState>,
            revision: Arc<AtomicU64>,
            target_cps: f32,
        ) {
            let mut input = WindowsInput::with_auth(process.auth());
            let mut binding = BindingGate::default();
            let mut current = None;
            let mut pending = None;
            let mut period = interval(target_cps);
            let mut period_checked_at = Some(Instant::now());
            let mut sequence = 0_u64;
            loop {
                let next = pending
                    .take()
                    .or_else(|| command.take())
                    .or_else(|| current.is_none().then(|| command.wait_blocking()));
                let stopping = matches!(&next, Some(Command::Stop(_)));
                match next {
                    Some(Command::Scan {
                        request,
                        settings,
                        input_sequence,
                        revision,
                    }) => {
                        current = Some((request, settings, input_sequence, revision));
                    }
                    Some(Command::Suspend(input_sequence))
                    | Some(Command::Stop(input_sequence)) => {
                        input_state.complete(input_sequence, input.quiesce_owned());
                        if let Some(lifecycle) = input_state.receipt_for(input_sequence) {
                            crate::games::bladeball::auto_parry::publish_manual(
                                process.pid,
                                CombatReceipt {
                                    status: CombatStatus::Suspended,
                                    sequence,
                                    ..Default::default()
                                },
                                lifecycle,
                            );
                        }
                        if stopping {
                            break;
                        }
                        current = None;
                        binding = BindingGate::default();
                        continue;
                    }
                    None => {}
                }
                let Some((request, settings, input_sequence, expected)) = current.as_ref() else {
                    continue;
                };
                let gate = DispatchGate {
                    armed: &armed,
                    revision: &revision,
                    expected: *expected,
                };
                refresh_interval(
                    &mut period,
                    &mut period_checked_at,
                    settings.target_cps,
                    Instant::now(),
                );
                sequence = sequence.wrapping_add(1).max(1);
                let active = binding.active_bound(&settings.binding);
                let mut receipt = CombatReceipt {
                    sequence,
                    enabled: settings.binding.enabled,
                    activation_active: active,
                    target_cps: Some(settings.target_cps),
                    period_us: period.map(|period| period.as_micros() as u64),
                    ..Default::default()
                };
                let can_send = gate.active();
                receipt.status = if !settings.binding.enabled {
                    CombatStatus::Disabled
                } else if !can_send {
                    CombatStatus::ReadyDisarmed
                } else if !active {
                    CombatStatus::BindingInactive
                } else if !target_foreground(&process) {
                    CombatStatus::NotForeground
                } else if !process.is_alive()
                    || !blade_ball_loaded(&process, request.data_model)
                    || period.is_none()
                {
                    CombatStatus::SignalUnavailable
                } else {
                    CombatStatus::Ready
                };
                if receipt.status != CombatStatus::Ready {
                    let released = input.quiesce_owned();
                    if !can_send {
                        input_state.complete(*input_sequence, released.clone());
                    }
                    receipt.error = released.err();
                    if receipt.error.is_some() {
                        receipt.status = CombatStatus::InputRejected;
                    }
                    if let Some(lifecycle) = input_state.receipt_for(*input_sequence) {
                        crate::games::bladeball::auto_parry::publish_manual(
                            process.pid,
                            receipt,
                            lifecycle,
                        );
                    }
                    pending = if can_send {
                        command.wait(Duration::from_millis(1))
                    } else {
                        Some(command.wait_blocking())
                    };
                    continue;
                }
                receipt.input_kind = Some(match settings.parry_type {
                    BladeBallParryType::Keyboard => "f_key_pulse",
                    BladeBallParryType::Mouse => "left_mouse_pulse",
                });
                let sent = if !gate.active() {
                    Ok(false)
                } else if let Some(error) = input.take_error() {
                    Err(error)
                } else {
                    dispatch_pulse(&mut input, &process, settings.parry_type, 0x46)
                };
                match sent {
                    Ok(true) => {
                        receipt.status = CombatStatus::Submitted;
                        receipt.input_submitted = true;
                    }
                    Ok(false) => {
                        receipt.status = CombatStatus::InputRejected;
                        receipt.error = Some("manual pulse was not completed".to_string());
                    }
                    Err(error) => {
                        receipt.status = CombatStatus::InputRejected;
                        receipt.error = Some(error);
                    }
                }
                let started = Instant::now();
                if let Some(lifecycle) = input_state.receipt_for(*input_sequence) {
                    crate::games::bladeball::auto_parry::publish_manual(
                        process.pid,
                        receipt,
                        lifecycle,
                    );
                }
                if let Some(period) = period {
                    while gate.active() && started.elapsed() < period {
                        std::hint::spin_loop();
                    }
                }
            }
        }

        #[cfg(test)]
        mod tests {
            use super::*;

            #[test]
            fn period_truncates_cps_then_microseconds_and_rejects_zero() {
                assert_eq!(interval(150.0), Some(Duration::from_micros(6666)));
                assert_eq!(interval(150.9), interval(150.0));
                assert_eq!(interval(0.0), None);
            }

            #[test]
            fn period_refreshes_on_the_source_half_second_boundary() {
                let now = Instant::now();
                let mut period = None;
                let mut checked_at = None;

                refresh_interval(&mut period, &mut checked_at, 150.0, now);
                assert_eq!(period, Some(Duration::from_micros(6666)));

                refresh_interval(
                    &mut period,
                    &mut checked_at,
                    300.0,
                    now + Duration::from_millis(499),
                );
                assert_eq!(period, Some(Duration::from_micros(6666)));

                refresh_interval(
                    &mut period,
                    &mut checked_at,
                    300.0,
                    now + Duration::from_millis(500),
                );
                assert_eq!(period, Some(Duration::from_micros(3333)));
            }
        }
    }

    use parking_lot::Mutex;
    use serde::Serialize;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    static __input_owner: AtomicU64 = AtomicU64::new(0);

    pub(in crate::games::bladeball::auto_parry) struct DispatchGate<'a> {
        pub(in crate::games::bladeball::auto_parry) armed: &'a AtomicBool,
        pub(in crate::games::bladeball::auto_parry) revision: &'a AtomicU64,
        pub(in crate::games::bladeball::auto_parry) expected: u64,
    }

    impl DispatchGate<'_> {
        pub(in crate::games::bladeball::auto_parry) fn active(&self) -> bool {
            self.armed.load(Ordering::Acquire)
                && self.revision.load(Ordering::Acquire) == self.expected
        }
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub(crate) enum InputPhase {
        Active,
        Quiescing,
        #[default]
        Quiescent,
        Rejected,
    }

    #[derive(Clone, Debug, Default, Serialize)]
    pub(crate) struct InputLifecycleReceipt {
        pub(crate) owner: u64,
        pub(crate) sequence: u64,
        pub(crate) phase: InputPhase,
        pub(crate) error: Option<String>,
    }

    impl InputLifecycleReceipt {
        pub(in crate::games::bladeball::auto_parry) fn accepts(&self, next: &Self) -> bool {
            (next.owner, next.sequence) >= (self.owner, self.sequence)
        }
    }

    #[derive(Debug)]
    pub(in crate::games::bladeball::auto_parry) struct InputState {
        state: Mutex<InputLifecycleReceipt>,
    }

    impl Default for InputState {
        fn default() -> Self {
            Self {
                state: Mutex::new(InputLifecycleReceipt {
                    owner: __input_owner
                        .fetch_add(1, Ordering::Relaxed)
                        .wrapping_add(1),
                    ..Default::default()
                }),
            }
        }
    }

    impl InputState {
        pub(in crate::games::bladeball::auto_parry) fn request(&self, active: bool) -> (u64, bool) {
            let mut state = self.state.lock();
            match (active, state.phase) {
                (true, InputPhase::Quiescent) => {
                    state.sequence = state.sequence.wrapping_add(1).max(1);
                    state.phase = InputPhase::Active;
                }
                (false, InputPhase::Active) => {
                    state.sequence = state.sequence.wrapping_add(1).max(1);
                    state.phase = InputPhase::Quiescing;
                }
                _ => {}
            }
            (state.sequence, active && state.phase == InputPhase::Active)
        }

        pub(in crate::games::bladeball::auto_parry) fn complete(
            &self,
            sequence: u64,
            result: Result<(), String>,
        ) {
            let mut state = self.state.lock();
            if state.sequence != sequence || state.phase == InputPhase::Active {
                return;
            }
            state.error = result.err();
            state.phase = if state.error.is_some() {
                InputPhase::Rejected
            } else {
                InputPhase::Quiescent
            };
        }

        pub(in crate::games::bladeball::auto_parry) fn receipt(&self) -> InputLifecycleReceipt {
            self.state.lock().clone()
        }

        pub(in crate::games::bladeball::auto_parry) fn receipt_for(
            &self,
            sequence: u64,
        ) -> Option<InputLifecycleReceipt> {
            let state = self.state.lock();
            (state.sequence == sequence).then(|| state.clone())
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn rearming_waits_for_matching_release_acknowledgement() {
            let state = InputState::default();
            let (active, allowed) = state.request(true);
            assert!(allowed);
            let (stopping, allowed) = state.request(false);
            assert!(!allowed);
            assert!(state.receipt_for(active).is_none());
            assert_eq!(
                state.receipt_for(stopping).unwrap().phase,
                InputPhase::Quiescing
            );
            state.complete(active, Ok(()));
            assert_eq!(state.receipt().phase, InputPhase::Quiescing);
            assert!(!state.request(true).1);
            state.complete(stopping, Err("release failed".into()));
            assert!(!state.request(true).1);
            state.complete(stopping, Ok(()));
            assert!(state.request(true).1);
            assert!(state.receipt_for(stopping).is_none());
        }

        #[test]
        fn new_worker_rejects_receipts_from_the_previous_input_owner() {
            let mut old = InputState::default().receipt();
            let current = InputState::default().receipt();
            old.sequence = 1000;
            assert!(!current.accepts(&old));
            assert!(old.accepts(&current));
            let active = InputLifecycleReceipt {
                sequence: 2,
                phase: InputPhase::Active,
                ..current.clone()
            };
            assert!(!active.accepts(&current));
            assert!(current.accepts(&active));
        }
    }
}
mod reader {
    pub(in crate::games::bladeball::auto_parry) mod reader_types {

        use serde::Serialize;

        use crate::shared::shared_math::Vec3;

        #[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
        #[serde(rename_all = "snake_case")]
        pub(crate) enum BallSource {
            #[default]
            Balls,
            TrainingBalls,
        }

        impl BallSource {
            pub(in crate::games::bladeball::auto_parry) fn name(self) -> &'static str {
                match self {
                    Self::Balls => "Balls",
                    Self::TrainingBalls => "TrainingBalls",
                }
            }
        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub(in crate::games::bladeball::auto_parry) struct ReaderRequest {
            pub(in crate::games::bladeball::auto_parry) data_model: usize,
            pub(in crate::games::bladeball::auto_parry) workspace: usize,
        }

        #[derive(Clone, Copy, Debug, Default)]
        pub(in crate::games::bladeball::auto_parry) struct ReaderSignals {
            pub(in crate::games::bladeball::auto_parry) cooldown: bool,
            pub(in crate::games::bladeball::auto_parry) auto_spam: bool,
        }

        #[derive(Clone, Debug, Default)]
        pub(in crate::games::bladeball::auto_parry) struct BallSnapshot {
            pub(in crate::games::bladeball::auto_parry) ball: usize,
            pub(in crate::games::bladeball::auto_parry) source: BallSource,
            pub(in crate::games::bladeball::auto_parry) container: usize,
            pub(in crate::games::bladeball::auto_parry) real_ball: bool,
            pub(in crate::games::bladeball::auto_parry) target: String,
            pub(in crate::games::bladeball::auto_parry) ball_position: Vec3,
            pub(in crate::games::bladeball::auto_parry) ball_velocity: Vec3,
        }

        #[derive(Clone, Copy, Debug)]
        pub(in crate::games::bladeball::auto_parry) struct NearestPlayer {
            pub(in crate::games::bladeball::auto_parry) character: usize,
            pub(in crate::games::bladeball::auto_parry) root: usize,
            pub(in crate::games::bladeball::auto_parry) position: Vec3,
            pub(in crate::games::bladeball::auto_parry) pulsed: bool,
        }

        #[derive(Debug, Default)]
        pub(in crate::games::bladeball::auto_parry) struct BallGeneration {
            pub(in crate::games::bladeball::auto_parry) balls: Vec<BallSnapshot>,
            pub(in crate::games::bladeball::auto_parry) other_balls: Vec<BallSnapshot>,
            pub(in crate::games::bladeball::auto_parry) ball_addresses: Vec<usize>,
            pub(in crate::games::bladeball::auto_parry) normal_children: Option<Vec<usize>>,
            pub(in crate::games::bladeball::auto_parry) normal_local_balls: Vec<usize>,
            pub(in crate::games::bladeball::auto_parry) spam_ball: Option<BallSnapshot>,
            pub(in crate::games::bladeball::auto_parry) trigger_ball: Option<BallSnapshot>,
            pub(in crate::games::bladeball::auto_parry) nearest: Option<NearestPlayer>,
            pub(in crate::games::bladeball::auto_parry) nearest_error: Option<String>,
            pub(in crate::games::bladeball::auto_parry) local_player: String,
            pub(in crate::games::bladeball::auto_parry) local_character: usize,
            pub(in crate::games::bladeball::auto_parry) player_position: Vec3,
            pub(in crate::games::bladeball::auto_parry) ping_ms: f32,
            pub(in crate::games::bladeball::auto_parry) singularity_active: Option<bool>,
            pub(in crate::games::bladeball::auto_parry) cooldown_active: Option<bool>,
        }
    }

    mod nearest {

        use crate::process::ProcessIo;
        use crate::sdk::Instance;
        use crate::shared::shared_math::Vec3;

        use super::reader_types::NearestPlayer;

        pub(in crate::games::bladeball::auto_parry) fn read_nearest(
            process: &dyn ProcessIo,
            workspace: usize,
            local_name: &str,
            local_position: Vec3,
        ) -> Result<Option<NearestPlayer>, String> {
            let unavailable = || "nearest_alive_signal_unavailable".to_string();
            let alive = Instance::new(process, workspace)
                .find_child("Alive")
                .map_err(|_| unavailable())?
                .ok_or_else(unavailable)?;
            let mut nearest = None;
            let mut distance = f32::MAX;
            for character in alive.children().map_err(|_| unavailable())? {
                if character.name().map_err(|_| unavailable())? == local_name {
                    continue;
                }
                let Some(root) = character
                    .find_child("HumanoidRootPart")
                    .map_err(|_| unavailable())?
                else {
                    continue;
                };
                let Some(position) = root.position().map_err(|_| unavailable())? else {
                    continue;
                };
                let current = local_position.distance(position);
                if !current.is_finite() {
                    continue;
                }
                if current < distance {
                    distance = current;
                    nearest = Some(NearestPlayer {
                        character: character.address,
                        root: root.address,
                        position,
                        pulsed: false,
                    });
                }
            }
            if let Some(nearest) = nearest.as_mut() {
                nearest.pulsed = Instance::new(process, nearest.character)
                    .attribute_bool("Pulsed")
                    .map_err(|_| unavailable())?
                    .unwrap_or(false);
            }
            Ok(nearest)
        }

        #[cfg(test)]
        mod tests {
            use bytemuck::{Pod, bytes_of};

            use super::*;
            use crate::offsets;
            use crate::process::ProcessError;

            struct FakeProcess(Vec<u8>);

            impl ProcessIo for FakeProcess {
                fn read_bytes(
                    &self,
                    address: usize,
                    buffer: &mut [u8],
                ) -> Result<(), ProcessError> {
                    buffer.copy_from_slice(&self.0[address..address + buffer.len()]);
                    Ok(())
                }
            }

            impl FakeProcess {
                fn set<T: Pod>(&mut self, address: usize, value: T) {
                    self.0[address..address + size_of::<T>()].copy_from_slice(bytes_of(&value));
                }

                fn node(&mut self, address: usize, name: &str, children: &[usize]) {
                    let container = address + 0x400;
                    let string = container + offsets::instance::__name;
                    self.set(address + offsets::instance::__name_container, container);
                    self.set(string + offsets::misc::__string_length, name.len() as u64);
                    let data = if name.len() < 16 {
                        string
                    } else {
                        self.set(string, address + 0x440);
                        address + 0x440
                    };
                    self.0[data..data + name.len()].copy_from_slice(name.as_bytes());
                    self.set(
                        address + offsets::instance::__children_start,
                        address + 0x500,
                    );
                    self.set(address + 0x500, address + 0x520);
                    self.set(
                        address + 0x500 + offsets::instance::__children_end,
                        address + 0x520 + children.len() * 0x10,
                    );
                    for (index, child) in children.iter().enumerate() {
                        self.set(address + 0x520 + index * 0x10, *child);
                    }
                }
            }

            #[test]
            fn skips_a_bad_peer_and_keeps_the_valid_nearest() {
                let mut process = FakeProcess(vec![0; 0x7000]);
                process.node(0x1000, "Workspace", &[0x2000]);
                process.node(0x2000, "Alive", &[0x3000, 0x4000]);
                process.node(0x3000, "first", &[0x5000]);
                process.node(0x4000, "peer", &[0x6000]);
                process.node(0x5000, "HumanoidRootPart", &[]);
                process.node(0x6000, "HumanoidRootPart", &[]);
                process.set(0x5000 + offsets::base_part::__primitive, 0x5600_usize);
                process.set(0x6000 + offsets::base_part::__primitive, 0x6600_usize);
                process.set(0x5600 + offsets::primitive::__position, 5.0_f32);
                let peer_position = 0x6600 + offsets::primitive::__position;
                process.set(peer_position, 10.0_f32);
                let read =
                    |process: &FakeProcess| read_nearest(process, 0x1000, "local", Vec3::default());

                assert_eq!(read(&process).unwrap().unwrap().character, 0x3000);
                process.set(peer_position, f32::NAN);
                assert_eq!(read(&process).unwrap().unwrap().character, 0x3000);
                process.set(peer_position, f32::MAX);
                assert_eq!(read(&process).unwrap().unwrap().character, 0x3000);
            }
        }
    }

    use std::mem::size_of;
    use std::time::{Duration, Instant};

    use bytemuck::{Pod, Zeroable};

    use crate::offsets;
    use crate::process::{ProcessIo, TargetProcess, read_value};
    use crate::sdk::Instance;
    use crate::shared::shared_math::Vec3;

    use self::nearest::read_nearest;
    pub(in crate::games::bladeball::auto_parry) use self::reader_types::{
        BallGeneration, BallSnapshot, BallSource, ReaderRequest, ReaderSignals,
    };

    pub(in crate::games::bladeball::auto_parry) const __blade_ball_universe_id: u64 = 4_777_817_887;
    const __cooldown_refresh: Duration = Duration::from_millis(100);
    const __cooldown_threshold: f32 = 0.4;

    mod __state {

        use super::*;

        impl BallReader {
            pub(in crate::games::bladeball::auto_parry) fn read_local_player(
                &mut self,
                process: &TargetProcess,
            ) -> Option<(String, Vec3)> {
                if self.local_player == 0 {
                    let data_model = Instance::new(process, self.data_model);
                    let players = data_model.find_class("Players").ok().flatten()?;
                    self.local_player = read_value(
                        process,
                        players
                            .address
                            .checked_add(offsets::player::__local_player)?,
                    )
                    .ok()?;
                }
                if self.local_name.is_empty() {
                    self.local_name = Instance::new(process, self.local_player).name().ok()?;
                }
                let character = Instance::new(process, self.local_player)
                    .model()
                    .ok()
                    .flatten()?;
                if self.local_character != character.address {
                    self.local_character = character.address;
                    self.local_root = 0;
                    self.local_root_primitive = 0;
                    self.cooldown_gradient = 0;
                    self.cooldown_checked_at = None;
                }
                if self.local_root_primitive == 0 {
                    let root = character.find_child("HumanoidRootPart").ok().flatten()?;
                    self.local_root = root.address;
                    self.local_root_primitive = root.primitive().ok().flatten()?;
                }
                let position = self
                    .local_root_primitive
                    .checked_add(offsets::primitive::__position)
                    .and_then(|address| process.read::<Vec3>(address).ok())
                    .filter(|position| valid_vec(*position));
                let Some(position) = position else {
                    self.local_root_primitive = 0;
                    return None;
                };
                Some((self.local_name.clone(), position))
            }

            pub(in crate::games::bladeball::auto_parry) fn read_ping(
                &mut self,
                process: &TargetProcess,
            ) -> f32 {
                if self.ping_item == 0 {
                    self.ping_item = find_ping_item(process, self.data_model).unwrap_or_default();
                }
                let Some(ping_ms) = read_ping(process, self.ping_item) else {
                    self.ping_item = 0;
                    return 0.0;
                };
                ping_ms
            }

            pub(in crate::games::bladeball::auto_parry) fn read_cooldown(
                &mut self,
                process: &TargetProcess,
                enabled: bool,
                now: Instant,
            ) -> Option<bool> {
                if !enabled {
                    return None;
                }
                let stale = self.cooldown_checked_at.is_none_or(|checked| {
                    now.saturating_duration_since(checked) >= __cooldown_refresh
                });
                if self.cooldown_gradient == 0 && stale {
                    self.cooldown_gradient =
                        find_block_gradient(process, self.local_player).unwrap_or_default();
                    self.cooldown_checked_at = Some(now);
                }
                if self.cooldown_gradient == 0 {
                    return None;
                }
                let component = self
                    .cooldown_gradient
                    .checked_add(offsets::ui_gradient::__offset + size_of::<f32>())
                    .and_then(|address| process.read::<f32>(address).ok())
                    .filter(|value| value.is_finite() && (-1.0..=1.0).contains(value));
                let Some(component) = component else {
                    self.cooldown_gradient = 0;
                    return None;
                };
                Some(component < __cooldown_threshold)
            }
        }
    }

    #[derive(Clone, Copy, Debug, Pod, Zeroable)]
    #[repr(C)]
    struct BallMotion {
        position: Vec3,
        velocity: Vec3,
    }

    #[derive(Debug, Default)]
    pub(in crate::games::bladeball::auto_parry) struct BallReader {
        data_model: usize,
        workspace: usize,
        balls: usize,
        training_balls: usize,
        local_player: usize,
        local_character: usize,
        local_root: usize,
        local_root_primitive: usize,
        local_name: String,
        ping_item: usize,
        generation: BallGeneration,
        generation_valid: bool,
        cooldown_gradient: usize,
        cooldown_checked_at: Option<Instant>,
    }

    impl BallReader {
        pub(in crate::games::bladeball::auto_parry) fn begin_scan(&mut self) {
            self.generation_valid = false;
        }

        pub(in crate::games::bladeball::auto_parry) fn completed_generation(
            &self,
        ) -> Option<&BallGeneration> {
            self.generation_valid.then_some(&self.generation)
        }

        pub(in crate::games::bladeball::auto_parry) fn scan(
            &mut self,
            process: &TargetProcess,
            request: ReaderRequest,
            signals: ReaderSignals,
            now: Instant,
        ) -> Option<&BallGeneration> {
            self.generation_valid = false;
            self.refresh_scope(request);
            self.generation.balls.clear();
            if !blade_ball_loaded(process, request.data_model) {
                self.balls = 0;
                self.training_balls = 0;
                return None;
            }
            let (local_player, player_position) = self.read_local_player(process)?;
            let ping_ms = self.read_ping(process);
            let cooldown_active = self.read_cooldown(process, signals.cooldown, now);
            let singularity_active = Instance::new(process, self.local_root)
                .find_child("SingularityCape")
                .ok()
                .map(|marker| marker.is_some());
            let (nearest, nearest_error) = if signals.auto_spam {
                match read_nearest(process, self.workspace, &local_player, player_position) {
                    Ok(nearest) => (nearest, None),
                    Err(error) => (None, Some(error)),
                }
            } else {
                (None, None)
            };

            let workspace = self.workspace;
            let normal = read_container_children(process, workspace, &mut self.balls, "Balls");
            let training = read_container_children(
                process,
                workspace,
                &mut self.training_balls,
                "TrainingBalls",
            );
            let mut balls = std::mem::take(&mut self.generation.balls);
            let mut other_balls = std::mem::take(&mut self.generation.other_balls);
            let mut ball_addresses = std::mem::take(&mut self.generation.ball_addresses);
            other_balls.clear();
            ball_addresses.clear();
            let mut normal_local_balls = Vec::new();
            let mut spam_ball = None;
            let mut trigger_ball = None;
            let mut first_normal_real = false;
            let mut first_local = false;
            for (children, source, container) in [
                (&normal, BallSource::Balls, self.balls),
                (&training, BallSource::TrainingBalls, self.training_balls),
            ] {
                for address in children
                    .iter()
                    .flatten()
                    .copied()
                    .filter(|address| *address != 0)
                {
                    ball_addresses.push(address);
                    let ball = Instance::new(process, address);
                    let Ok((Some(true), target)) = ball.attribute_bool_string("realBall", "target")
                    else {
                        continue;
                    };
                    let target = target.unwrap_or_default();
                    let first_trigger = target == local_player && !first_local;
                    first_local |= target == local_player;
                    if source == BallSource::Balls && target == local_player {
                        normal_local_balls.push(address);
                    }
                    let first_spam = source == BallSource::Balls && !first_normal_real;
                    first_normal_real |= source == BallSource::Balls;
                    let snapshot = read_ball_snapshot(process, ball, source, container, target);
                    if first_trigger {
                        trigger_ball = snapshot.clone();
                    }
                    if signals.auto_spam && first_spam {
                        spam_ball = snapshot.clone();
                    }
                    if let Some(snapshot) = snapshot {
                        if snapshot.target == local_player {
                            balls.push(snapshot);
                        } else {
                            other_balls.push(snapshot);
                        }
                    }
                }
            }

            self.generation = BallGeneration {
                balls,
                other_balls,
                ball_addresses,
                normal_children: normal,
                normal_local_balls,
                spam_ball,
                trigger_ball,
                nearest,
                nearest_error,
                local_player,
                local_character: self.local_character,
                player_position,
                ping_ms,
                cooldown_active,
                singularity_active,
            };
            self.generation_valid = true;
            Some(&self.generation)
        }

        pub(in crate::games::bladeball::auto_parry) fn reset(&mut self) {
            *self = Self::default();
        }

        fn refresh_scope(&mut self, request: ReaderRequest) {
            if self.data_model == request.data_model && self.workspace == request.workspace {
                return;
            }
            *self = Self {
                data_model: request.data_model,
                workspace: request.workspace,
                ..Self::default()
            };
        }
    }

    pub(in crate::games::bladeball::auto_parry) fn validate_candidate(
        process: &TargetProcess,
        workspace: usize,
        selected: &BallSnapshot,
        local_player: &str,
    ) -> Option<BallSnapshot> {
        let workspace = Instance::new(process, workspace);
        let container = workspace
            .find_child(selected.source.name())
            .ok()
            .flatten()?;
        if container.address != selected.container {
            return None;
        }
        let candidate = container
            .children()
            .ok()?
            .into_iter()
            .find(|candidate| candidate.address == selected.ball)?;
        let (real, target) = candidate.attribute_bool_string("realBall", "target").ok()?;
        let target = target.filter(|target| target == local_player)?;
        if real != Some(true) {
            return None;
        }
        read_ball_snapshot(
            process,
            candidate,
            selected.source,
            selected.container,
            target,
        )
    }

    fn read_container_children(
        process: &TargetProcess,
        workspace: usize,
        container: &mut usize,
        name: &str,
    ) -> Option<Vec<usize>> {
        if *container != 0 {
            let instance = Instance::new(process, *container);
            if instance.name().ok().as_deref() != Some(name)
                || instance
                    .parent()
                    .ok()
                    .flatten()
                    .map(|parent| parent.address)
                    != Some(workspace)
            {
                *container = 0;
            }
        }
        if *container == 0 {
            *container = Instance::new(process, workspace)
                .find_child(name)
                .ok()
                .flatten()
                .map(|instance| instance.address)
                .unwrap_or_default();
        }
        if *container == 0 {
            return None;
        }
        let result = read_child_addresses(process, *container);
        if result.is_none() {
            *container = 0;
        }
        result
    }

    fn read_child_addresses(process: &TargetProcess, container: usize) -> Option<Vec<usize>> {
        let list: usize = process
            .read(container.checked_add(offsets::instance::__children_start)?)
            .ok()?;
        if list == 0 {
            return Some(Vec::new());
        }
        let start: usize = process.read(list).ok()?;
        let end: usize = process
            .read(list.checked_add(offsets::instance::__children_end)?)
            .ok()?;
        let length = end.checked_sub(start)?;
        if length % 0x10 != 0 || length / 0x10 > 4096 {
            return None;
        }
        (0..length / 0x10)
            .map(|index| process.read(start.checked_add(index * 0x10)?).ok())
            .collect()
    }

    fn read_ball_snapshot(
        process: &TargetProcess,
        ball: Instance<'_>,
        source: BallSource,
        container: usize,
        target: String,
    ) -> Option<BallSnapshot> {
        let primitive = ball.primitive().ok().flatten()?;
        let (ball_position, ball_velocity) = read_motion(process, primitive)?;
        Some(BallSnapshot {
            ball: ball.address,
            source,
            container,
            real_ball: true,
            target,
            ball_position,
            ball_velocity,
        })
    }

    fn find_block_gradient(process: &TargetProcess, local_player: usize) -> Option<usize> {
        let player = Instance::new(process, local_player);
        let player_gui = player.find_child("PlayerGui").ok().flatten()?;
        let hotbar = player_gui.find_child("Hotbar").ok().flatten()?;
        let block = hotbar.find_child("Block").ok().flatten()?;
        block
            .find_class("UIGradient")
            .ok()
            .flatten()
            .map(|gradient| gradient.address)
    }

    pub(crate) fn blade_ball_loaded<P: ProcessIo + ?Sized>(process: &P, data_model: usize) -> bool {
        if data_model == 0 {
            return false;
        }
        let Some(address) = data_model.checked_add(offsets::data_model::__game_id) else {
            return false;
        };
        let mut bytes = [0; std::mem::size_of::<u64>()];
        process.read_bytes(address, &mut bytes).is_ok()
            && u64::from_ne_bytes(bytes) == __blade_ball_universe_id
    }

    fn read_motion(process: &TargetProcess, primitive: usize) -> Option<(Vec3, Vec3)> {
        let position = primitive.checked_add(offsets::primitive::__position)?;
        let motion = if offsets::primitive::__assembly_linear_velocity
            == offsets::primitive::__position + std::mem::size_of::<Vec3>()
        {
            process.read::<BallMotion>(position).ok()?
        } else {
            BallMotion {
                position: process.read(position).ok()?,
                velocity: process
                    .read(primitive.checked_add(offsets::primitive::__assembly_linear_velocity)?)
                    .ok()?,
            }
        };
        (valid_vec(motion.position) && valid_vec(motion.velocity))
            .then_some((motion.position, motion.velocity))
    }

    fn find_ping_item(process: &TargetProcess, data_model: usize) -> Option<usize> {
        let stats = Instance::new(process, data_model)
            .find_class("Stats")
            .ok()
            .flatten()?;
        find_path(stats, &["Network", "ServerStatsItem", "Data Ping"]).map(|item| item.address)
    }

    fn find_path<'a>(mut instance: Instance<'a>, path: &[&str]) -> Option<Instance<'a>> {
        for name in path {
            instance = instance.find_child(name).ok().flatten()?;
        }
        Some(instance)
    }

    fn read_ping(process: &TargetProcess, item: usize) -> Option<f32> {
        let address = item.checked_add(offsets::stats_item::__value)?;
        let value = process
            .read::<f64>(address)
            .ok()
            .filter(|value| value.is_finite() && (0.01..=100_000.0).contains(value))
            .map(|value| value as f32)
            .or_else(|| {
                process
                    .read::<u64>(address)
                    .ok()
                    .filter(|value| (1..=100_000).contains(value))
                    .map(|value| value as f32)
            })
            .or_else(|| {
                process
                    .read::<f32>(address)
                    .ok()
                    .filter(|value| value.is_finite() && (0.01..=100_000.0).contains(value))
            })?;
        let milliseconds = if value < 1.0 { value * 1_000.0 } else { value };
        (milliseconds <= 2_000.0).then_some(milliseconds)
    }

    fn valid_vec(value: Vec3) -> bool {
        value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
    }
}
mod runtime {
    use std::sync::OnceLock;
    use std::time::Instant;

    use parking_lot::RwLock;
    use serde::Serialize;

    use crate::games::game_observer::{GameObserverStart, GameObserverStatusDto};
    use crate::games::game_runtime::GameModifierHost;
    use crate::settings::{AppSettings, BladeBallSettings};
    use crate::settings::{BladeBallAutoCurveMode, BladeBallBallStatsSettings};
    use crate::shared::frame::RenderFrame;

    use super::anti_phantom::{AntiPhantomReceipt, AntiPhantomRuntime};
    use super::ball_stats::BallStatsReceipt;
    use super::capture::CaptureRuntime;
    use super::combat_types::CombatReceipt;
    use super::input_state::{InputLifecycleReceipt, InputPhase};
    use super::manual::ManualWorker;
    use super::reader::{__blade_ball_universe_id, ReaderRequest};
    use super::reader_types::BallSource;
    use super::worker::AutoParryWorker;
    use super::{ball_stats, capture_schema, worker};

    use super::decision::AutoParryDecisionStatus;

    #[derive(Clone, Debug, Default, Serialize)]
    pub(crate) struct AutoParryDecisionReceipt {
        pub(crate) anti_phantom: AntiPhantomReceipt,
        pub(crate) auto_spam: CombatReceipt,
        pub(crate) manual_spam: CombatReceipt,
        pub(crate) triggerbot: CombatReceipt,
        pub(crate) ability_triggerbot: CombatReceipt,
        pub(crate) input_lifecycle: InputLifecycleReceipt,
        pub(crate) manual_input_lifecycle: InputLifecycleReceipt,
        pub(crate) ball_stats: BallStatsReceipt,
        pub(crate) sequence: u64,
        pub(crate) target_pid: Option<u32>,
        pub(crate) published_at_unix_ms: u64,
        pub(crate) status: AutoParryDecisionStatus,
        pub(crate) enabled: bool,
        pub(crate) activation_active: bool,
        pub(crate) foreground: bool,
        pub(crate) candidate_count: usize,
        pub(crate) ball: Option<usize>,
        pub(crate) ball_source: Option<BallSource>,
        pub(crate) ball_container: Option<usize>,
        pub(crate) real_ball: Option<bool>,
        pub(crate) raw_target: Option<String>,
        pub(crate) local_player: Option<String>,
        pub(crate) local_target: bool,
        pub(crate) singularity_check_active: bool,
        pub(crate) singularity_active: Option<bool>,
        pub(crate) ability_cache_ready: bool,
        pub(crate) tornado_present: bool,
        pub(crate) aerodynamic_detection_active: bool,
        pub(crate) aerodynamic_active: Option<bool>,
        pub(crate) aerodynamic_protected: bool,
        pub(crate) cooldown_protection_active: bool,
        pub(crate) cooldown_active: Option<bool>,
        pub(crate) dot_protection: bool,
        pub(crate) stationary_ball_protection: bool,
        pub(crate) stationary_ball_bypass: bool,
        pub(crate) randomized_curve_multiplier: bool,
        pub(crate) auto_curve_active: bool,
        pub(crate) effective_curve_mode: Option<BladeBallAutoCurveMode>,
        pub(crate) curve_x: Option<i32>,
        pub(crate) curve_y: Option<i32>,
        pub(crate) curve_moved: bool,
        pub(crate) curve_wait_ns: Option<u64>,
        pub(crate) curve_restored: bool,
        pub(crate) curve_error: Option<String>,
        pub(crate) speed: Option<f32>,
        pub(crate) distance: Option<f32>,
        pub(crate) approach_dot: Option<f32>,
        pub(crate) curve_multiplier: Option<f32>,
        pub(crate) trigger_distance: Option<f32>,
        pub(crate) curve_rejected: bool,
        pub(crate) preparry: bool,
        pub(crate) closing_speed: Option<f32>,
        pub(crate) sample_interval_ms: Option<f32>,
        pub(crate) valid_decision: bool,
        pub(crate) input_kind: Option<String>,
        pub(crate) input_dispatched: bool,
        pub(crate) error: Option<String>,
    }

    static __decision: OnceLock<RwLock<AutoParryDecisionReceipt>> = OnceLock::new();

    fn decision_state() -> &'static RwLock<AutoParryDecisionReceipt> {
        __decision.get_or_init(|| RwLock::new(AutoParryDecisionReceipt::default()))
    }

    pub(in crate::games::bladeball::auto_parry) fn publish_decision(
        mut receipt: AutoParryDecisionReceipt,
    ) -> AutoParryDecisionReceipt {
        receipt.published_at_unix_ms = crate::shared::time::unix_ms();
        for combat in [
            &mut receipt.auto_spam,
            &mut receipt.triggerbot,
            &mut receipt.ability_triggerbot,
        ] {
            combat.target_pid = receipt.target_pid;
            combat.published_at_unix_ms = receipt.published_at_unix_ms;
        }
        let mut current = decision_state().write();
        receipt.anti_phantom = current.anti_phantom.clone();
        receipt.manual_spam = current.manual_spam.clone();
        receipt.manual_input_lifecycle = current.manual_input_lifecycle.clone();
        if current.input_lifecycle.accepts(&receipt.input_lifecycle) {
            *current = receipt.clone();
        }
        receipt
    }

    pub(in crate::games::bladeball::auto_parry) fn publish_anti_phantom(
        receipt: AntiPhantomReceipt,
    ) {
        let mut current = decision_state().write();
        if current
            .anti_phantom
            .input_lifecycle
            .accepts(&receipt.input_lifecycle)
        {
            current.anti_phantom = receipt;
        }
    }

    pub(in crate::games::bladeball::auto_parry) fn publish_ball_stats(
        owner: u64,
        receipt: BallStatsReceipt,
    ) {
        let mut current = decision_state().write();
        if ball_stats_owner_accepted(current.input_lifecycle.owner, owner) {
            current.ball_stats = receipt;
        }
    }

    pub(in crate::games::bladeball::auto_parry) fn ball_stats_owner_accepted(
        current: u64,
        next: u64,
    ) -> bool {
        next >= current
    }

    pub(in crate::games::bladeball::auto_parry) fn publish_manual(
        target_pid: u32,
        mut receipt: CombatReceipt,
        lifecycle: InputLifecycleReceipt,
    ) {
        receipt.target_pid = Some(target_pid);
        receipt.published_at_unix_ms = crate::shared::time::unix_ms();
        let mut current = decision_state().write();
        if !current.manual_input_lifecycle.accepts(&lifecycle) {
            return;
        }
        current.manual_spam = receipt;
        current.manual_input_lifecycle = lifecycle;
    }

    #[allow(dead_code)]
    pub(crate) fn decision_receipt() -> AutoParryDecisionReceipt {
        decision_state().read().clone()
    }

    pub(crate) fn combat_receipt() -> impl Serialize {
        capture_schema::DecisionRecord::from(&decision_receipt())
    }

    #[derive(Default)]
    pub(crate) struct AutoParryRuntime {
        pub(in crate::games::bladeball::auto_parry) startup: worker::Startup,
        pub(in crate::games::bladeball::auto_parry) anti_phantom: Option<AntiPhantomRuntime>,
        pub(in crate::games::bladeball::auto_parry) worker: Option<AutoParryWorker>,
        pub(in crate::games::bladeball::auto_parry) manual: Option<ManualWorker>,
        capture: CaptureRuntime,
    }

    impl AutoParryRuntime {
        pub(crate) fn update(
            &mut self,
            host: &mut dyn GameModifierHost,
            settings: &AppSettings,
            _now: Instant,
        ) -> Result<(), String> {
            self.capture.poll();
            let request = ReaderRequest {
                data_model: host.data_model(),
                workspace: host.workspace(),
            };
            let capture_active = self.capture.is_active();
            if let Err(error) = self.start_workers(host, &settings.blade_ball, capture_active) {
                self.suspend();
                return Err(error);
            }
            if let Some(manual) = self.manual.as_ref() {
                manual.request(
                    request,
                    settings.blade_ball.manual_spam.clone(),
                    !capture_active,
                );
            }
            if let Some(worker) = self.worker.as_ref() {
                let publisher = self
                    .input_quiescence()
                    .0
                    .then(|| self.capture.publisher())
                    .flatten();
                worker.request(
                    request,
                    settings.blade_ball.clone(),
                    (settings.blade_ball.auto_parry.enabled
                        || settings.blade_ball.auto_spam.binding.enabled
                        || settings.blade_ball.triggerbot.binding.enabled
                        || settings.blade_ball.ability_triggerbot.binding.enabled)
                        && !capture_active,
                    publisher,
                );
            }
            let anti_settings = &settings.blade_ball.auto_parry.anti_phantom;
            if capture_active {
                if let Some(anti_phantom) = self.anti_phantom.as_mut() {
                    anti_phantom.disable();
                }
                return Ok(());
            }
            if let Some(anti_phantom) = self.anti_phantom.as_mut() {
                if anti_settings.binding.enabled {
                    anti_phantom.update(request, anti_settings);
                } else {
                    anti_phantom.disable();
                }
            }
            Ok(())
        }

        pub(crate) fn suspend(&mut self) {
            self.capture.poll();
            if let Some(manual) = self.manual.as_ref() {
                manual.suspend();
            }
            if let Some(worker) = self.worker.as_ref() {
                worker.suspend(
                    self.input_quiescence()
                        .0
                        .then(|| self.capture.publisher())
                        .flatten(),
                );
            }
            if let Some(anti_phantom) = self.anti_phantom.as_mut() {
                if self.capture.is_active() {
                    anti_phantom.disable();
                } else {
                    anti_phantom.suspend();
                }
            }
        }

        pub(crate) fn start_observer(
            &mut self,
            start: GameObserverStart,
        ) -> Result<GameObserverStatusDto, String> {
            if !observer_universe_accepted(start.provenance.universe_id) {
                return Err("game observer requires Blade Ball universe 4777817887".to_string());
            }
            self.capture.start(start)?;
            if let Some(manual) = self.manual.as_ref() {
                manual.suspend();
            }
            if let Some(worker) = self.worker.as_ref() {
                worker.suspend(None);
            }
            if let Some(anti_phantom) = self.anti_phantom.as_mut() {
                anti_phantom.disable();
            }
            Ok(self.observer_status())
        }

        pub(crate) fn quiesce_input(&mut self) -> Result<bool, String> {
            self.suspend();
            let (ready, error) = self.input_quiescence();
            error.map_or(Ok(ready), Err)
        }

        pub(crate) fn suspend_input(&mut self) -> Result<(), String> {
            self.suspend();
            input_release_error(self.input_quiescence())
        }

        pub(crate) fn leave_universe(&mut self) -> Result<(), String> {
            self.capture.poll();
            if self.capture.is_active() {
                self.capture.stop(false)?;
            }
            self.suspend_input()
        }

        pub(crate) fn stop_observer(&mut self) -> Result<GameObserverStatusDto, String> {
            self.capture.stop(true)?;
            Ok(self.observer_status())
        }

        pub(crate) fn observer_status(&self) -> GameObserverStatusDto {
            let mut status = self.capture.status();
            (status.input_quiescent, status.input_error) = self.input_quiescence();
            status.accepting &= status.input_quiescent;
            status
        }

        pub(crate) fn input_quiescence(&self) -> (bool, Option<String>) {
            let parry = self
                .worker
                .as_ref()
                .map(AutoParryWorker::input_receipt)
                .unwrap_or_default();
            let manual = self
                .manual
                .as_ref()
                .map(ManualWorker::input_receipt)
                .unwrap_or_default();
            let anti_phantom = self
                .anti_phantom
                .as_ref()
                .map(AntiPhantomRuntime::input_receipt)
                .unwrap_or_default();
            (
                parry.phase == InputPhase::Quiescent
                    && manual.phase == InputPhase::Quiescent
                    && anti_phantom.phase == InputPhase::Quiescent,
                parry.error.or(manual.error).or(anti_phantom.error),
            )
        }

        pub(crate) fn demand(&self, settings: &BladeBallSettings) -> bool {
            self.capture.is_active()
                || settings.auto_parry.enabled
                || settings.auto_parry.anti_phantom.binding.enabled
                || settings.auto_spam.binding.enabled
                || settings.manual_spam.binding.enabled
                || settings.triggerbot.binding.enabled
                || settings.ability_triggerbot.binding.enabled
        }

        #[allow(dead_code)]
        pub(crate) fn ball_stats_demand(&self, settings: &BladeBallBallStatsSettings) -> bool {
            settings.any_enabled()
        }

        #[allow(dead_code)]
        pub(crate) fn draw_ball_stats(
            &self,
            frame: &mut RenderFrame,
            settings: &BladeBallBallStatsSettings,
        ) {
            ball_stats::draw_frame(frame, &decision_receipt().ball_stats, settings);
        }
    }

    pub(in crate::games::bladeball::auto_parry) fn observer_universe_accepted(
        universe_id: Option<u64>,
    ) -> bool {
        universe_id == Some(__blade_ball_universe_id)
    }

    pub(in crate::games::bladeball::auto_parry) fn input_release_error(
        (_, error): (bool, Option<String>),
    ) -> Result<(), String> {
        error.map_or(Ok(()), Err)
    }
}
mod trigger {
    use std::time::Instant;

    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

    use crate::settings::{BladeBallTriggerSettings, BoundFeatureSettings, FeatureMode};
    use crate::shared::shared_math::Vec3;

    use super::combat_types::{CombatReceipt, CombatStatus};
    use super::reader::{BallGeneration, BallSource};

    #[derive(Clone, Copy, Debug, Default)]
    pub(crate) struct TriggerParryState {
        initialized: bool,
        keybind: u16,
        mode: Option<FeatureMode>,
        previous_down: bool,
        toggle_active: bool,
        previous_enabled: bool,
        restore: bool,
    }

    impl TriggerParryState {
        pub(crate) fn observe_binding(
            &mut self,
            binding: &BoundFeatureSettings,
            auto_turn_off: bool,
            allowed: bool,
            parry: &mut bool,
        ) -> bool {
            if !allowed {
                return self.previous_enabled;
            }
            let active = self.binding_active(binding);
            self.observe(active, auto_turn_off, parry);
            auto_turn_off && active
        }

        pub(crate) fn observe(&mut self, enabled: bool, auto_turn_off: bool, parry: &mut bool) {
            if !auto_turn_off {
                self.previous_enabled = false;
                return;
            }
            if !enabled {
                self.previous_enabled = false;
                return;
            }
            if !self.previous_enabled {
                self.restore = *parry;
            }
            self.previous_enabled = true;
            *parry = false;
        }

        pub(crate) fn restore_auto_turn_off(&mut self, any_active: bool, parry: &mut bool) {
            if any_active || !self.restore {
                return;
            }
            *parry = true;
            self.restore = false;
        }

        pub(crate) fn reset_auto_turn_off(&mut self, parry: &mut bool) {
            if self.restore {
                *parry = true;
            }
            *self = Self::default();
        }

        fn binding_active(&mut self, binding: &BoundFeatureSettings) -> bool {
            if !binding.enabled {
                self.initialized = false;
                self.keybind = 0;
                self.mode = None;
                self.previous_down = false;
                self.toggle_active = false;
                return false;
            }
            if binding.keybind == 0 {
                self.initialized = false;
                self.keybind = 0;
                self.mode = None;
                self.previous_down = false;
                self.toggle_active = false;
                return true;
            }
            let down = unsafe { GetAsyncKeyState(binding.keybind as i32) as u16 & 0x8000 != 0 };
            if !self.initialized
                || self.keybind != binding.keybind
                || self.mode != Some(binding.mode)
            {
                self.initialized = true;
                self.keybind = binding.keybind;
                self.mode = Some(binding.mode);
                self.previous_down = down;
                self.toggle_active = true;
                return match binding.mode {
                    FeatureMode::Hold => down,
                    FeatureMode::Toggle => true,
                };
            }
            let pressed = down && !self.previous_down;
            self.previous_down = down;
            match binding.mode {
                FeatureMode::Hold => down,
                FeatureMode::Toggle => {
                    if pressed {
                        self.toggle_active = !self.toggle_active;
                    }
                    self.toggle_active
                }
            }
        }
    }

    #[derive(Debug)]
    struct Pending {
        ball: usize,
        source: BallSource,
        container: usize,
        started: Instant,
        delay_ms: u32,
    }

    #[derive(Debug, Default)]
    pub(in crate::games::bladeball::auto_parry) struct TriggerState {
        previous: Option<usize>,
        fired: bool,
        pending: Option<Pending>,
    }

    impl TriggerState {
        pub(in crate::games::bladeball::auto_parry) fn cancel(&mut self) {
            self.pending = None;
        }

        pub(in crate::games::bladeball::auto_parry) fn evaluate(
            &mut self,
            generation: Option<&BallGeneration>,
            settings: &BladeBallTriggerSettings,
            singularity_check: bool,
            now: Instant,
            mut random: impl FnMut() -> Result<u16, String>,
        ) -> CombatReceipt {
            let mut receipt = CombatReceipt {
                status: CombatStatus::SignalUnavailable,
                singularity_active: generation.and_then(|generation| generation.singularity_active),
                ..Default::default()
            };
            if singularity_check && receipt.singularity_active != Some(false) {
                self.cancel();
                if receipt.singularity_active == Some(true) {
                    receipt.status = CombatStatus::SingularityBlocked;
                }
                return receipt;
            }
            if let Some(pending) = self.pending.as_ref() {
                receipt.ball = Some(pending.ball);
                receipt.source = Some(pending.source);
                receipt.container = Some(pending.container);
                receipt.local_target = true;
                receipt.delay_ms = Some(pending.delay_ms);
                receipt.status = CombatStatus::Waiting;
                if now.saturating_duration_since(pending.started).as_millis()
                    >= u128::from(pending.delay_ms)
                {
                    self.pending = None;
                    receipt.status = CombatStatus::Ready;
                }
                return receipt;
            }
            let selected = generation.and_then(|generation| generation.trigger_ball.as_ref());
            let ball = selected.map(|ball| ball.ball);
            if ball != self.previous {
                self.previous = ball;
                self.fired = false;
            }
            let Some(ball) = selected else {
                self.fired = false;
                receipt.status = CombatStatus::NoValidBall;
                return receipt;
            };
            receipt.ball = Some(ball.ball);
            receipt.source = Some(ball.source);
            receipt.container = Some(ball.container);
            receipt.local_target = true;
            receipt.speed = Some(ball.ball_velocity.distance(Vec3::default()));
            if self.fired {
                receipt.status = CombatStatus::Latched;
                return receipt;
            }
            if settings.no_click_on_spawn
                && receipt
                    .speed
                    .is_none_or(|speed| !speed.is_finite() || speed < settings.minimum_speed)
            {
                receipt.status = CombatStatus::Tracking;
                return receipt;
            }
            let delay = if settings.randomized_reaction {
                let sample = match random() {
                    Ok(sample) => sample,
                    Err(error) => {
                        receipt.error = Some(error);
                        return receipt;
                    }
                };
                reaction_delay(settings, sample)
            } else {
                settings.reaction_ms.trunc() as u32
            };
            receipt.delay_ms = Some(delay);
            self.fired = true;
            receipt.status = if delay == 0 {
                CombatStatus::Ready
            } else {
                self.pending = Some(Pending {
                    ball: ball.ball,
                    source: ball.source,
                    container: ball.container,
                    started: now,
                    delay_ms: delay,
                });
                CombatStatus::Waiting
            };
            receipt
        }
    }

    fn reaction_delay(settings: &BladeBallTriggerSettings, sample: u16) -> u32 {
        let lo = settings.min_reaction_ms.min(settings.max_reaction_ms);
        let hi = settings.min_reaction_ms.max(settings.max_reaction_ms);
        (f32::from(sample & 0x7fff) / (32767.0 / (hi - lo)) + lo).trunc() as u32
    }

    #[cfg(test)]
    mod tests {
        use super::super::reader::BallSnapshot;
        use super::*;
        use std::time::Duration;

        #[test]
        fn auto_parry_restore_belongs_to_the_trigger_that_disabled_it() {
            let mut ordinary = TriggerParryState::default();
            let mut ability = TriggerParryState::default();
            let mut parry = true;
            ordinary.observe(true, true, &mut parry);
            ability.observe(true, true, &mut parry);
            assert!(!parry);
            ordinary.observe(false, true, &mut parry);
            ordinary.restore_auto_turn_off(true, &mut parry);
            assert!(!parry);
            parry = false;
            ability.observe(false, true, &mut parry);
            ability.restore_auto_turn_off(false, &mut parry);
            ordinary.restore_auto_turn_off(false, &mut parry);
            assert!(parry);

            parry = true;
            ordinary.observe(true, true, &mut parry);
            parry = true;
            ordinary.observe(true, true, &mut parry);
            assert!(!parry);
        }

        #[test]
        fn disabling_auto_turn_off_releases_its_auto_parry_change() {
            let mut trigger = TriggerParryState::default();
            let mut parry = true;

            trigger.observe(true, true, &mut parry);
            assert!(!parry);

            trigger.observe(true, false, &mut parry);
            trigger.restore_auto_turn_off(false, &mut parry);
            assert!(parry);
        }

        #[test]
        fn reaction_delay_includes_endpoints_and_equal_bounds() {
            let settings = BladeBallTriggerSettings {
                min_reaction_ms: 20.0,
                max_reaction_ms: 80.0,
                ..Default::default()
            };
            assert_eq!(reaction_delay(&settings, 0), 20);
            assert_eq!(reaction_delay(&settings, 0x7fff), 80);

            let equal = BladeBallTriggerSettings {
                min_reaction_ms: 37.5,
                max_reaction_ms: 37.5,
                ..Default::default()
            };
            assert_eq!(reaction_delay(&equal, 0), 37);
            assert_eq!(reaction_delay(&equal, 0x7fff), 37);
        }

        #[test]
        fn no_click_on_spawn_rejects_below_minimum_and_non_finite_speed() {
            let now = Instant::now();
            let settings = BladeBallTriggerSettings {
                no_click_on_spawn: true,
                minimum_speed: 10.0,
                ..Default::default()
            };
            let mut generation = BallGeneration {
                trigger_ball: Some(BallSnapshot {
                    ball: 7,
                    real_ball: true,
                    target: "local".into(),
                    ball_velocity: Vec3 {
                        x: 9.0,
                        y: 0.0,
                        z: 0.0,
                    },
                    ..Default::default()
                }),
                singularity_active: Some(false),
                ..Default::default()
            };

            assert_eq!(
                TriggerState::default()
                    .evaluate(Some(&generation), &settings, true, now, || Ok(0))
                    .status,
                CombatStatus::Tracking
            );
            generation
                .trigger_ball
                .as_mut()
                .expect("test ball")
                .ball_velocity
                .x = 10.0;
            assert_eq!(
                TriggerState::default()
                    .evaluate(Some(&generation), &settings, true, now, || Ok(0))
                    .status,
                CombatStatus::Ready
            );
            generation
                .trigger_ball
                .as_mut()
                .expect("test ball")
                .ball_velocity
                .x = f32::NAN;
            assert_eq!(
                TriggerState::default()
                    .evaluate(Some(&generation), &settings, true, now, || Ok(0))
                    .status,
                CombatStatus::Tracking
            );
        }

        #[test]
        fn blocked_binding_keeps_owned_auto_parry_state_until_release() {
            let mut trigger = TriggerParryState::default();
            let binding = BoundFeatureSettings {
                enabled: true,
                keybind: 0,
                mode: FeatureMode::Hold,
                notify: false,
            };
            let mut parry = true;

            assert!(trigger.observe_binding(&binding, true, true, &mut parry));
            assert!(!parry);
            assert!(trigger.observe_binding(&binding, true, false, &mut parry));
            assert!(!parry);

            let disabled = BoundFeatureSettings {
                enabled: false,
                ..binding
            };
            assert!(!trigger.observe_binding(&disabled, true, true, &mut parry));
            trigger.restore_auto_turn_off(false, &mut parry);
            assert!(parry);
        }

        #[test]
        fn leaving_the_lane_releases_owned_auto_parry_state() {
            let mut trigger = TriggerParryState::default();
            let mut parry = true;

            trigger.observe(true, true, &mut parry);
            assert!(!parry);

            trigger.reset_auto_turn_off(&mut parry);
            assert!(parry);
        }

        #[test]
        fn delay_uses_the_latched_ball_before_reselection_and_cancels_on_singularity() {
            let now = Instant::now();
            let settings = BladeBallTriggerSettings {
                reaction_ms: 20.9,
                ..Default::default()
            };
            let mut generation = BallGeneration {
                trigger_ball: Some(BallSnapshot {
                    ball: 7,
                    real_ball: true,
                    target: "local".into(),
                    ..Default::default()
                }),
                singularity_active: Some(false),
                ..Default::default()
            };
            let mut trigger = TriggerState::default();
            assert_eq!(
                trigger
                    .evaluate(Some(&generation), &settings, true, now, || Ok(0))
                    .status,
                CombatStatus::Waiting
            );
            generation.trigger_ball = None;
            assert_eq!(
                trigger
                    .evaluate(
                        Some(&generation),
                        &settings,
                        true,
                        now + Duration::from_millis(19),
                        || Ok(0)
                    )
                    .status,
                CombatStatus::Waiting
            );
            let due = trigger.evaluate(
                Some(&generation),
                &settings,
                true,
                now + Duration::from_millis(20),
                || Ok(0),
            );
            assert_eq!((due.status, due.ball), (CombatStatus::Ready, Some(7)));
            trigger.pending = Some(Pending {
                ball: 7,
                source: BallSource::Balls,
                container: 1,
                started: now,
                delay_ms: 20,
            });
            generation.singularity_active = Some(true);
            assert_eq!(
                trigger
                    .evaluate(
                        Some(&generation),
                        &settings,
                        true,
                        now + Duration::from_millis(21),
                        || Ok(0)
                    )
                    .status,
                CombatStatus::SingularityBlocked
            );
            assert!(trigger.pending.is_none());
            assert!(trigger.fired);
            assert_eq!(trigger.previous, Some(7));
        }
    }
}
mod worker {
    use super::anti_phantom::AntiPhantomRuntime;
    use super::manual::ManualWorker;
    use super::runtime::AutoParryRuntime;

    use parking_lot::Mutex;
    use std::os::windows::io::AsRawHandle;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::thread::{self, JoinHandle};

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Threading::{SetThreadPriority, THREAD_PRIORITY_HIGHEST};
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    use crate::platform::platform_input::{
        InputDispatchReceipt, InputRequest, InputSink, WindowsInput, physical_key,
    };
    use crate::process::TargetProcess;
    use crate::settings::{
        BladeBallAutoParrySettings, BladeBallParryType, BladeBallSettings, BoundFeatureSettings,
        FeatureMode,
    };
    use crate::shared::latest_slot::LatestSlot;

    use super::ability::{AbilitySignalWorker, AerodynamicDecision, AerodynamicRuntime};
    use super::ball_stats::{BallStatsTracker, BallStatsUnavailableCode};
    use super::capture::CapturePublisher;
    use super::combat::CombatRuntime;
    use super::core::{AutoParryCore, BallObservation, CoreDecision, CoreDecisionStatus};
    use super::curve::CurveRuntime;
    use super::decision::scan_and_dispatch;
    use super::input_state::{DispatchGate, InputLifecycleReceipt, InputState};
    use super::reader::{BallGeneration, BallReader, BallSnapshot, ReaderRequest};
    use super::{AutoParryDecisionReceipt, AutoParryDecisionStatus, publish_decision};

    mod __run {

        use super::*;

        pub(in crate::games::bladeball::auto_parry) fn run_worker(
            process: TargetProcess,
            ability: AbilitySignalWorker,
            mailbox: Arc<WorkerMailbox>,
            armed: Arc<AtomicBool>,
            input_state: Arc<InputState>,
            revision: Arc<AtomicU64>,
        ) {
            let mut reader = BallReader::default();
            let mut ball_stats = BallStatsTracker::with_owner(input_state.receipt().owner);
            let mut core = AutoParryCore::default();
            let mut curve = CurveRuntime::default();
            let mut aerodynamic = AerodynamicRuntime::default();
            let mut input = WindowsInput::with_auth(process.auth());
            let mut bindings = BindingSet::default();
            let mut combat = CombatRuntime::default();
            let mut scope = None;
            let mut sequence = 0_u64;
            loop {
                match mailbox.command.wait_blocking() {
                    WorkerCommand::Suspend {
                        capture,
                        input_sequence,
                    } => {
                        ability.suspend();
                        aerodynamic.reset();
                        reader.reset();
                        core.reset();
                        curve.reset();
                        bindings.reset();
                        combat.suspend();
                        sequence = sequence.wrapping_add(1).max(1);
                        let error = input.quiesce_owned().err();
                        input_state.complete(input_sequence, error.clone().map_or(Ok(()), Err));
                        let Some(lifecycle) = input_state.receipt_for(input_sequence) else {
                            continue;
                        };
                        let receipt = AutoParryDecisionReceipt {
                            sequence,
                            target_pid: Some(process.pid),
                            status: if error.is_some() {
                                AutoParryDecisionStatus::InputRejected
                            } else {
                                AutoParryDecisionStatus::Suspended
                            },
                            error,
                            input_lifecycle: lifecycle,
                            ball_stats: ball_stats
                                .unavailable(sequence, BallStatsUnavailableCode::Suspended),
                            ..Default::default()
                        };
                        let receipt = publish_decision(receipt);
                        if let Some(capture) = capture.as_ref() {
                            capture.publish(None, &receipt);
                        }
                    }
                    WorkerCommand::Scan {
                        reader: request,
                        settings,
                        input_sequence,
                        revision: expected,
                        capture,
                    } => {
                        let gate = DispatchGate {
                            armed: &armed,
                            revision: &revision,
                            expected,
                        };
                        let next_scope = (request.data_model, request.workspace);
                        if scope != Some(next_scope) {
                            core.reset();
                            curve.reset();
                            combat = CombatRuntime::default();
                            bindings.reset();
                            scope = Some(next_scope);
                        }
                        sequence = sequence.wrapping_add(1).max(1);
                        reader.begin_scan();
                        let mut receipt = scan_and_dispatch(
                            &process,
                            &ability,
                            &mut aerodynamic,
                            &mut reader,
                            &mut core,
                            &mut curve,
                            &mut input,
                            &mut bindings,
                            request,
                            &settings.auto_parry,
                            settings.auto_spam.binding.enabled || capture.is_some(),
                            &gate,
                            sequence,
                        );
                        combat.update(
                            &process,
                            &mut input,
                            reader.completed_generation(),
                            request,
                            &settings,
                            &gate,
                            &mut receipt,
                        );
                        if !gate.active() {
                            input_state.complete(input_sequence, input.quiesce_owned());
                        }
                        let Some(lifecycle) = input_state.receipt_for(input_sequence) else {
                            continue;
                        };
                        receipt.input_lifecycle = lifecycle;
                        receipt.target_pid = Some(process.pid);
                        receipt.ball_stats = if capture.is_some() {
                            ball_stats
                                .unavailable(sequence, BallStatsUnavailableCode::ObserverActive)
                        } else {
                            ball_stats.observe(
                                request,
                                reader.completed_generation(),
                                &receipt,
                                &settings.ball_stats,
                            )
                        };
                        let receipt = publish_decision(receipt);
                        if let Some(capture) = capture.as_ref() {
                            capture.publish(reader.completed_generation(), &receipt);
                        }
                    }
                    WorkerCommand::Stop { input_sequence } => {
                        curve.reset();
                        input_state.complete(input_sequence, input.quiesce_owned());
                        let lifecycle = input_state.receipt();
                        publish_decision(AutoParryDecisionReceipt {
                            sequence: sequence.wrapping_add(1).max(1),
                            target_pid: Some(process.pid),
                            status: if lifecycle.error.is_some() {
                                AutoParryDecisionStatus::InputRejected
                            } else {
                                AutoParryDecisionStatus::Suspended
                            },
                            error: lifecycle.error.clone(),
                            input_lifecycle: lifecycle,
                            ..Default::default()
                        });
                        break;
                    }
                }
            }
            input.release_keyboard();
            input.release_mouse();
        }
    }
    use __run::run_worker;

    #[derive(Debug)]
    enum WorkerCommand {
        Scan {
            reader: ReaderRequest,
            settings: BladeBallSettings,
            input_sequence: u64,
            revision: u64,
            capture: Option<CapturePublisher>,
        },
        Suspend {
            capture: Option<CapturePublisher>,
            input_sequence: u64,
        },
        Stop {
            input_sequence: u64,
        },
    }

    #[derive(Debug, Default)]
    struct WorkerMailbox {
        command: LatestSlot<WorkerCommand>,
    }

    pub(in crate::games::bladeball::auto_parry) struct AutoParryWorker {
        mailbox: Arc<WorkerMailbox>,
        armed: Arc<AtomicBool>,
        input_state: Arc<InputState>,
        revision: Arc<AtomicU64>,
        last_request: Mutex<Option<(ReaderRequest, BladeBallSettings)>>,
        thread: Option<JoinHandle<()>>,
    }

    impl AutoParryWorker {
        pub(in crate::games::bladeball::auto_parry) fn spawn(
            process: TargetProcess,
            ability_process: TargetProcess,
        ) -> Result<Self, String> {
            let mailbox = Arc::new(WorkerMailbox::default());
            let worker_mailbox = mailbox.clone();
            let armed = Arc::new(AtomicBool::new(false));
            let worker_armed = armed.clone();
            let input_state = Arc::new(InputState::default());
            let worker_input_state = input_state.clone();
            let revision = Arc::new(AtomicU64::new(0));
            let worker_revision = revision.clone();
            let ability = AbilitySignalWorker::spawn(ability_process)?;
            let thread = thread::Builder::new()
                .name("a7omic-auto-parry".to_string())
                .spawn(move || {
                    run_worker(
                        process,
                        ability,
                        worker_mailbox,
                        worker_armed,
                        worker_input_state,
                        worker_revision,
                    );
                })
                .map_err(|error| format!("Auto Parry worker could not start: {error}"))?;
            // thread owns this handle; no scan is published before setup succeeds.
            if let Err(error) = unsafe {
                SetThreadPriority(HANDLE(thread.as_raw_handle()), THREAD_PRIORITY_HIGHEST)
            } {
                let (input_sequence, _) = input_state.request(false);
                mailbox
                    .command
                    .publish(WorkerCommand::Stop { input_sequence });
                return Err(format!("Auto Parry worker priority failed: {error}"));
            }
            Ok(Self {
                mailbox,
                armed,
                input_state,
                revision,
                last_request: Mutex::new(None),
                thread: Some(thread),
            })
        }

        pub(in crate::games::bladeball::auto_parry) fn request(
            &self,
            reader: ReaderRequest,
            settings: BladeBallSettings,
            armed: bool,
            capture: Option<CapturePublisher>,
        ) {
            let mut previous = self.last_request.lock();
            if previous
                .as_ref()
                .is_none_or(|(last_reader, last_settings)| {
                    *last_reader != reader || last_settings != &settings
                })
            {
                self.armed.store(false, Ordering::Release);
                self.revision.fetch_add(1, Ordering::AcqRel);
                self.input_state.request(false);
                *previous = Some((reader, settings.clone()));
            }
            drop(previous);
            let revision = self.revision.load(Ordering::Acquire);
            let (input_sequence, armed) = self.input_state.request(armed);
            self.armed.store(armed, Ordering::Release);
            self.mailbox.command.publish(WorkerCommand::Scan {
                reader,
                settings,
                input_sequence,
                revision,
                capture,
            });
        }

        pub(in crate::games::bladeball::auto_parry) fn suspend(
            &self,
            capture: Option<CapturePublisher>,
        ) {
            self.armed.store(false, Ordering::Release);
            self.revision.fetch_add(1, Ordering::AcqRel);
            let (input_sequence, _) = self.input_state.request(false);
            self.mailbox.command.publish(WorkerCommand::Suspend {
                capture,
                input_sequence,
            });
        }

        pub(in crate::games::bladeball::auto_parry) fn input_receipt(
            &self,
        ) -> InputLifecycleReceipt {
            self.input_state.receipt()
        }
    }

    impl Drop for AutoParryWorker {
        fn drop(&mut self) {
            self.armed.store(false, Ordering::Release);
            self.revision.fetch_add(1, Ordering::AcqRel);
            let (input_sequence, _) = self.input_state.request(false);
            self.mailbox
                .command
                .publish(WorkerCommand::Stop { input_sequence });
            if let Some(thread) = self.thread.take().filter(JoinHandle::is_finished) {
                let _ = thread.join();
            }
        }
    }

    pub(in crate::games::bladeball::auto_parry) fn decision_precedes(
        candidate: &CoreDecision,
        current: &CoreDecision,
    ) -> bool {
        let candidate_ready = candidate.status == CoreDecisionStatus::Ready;
        let current_ready = current.status == CoreDecisionStatus::Ready;
        if candidate_ready != current_ready {
            return candidate_ready;
        }
        candidate.distance.unwrap_or(f32::INFINITY) < current.distance.unwrap_or(f32::INFINITY)
    }

    pub(in crate::games::bladeball::auto_parry) fn record_decision(
        receipt: &mut AutoParryDecisionReceipt,
        snapshot: &BallSnapshot,
        generation: &BallGeneration,
        decision: CoreDecision,
        aerodynamic: AerodynamicDecision,
    ) {
        record_candidate(receipt, snapshot, generation);
        record_aerodynamic(receipt, aerodynamic);
        receipt.speed = decision.speed;
        receipt.distance = decision.distance;
        receipt.approach_dot = decision.approach_dot;
        receipt.curve_multiplier = decision.curve_multiplier;
        receipt.trigger_distance = decision.trigger_distance;
        receipt.curve_rejected = decision.curve_rejected;
        receipt.preparry = decision.preparry;
        receipt.closing_speed = decision.closing_speed;
        receipt.sample_interval_ms = decision.sample_interval_ms;
        receipt.stationary_ball_bypass = decision.stationary_ball_bypass;
        receipt.status = match decision.status {
            CoreDecisionStatus::InvalidObservation => AutoParryDecisionStatus::InvalidObservation,
            CoreDecisionStatus::Latched => AutoParryDecisionStatus::Latched,
            CoreDecisionStatus::Outbound => AutoParryDecisionStatus::Outbound,
            CoreDecisionStatus::CurveHold => AutoParryDecisionStatus::CurveHold,
            CoreDecisionStatus::Tracking => AutoParryDecisionStatus::Tracking,
            CoreDecisionStatus::Ready => AutoParryDecisionStatus::ReadyDisarmed,
        };
    }

    pub(in crate::games::bladeball::auto_parry) fn record_candidate(
        receipt: &mut AutoParryDecisionReceipt,
        snapshot: &BallSnapshot,
        generation: &BallGeneration,
    ) {
        receipt.ball = Some(snapshot.ball);
        receipt.ball_source = Some(snapshot.source);
        receipt.ball_container = Some(snapshot.container);
        receipt.real_ball = Some(snapshot.real_ball);
        receipt.raw_target = Some(snapshot.target.clone());
        receipt.local_target = snapshot.target == generation.local_player;
    }

    pub(in crate::games::bladeball::auto_parry) fn record_aerodynamic(
        receipt: &mut AutoParryDecisionReceipt,
        decision: AerodynamicDecision,
    ) {
        receipt.aerodynamic_active = decision.active;
        receipt.aerodynamic_protected = decision.protected;
    }

    pub(in crate::games::bladeball::auto_parry) fn observation<'a>(
        snapshot: &'a BallSnapshot,
        generation: &'a BallGeneration,
    ) -> BallObservation<'a> {
        BallObservation {
            ball: snapshot.ball,
            real_ball: snapshot.real_ball,
            target: &snapshot.target,
            local_player: &generation.local_player,
            ball_position: snapshot.ball_position,
            ball_velocity: snapshot.ball_velocity,
            player_position: generation.player_position,
            ping_ms: generation.ping_ms,
        }
    }

    pub(in crate::games::bladeball::auto_parry) fn target_foreground(
        process: &TargetProcess,
    ) -> bool {
        std::ptr::eq(unsafe { GetForegroundWindow() }.0, process.hwnd.0)
    }

    pub(in crate::games::bladeball::auto_parry) fn dispatch(
        input: &mut WindowsInput,
        process: &TargetProcess,
        settings: &BladeBallAutoParrySettings,
    ) -> Result<bool, String> {
        dispatch_pulse(input, process, settings.parry_type, settings.parry_key)
    }

    pub(in crate::games::bladeball::auto_parry) fn dispatch_pulse(
        input: &mut WindowsInput,
        process: &TargetProcess,
        parry_type: BladeBallParryType,
        virtual_key: u16,
    ) -> Result<bool, String> {
        let request = match parry_type {
            BladeBallParryType::Keyboard => {
                let key = physical_key(virtual_key)
                    .map_err(|_| "keyboard scan code could not be mapped".to_string())?;
                InputRequest::KeyPulse {
                    key,
                    target_hwnd: process.hwnd.0 as usize,
                }
            }
            BladeBallParryType::Mouse => InputRequest::MousePulse {
                owner: crate::platform::platform_input::PrimaryInputOwner::MousePulse,
                target_hwnd: process.hwnd.0 as usize,
            },
        };
        match input.send_input(request) {
            Ok(InputDispatchReceipt::KeyPulse(receipt)) => Ok(receipt.complete),
            Ok(InputDispatchReceipt::MousePulse(receipt)) => Ok(receipt.complete),
            Ok(_) => Err("unexpected input dispatch receipt".to_string()),
            Err(error) => Err(error),
        }
    }

    pub(in crate::games::bladeball::auto_parry) fn dispatch_key(
        input: &mut WindowsInput,
        process: &TargetProcess,
        virtual_key: u16,
    ) -> Result<bool, String> {
        let key = physical_key(virtual_key)
            .map_err(|_| "keyboard scan code could not be mapped".to_string())?;
        match input.send_input(InputRequest::KeyPulse {
            key,
            target_hwnd: process.hwnd.0 as usize,
        }) {
            Ok(InputDispatchReceipt::KeyPulse(receipt)) => Ok(receipt.complete),
            Ok(_) => Err("unexpected cooldown input dispatch receipt".to_string()),
            Err(error) => Err(error),
        }
    }

    #[derive(Debug, Default)]
    pub(in crate::games::bladeball::auto_parry) struct BindingSet {
        pub(in crate::games::bladeball::auto_parry) auto_parry: BindingGate,
        pub(in crate::games::bladeball::auto_parry) singularity: BindingGate,
        pub(in crate::games::bladeball::auto_parry) cooldown: BindingGate,
        pub(in crate::games::bladeball::auto_parry) randomized_curve: BindingGate,
        pub(in crate::games::bladeball::auto_parry) auto_curve: BindingGate,
    }

    impl BindingSet {
        fn reset(&mut self) {
            *self = Self::default();
        }
    }

    #[derive(Debug, Default)]
    pub(in crate::games::bladeball::auto_parry) struct BindingGate {
        initialized: bool,
        keybind: u16,
        mode: Option<FeatureMode>,
        previous_down: bool,
        toggle_active: bool,
    }

    impl BindingGate {
        pub(in crate::games::bladeball::auto_parry) fn active_bound(
            &mut self,
            settings: &BoundFeatureSettings,
        ) -> bool {
            self.active(settings.enabled, settings.keybind, settings.mode)
        }

        pub(in crate::games::bladeball::auto_parry) fn active(
            &mut self,
            enabled: bool,
            keybind: u16,
            mode: FeatureMode,
        ) -> bool {
            if !enabled {
                *self = Self::default();
                return false;
            }
            if keybind == 0 {
                *self = Self::default();
                return true;
            }

            let down = key_down(keybind);
            if !self.initialized || self.keybind != keybind || self.mode != Some(mode) {
                self.initialized = true;
                self.keybind = keybind;
                self.mode = Some(mode);
                self.previous_down = down;
                self.toggle_active = true;
                return match mode {
                    FeatureMode::Hold => down,
                    FeatureMode::Toggle => true,
                };
            }
            let pressed = down && !self.previous_down;
            self.previous_down = down;
            match mode {
                FeatureMode::Hold => down,
                FeatureMode::Toggle => {
                    if pressed {
                        self.toggle_active = !self.toggle_active;
                    }
                    self.toggle_active
                }
            }
        }
    }

    fn key_down(key: u16) -> bool {
        unsafe { GetAsyncKeyState(key as i32) as u16 & 0x8000 != 0 }
    }

    pub(in crate::games::bladeball::auto_parry) mod startup {

        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::thread::{self, JoinHandle};

        use crate::games::game_runtime::GameModifierHost;
        use crate::process::{ProcessError, ProcessStart, TargetProcess};
        use crate::settings::BladeBallSettings;

        use super::{AntiPhantomRuntime, AutoParryRuntime, AutoParryWorker, ManualWorker};

        #[derive(Default)]
        struct Readers {
            manual: Option<TargetProcess>,
            parry: Option<(TargetProcess, TargetProcess)>,
            anti_phantom: Option<TargetProcess>,
        }

        impl Readers {
            fn matches(&self, source: &ProcessStart) -> bool {
                self.manual
                    .as_ref()
                    .is_none_or(|reader| source.matches_reader(reader))
                    && self.parry.as_ref().is_none_or(|(reader, ability)| {
                        source.matches_reader(reader) && source.matches_reader(ability)
                    })
                    && self
                        .anti_phantom
                        .as_ref()
                        .is_none_or(|reader| source.matches_reader(reader))
            }
        }

        #[derive(Default)]
        pub(in crate::games::bladeball::auto_parry) struct Startup {
            thread: Option<JoinHandle<Result<Readers, String>>>,
            cancelled: Arc<AtomicBool>,
            error: Option<String>,
        }

        impl Startup {
            fn poll(&mut self) -> Result<Option<Readers>, String> {
                if let Some(error) = &self.error {
                    return Err(error.clone());
                }
                if self
                    .thread
                    .as_ref()
                    .is_none_or(|thread| !thread.is_finished())
                {
                    return Ok(None);
                }
                let result = self
                    .thread
                    .take()
                    .expect("reader preparation is finished")
                    .join()
                    .map_err(|_| "Blade Ball reader preparation panicked".to_string())
                    .and_then(|result| result);
                match result {
                    Ok(readers) => Ok(Some(readers)),
                    Err(error) => {
                        self.error = Some(error.clone());
                        Err(error)
                    }
                }
            }

            fn start(
                &mut self,
                source: ProcessStart,
                manual: bool,
                parry: bool,
                anti_phantom: bool,
            ) -> Result<(), String> {
                let cancelled = self.cancelled.clone();
                let thread = thread::Builder::new()
                    .name("a7omic-bladeball-startup".to_string())
                    .spawn(move || {
                        prepare(source, &cancelled, manual, parry, anti_phantom).map_err(|error| {
                            format!("Blade Ball reader preparation failed: {error}")
                        })
                    });
                match thread {
                    Ok(thread) => {
                        self.thread = Some(thread);
                        Ok(())
                    }
                    Err(error) => {
                        let error =
                            format!("Blade Ball reader preparation could not start: {error}");
                        self.error = Some(error.clone());
                        Err(error)
                    }
                }
            }
        }

        impl Drop for Startup {
            fn drop(&mut self) {
                self.cancelled.store(true, Ordering::Release);
                if let Some(thread) = self.thread.take().filter(JoinHandle::is_finished) {
                    let _ = thread.join();
                }
            }
        }

        fn check_cancelled(cancelled: &AtomicBool) -> Result<(), ProcessError> {
            if cancelled.load(Ordering::Acquire) {
                return Err(ProcessError::Identity(
                    "reader preparation was cancelled".to_string(),
                ));
            }
            Ok(())
        }

        fn prepare(
            source: ProcessStart,
            cancelled: &AtomicBool,
            manual: bool,
            parry: bool,
            anti_phantom: bool,
        ) -> Result<Readers, ProcessError> {
            let read = || {
                check_cancelled(cancelled)?;
                source.open_reader()
            };
            let manual = manual.then(read).transpose()?;
            let parry = if parry {
                Some((read()?, read()?))
            } else {
                None
            };
            check_cancelled(cancelled)?;
            let anti_phantom = anti_phantom.then(|| source.open()).transpose()?;
            check_cancelled(cancelled)?;
            Ok(Readers {
                manual,
                parry,
                anti_phantom,
            })
        }

        impl AutoParryRuntime {
            pub(in crate::games::bladeball::auto_parry) fn start_workers(
                &mut self,
                host: &dyn GameModifierHost,
                settings: &BladeBallSettings,
                capture_active: bool,
            ) -> Result<(), String> {
                let parry_needed = capture_active
                    || settings.auto_parry.enabled
                    || settings.auto_spam.binding.enabled
                    || settings.triggerbot.binding.enabled
                    || settings.ability_triggerbot.binding.enabled
                    || settings.ball_stats.any_enabled();
                if let Some(readers) = self.startup.poll()? {
                    if !readers.matches(&host.prepare_process(false)?) {
                        return Err(
                            "Blade Ball target changed during reader preparation".to_string()
                        );
                    }
                    // only accepted readers may create input owners or receive current settings.
                    if self.manual.is_none()
                        && settings.manual_spam.binding.enabled
                        && let Some(process) = readers.manual
                    {
                        self.manual = Some(ManualWorker::spawn(
                            process,
                            settings.manual_spam.target_cps,
                        )?);
                    }
                    if self.worker.is_none()
                        && parry_needed
                        && let Some((process, ability)) = readers.parry
                    {
                        self.worker = Some(AutoParryWorker::spawn(process, ability)?);
                    }
                    if self.anti_phantom.is_none()
                        && settings.auto_parry.anti_phantom.binding.enabled
                        && !capture_active
                        && let Some(process) = readers.anti_phantom
                    {
                        self.anti_phantom = Some(AntiPhantomRuntime::spawn(process)?);
                    }
                }
                if self.startup.thread.is_none() {
                    let manual = self.manual.is_none() && settings.manual_spam.binding.enabled;
                    let parry = self.worker.is_none() && parry_needed;
                    let anti_phantom = self.anti_phantom.is_none()
                        && settings.auto_parry.anti_phantom.binding.enabled
                        && !capture_active;
                    if manual || parry || anti_phantom {
                        self.startup.start(
                            host.prepare_process(anti_phantom)?,
                            manual,
                            parry,
                            anti_phantom,
                        )?;
                    }
                }
                Ok(())
            }
        }

        #[cfg(test)]
        mod tests {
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
        }
    }

    pub(in crate::games::bladeball::auto_parry) use startup::Startup;
}

use combat::{combat_types, spam};
use decision::recheck;
use input_state::{curve, manual};
use reader::reader_types;

#[cfg(test)]
use anti_phantom::{anti_phantom_action, anti_phantom_reader};

#[cfg(test)]
mod anti_phantom_tests {
    use super::anti_phantom_action::{
        ActionFailure, ActionOutcome, apply_teleport, teleport_destination,
    };
    use super::anti_phantom_reader::{DetectorNode, checked_child_count, classify_nodes};
    use crate::process::{ProcessError, ProcessIo, ProcessWrite};
    use crate::shared::shared_math::Vec3;

    #[test]
    fn direct_marker_builds_the_recovered_teleport_target() {
        let nodes = [
            DetectorNode {
                address: 0xA7,
                name: "maxTransmission".to_string(),
                direct_children: vec!["WeldConstraint".to_string()],
            },
            DetectorNode {
                address: 0xB7,
                name: "transmissionpart".to_string(),
                direct_children: vec!["Folder".to_string()],
            },
        ];
        assert_eq!(classify_nodes(&nodes), Some(0xA7));
        assert_eq!(
            teleport_destination(
                Vec3 {
                    x: 10.0,
                    y: 5.0,
                    z: 0.0,
                },
                Vec3 {
                    x: 14.0,
                    y: 5.0,
                    z: 0.0,
                },
            ),
            Some(Vec3 {
                x: 11.5,
                y: 5.0,
                z: 0.0,
            })
        );
    }

    #[test]
    fn malformed_or_oversized_direct_child_lists_are_unavailable() {
        assert_eq!(
            checked_child_count(0x2000, 0x1FF0),
            Err("direct child list end precedes start")
        );
        assert_eq!(
            checked_child_count(0x2000, 0x2001),
            Err("direct child list is malformed")
        );
        assert_eq!(
            checked_child_count(0x2000, 0x2000 + 4097 * 0x10),
            Err("direct child list exceeds 4096 entries")
        );
    }

    #[test]
    fn cancelled_teleport_does_not_write_after_its_last_read() {
        struct NoWrite;
        impl ProcessIo for NoWrite {
            fn read_bytes(&self, _address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
                buffer.fill(0);
                Ok(())
            }
        }
        impl ProcessWrite for NoWrite {
            fn write_bytes(&self, _address: usize, _buffer: &[u8]) -> Result<(), ProcessError> {
                panic!("cancelled teleport reached the write boundary")
            }
        }
        let mut outcome = ActionOutcome::default();
        let (failure, _) = apply_teleport(
            &NoWrite,
            0x1000,
            Vec3::default(),
            &mut || false,
            &mut outcome,
        )
        .unwrap_err();
        assert_eq!(failure, ActionFailure::Unavailable);
        assert!(!outcome.teleport_written);
    }
}

#[cfg(test)]
mod capture_tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::channel;
    use std::thread;
    use std::time::{Duration, Instant};

    use serde_json::Value;
    use sha2::{Digest, Sha256};

    use crate::games::game_observer::{
        GameObserverProvenance, GameObserverStart, GameObserverStartDto,
    };
    use crate::settings::BladeBallAntiPhantomProtection;
    use crate::shared::shared_math::Vec3;

    use super::anti_phantom::{AntiPhantomReceipt, AntiPhantomStatus};
    use super::capture::CaptureRuntime;
    use super::reader::{BallGeneration, BallSnapshot};
    use super::{AutoParryDecisionReceipt, AutoParryDecisionStatus};

    fn test_workspace(label: &str) -> PathBuf {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("Tauri crate must live under the project root")
            .join("work")
            .join("bladeball_observer_tests")
            .join(format!(
                "{label}-{}-{}",
                std::process::id(),
                crate::shared::time::unix_ms()
            ));
        fs::create_dir_all(root.join("src-tauri")).unwrap();
        fs::write(root.join("src-tauri").join("Cargo.toml"), "[package]\n").unwrap();
        root
    }

    fn observer_start(workspace_root: &Path, run_id: &str) -> GameObserverStart {
        let target_path = workspace_root.join("RobloxPlayerBeta.exe");
        let target_bytes = b"observer target fixture";
        fs::write(&target_path, target_bytes).unwrap();
        GameObserverStart {
            request: GameObserverStartDto {
                run_id: run_id.to_string(),
            },
            workspace_root: workspace_root.to_path_buf(),
            target_path,
            provenance: GameObserverProvenance {
                captured_at_unix_ms: 1000,
                target_pid: 4242,
                target_version: "version-test".to_string(),
                target_executable: "RobloxPlayerBeta.exe".to_string(),
                target_sha256: format!("{:x}", Sha256::digest(target_bytes)),
                target_identity_verified: true,
                universe_id: Some(4_777_817_887),
                place_id: Some(13772394625),
                auth_active: true,
                auth_build_id: "build-test".to_string(),
                auth_generation: "7".to_string(),
            },
        }
    }

    fn generation() -> BallGeneration {
        BallGeneration {
            balls: vec![BallSnapshot {
                ball: 0x1234,
                source: super::reader::BallSource::Balls,
                container: 0x1000,
                real_ball: true,
                target: "sensitive_player_name".to_string(),
                ball_position: Vec3 {
                    x: 1.25,
                    y: -2.5,
                    z: 3.75,
                },
                ball_velocity: Vec3 {
                    x: -4.5,
                    y: 5.25,
                    z: -6.75,
                },
            }],
            local_player: "sensitive_player_name".to_string(),
            player_position: Vec3 {
                x: 10.0,
                y: 20.0,
                z: 30.0,
            },
            ping_ms: 41.5,
            cooldown_active: Some(false),
            ..Default::default()
        }
    }

    fn receipt(sequence: u64, speed: f32) -> AutoParryDecisionReceipt {
        AutoParryDecisionReceipt {
            sequence,
            status: AutoParryDecisionStatus::Tracking,
            enabled: true,
            candidate_count: 1,
            ball: Some(0x1234),
            real_ball: Some(true),
            raw_target: Some("sensitive_player_name".to_string()),
            local_player: Some("sensitive_player_name".to_string()),
            local_target: true,
            speed: Some(speed),
            distance: Some(12.25),
            ..Default::default()
        }
    }

    fn finish(capture: &mut CaptureRuntime) -> crate::games::game_observer::GameObserverStatusDto {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            capture.poll();
            let status = capture.status();
            if !status.stopping {
                return status;
            }
            assert!(Instant::now() < deadline, "observer writer did not finish");
            thread::yield_now();
        }
    }

    fn wait_startup(
        capture: &CaptureRuntime,
    ) -> crate::games::game_observer::GameObserverStatusDto {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let status = capture.status();
            if !status.starting {
                return status;
            }
            assert!(Instant::now() < deadline, "observer startup did not finish");
            thread::yield_now();
        }
    }

    #[test]
    fn observer_writes_ordered_redacted_publications_and_a_complete_artifact() {
        let workspace = test_workspace("ordered-clean");
        let mut capture = CaptureRuntime::default();
        let resume = capture
            .start_paused(observer_start(&workspace, "ordered-clean"), 2, false)
            .unwrap();
        assert!(wait_startup(&capture).accepting);
        let publisher = capture.publisher().unwrap();
        let mut generation = generation();
        let mut training = generation.balls[0].clone();
        training.ball = 0x2234;
        training.source = super::reader::BallSource::TrainingBalls;
        training.container = 0x2000;
        generation.balls.push(training);
        generation.normal_children = Some(vec![0x1234, 0, 0x3333]);
        generation.normal_local_balls = vec![0x1234];
        generation.spam_ball = Some(generation.balls[0].clone());

        let mut accepted = receipt(7, 3.5);
        accepted.anti_phantom = AntiPhantomReceipt {
            sequence: 11,
            status: AntiPhantomStatus::TeleportApplied,
            enabled: true,
            activation_active: true,
            detector_active: Some(true),
            marker: Some(0x4455),
            ball: Some(0x1234),
            real_ball: Some(true),
            local_target: true,
            protection_type: Some(BladeBallAntiPhantomProtection::Teleport),
            teleport_written: true,
            teleport_read_back: true,
            error: Some("sensitive anti phantom detail".to_string()),
            ..Default::default()
        };
        publisher.publish(Some(&generation), &accepted);
        let mut rejected = receipt(8, 7.25);
        rejected.status = AutoParryDecisionStatus::InputRejected;
        rejected.error = Some("keyboard input key is already physically pressed".to_string());
        rejected.input_lifecycle.error = Some(
            "keyboard input key is already physically pressed: sensitive_player_name".to_string(),
        );
        publisher.publish(Some(&generation), &rejected);
        let (stopped_tx, stopped_rx) = channel();
        let stopping = thread::spawn(move || {
            let pending = capture.stop(true).unwrap();
            stopped_tx.send((capture, pending)).unwrap();
        });
        let stopped = stopped_rx.recv_timeout(Duration::from_millis(250));
        resume.send(()).unwrap();
        stopping.join().unwrap();
        let (mut capture, pending) = stopped.expect("observer stop waited for disk writer");
        assert!(pending.stopping);
        assert!(!pending.accepting);
        assert!(!pending.complete);
        publisher.publish(Some(&generation), &receipt(9, 9.0));
        let status = finish(&mut capture);

        assert!(!status.active);
        assert!(status.complete);
        assert_eq!(status.attempted, 2);
        assert_eq!(status.enqueued, 2);
        assert_eq!(status.written, 2);
        assert_eq!(status.dropped, 0);
        assert_eq!(status.oversize, 0);
        assert_eq!(status.writer_errors, 0);
        assert_eq!(status.publication_sha256.as_deref().map(str::len), Some(64));

        let artifact = workspace.join(status.artifact_path.as_deref().unwrap());
        let publications = fs::read_to_string(artifact.join("publications.v1.jsonl")).unwrap();
        let rows = publications
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["capture_sequence"], 1);
        assert_eq!(rows[1]["capture_sequence"], 2);
        assert_eq!(rows[0]["decision"]["sequence"], 7);
        assert_eq!(rows[1]["decision"]["sequence"], 8);
        assert_eq!(rows[0]["decision"]["speed_bits"], 3.5_f32.to_bits());
        assert_eq!(rows[1]["decision"]["speed_bits"], 7.25_f32.to_bits());
        assert_eq!(rows[0]["decision"]["anti_phantom"]["sequence"], 11);
        assert_eq!(
            rows[0]["decision"]["anti_phantom"]["status"],
            "teleport_applied"
        );
        assert_eq!(
            rows[0]["decision"]["anti_phantom"]["protection_type"],
            "teleport"
        );
        assert_eq!(
            rows[0]["decision"]["anti_phantom"]["error_code"],
            "unclassified_error"
        );
        assert_eq!(rows[1]["decision"]["error_code"], "key_already_pressed");
        assert_eq!(
            rows[1]["decision"]["input_lifecycle"]["error_code"],
            "unclassified_error"
        );
        assert_eq!(rows[0]["reader"]["balls"][0]["source"], "balls");
        assert_eq!(rows[0]["reader"]["balls"][1]["source"], "training_balls");
        assert_eq!(rows[0]["reader"]["balls"][1]["container"], 0x2000);
        assert_eq!(rows[0]["reader"]["normal_children"][1], 0);
        assert_eq!(rows[0]["reader"]["spam_ball"]["ball"], 0x1234);
        assert!(!publications.contains("sensitive_player_name"));

        let start = fs::read_to_string(artifact.join("manifest.start.json")).unwrap();
        let end = fs::read_to_string(artifact.join("manifest.end.json")).unwrap();
        assert!(!start.contains("session_id"));
        assert!(!start.contains("device_id"));
        assert!(!start.contains("release_id"));
        assert!(serde_json::from_str::<Value>(&end).unwrap()["complete"] == true);

        fs::remove_dir_all(&workspace).unwrap();
    }

    #[test]
    fn observer_disables_after_one_nonblocking_capacity_drop_without_synthesizing_rows() {
        let workspace = test_workspace("capacity-drop");
        let mut capture = CaptureRuntime::default();
        let resume = capture
            .start_paused(observer_start(&workspace, "capacity-drop"), 1, false)
            .unwrap();
        assert!(wait_startup(&capture).accepting);
        let publisher = capture.publisher().unwrap();
        let (done_tx, done_rx) = channel();
        let publish = thread::spawn(move || {
            let generation = generation();
            publisher.publish(Some(&generation), &receipt(20, 1.0));
            publisher.publish(Some(&generation), &receipt(21, 2.0));
            publisher.publish(Some(&generation), &receipt(22, 3.0));
            done_tx.send(()).unwrap();
        });

        let nonblocking = done_rx.recv_timeout(Duration::from_millis(250));
        resume.send(()).unwrap();
        publish.join().unwrap();
        assert!(nonblocking.is_ok(), "publish waited for queue capacity");

        let live = capture.status();
        assert_eq!(live.attempted, 2);
        assert_eq!(live.enqueued, 1);
        assert_eq!(live.dropped, 1);
        assert_eq!(live.last_error.as_deref(), Some("capture_queue_full"));

        capture.stop(true).unwrap();
        let status = finish(&mut capture);
        assert!(!status.active);
        assert!(!status.complete);
        assert_eq!(status.attempted, 2);
        assert_eq!(status.enqueued, 1);
        assert_eq!(status.written, 1);
        assert_eq!(status.dropped, 1);
        assert_eq!(status.oversize, 0);
        assert_eq!(status.writer_errors, 0);

        let artifact = workspace.join(status.artifact_path.as_deref().unwrap());
        let publications = fs::read_to_string(artifact.join("publications.v1.jsonl")).unwrap();
        let rows = publications
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["capture_sequence"], 1);
        assert_eq!(rows[0]["decision"]["sequence"], 20);

        let end = fs::read_to_string(artifact.join("manifest.end.json")).unwrap();
        let end = serde_json::from_str::<Value>(&end).unwrap();
        assert_eq!(end["complete"], false);
        assert_eq!(end["attempted"], 2);
        assert_eq!(end["enqueued"], 1);
        assert_eq!(end["written"], 1);
        assert_eq!(end["dropped"], 1);

        fs::remove_dir_all(&workspace).unwrap();
    }

    #[test]
    fn observer_startup_holds_publication_and_accepts_stop_before_disk_work_finishes() {
        let workspace = test_workspace("startup-pending");
        let mut capture = CaptureRuntime::default();
        let resume = capture
            .start_paused(observer_start(&workspace, "startup-pending"), 1, true)
            .unwrap();
        let status = capture.status();
        assert!(status.active && status.starting && !status.accepting);
        assert!(capture.publisher().is_none());
        assert!(
            !workspace
                .join(status.artifact_path.as_ref().unwrap())
                .exists()
        );
        let pending = capture.stop(true).unwrap();
        assert!(pending.stopping && !pending.starting && !pending.complete);
        resume.send(()).unwrap();
        assert!(finish(&mut capture).complete);
        fs::remove_dir_all(&workspace).unwrap();
    }

    #[test]
    fn observer_rejects_a_changed_target_before_creating_capture_files() {
        let workspace = test_workspace("startup-target-change");
        let start = observer_start(&workspace, "startup-target-change");
        let target_path = start.target_path.clone();
        let mut capture = CaptureRuntime::default();
        let resume = capture.start_paused(start, 1, true).unwrap();
        fs::write(target_path, b"changed target fixture").unwrap();
        resume.send(()).unwrap();
        let status = wait_startup(&capture);
        assert!(status.active && !status.accepting && !status.complete);
        assert_eq!(
            status.last_error.as_deref(),
            Some("game observer target SHA-256 changed during provenance capture")
        );
        assert_eq!(status.writer_errors, 1);
        assert!(capture.publisher().is_none());
        assert!(
            !workspace
                .join(status.artifact_path.as_ref().unwrap())
                .exists()
        );
        capture.stop(true).unwrap();
        assert!(!finish(&mut capture).complete);
        fs::remove_dir_all(&workspace).unwrap();
    }
}

#[cfg(test)]
mod publisher_tests {
    use super::{ball_stats_owner_accepted, input_release_error, observer_universe_accepted};

    #[test]
    fn stale_worker_cannot_clear_newer_ball_stats() {
        assert!(ball_stats_owner_accepted(12, 12));
        assert!(ball_stats_owner_accepted(12, 13));
        assert!(!ball_stats_owner_accepted(13, 12));
    }

    #[test]
    fn observer_rejects_non_blade_ball_universes() {
        assert!(observer_universe_accepted(Some(4_777_817_887)));
        assert!(!observer_universe_accepted(Some(6_739_698_191)));
        assert!(!observer_universe_accepted(None));
    }

    #[test]
    fn pending_release_is_not_an_input_error() {
        assert!(input_release_error((false, None)).is_ok());
        assert!(input_release_error((true, None)).is_ok());
        assert_eq!(
            input_release_error((false, Some("release failed".to_string()))).unwrap_err(),
            "release failed"
        );
    }
}

pub(crate) use decision::AutoParryDecisionStatus;
pub(crate) use reader::blade_ball_loaded;
pub(crate) use runtime::{
    AutoParryDecisionReceipt, AutoParryRuntime, combat_receipt, decision_receipt,
};
pub(crate) use trigger::TriggerParryState;

use runtime::{
    ball_stats_owner_accepted, input_release_error, observer_universe_accepted,
    publish_anti_phantom, publish_ball_stats, publish_decision, publish_manual,
};
