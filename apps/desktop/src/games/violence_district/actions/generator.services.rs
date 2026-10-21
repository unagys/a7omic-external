mod generator_skill_check {
    use crate::settings::SkillCheckMode;
    use p256::elliptic_curve::rand_core::{OsRng, RngCore};

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) struct GeneratorSkillCheckFrame {
        pub(crate) active: bool,
        pub(crate) enabled: bool,
        pub(crate) generation: u64,
        pub(crate) goal_degrees: Option<f32>,
        pub(crate) in_generator_range: bool,
        pub(crate) input_allowed: bool,
        pub(crate) line_degrees: Option<f32>,
        pub(crate) local_is_survivor: bool,
        pub(crate) mapped: bool,
        pub(crate) perfect_skill_check: bool,
        pub(crate) skill_check_mode: Option<SkillCheckMode>,
        pub(crate) sample_age_us: u64,
        pub(crate) sample_us: u64,
        pub(crate) skill_check_delay_ms: u16,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(crate) enum GeneratorSkillCheckDecision {
        Fire,
        Hold,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(crate) enum GeneratorSkillCheckStatus {
        Submitted,
        Cancelled,
    }

    #[derive(Clone, Copy, Debug)]
    struct RotationSample {
        generation: u64,
        line_degrees: f32,
        goal_degrees: f32,
        sample_us: u64,
    }

    #[derive(Debug, Default)]
    pub(crate) struct GeneratorSkillCheckEngine {
        armed_generation: Option<u64>,
        cancelled_generation: Option<u64>,
        consumed_generation: Option<u64>,
        last_sample: Option<RotationSample>,
        motion_direction: Option<f32>,
        motion_samples: u8,
        degrees_per_us: Option<f32>,
        sample_gap_us: u64,
        target_entered_at_us: Option<u64>,
        selected_window: Option<(u64, (f32, f32))>,
        random_state: u64,
    }

    impl GeneratorSkillCheckEngine {
        pub(crate) fn update(&mut self, frame: GeneratorSkillCheckFrame) -> GeneratorSkillCheckDecision {

            if !frame.active {

                // an unreadable prompt is not evidence of a new check.
                self.clear_tracking();
                return GeneratorSkillCheckDecision::Hold;

            }
            let Some(line_degrees) = frame.line_degrees.filter(|value| value.is_finite()) else {

                self.clear_tracking();
                return GeneratorSkillCheckDecision::Hold;

            };
            let Some(goal_degrees) = frame.goal_degrees.filter(|value| value.is_finite()) else {

                self.clear_tracking();
                return GeneratorSkillCheckDecision::Hold;

            };
            if !frame.enabled
                || !frame.in_generator_range
                || !frame.input_allowed
                || !frame.local_is_survivor
                || !frame.mapped
                || frame.generation == 0
            {

                self.clear_tracking();
                return GeneratorSkillCheckDecision::Hold;

            }
            if self.consumed_generation == Some(frame.generation) || self.cancelled_generation == Some(frame.generation)
            {
                return GeneratorSkillCheckDecision::Hold;
            }

            let (target_start, target_end) = self.target_window(frame);
            let inside_target = angle_inside(line_degrees, goal_degrees + target_start, goal_degrees + target_end);
            let last_sample = self.last_sample.filter(|last| last.generation == frame.generation);
            let sample = RotationSample {
                generation: frame.generation,
                line_degrees,
                goal_degrees,
                sample_us: frame.sample_us,
            };

            let Some(last_sample) = last_sample else {

                self.clear_tracking();
                self.last_sample = Some(sample);
                return GeneratorSkillCheckDecision::Hold;

            };
            let Some(elapsed_us) = frame.sample_us.checked_sub(last_sample.sample_us) else {

                self.clear_tracking();
                return GeneratorSkillCheckDecision::Hold;

            };
            if elapsed_us == 0 {
                return GeneratorSkillCheckDecision::Hold;
            }
            if elapsed_us > __max_sample_gap_us
                || signed_angle_delta(last_sample.goal_degrees, goal_degrees).abs() > 0.25
            {

                self.clear_tracking();
                self.last_sample = Some(sample);
                return GeneratorSkillCheckDecision::Hold;

            }

            let movement = signed_angle_delta(last_sample.line_degrees, line_degrees);
            if movement.abs() < __arm_movement_degrees {
                // repeated polls are not new motion samples.
                return self.target_decision(frame, inside_target);
            }
            if movement.abs() > __max_sample_movement_degrees {

                self.clear_tracking();
                self.last_sample = Some(sample);
                return GeneratorSkillCheckDecision::Hold;

            }

            let direction = movement.signum();
            self.last_sample = Some(sample);
            self.degrees_per_us = Some(movement / elapsed_us as f32);
            self.sample_gap_us = elapsed_us;
            if self.motion_direction == Some(direction) {
                self.motion_samples = self.motion_samples.saturating_add(1);
            } else {

                self.armed_generation = None;
                self.motion_direction = Some(direction);
                self.motion_samples = 1;
                self.target_entered_at_us = None;

            }
            if self.motion_samples >= __arm_motion_samples {
                self.armed_generation = Some(frame.generation);
            }
            if self.armed_generation != Some(frame.generation) {

                self.target_entered_at_us = None;
                return GeneratorSkillCheckDecision::Hold;

            }

            self.target_decision(frame, inside_target)

        }

        fn target_window(&mut self, frame: GeneratorSkillCheckFrame) -> (f32, f32) {

            if let Some((generation, window)) = self.selected_window
                && generation == frame.generation
            {
                return window;
            }
            let window = match frame.skill_check_mode {

                Some(SkillCheckMode::Randomize) => self.random_legit_window(frame),
                Some(SkillCheckMode::Legit) => {
                    (__legit_target_start_degrees, __legit_target_end_degrees)
                }
                Some(SkillCheckMode::Perfect) => {
                    (__perfect_target_start_degrees, __perfect_target_end_degrees)
                }
                None if frame.perfect_skill_check => {
                    (__perfect_target_start_degrees, __perfect_target_end_degrees)
                }
                None => (__normal_target_start_degrees, __normal_target_end_degrees),

            };
            self.selected_window = Some((frame.generation, window));
            window

        }

        fn random_legit_window(&mut self, frame: GeneratorSkillCheckFrame) -> (f32, f32) {

            let mut os_bytes = [0_u8; 8];
            let os_random = if OsRng.try_fill_bytes(&mut os_bytes).is_ok() {
                u64::from_le_bytes(os_bytes)
            } else {
                0
            };
            self.random_state = self
                .random_state
                .wrapping_add(frame.sample_us)
                .wrapping_add(frame.generation)
                .wrapping_add(0x9e3779b97f4a7c15);
            let mut choice = self.random_state ^ os_random;
            choice = (choice ^ (choice >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            choice = (choice ^ (choice >> 27)).wrapping_mul(0x94d049bb133111eb);
            choice ^= choice >> 31;

            let safe_start = __legit_target_start_degrees + __random_target_margin_degrees;
            let safe_end = __legit_target_end_degrees - __random_target_margin_degrees;
            let travel = safe_end - safe_start - __random_target_width_degrees;
            let unit = (choice >> 40) as f32 / ((1_u32 << 24) - 1) as f32;
            let start = safe_start + travel * unit;

            (start, start + __random_target_width_degrees)

        }

        pub(crate) fn commit(&mut self, generation: u64) {

            self.consumed_generation = Some(generation);

        }

        pub(crate) fn status(&self, generation: u64) -> Option<GeneratorSkillCheckStatus> {

            if self.consumed_generation == Some(generation) {
                Some(GeneratorSkillCheckStatus::Submitted)
            } else if self.cancelled_generation == Some(generation) {
                Some(GeneratorSkillCheckStatus::Cancelled)
            } else {
                None
            }

        }

        pub(crate) fn reset(&mut self) {

            self.cancelled_generation = None;
            self.consumed_generation = None;
            self.selected_window = None;
            self.clear_tracking();

        }

        pub(crate) fn cancel(&mut self) {

            if let Some(sample) = self.last_sample {
                self.cancelled_generation = Some(sample.generation);
            }
            self.clear_tracking();

        }

        pub(crate) fn pause(&mut self) {

            self.clear_tracking();

        }

        fn clear_tracking(&mut self) {

            self.armed_generation = None;
            self.last_sample = None;
            self.motion_direction = None;
            self.motion_samples = 0;
            self.degrees_per_us = None;
            self.sample_gap_us = 0;
            self.target_entered_at_us = None;

        }

        fn target_decision(
            &mut self,
            frame: GeneratorSkillCheckFrame,
            inside_target: bool,
        ) -> GeneratorSkillCheckDecision {

            if self.armed_generation != Some(frame.generation) || !inside_target {

                self.target_entered_at_us = None;
                return GeneratorSkillCheckDecision::Hold;

            }
            if self.target_entered_at_us.is_none() && frame.sample_age_us > __max_sample_gap_us / 2 {
                return GeneratorSkillCheckDecision::Hold;
            }
            let entered_at = *self.target_entered_at_us.get_or_insert(frame.sample_us);
            let delay_us = u64::from(frame.skill_check_delay_ms.min(500)) * 1_000;
            let mut closing = false;
            if let Some(speed) = self.degrees_per_us.filter(|speed| speed.abs() > f32::EPSILON) {

                let (start, end) = self.target_window(frame);
                let relative = (frame.line_degrees.unwrap() - frame.goal_degrees.unwrap()).rem_euclid(360.0);
                let remaining = if speed > 0.0 { end - relative } else { relative - start };
                let remaining_us = remaining.max(0.0) / speed.abs();
                // prediction can reject an expired sample, never enter an unseen target.
                if frame.sample_age_us as f32 > remaining_us {

                    self.target_entered_at_us = None;
                    return GeneratorSkillCheckDecision::Hold;

                }
                closing =
                    remaining_us <= frame.sample_age_us.saturating_add(self.sample_gap_us).saturating_add(1_000) as f32;

            }
            if frame.sample_us.saturating_sub(entered_at) >= delay_us || closing {
                GeneratorSkillCheckDecision::Fire
            } else {
                GeneratorSkillCheckDecision::Hold
            }

        }
    }

    const __arm_movement_degrees: f32 = 0.25;
    const __arm_motion_samples: u8 = 2;
    const __max_sample_movement_degrees: f32 = 90.0;
    const __max_sample_gap_us: u64 = 50_000;
    const __legit_target_end_degrees: f32 = 155.0;
    const __legit_target_start_degrees: f32 = 120.0;
    const __normal_target_end_degrees: f32 = 116.0;
    const __normal_target_start_degrees: f32 = 102.0;
    const __perfect_target_end_degrees: f32 = 114.0;
    const __perfect_target_start_degrees: f32 = 104.0;
    const __random_target_margin_degrees: f32 = 4.0;
    const __random_target_width_degrees: f32 = 10.0;

    fn angle_inside(angle: f32, start: f32, end: f32) -> bool {

        let angle = angle.rem_euclid(360.0);
        let start = start.rem_euclid(360.0);
        let end = end.rem_euclid(360.0);
        if start > end {
            angle >= start || angle <= end
        } else {
            angle >= start && angle <= end
        }

    }

    fn signed_angle_delta(from: f32, to: f32) -> f32 {

        (to - from + 180.0).rem_euclid(360.0) - 180.0

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/actions/generator.services/generator_skill_check/inline_tests.rs"]
    mod tests;
}

mod generator_skill_check_observer {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use crate::offsets;
    use crate::process::{ProcessIo, TargetProcess, read_value};
    use crate::sdk::Instance;
    use crate::services::players::PlayerKey;
    use crate::shared::latest_slot::LatestSlot;

    const __discovery_interval: Duration = Duration::from_millis(250);

    mod skill_check_reader {
        use super::*;

        pub(super) struct Reader {
            started_at: Instant,
            generation: u64,
            active: bool,
            check: usize,
            last_rotations: Option<(f32, f32)>,
            restart_line: Option<f32>,
            last_discovery: Option<Instant>,
            mapping: GeneratorSkillCheckMapping,
            player: PlayerKey,
            character: usize,
        }

        impl Reader {
            pub(super) fn new(started_at: Instant) -> Self {

                Self {
                    started_at,
                    generation: 0,
                    active: false,
                    check: 0,
                    last_rotations: None,
                    restart_line: None,
                    last_discovery: None,
                    mapping: GeneratorSkillCheckMapping::default(),
                    player: PlayerKey::default(),
                    character: 0,
                }

            }

            #[cfg(test)]
            pub(super) fn set_generation_for_test(&mut self, generation: u64) {

                self.generation = generation;

            }

            pub(super) fn read(
                &mut self,
                process: &dyn ProcessIo,
                request: GeneratorSkillCheckRequest,
            ) -> GeneratorSkillCheckObservation {

                if request.player != self.player || request.character != self.character {

                    self.player = request.player;
                    self.character = request.character;
                    self.mapping = GeneratorSkillCheckMapping::default();
                    self.clear_active_check();
                    self.last_discovery = None;

                }
                if !current_character(process, self.player, self.character) {
                    return self.unavailable();
                }
                let now = Instant::now();
                if !self.mapping.has_candidate()
                    || self
                        .last_discovery
                        .is_none_or(|last| now.saturating_duration_since(last) >= __discovery_interval)
                {

                    self.mapping = find_mapping(process, self.player.player_address).unwrap_or_default();
                    self.last_discovery = Some(now);

                }
                let sample_started = Instant::now();
                let selection = select_active(process, self.mapping);
                let candidate = selection.ok().flatten();
                let rotations = candidate.and_then(|candidate| read_rotations(process, candidate));
                let consistent = selection.is_ok()
                    && (candidate.is_none() || rotations.is_some())
                    && select_active(process, self.mapping) == selection;
                if !current_character(process, self.player, self.character) {
                    return self.unavailable();
                }
                let observed_at = Instant::now();
                let read_span = observed_at.saturating_duration_since(sample_started);
                let reliable = consistent && read_span <= Duration::from_millis(25);
                // unknown reads must not rearm an already submitted check.
                if reliable {

                    let active = candidate.is_some();
                    let check = candidate.map_or(0, |candidate| candidate.check);
                    let replaced = active && (!self.active || self.check != check);
                    let restarted = active && !replaced && rotations.is_some_and(|current| self.restarted(current));
                    if replaced || restarted {

                        self.generation = self.generation.wrapping_add(1).max(1);
                        self.restart_line = None;

                    }
                    self.active = active;
                    self.check = check;
                    self.last_rotations = rotations;
                    if !active {
                        self.restart_line = None;
                    }

                } else {

                    self.last_rotations = None;
                    self.restart_line = None;

                }
                GeneratorSkillCheckObservation {
                    player: self.player,
                    character: self.character,
                    active: reliable && self.active,
                    generation: self.generation,
                    goal_degrees: rotations.map(|(goal, _)| goal),
                    line_degrees: rotations.map(|(_, line)| line),
                    mapped: reliable && candidate.is_some() && rotations.is_some(),
                    observed_at: Some(observed_at),
                    sample_us: observed_at.saturating_duration_since(self.started_at).as_micros().min(u64::MAX as u128)
                        as u64,
                    read_span_us: read_span.as_micros().min(u64::MAX as u128) as u64,
                }

            }

            fn restarted(&mut self, (_, line): (f32, f32)) -> bool {

                let Some((_, previous_line)) = self.last_rotations else {
                    return false;
                };
                if let Some(reset) = self.restart_line {

                    if line > reset + 0.25 && line < 90.0 {
                        return true;
                    }
                    if (line - reset).abs() > 0.25 {
                        self.restart_line = None;
                    }

                }
                // confirm forward motion after a reset; one bad rotation must not unlock Space.
                if (0.0..=45.0).contains(&line) && (90.0..315.0).contains(&previous_line) {
                    self.restart_line = Some(line);
                }
                false

            }

            fn unavailable(&mut self) -> GeneratorSkillCheckObservation {

                self.mapping = GeneratorSkillCheckMapping::default();
                self.last_discovery = None;
                self.last_rotations = None;
                self.restart_line = None;
                GeneratorSkillCheckObservation {
                    player: self.player,
                    character: self.character,
                    active: false,
                    generation: self.generation,
                    ..Default::default()
                }

            }

            fn clear_active_check(&mut self) {

                self.active = false;
                self.check = 0;
                self.last_rotations = None;
                self.restart_line = None;

            }
        }
    }
    use skill_check_reader::Reader;

    #[derive(Clone, Copy, Debug)]
    struct GeneratorSkillCheckRequest {
        player: PlayerKey,
        character: usize,
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub(crate) struct GeneratorSkillCheckObservation {
        pub(crate) player: PlayerKey,
        pub(crate) character: usize,
        pub(crate) active: bool,
        pub(crate) generation: u64,
        pub(crate) goal_degrees: Option<f32>,
        pub(crate) line_degrees: Option<f32>,
        pub(crate) mapped: bool,
        pub(crate) observed_at: Option<Instant>,
        pub(crate) sample_us: u64,
        pub(crate) read_span_us: u64,
    }

    #[derive(Debug, Default)]
    struct GeneratorSkillCheckMailbox {
        request: LatestSlot<GeneratorSkillCheckRequest>,
        result: LatestSlot<GeneratorSkillCheckObservation>,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    struct GeneratorSkillCheckCandidate {
        player: usize,
        gui: usize,
        check: usize,
        goal: usize,
        line: usize,
        prompt: usize,
    }

    #[derive(Clone, Copy, Debug, Default)]
    struct GeneratorSkillCheckMapping {
        candidates: [GeneratorSkillCheckCandidate; 2],
    }

    pub(crate) struct GeneratorSkillCheckObserver {
        mailbox: Arc<GeneratorSkillCheckMailbox>,
        running: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    }

    impl GeneratorSkillCheckObserver {
        pub(crate) fn spawn(process: TargetProcess) -> Result<Self, String> {

            let mailbox = Arc::new(GeneratorSkillCheckMailbox::default());
            let worker_mailbox = Arc::clone(&mailbox);
            let running = Arc::new(AtomicBool::new(true));
            let worker_running = Arc::clone(&running);
            let thread = thread::Builder::new()
                .name("a7omic-violence-generator-skill-check".to_string())
                .spawn(move || {

                    let mut reader = Reader::new(Instant::now());

                    while worker_running.load(Ordering::Acquire) {

                        let Some(request) = worker_mailbox.request.wait(Duration::from_millis(10)) else {
                            continue;
                        };
                        if !worker_running.load(Ordering::Acquire) {
                            break;
                        }
                        let observation = reader.read(&process, request);
                        if !worker_running.load(Ordering::Acquire) {
                            break;
                        }
                        worker_mailbox.result.publish(observation);

                    }

                })
                .map_err(|error| {
                    format!("violence district generator skill-check observer could not start: {error}")
                })?;

            Ok(Self { mailbox, running, thread: Some(thread) })

        }

        pub(crate) fn refresh(&self, player: PlayerKey, character: usize) -> Option<GeneratorSkillCheckObservation> {

            self.mailbox.request.publish(GeneratorSkillCheckRequest { player, character });
            self.mailbox
                .result
                .take()
                .filter(|observation| {
                    observation.player == player && observation.character == character
                })

        }

        pub(crate) fn stopped(&self) -> bool {

            self.thread.as_ref().is_some_and(JoinHandle::is_finished)

        }
    }

    impl Drop for GeneratorSkillCheckObserver {
        fn drop(&mut self) {

            self.running.store(false, Ordering::Release);
            self.mailbox.request.wake();
            // the worker owns its reader until its current bounded sample ends.
            self.thread.take();

        }
    }

    impl GeneratorSkillCheckCandidate {
        fn complete(self) -> bool {

            self.player != 0 && self.gui != 0 && self.prompt != 0 && self.check != 0 && self.goal != 0 && self.line != 0

        }
    }

    impl GeneratorSkillCheckMapping {
        fn has_candidate(self) -> bool {

            self.candidates.into_iter().any(|candidate| candidate.complete())

        }
    }

    fn find_mapping(process: &dyn ProcessIo, player: usize) -> Option<GeneratorSkillCheckMapping> {

        if player == 0 {
            return None;
        }
        let gui = Instance::new(process, player).find_child("PlayerGui").ok().flatten()?;
        let candidates = [
            find_candidate(process, player, gui.address, "SkillCheckPromptGui"),
            find_candidate(process, player, gui.address, "SkillCheckPromptGui-con"),
        ];
        let mapping = GeneratorSkillCheckMapping { candidates };
        mapping.has_candidate().then_some(mapping)

    }

    fn find_candidate(process: &dyn ProcessIo, player: usize, gui: usize, name: &str) -> GeneratorSkillCheckCandidate {

        let Some(prompt) = Instance::new(process, gui).find_child(name).ok().flatten() else {
            return GeneratorSkillCheckCandidate::default();
        };
        let Some(check) = prompt.find_child("Check").ok().flatten() else {
            return GeneratorSkillCheckCandidate::default();
        };
        let Some(goal) = check.find_child("Goal").ok().flatten() else {
            return GeneratorSkillCheckCandidate::default();
        };
        let Some(line) = check.find_child("Line").ok().flatten() else {
            return GeneratorSkillCheckCandidate::default();
        };
        GeneratorSkillCheckCandidate {
            player,
            gui,
            check: check.address,
            goal: goal.address,
            line: line.address,
            prompt: prompt.address,
        }

    }

    fn select_active(
        process: &dyn ProcessIo,
        mapping: GeneratorSkillCheckMapping,
    ) -> Result<Option<GeneratorSkillCheckCandidate>, ()> {

        if !mapping.has_candidate() {
            return Err(());
        }
        let mut selected = None;
        for candidate in mapping.candidates {

            if !candidate.complete() {
                continue;
            }
            if !read_active(process, candidate).ok_or(())? {
                continue;
            }
            if selected.is_some_and(|current| current != candidate) {
                return Err(());
            }
            selected = Some(candidate);

        }
        Ok(selected)

    }

    fn read_active(process: &dyn ProcessIo, candidate: GeneratorSkillCheckCandidate) -> Option<bool> {

        if !candidate.complete() {
            return Some(false);
        }
        for (child, parent) in [
            (candidate.gui, candidate.player),
            (candidate.prompt, candidate.gui),
            (candidate.check, candidate.prompt),
            (candidate.goal, candidate.check),
            (candidate.line, candidate.check),
        ] {
            if read_value::<usize>(process, child + offsets::instance::__parent).ok()? != parent {
                return None;
            }
        }
        let prompt_enabled = read_bool(process, candidate.prompt + offsets::gui_object::__enabled)?;
        let check_visible = read_bool(process, candidate.check + offsets::gui_object::__visible)?;
        let goal_visible = read_bool(process, candidate.goal + offsets::gui_object::__visible)?;
        let line_visible = read_bool(process, candidate.line + offsets::gui_object::__visible)?;
        Some(prompt_enabled && check_visible && goal_visible && line_visible)

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/actions/generator.services/generator_skill_check_observer/inline_visibility_tests.rs"]
    mod visibility_tests;

    fn read_rotation(process: &dyn ProcessIo, address: usize) -> Option<f32> {

        read_value::<f32>(process, address + offsets::gui_object::__rotation)
            .ok()
            .filter(|value| value.is_finite())

    }

    fn read_rotations(process: &dyn ProcessIo, candidate: GeneratorSkillCheckCandidate) -> Option<(f32, f32)> {

        for _ in 0..3 {

            let goal = read_rotation(process, candidate.goal)?;
            let line = read_rotation(process, candidate.line)?;
            if read_rotation(process, candidate.goal) == Some(goal)
                && read_rotation(process, candidate.line) == Some(line)
            {
                return Some((goal, line));
            }

        }
        None

    }

    fn current_character(process: &dyn ProcessIo, player: PlayerKey, character: usize) -> bool {

        player.player_address != 0
            && player.generation != 0
            && character != 0
            && read_value::<usize>(process, player.player_address + offsets::player::__model_instance)
                .is_ok_and(|current| current == character)

    }

    fn read_bool(process: &dyn ProcessIo, address: usize) -> Option<bool> {

        read_value::<u8>(process, address).ok().and_then(|value| match value {

            0 => Some(false),
            1 => Some(true),
            _ => None,

        })

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/actions/generator.services/generator_skill_check_observer/inline_tests.rs"]
    mod tests;
}

mod generator_skill_check_runtime {
    use std::time::{Duration, Instant};

    use crate::games::game_runtime::GameModifierHost;
    use crate::services::players::{PlayerKey, PlayerLifeState};
    use crate::settings::ViolenceDistrictWorldSettings;

    use super::action_status::Failure;
    use super::action_types::Action;
    use super::generator_skill_check::{
        GeneratorSkillCheckDecision, GeneratorSkillCheckEngine, GeneratorSkillCheckFrame, GeneratorSkillCheckStatus,
    };
    use super::generator_skill_check_observer::{GeneratorSkillCheckObservation, GeneratorSkillCheckObserver};

    const __key: u16 = 0x20;
    const __key_hold_ms: u16 = 30;
    const __sample_max_age: Duration = Duration::from_millis(50);

    #[derive(Default)]
    pub(crate) struct GeneratorSkillCheckRuntime {
        engine: GeneratorSkillCheckEngine,
        observer: Option<GeneratorSkillCheckObserver>,
        identity: Option<(PlayerKey, usize)>,
        last_observed: Option<Instant>,
        last_read_span_us: u64,
        note: Option<&'static str>,
    }

    impl GeneratorSkillCheckRuntime {
        pub(super) fn update(
            &mut self,
            host: &mut dyn GameModifierHost,
            settings: ViolenceDistrictWorldSettings,
            in_generator_range: bool,
            action_context: Option<Action>,
            auto_wiggle: bool,
            input_allowed: bool,
            now: Instant,
        ) -> Result<(), Failure> {

            let enabled =
                settings.auto_generator || settings.auto_skill_check || settings.auto_heal_skill_check || auto_wiggle;
            if !enabled {

                self.reset();
                return Ok(());

            }
            if !input_allowed {

                self.engine.pause();
                self.note = Some("Paused: game input is not focused or another action owns it");
                return Ok(());

            }
            self.note.get_or_insert("Waiting for the current survivor and skill-check prompt");
            let Some(local) = host.local_snapshot() else {

                self.engine.pause();
                self.note = Some("Waiting for the current survivor and skill-check prompt");
                return Ok(());

            };
            let identity = (local.key, local.character_address);
            if self.identity != Some(identity) {

                self.engine.reset();
                self.last_observed = None;
                self.identity = Some(identity);
                self.note = Some("Waiting for the current survivor and skill-check prompt");

            }
            let now_ms = crate::shared::time::unix_ms();
            let observed_context = action_context;
            let action_context = observed_context.or_else(|| state_context(local.life_state));
            let state_action = state_action(action_context, local.life_state);
            if let Err(reason) = check_context(observed_context, state_action, &local, now_ms) {

                self.engine.pause();
                self.note = Some(reason);
                return Ok(());

            }
            if self.observer.as_ref().is_some_and(GeneratorSkillCheckObserver::stopped) {

                self.observer = None;
                self.last_observed = None;
                self.engine.reset();

            }
            if self.observer.is_none() {
                self.observer =
                    Some(host.clone_reader().and_then(GeneratorSkillCheckObserver::spawn).map_err(|error| {

                        self.engine.pause();
                        Failure::Observation(error.into())

                    })?);
            }
            let observation =
                self.observer.as_ref().and_then(|observer| observer.refresh(local.key, local.character_address));
            // the control tick can predate a completed worker sample.
            let Some((observation, sample_age_us)) = self.accept_sample(observation, Instant::now().max(now)) else {
                return Ok(());
            };
            let local_is_survivor =
                check_context(observed_context, state_action, &local, crate::shared::time::unix_ms()).is_ok();
            let context_allowed = context_allowed(settings, in_generator_range, action_context, auto_wiggle);
            let decision = self.engine.update(GeneratorSkillCheckFrame {
                active: observation.active,
                enabled,
                generation: observation.generation,
                goal_degrees: observation.goal_degrees,
                in_generator_range: context_allowed,
                input_allowed,
                line_degrees: observation.line_degrees,
                local_is_survivor,
                mapped: observation.mapped,
                perfect_skill_check: settings.perfect_skill_check,
                skill_check_mode: settings.skill_check_mode,
                sample_age_us,
                sample_us: observation.sample_us,
                skill_check_delay_ms: settings.skill_check_delay_ms,
            });
            self.note = Some(self.check_note(observation, local_is_survivor, context_allowed));
            if decision == GeneratorSkillCheckDecision::Fire {
                match host.press_key(__key, __key_hold_ms) {

                    Ok(true) => {

                        self.engine.commit(observation.generation);
                        self.note = Some("Space submitted; the skill-check result is unconfirmed");

                    }
                    Ok(false) => {

                        self.engine.cancel();
                        self.note = Some("Input rejected or Space is already held; this check is cancelled");

                    }
                    Err(error) => {

                        self.engine.cancel();
                        self.note = Some("Input submission failed; this skill check is cancelled");
                        return Err(Failure::Input(error));

                    }

                }
            }
            Ok(())

        }

        fn accept_sample(
            &mut self,
            observation: Option<GeneratorSkillCheckObservation>,
            now: Instant,
        ) -> Option<(GeneratorSkillCheckObservation, u64)> {

            let Some(observation) = observation else {

                if self.last_observed.is_none_or(|last| sample_age(last, now, self.last_read_span_us).is_none()) {

                    self.engine.pause();
                    self.note = Some("Waiting for a fresh skill-check sample");

                }
                return None;

            };
            if self.last_observed.is_some_and(|last| sample_age(last, now, self.last_read_span_us).is_none()) {

                self.engine.pause();
                self.note = Some("Waiting for a fresh skill-check sample");

            }
            let age = observation.observed_at.and_then(|at| sample_age(at, now, observation.read_span_us));
            let Some(age) = age else {

                self.engine.pause();
                self.note = Some("Waiting for a fresh skill-check sample");
                return None;

            };
            self.last_observed = observation.observed_at;
            self.last_read_span_us = observation.read_span_us;
            Some((observation, age))

        }

        pub(crate) fn reset(&mut self) {

            self.engine.reset();
            self.observer = None;
            self.identity = None;
            self.last_observed = None;
            self.last_read_span_us = 0;
            self.note = None;

        }

        pub(super) fn note(&self) -> Option<&'static str> {

            self.note

        }

        fn check_note(
            &self,
            observation: GeneratorSkillCheckObservation,
            local_is_survivor: bool,
            context_allowed: bool,
        ) -> &'static str {

            if !local_is_survivor {
                return "Waiting for the current survivor state";
            }
            if !observation.active {
                return "Waiting for a visible skill check";
            }
            if !observation.mapped {
                return "Waiting for readable skill-check geometry";
            }
            match self.engine.status(observation.generation) {

                Some(GeneratorSkillCheckStatus::Submitted) => {
                    "Space submitted; the skill-check result is unconfirmed"
                }
                Some(GeneratorSkillCheckStatus::Cancelled) => {
                    "This skill check was cancelled; waiting for the next check"
                }
                None if !context_allowed => "Waiting for an enabled action context and range",
                None => "Tracking the candidate skill-check window",

            }

        }
    }

    fn sample_age(observed_at: Instant, now: Instant, read_span_us: u64) -> Option<u64> {

        let age = now.checked_duration_since(observed_at)?.checked_add(Duration::from_micros(read_span_us))?;
        (age <= __sample_max_age).then(|| age.as_micros() as u64)

    }

    fn prompt_allowed(settings: ViolenceDistrictWorldSettings, in_generator_range: bool) -> bool {

        settings.auto_skill_check || (settings.auto_generator && in_generator_range)

    }

    fn state_action(context: Option<Action>, life_state: PlayerLifeState) -> Action {

        match context {

            Some(Action::Heal) if life_state == PlayerLifeState::Downed => Action::SelfHeal,
            Some(Action::Heal) => Action::Heal,
            Some(Action::SelfHeal) => Action::SelfHeal,
            Some(Action::SelfRescue) => Action::SelfRescue,
            Some(Action::Wiggle) => Action::Wiggle,
            _ => Action::Repair,

        }

    }

    fn state_context(life_state: PlayerLifeState) -> Option<Action> {

        match life_state {

            PlayerLifeState::Downed => Some(Action::SelfHeal),
            PlayerLifeState::Hooked => Some(Action::SelfRescue),
            PlayerLifeState::Carried => Some(Action::Wiggle),
            _ => None,

        }

    }

    fn check_context(
        observed_context: Option<Action>,
        state_action: Action,
        local: &crate::services::players::PlayerSnapshot,
        now_ms: u64,
    ) -> Result<(), &'static str> {

        match observed_context {

            Some(action) => action.check_prompt(local, now_ms),
            None => state_action.check_local(local, now_ms),

        }

    }

    fn context_allowed(
        settings: ViolenceDistrictWorldSettings,
        in_generator_range: bool,
        context: Option<Action>,
        auto_wiggle: bool,
    ) -> bool {

        if settings.auto_skill_check {
            return true;
        }
        match context {

            Some(Action::Repair) => settings.auto_generator,
            Some(Action::Heal | Action::SelfHeal) => settings.auto_heal_skill_check,
            Some(Action::Wiggle) => auto_wiggle,
            None => prompt_allowed(settings, in_generator_range),
            _ => false,

        }

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/actions/generator.services/generator_skill_check_runtime/inline_tests.rs"]
    mod tests;
}
