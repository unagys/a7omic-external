mod action_feedback {
    use crate::services::players::{PlayerLifeState, PlayerRosterSnapshot, PlayerSnapshot};
    use crate::services::world::{PalletState, WorldEntityKind, WorldSnapshot};

    use super::action_types::{Action, Target, current_player, fresh_state};
    use super::player_role::{ViolenceDistrictRole, detect_player_role};

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Value {
        Player(PlayerLifeState),
        Generator(Option<f32>, Option<u32>),
        Pallet(PalletState),
    }

    #[derive(Clone, Copy)]
    struct Sample {
        value: Value,
        at_ms: u64,
    }

    pub(super) struct Feedback {
        previous: Option<Sample>,
        submitted_at_ms: u64,
        hook_victim: Option<Target>,
    }

    impl Feedback {
        pub(super) fn capture(
            target: Target,
            local: &PlayerSnapshot,
            roster: &PlayerRosterSnapshot,
            world: Option<&WorldSnapshot>,
            now_ms: u64,
        ) -> Self {

            let hook_victim = hook_victim(target, local, roster, world, now_ms);
            Self {
                previous: hook_victim
                    .map(|target| read(target, local, roster, world, now_ms))
                    .unwrap_or_else(|| read(target, local, roster, world, now_ms)),
                submitted_at_ms: now_ms,
                hook_victim,
            }

        }

        pub(super) fn submitted(&mut self, at_ms: u64) {

            self.submitted_at_ms = at_ms;

        }

        pub(super) fn can_observe(&self, action: Action) -> bool {

            match (action, self.previous.map(|sample| sample.value)) {

                (Action::Repair, Some(Value::Generator(Some(_), _)))
                | (Action::Kick, Some(Value::Generator(_, _)))
                | (Action::Pallet, Some(Value::Pallet(_)))
                | (Action::Break, Some(Value::Pallet(PalletState::Dropped)))
                | (
                    Action::Heal
                    | Action::SelfHeal
                    | Action::Rescue
                    | Action::SelfRescue
                    | Action::Wiggle
                    | Action::Carry
                    | Action::Lunge,
                    Some(Value::Player(_)),
                ) => true,
                (Action::Hook, Some(Value::Player(_))) if self.hook_victim.is_some() => true,
                _ => false,

            }

        }

        pub(super) fn observe(
            &mut self,
            action: Action,
            target: Target,
            local: &PlayerSnapshot,
            roster: &PlayerRosterSnapshot,
            world: Option<&WorldSnapshot>,
            now_ms: u64,
        ) -> Option<&'static str> {

            let current = self
                .hook_victim
                .filter(|_| action == Action::Hook)
                .map(|target| read(target, local, roster, world, now_ms))
                .unwrap_or_else(|| read(target, local, roster, world, now_ms));
            let previous = self.previous;
            self.previous = current;
            let (previous, current) = (previous?, current?);
            if current.at_ms < previous.at_ms || (current.at_ms == previous.at_ms && current.value != previous.value) {

                self.previous = None;
                return None;

            }
            let max_gap = if matches!(current.value, Value::Player(_)) {
                100
            } else {
                1_000
            };
            if current.at_ms <= previous.at_ms
                || current.at_ms <= self.submitted_at_ms
                || current.at_ms - previous.at_ms > max_gap
            {
                return None;
            }
            changed(action, previous.value, current.value)

        }
    }

    fn hook_victim(
        target: Target,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        now_ms: u64,
    ) -> Option<Target> {

        let Target::World(key) = target else {
            return None;
        };
        let world = world.filter(|world| world.fresh(now_ms))?;
        if !world.entities.iter().any(|entity| entity.key == key && entity.kind == WorldEntityKind::Hook) {
            return None;
        }
        if detect_player_role(local) != ViolenceDistrictRole::Killer
            || local.control.carrying != Some(true)
            || !fresh_state(local.state_updated_at_ms, now_ms)
        {
            return None;
        }
        let carried_user_id = local.control.carried_user_id?;

        let mut candidates = roster.players.iter().filter(|player| {
            player.key != local.key
                && player.character_address != local.character_address
                && current_player(roster, player, now_ms)
                && detect_player_role(player) == ViolenceDistrictRole::Survivor
                && player.life_state == PlayerLifeState::Carried
                && player.user_id == Some(carried_user_id)
                && fresh_state(player.state_updated_at_ms, now_ms)
        });
        let player = candidates.next()?;
        candidates.next().is_none().then_some(Target::Player(player.key, player.character_address))

    }

    fn read(
        target: Target,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        now_ms: u64,
    ) -> Option<Sample> {

        match target {

            Target::Player(key, character) => {

                let player = if local.key == key {
                    local
                } else {
                    roster.players.iter().find(|player| player.key == key && current_player(roster, player, now_ms))?
                };
                if key.player_address == 0
                    || key.generation == 0
                    || character == 0
                    || player.character_address != character
                    || !fresh_state(player.state_updated_at_ms, now_ms)
                    || player.life_state == PlayerLifeState::Unknown
                {
                    return None;
                }
                Some(Sample {
                    value: Value::Player(player.life_state),
                    at_ms: player.state_updated_at_ms,
                })

            }
            Target::World(key) => {

                let world = world.filter(|world| world.fresh(now_ms))?;
                if key.address == 0 || key.generation == 0 {
                    return None;
                }
                let entity = world.entities.iter().find(|entity| entity.key == key)?;
                let value = match entity.kind {

                    WorldEntityKind::Generator => {

                        let progress =
                            entity.generator_progress.filter(|value| value.is_finite() && (0.0..=1.0).contains(value));
                        let kicks = entity.generator_activity.kicks;
                        if progress.is_none() && kicks.is_none() {
                            return None;
                        }
                        Value::Generator(progress, kicks)

                    }
                    WorldEntityKind::Pallet => Value::Pallet(entity.pallet_state?),
                    _ => return None,

                };
                Some(Sample { value, at_ms: world.updated_at_ms })

            }
            Target::Prompt(_, _) => None,

        }

    }

    fn changed(action: Action, previous: Value, current: Value) -> Option<&'static str> {

        use PlayerLifeState::{Alive, Carried, Downed, Hooked, Injured};
        use Value::{Generator, Pallet, Player};
        match (action, previous, current) {

            (Action::Heal | Action::SelfHeal, Player(Injured | Downed), Player(Alive)) => {
                Some("Selected player became healthy; healing attribution is unconfirmed")
            }
            (Action::Heal | Action::SelfHeal, Player(Downed), Player(Injured)) => {
                Some("Selected player recovered from downed; healing attribution is unconfirmed")
            }
            (Action::Rescue | Action::SelfRescue, Player(Hooked), Player(Alive | Injured | Downed)) => {
                Some("Selected player left the hook; rescue attribution is unconfirmed")
            }
            (Action::Wiggle, Player(Carried), Player(Alive | Injured | Downed)) => {
                Some("Local player is no longer carried; wiggle attribution is unconfirmed")
            }
            (Action::Carry, Player(Downed), Player(Carried)) => {
                Some("Selected survivor became carried; carrier ownership is unconfirmed")
            }
            (Action::Hook, Player(Carried), Player(Hooked)) => {
                Some("Selected survivor became hooked; hook attribution is unconfirmed")
            }
            (Action::Lunge, Player(Alive | Injured), Player(Downed)) => {
                Some("Selected survivor became downed; hit attribution is unconfirmed")
            }
            (Action::Repair, Generator(Some(before), _), Generator(Some(after), _)) if before < 1.0 && after == 1.0 => {
                Some("Selected generator completed; local contribution is unconfirmed")
            }
            (Action::Kick, Generator(_, Some(before)), Generator(_, Some(after))) if after > before => {
                Some("Selected generator kick count increased; local kick attribution is unconfirmed")
            }
            (Action::Kick, Generator(Some(before), _), Generator(Some(after), _)) if after < before => {
                Some("Selected generator lost progress; kick attribution is unconfirmed")
            }
            (Action::Pallet, Pallet(PalletState::Available), Pallet(PalletState::Dropped)) => {
                Some("Selected pallet became dropped; input attribution is unconfirmed")
            }
            (Action::Break, Pallet(PalletState::Dropped), Pallet(PalletState::Destroyed)) => {
                Some("Selected pallet Destroyed flag became true; local break attribution is unconfirmed")
            }
            _ => None,

        }

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/actions/interaction.services/action_feedback/inline_tests.rs"]
    mod tests;
}

mod action_observer {
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use crate::offsets;
    use crate::process::{ProcessIo, TargetProcess, read_value};
    use crate::services::players::PlayerKey;
    use crate::services::world::WorldEntityKey;
    use crate::shared::latest_slot::LatestSlot;

    use super::action_prompt::{Binding, Mapping, Progress, ReadError};
    use super::action_types::{Action, Offer};
    use super::gate_power::{self, Gate};

    const __discovery: Duration = Duration::from_millis(250);
    pub(super) const __max_age: Duration = Duration::from_millis(50);

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(super) enum Issue {
        Destroy(&'static str),
        Mapping(ReadError),
        PromptRoot(ReadError),
        Prompt {
            address: usize,
            action: Action,
            error: ReadError,
        },
        Progress(ReadError),
        SkillCheck(ReadError),
        GatePower(WorldEntityKey),
    }

    impl std::fmt::Display for Issue {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {

            match self {

                Self::Destroy(reason) => write!(formatter, "destroy action: {reason}"),
                Self::Mapping(error) => write!(formatter, "current player UI mapping: {error}"),
                Self::PromptRoot(error) => write!(formatter, "action prompt discovery: {error}"),
                Self::Prompt { address, action, error } => write!(formatter, "{action:?} prompt {address:#x}: {error}"),
                Self::Progress(error) => write!(formatter, "action progress: {error}"),
                Self::SkillCheck(error) => write!(formatter, "skill-check visibility: {error}"),
                Self::GatePower(key) => write!(
                formatter,
                "exit gate {:#x}: power state unavailable; no verified power signal",
                key.address
            ),

            }

        }
    }

    #[derive(Clone)]
    struct Request {
        player: PlayerKey,
        character: usize,
        gates: Arc<[WorldEntityKey]>,
        sprint: bool,
    }

    #[derive(Clone)]
    pub(super) struct Observation {
        pub player: PlayerKey,
        pub character: usize,
        pub offers: Arc<[Offer]>,
        pub issues: Arc<[Issue]>,
        pub progress: Option<Action>,
        pub progress_visible: bool,
        pub skill_check_visible: bool,
        pub reliable: bool,
        pub ui_readable: bool,
        pub sprint: super::sprint::State,
        pub observed_at: Instant,
        pub observed_at_ms: u64,
        pub read_span: Duration,
        pub gates: Arc<[Gate]>,
    }

    impl Observation {
        pub(super) fn fresh(&self, now: Instant) -> bool {

            now.checked_duration_since(self.observed_at)
                .and_then(|age| age.checked_add(self.read_span))
                .is_some_and(|age| age <= __max_age)

        }
    }

    #[derive(Default)]
    struct Mailbox {
        request: LatestSlot<Request>,
        result: LatestSlot<Observation>,
    }

    pub(super) struct ActionObserver {
        mailbox: Arc<Mailbox>,
        running: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    }

    impl ActionObserver {
        #[cfg(test)]
        pub(super) fn sample_for_test(sample: Observation) -> Self {

            let mailbox = Arc::new(Mailbox::default());
            mailbox.result.publish(sample);
            Self {
                mailbox,
                running: Arc::new(AtomicBool::new(false)),
                thread: None,
            }

        }

        pub(super) fn spawn(process: TargetProcess) -> Result<Self, String> {

            let mailbox = Arc::new(Mailbox::default());
            let worker = Arc::clone(&mailbox);
            let running = Arc::new(AtomicBool::new(true));
            let alive = Arc::clone(&running);
            let thread = thread::Builder::new()
                .name("a7omic-vd-actions".into())
                .spawn(move || {

                    let mut identity = None;
                    let mut mapping = Mapping::default();
                    let mut discovery = None;
                    let mut mapped = false;
                    let mut mapping_error = None;
                    let mut generation = 0_u64;
                    let mut active = HashMap::<usize, (bool, Action, Binding, u64)>::new();
                    let mut gates = Vec::new();
                    let mut interaction = None;
                    let mut gate_keys: Arc<[WorldEntityKey]> = Arc::from([]);
                    while alive.load(Ordering::Acquire) {

                        let Some(request) = worker.request.wait(Duration::from_millis(100)) else {
                            continue;
                        };
                        let now = Instant::now();
                        if identity != Some((request.player, request.character)) {

                            identity = Some((request.player, request.character));
                            mapping = Mapping::default();
                            active.clear();
                            discovery = None;
                            mapped = false;
                            mapping_error = None;

                        }
                        if !current(&process, &request) {
                            continue;
                        }
                        if discovery.is_none_or(|last: Instant| {
                            now.saturating_duration_since(last) >= __discovery
                        }) {

                            match Mapping::find(&process, request.player.player_address) {

                                Ok(next) => {

                                    retain_prompts(&next, &mut active);
                                    mapping = next;
                                    mapping_error = None;
                                    mapped = true;

                                }
                                Err(error) => {

                                    mapping_error = Some(error);
                                    mapped = false;

                                }

                            }
                            gates = gate_power::find(&process, &request.gates);
                            interaction = super::interaction_state::find(&process, request.character);
                            gate_keys = Arc::clone(&request.gates);
                            discovery = Some(now);

                        } else if gate_keys.as_ref() != request.gates.as_ref() {

                            gates = gate_power::find(&process, &request.gates);
                            gate_keys = Arc::clone(&request.gates);

                        }
                        let sample_started = Instant::now();
                        let mut reliable = mapped;
                        let mut offers = Vec::with_capacity(mapping.prompts.len());
                        let mut issues = Vec::new();
                        if !mapped {
                            issues.push(Issue::Mapping(mapping_error.unwrap_or(
                                ReadError::Missing {
                                    parent: request.player.player_address,
                                    name: "PlayerGui",
                                },
                            )));
                        }
                        let mut progress = Ok(Progress::Hidden);
                        let mut skill_check = Ok(false);
                        if mapped {

                            if let Some(error) = mapping.prompt_error {
                                issues.push(Issue::PromptRoot(error));
                            }
                            progress = mapping.progress(&process);
                            for prompt in &mapping.prompts {

                                let reading = prompt.read(&process);
                                let action = reading
                                    .as_ref()
                                    .ok()
                                    .and_then(|reading| reading.as_ref())
                                    .and_then(|binding| binding.action)
                                    .unwrap_or_else(|| {
                                        progress.unwrap_or_default().offer_action(prompt.action)
                                    });
                                match read_offer(
                                    prompt.address,
                                    action,
                                    reading,
                                    &mut active,
                                    &mut generation,
                                ) {

                                    Ok(Some(offer)) => offers.push(offer),
                                    Ok(None) => {}
                                    Err(issue) => issues.push(issue),

                                }

                            }
                            let continuation = match progress {

                                Ok(Progress::RecoveryOffer(address)) => {
                                    Some((address, Action::SelfHeal))
                                }
                                Ok(Progress::Active(Some(action))) if continuous(action) => {
                                    mapping.progress_address().map(|address| (address, action))
                                }
                                _ => None,

                            };
                            let continuation = continuation.and_then(|(address, action)| match mapping
                                .progress_binding(&process)
                            {

                                Ok(mut binding) => {

                                    binding.action = Some(action);
                                    Some((address, action, binding))

                                }
                                Err(error) => {

                                    issues.push(Issue::Progress(error));
                                    None

                                }

                            });
                            if let Some((address, action, binding)) = continuation
                                && !offers.iter().any(|offer| offer.action == action)
                            {
                                match read_offer(
                                    address,
                                    action,
                                    Ok(Some(binding)),
                                    &mut active,
                                    &mut generation,
                                ) {

                                    Ok(Some(offer)) => offers.push(offer),
                                    Ok(None) => {}
                                    Err(issue) => issues.push(issue),

                                }
                            } else if progress.is_ok()
                                && let Some(address) = mapping.progress_address()
                            {
                                let _ = read_offer(
                                    address,
                                    Action::SelfHeal,
                                    Ok(None),
                                    &mut active,
                                    &mut generation,
                                );
                            }
                            skill_check = mapping.skill_check_visible(&process);

                        }
                        reliable &= progress.is_ok();
                        if let Err(error) = progress {
                            issues.push(Issue::Progress(error));
                        }
                        let activity = interaction.and_then(|address| {

                            let value =
                                super::interaction_state::read(&process, request.character, address);
                            if value.is_none() {

                                reliable = false;
                                issues.push(Issue::Progress(ReadError::Changed(address)));

                            }
                            value

                        });
                        let progress =
                            super::interaction_state::merge(progress.unwrap_or_default(), activity);
                        let (progress_visible, progress) = match progress {

                            Progress::Active(action) => (true, action),
                            Progress::Hidden | Progress::Passive | Progress::RecoveryOffer(_) => {
                                (false, None)
                            }

                        };
                        reliable &= skill_check.is_ok();
                        if let Err(error) = skill_check {
                            issues.push(Issue::SkillCheck(error));
                        }
                        let gates = gate_power::read(&process, &gates);
                        let sprint = if request.sprint {

                            let player =
                                crate::sdk::Instance::new(&process, request.player.player_address)
                                    .typed_attributes()
                                    .ok()
                                    .flatten();
                            let character = crate::sdk::Instance::new(&process, request.character)
                                .typed_attributes()
                                .ok()
                                .flatten();
                            super::sprint::State {
                                toggle: player.and_then(|attributes| attributes.boolean("runtoggle")),
                                running: character
                                    .and_then(|attributes| attributes.boolean("IsRunning")),
                            }

                        } else {
                            super::sprint::State::default()
                        };
                        issues.extend(
                            gates
                                .iter()
                                .filter(|gate| gate.powered.is_none())
                                .map(|gate| Issue::GatePower(gate.key)),
                        );
                        if !current(&process, &request) {
                            continue;
                        }
                        let observed_at = Instant::now();
                        let observed_at_ms = crate::shared::time::unix_ms();
                        let read_span = observed_at.saturating_duration_since(sample_started);
                        worker.result.publish(Observation {
                            player: request.player,
                            character: request.character,
                            offers: offers.into(),
                            issues: issues.into(),
                            progress,
                            progress_visible,
                            skill_check_visible: skill_check.unwrap_or(false),
                            reliable: reliable && read_span <= __max_age,
                            ui_readable: reliable && read_span <= __max_age,
                            sprint,
                            observed_at,
                            observed_at_ms,
                            read_span,
                            gates,
                        });

                    }

                })
                .map_err(|error| format!("VD action observer could not start: {error}"))?;
            Ok(Self { mailbox, running, thread: Some(thread) })

        }

        pub(super) fn refresh(
            &self,
            player: PlayerKey,
            character: usize,
            gates: Arc<[WorldEntityKey]>,
            sprint: bool,
        ) -> Option<Observation> {

            self.mailbox.request.publish(Request { player, character, gates, sprint });
            self.mailbox.result.take().filter(|sample| sample.player == player && sample.character == character)

        }

        pub(super) fn stopped(&self) -> bool {

            self.thread.as_ref().is_some_and(JoinHandle::is_finished)

        }
    }

    impl Drop for ActionObserver {
        fn drop(&mut self) {

            self.running.store(false, Ordering::Release);
            self.mailbox.request.wake();
            self.thread.take();

        }
    }

    fn read_offer(
        address: usize,
        action: Action,
        binding: Result<Option<Binding>, ReadError>,
        active: &mut HashMap<usize, (bool, Action, Binding, u64)>,
        generation: &mut u64,
    ) -> Result<Option<Offer>, Issue> {

        let binding = binding.map_err(|error| Issue::Prompt { address, action, error })?;
        let Some(binding) = binding else {

            if let Some(previous) = active.get_mut(&address) {
                previous.0 = false;
            }
            return Ok(None);

        };
        let previous = active.entry(address).or_insert((false, action, Binding::default(), 0));
        if !previous.0 || previous.1 != action || previous.2 != binding {

            *generation = generation.wrapping_add(1).max(1);
            *previous = (true, action, binding, *generation);

        }
        Ok(Some(Offer {
            action,
            prompt: address,
            generation: previous.3,
            key: binding.key,
            mode: binding.mode,
            source: false,
        }))

    }

    fn retain_prompts(mapping: &Mapping, active: &mut HashMap<usize, (bool, Action, Binding, u64)>) {

        if mapping.prompt_error.is_none() {

            let progress = mapping.progress_address();
            active.retain(|address, _| {
                progress == Some(*address) || mapping.prompts.iter().any(|prompt| prompt.address == *address)
            });

        }

    }

    fn current(process: &dyn ProcessIo, request: &Request) -> bool {

        request.player.player_address != 0
            && request.player.generation != 0
            && request.character != 0
            && read_value::<usize>(process, request.player.player_address + offsets::player::__model_instance)
                .is_ok_and(|character| character == request.character)

    }

    fn continuous(action: Action) -> bool {

        matches!(
        action,
        Action::Repair
            | Action::Heal
            | Action::SelfHeal
            | Action::Rescue
            | Action::Gate
            | Action::Wiggle
    )

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/actions/interaction.services/action_observer/inline_tests.rs"]
    mod tests;
}

mod action_prompt {
    use crate::offsets;
    use crate::process::{ProcessIo, read_value};
    use crate::sdk::{Instance, read_string};
    use crate::settings::ViolenceDistrictInputMode;

    use super::action_types::Action;

    mod input {
        use super::{Action, Binding, ViolenceDistrictInputMode};

        pub(super) fn plain(text: &str) -> String {

            let mut result = String::with_capacity(text.len());
            let mut tag = false;
            for character in text.chars() {
                match character {

                    '<' => tag = true,
                    '>' => tag = false,
                    _ if !tag => result.push(character),
                    _ => {}

                }
            }
            result

        }

        pub(super) fn parse_binding(text: &str, key_label: bool) -> Binding {

            let upper = text.trim().to_ascii_uppercase();
            let (mode, label) = if upper == "HOLD" {
                (Some(ViolenceDistrictInputMode::Hold), "")
            } else if matches!(upper.as_str(), "PRESS" | "TAP") {
                (Some(ViolenceDistrictInputMode::Press), "")
            } else if let Some(label) = upper.strip_prefix("HOLD ") {
                (Some(ViolenceDistrictInputMode::Hold), label)
            } else if let Some(label) = upper.strip_prefix("PRESS ").or_else(|| upper.strip_prefix("TAP ")) {
                (Some(ViolenceDistrictInputMode::Press), label)
            } else {
                (None, upper.as_str())
            };
            let label = label.split(" TO ").next().unwrap_or(label).trim();
            let action = (upper.contains("RECOVER")
                || upper.contains("SELF HEAL")
                || upper.contains("SELF-HEAL")
                || upper.contains("HEAL YOURSELF"))
            .then_some(Action::SelfHeal);
            let bracketed =
                (label.starts_with('[') && label.ends_with(']')) || (label.starts_with('(') && label.ends_with(')'));
            let key = match label.trim_matches(['[', ']', '(', ')']) {

                "SPACE" | "SPACEBAR" => Some(0x20),
                "LMB" | "MOUSE1" | "MOUSE 1" | "LEFT MOUSE" | "MOUSEBUTTON1" => Some(0x01),
                "RMB" | "MOUSE2" | "MOUSE 2" | "RIGHT MOUSE" | "MOUSEBUTTON2" => Some(0x02),
                "SHIFT" | "LEFT SHIFT" => Some(0xA0),
                "CTRL" | "LEFT CTRL" => Some(0xA2),
                value
                    if (key_label || bracketed || mode.is_some())
                        && value.len() == 1
                        && value.as_bytes()[0].is_ascii_alphanumeric() =>
                {
                    Some(u16::from(value.as_bytes()[0]))
                }
                _ => None,

            };
            Binding { key, mode, action }

        }

        pub(super) fn parse_input_image(image: &str) -> Binding {

            // observed on the current game's visible self-rescue prompt.
            let key = match image.trim() {

                "rbxassetid://123571635310131" => Some(0x01),
                _ => None,

            };
            Binding { key, mode: None, action: None }

        }
    }
    use input::{parse_binding, parse_input_image, plain};

    mod prompt_read {
        use std::collections::VecDeque;

        use crate::offsets;
        use crate::process::ProcessIo;
        use crate::sdk::Instance;

        use super::{Label, Link, ReadError, class, is_gui, link};

        pub(super) fn find_labels(
            process: &dyn ProcessIo,
            root: usize,
            chain: &[Link],
        ) -> Result<Vec<Label>, ReadError> {

            let mut queue = VecDeque::from([(root, chain.to_vec(), 0)]);
            let mut labels = Vec::new();
            let mut visited = 0;
            while let Some((address, chain, depth)) = queue.pop_front() {

                visited += 1;
                if visited > 96 {
                    return Err(ReadError::Discovery(root));
                }
                let instance = Instance::new(process, address);
                let instance_class = class(instance)?;
                if matches!(instance_class.as_str(), "TextLabel" | "TextButton") {

                    let name =
                        instance.name().map_err(|_| ReadError::Name(address + offsets::instance::__name_container))?;
                    let key_label = matches!(
                name.to_ascii_lowercase().as_str(),
                "key" | "keycode" | "keybind" | "inputkey" | "keyboardkey"
            );
                    labels.push(Label { address, chain: chain.clone(), key_label, image: false });

                } else if matches!(instance_class.as_str(), "ImageLabel" | "ImageButton") {
                    labels.push(Label { address, chain: chain.clone(), key_label: false, image: true });
                }
                let children = instance.children_complete(24).map_err(|_| ReadError::Discovery(address))?;
                for child in children {

                    if !is_gui(&class(child)?) {
                        continue;
                    }
                    if depth >= 4 {
                        return Err(ReadError::Discovery(child.address));
                    }
                    let mut child_chain = chain.clone();
                    child_chain.push(link(child.address, address, Some(offsets::gui_object::__visible)));
                    queue.push_back((child.address, child_chain, depth + 1));

                }

            }
            Ok(labels)

        }
    }
    use prompt_read::find_labels;

    pub(crate) mod round {
        use super::*;

        #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
        pub(crate) struct Round {
            pub(crate) generators: Option<u32>,
            pub(crate) seconds: Option<u32>,
        }

        impl Round {
            pub(crate) fn label(self) -> Option<String> {

                match (self.generators, self.seconds) {

                    (Some(count), Some(seconds)) => Some(format!(
                "Generators {count} · {:02}:{:02}",
                seconds / 60,
                seconds % 60
            )),
                    (Some(count), None) => Some(format!("Generators {count} · Time unknown")),
                    (None, Some(seconds)) => Some(format!(
                "Generators unknown · {:02}:{:02}",
                seconds / 60,
                seconds % 60
            )),
                    (None, None) => None,

                }

            }
        }

        pub(crate) fn read(process: &dyn ProcessIo, data_model: usize, character: usize) -> Option<Round> {

            let players = Instance::new(process, data_model).find_class("Players").ok()??;
            let local = read_value::<usize>(process, players.address + offsets::player::__local_player).ok()?;
            let player = Instance::new(process, local);
            if local == 0
                || character == 0
                || player.class().ok()? != "Player"
                || player.parent().ok()??.address != players.address
                || player.model().ok()??.address != character
            {
                return None;
            }
            let result = read_player(process, player).ok()?;
            if read_value::<usize>(process, players.address + offsets::player::__local_player).ok()? != local
                || player.model().ok()??.address != character
                || players.parent().ok()??.address != data_model
            {
                return None;
            }
            Some(result)

        }

        pub(super) fn read_player(process: &dyn ProcessIo, player: Instance<'_>) -> Result<Round, ReadError> {

            let gui = player_gui(player)?;
            let root = child(gui, "Survivor")?;
            expect_class(root, "ScreenGui")?;
            let chain = [
                link(gui.address, player.address, None),
                link(root.address, gui.address, Some(offsets::gui_object::__enabled)),
            ];
            if !visible(process, &chain)? {
                return Ok(Round::default());
            }
            let generators =
                text(process, root, "Gen", "Gencount", &chain).ok().flatten().and_then(|text| count(&text));
            let seconds =
                text(process, root, "time", "TimerLabel", &chain).ok().flatten().and_then(|text| timer(&text));
            if !visible(process, &chain)? {
                return Err(ReadError::Changed(root.address));
            }
            expect_class(root, "ScreenGui")?;
            if root.name().ok().as_deref() != Some("Survivor") {
                return Err(ReadError::Changed(root.address));
            }
            Ok(Round { generators, seconds })

        }

        fn text(
            process: &dyn ProcessIo,
            root: Instance<'_>,
            group_name: &'static str,
            name: &'static str,
            chain: &[Link],
        ) -> Result<Option<String>, ReadError> {

            let group = child(root, group_name)?;
            gui_class(group)?;
            let label = child(group, name)?;
            expect_class(label, "TextLabel")?;
            let mut chain = chain.to_vec();
            chain.push(link(group.address, root.address, Some(offsets::gui_object::__visible)));
            chain.push(link(label.address, group.address, Some(offsets::gui_object::__visible)));
            if !visible(process, &chain)? {
                return Ok(None);
            }
            let address = label.address + offsets::gui_object::__text;
            let value = read_string(process, address).map_err(|_| ReadError::Text(address))?;
            if !visible(process, &chain)?
                || label.name().ok().as_deref() != Some(name)
                || group.name().ok().as_deref() != Some(group_name)
            {
                return Err(ReadError::Changed(label.address));
            }
            expect_class(label, "TextLabel")?;
            gui_class(group)?;
            Ok(Some(value))

        }

        fn count(text: &str) -> Option<u32> {

            let text = text.trim();
            (!text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()))
                .then(|| text.parse().ok())
                .flatten()

        }

        fn timer(text: &str) -> Option<u32> {

            let (minutes, seconds) = text.trim().split_once(':')?;
            if minutes.is_empty()
                || seconds.len() != 2
                || !minutes.bytes().chain(seconds.bytes()).all(|byte| byte.is_ascii_digit())
            {
                return None;
            }
            let seconds = count(seconds).filter(|seconds| *seconds < 60)?;
            count(minutes)?.checked_mul(60)?.checked_add(seconds)

        }
    }

    const __ui_children: usize = 256;

    #[derive(Clone, Copy)]
    struct Link {
        address: usize,
        parent: usize,
        visible: Option<usize>,
    }

    #[derive(Clone)]
    struct Label {
        address: usize,
        chain: Vec<Link>,
        key_label: bool,
        image: bool,
    }

    pub(super) struct Prompt {
        pub address: usize,
        pub action: Action,
        chain: Vec<Link>,
        labels: Vec<Label>,
        label_error: Option<ReadError>,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(super) enum ReadError {
        Parent(usize),
        Visibility(usize),
        Text(usize),
        Image(usize),
        Name(usize),
        Class(usize),
        KeyConflict(usize),
        ModeConflict(usize),
        Changed(usize),
        Discovery(usize),
        Missing { parent: usize, name: &'static str },
        Duplicate { parent: usize, name: &'static str },
    }

    impl std::fmt::Display for ReadError {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {

            match *self {

                Self::Parent(address) => write!(
                formatter,
                "ancestry is unreadable or changed at {address:#x}"
            ),
                Self::Visibility(address) => write!(
                formatter,
                "visibility is unreadable or invalid at {address:#x}"
            ),
                Self::Text(address) => write!(formatter, "text is unreadable at {address:#x}"),
                Self::Image(address) => write!(formatter, "input icon is unreadable at {address:#x}"),
                Self::Name(address) => write!(formatter, "instance name is unreadable at {address:#x}"),
                Self::Class(address) => write!(
                formatter,
                "instance class is unreadable or incompatible at {address:#x}"
            ),
                Self::KeyConflict(address) => {
                    write!(formatter, "visible key labels disagree at {address:#x}")
                }
                Self::ModeConflict(address) => write!(
                formatter,
                "visible press/hold labels disagree at {address:#x}"
            ),
                Self::Changed(address) => write!(
                formatter,
                "visibility changed during the read at {address:#x}"
            ),
                Self::Discovery(address) => {
                    write!(formatter, "UI discovery is incomplete at {address:#x}")
                }
                Self::Missing { parent, name } => {
                    write!(formatter, "required {name} is missing under {parent:#x}")
                }
                Self::Duplicate { parent, name } => write!(
                formatter,
                "multiple {name} instances exist under {parent:#x}"
            ),

            }

        }
    }

    pub(super) struct Mapping {
        pub prompts: Vec<Prompt>,
        pub prompt_error: Option<ReadError>,
        progress: Result<Option<Label>, ReadError>,
        progress_inputs: Result<Vec<Label>, ReadError>,
        checks: Result<Vec<Vec<Link>>, ReadError>,
    }

    impl Default for Mapping {
        fn default() -> Self {

            Self {
                prompts: Vec::new(),
                prompt_error: None,
                progress: Ok(None),
                progress_inputs: Ok(Vec::new()),
                checks: Ok(Vec::new()),
            }

        }
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub(super) struct Binding {
        pub key: Option<u16>,
        pub mode: Option<ViolenceDistrictInputMode>,
        pub action: Option<Action>,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub(super) enum Progress {
        #[default]
        Hidden,
        Passive,
        RecoveryOffer(usize),
        Active(Option<Action>),
    }

    impl Progress {
        pub(super) fn offer_action(self, action: Action) -> Action {

            if matches!(self, Self::RecoveryOffer(_)) && action == Action::Heal {
                Action::SelfHeal
            } else {
                action
            }

        }
    }

    impl Mapping {
        pub(super) fn find(process: &dyn ProcessIo, player: usize) -> Result<Self, ReadError> {

            let gui = player_gui(Instance::new(process, player))?;
            let gui_link = link(gui.address, player, None);
            let roots = named_children(gui)?;
            let mut mapping = Self::default();
            if let Err(error) = mapping.find_prompts(process, gui, gui_link, &roots) {
                mapping.prompt_error.get_or_insert(error);
            }
            mapping.progress = find_progress(gui, gui_link, &roots);
            mapping.progress_inputs = find_progress_inputs(process, gui, gui_link, &roots);
            mapping.checks = find_checks(gui, gui_link, &roots);
            Ok(mapping)

        }

        fn find_prompts(
            &mut self,
            process: &dyn ProcessIo,
            gui: Instance<'_>,
            gui_link: Link,
            roots: &[(Instance<'_>, String)],
        ) -> Result<(), ReadError> {

            let Some(root) = named(roots, gui.address, "pcprompts")? else {
                return Ok(());
            };
            expect_class(root, "ScreenGui")?;
            let frame = child(root, "Frame")?;
            gui_class(frame)?;
            let chain = vec![
            gui_link,
            link(
                root.address,
                gui.address,
                Some(offsets::gui_object::__enabled),
            ),
            link(
                frame.address,
                root.address,
                Some(offsets::gui_object::__visible),
            ),
        ];
            for child in frame.children_complete(__ui_children).map_err(|_| ReadError::Discovery(frame.address))? {

                let name = match child.name() {

                    Ok(name) => name,
                    Err(_) => {

                        self.prompt_error
                            .get_or_insert(ReadError::Name(child.address + offsets::instance::__name_container));
                        continue;

                    }

                };
                let Some(action) = Action::prompt(&name) else {
                    continue;
                };
                let class = gui_class(child);
                let mut chain = chain.clone();
                chain.push(link(child.address, frame.address, class.is_ok().then_some(offsets::gui_object::__visible)));
                let (labels, label_error) = match class.and_then(|()| find_labels(process, child.address, &chain)) {

                    Ok(labels) => (labels, None),
                    Err(error) => (Vec::new(), Some(error)),

                };
                self.prompts.push(Prompt { address: child.address, action, labels, label_error, chain });

            }
            Ok(())

        }

        pub(super) fn progress(&self, process: &dyn ProcessIo) -> Result<Progress, ReadError> {

            let Some(label) = self.progress.as_ref().map_err(|error| *error)? else {
                return Ok(Progress::Hidden);
            };
            if !visible(process, &label.chain)? {
                return Ok(Progress::Hidden);
            }
            let address = label.address + offsets::gui_object::__text;
            let text = read_string(process, address).map_err(|_| ReadError::Text(address))?;
            if !visible(process, &label.chain)? {
                return Err(ReadError::Changed(label.address));
            }
            let text = plain(&text);
            if text.trim().eq_ignore_ascii_case("RECOVER") {
                return Ok(Progress::RecoveryOffer(label.address));
            }
            if passive_progress(&text) {
                return Ok(Progress::Passive);
            }
            Ok(Progress::Active(Action::progress(&text)))

        }

        pub(super) fn skill_check_visible(&self, process: &dyn ProcessIo) -> Result<bool, ReadError> {

            let mut active = false;
            for chain in self.checks.as_ref().map_err(|error| *error)? {
                active |= visible(process, chain)?;
            }
            Ok(active)

        }

        pub(super) fn progress_address(&self) -> Option<usize> {

            self.progress.as_ref().ok().and_then(|label| label.as_ref()).map(|label| label.address)

        }

        pub(super) fn progress_binding(&self, process: &dyn ProcessIo) -> Result<Binding, ReadError> {

            read_labels(process, self.progress_inputs.as_ref().map_err(|error| *error)?)

        }
    }

    fn passive_progress(text: &str) -> bool {

        let text = text.trim().trim_end_matches('.').trim().to_ascii_uppercase();
        matches!(text.as_str(), "ANTI CAMP" | "ANTI-CAMP" | "FIND HELP")

    }

    fn player_gui(player: Instance<'_>) -> Result<Instance<'_>, ReadError> {

        let mut found = None;
        for child in player.children_complete(__ui_children).map_err(|_| ReadError::Discovery(player.address))? {

            if class(child)? != "PlayerGui" {
                continue;
            }
            if found.is_some() {
                return Err(ReadError::Duplicate { parent: player.address, name: "PlayerGui" });
            }
            found = Some(child);

        }
        found.ok_or(ReadError::Missing { parent: player.address, name: "PlayerGui" })

    }

    fn named_children(parent: Instance<'_>) -> Result<Vec<(Instance<'_>, String)>, ReadError> {

        parent
            .children_complete(__ui_children)
            .map_err(|_| ReadError::Discovery(parent.address))?
            .into_iter()
            .map(|child| {
                child
                    .name()
                    .map(|name| (child, name))
                    .map_err(|_| ReadError::Name(child.address + offsets::instance::__name_container))
            })
            .collect()

    }

    fn named<'a>(
        children: &[(Instance<'a>, String)],
        parent: usize,
        name: &'static str,
    ) -> Result<Option<Instance<'a>>, ReadError> {

        let mut found = None;
        for (child, candidate) in children {

            if candidate != name {
                continue;
            }
            if found.is_some() {
                return Err(ReadError::Duplicate { parent, name });
            }
            found = Some(*child);

        }
        Ok(found)

    }

    fn child<'a>(parent: Instance<'a>, name: &'static str) -> Result<Instance<'a>, ReadError> {

        named(&named_children(parent)?, parent.address, name)?
            .ok_or(ReadError::Missing { parent: parent.address, name })

    }

    fn class(instance: Instance<'_>) -> Result<String, ReadError> {

        instance
            .class()
            .map_err(|_| ReadError::Class(instance.address + offsets::instance::__class_descriptor))
            .and_then(|class| {
                if class.is_empty() {
                    Err(ReadError::Class(instance.address + offsets::instance::__class_descriptor))
                } else {
                    Ok(class)
                }
            })

    }

    fn expect_class(instance: Instance<'_>, expected: &str) -> Result<(), ReadError> {

        if class(instance)? == expected {
            Ok(())
        } else {
            Err(ReadError::Class(instance.address + offsets::instance::__class_descriptor))
        }

    }

    fn gui_class(instance: Instance<'_>) -> Result<(), ReadError> {

        if is_gui(&class(instance)?) {
            Ok(())
        } else {
            Err(ReadError::Class(instance.address + offsets::instance::__class_descriptor))
        }

    }

    fn find_progress(
        gui: Instance<'_>,
        gui_link: Link,
        roots: &[(Instance<'_>, String)],
    ) -> Result<Option<Label>, ReadError> {

        let Some(root) = named(roots, gui.address, "ProgressPromptGui")? else {
            return Ok(None);
        };
        expect_class(root, "ScreenGui")?;
        let frame = child(root, "Frame")?;
        gui_class(frame)?;
        let label = child(frame, "TextLabel")?;
        expect_class(label, "TextLabel")?;
        Ok(Some(Label {
            address: label.address,
            key_label: false,
            image: false,
            chain: vec![
            gui_link,
            link(
                root.address,
                gui.address,
                Some(offsets::gui_object::__enabled),
            ),
            link(
                frame.address,
                root.address,
                Some(offsets::gui_object::__visible),
            ),
            link(
                label.address,
                frame.address,
                Some(offsets::gui_object::__visible),
            ),
        ],
        }))

    }

    fn find_progress_inputs(
        process: &dyn ProcessIo,
        gui: Instance<'_>,
        gui_link: Link,
        roots: &[(Instance<'_>, String)],
    ) -> Result<Vec<Label>, ReadError> {

        let Some(root) = named(roots, gui.address, "ProgressPromptGui")? else {
            return Ok(Vec::new());
        };
        expect_class(root, "ScreenGui")?;
        let chain = vec![
        gui_link,
        link(
            root.address,
            gui.address,
            Some(offsets::gui_object::__enabled),
        ),
    ];
        find_labels(process, root.address, &chain)

    }

    fn find_checks(
        gui: Instance<'_>,
        gui_link: Link,
        roots: &[(Instance<'_>, String)],
    ) -> Result<Vec<Vec<Link>>, ReadError> {

        let mut checks = Vec::new();
        for name in ["SkillCheckPromptGui", "SkillCheckPromptGui-con"] {

            let Some(root) = named(roots, gui.address, name)? else {
                continue;
            };
            expect_class(root, "ScreenGui")?;
            let check = child(root, "Check")?;
            gui_class(check)?;
            checks.push(vec![
            gui_link,
            link(
                root.address,
                gui.address,
                Some(offsets::gui_object::__enabled),
            ),
            link(
                check.address,
                root.address,
                Some(offsets::gui_object::__visible),
            ),
        ]);

        }
        Ok(checks)

    }

    impl Prompt {
        pub(super) fn read(&self, process: &dyn ProcessIo) -> Result<Option<Binding>, ReadError> {

            if !visible(process, &self.chain)? {
                return Ok(None);
            }
            if let Some(error) = self.label_error {
                return Err(error);
            }
            let binding = read_labels(process, &self.labels)?;
            if !visible(process, &self.chain)? {
                return Err(ReadError::Changed(self.address));
            }
            Ok(Some(binding))

        }
    }

    fn read_labels(process: &dyn ProcessIo, labels: &[Label]) -> Result<Binding, ReadError> {

        let mut binding = Binding::default();
        for label in labels {

            if !visible(process, &label.chain)? {
                continue;
            }
            let address = label.address
                + if label.image {
                    offsets::gui_object::__image
                } else {
                    offsets::gui_object::__text
                };
            let text = read_string(process, address).map_err(|_| {
                if label.image {
                    ReadError::Image(address)
                } else {
                    ReadError::Text(address)
                }
            })?;
            if !visible(process, &label.chain)? {
                return Err(ReadError::Changed(label.address));
            }
            let candidate = if label.image {
                parse_input_image(&text)
            } else {
                parse_binding(&plain(&text), label.key_label)
            };
            if let Some(key) = candidate.key {

                if binding.key.is_some_and(|current| current != key) {
                    return Err(ReadError::KeyConflict(label.address));
                }
                binding.key = Some(key);

            }
            if let Some(mode) = candidate.mode {

                if binding.mode.is_some_and(|current| current != mode) {
                    return Err(ReadError::ModeConflict(label.address));
                }
                binding.mode = Some(mode);

            }
            binding.action = binding.action.or(candidate.action);

        }
        Ok(binding)

    }

    fn visible(process: &dyn ProcessIo, chain: &[Link]) -> Result<bool, ReadError> {

        let mut shown = true;
        for item in chain {

            let address = item.address + offsets::instance::__parent;
            if read_value::<usize>(process, address).map_err(|_| ReadError::Parent(address))? != item.parent {
                return Err(ReadError::Parent(address));
            }
            if let Some(offset) = item.visible {

                let address = item.address + offset;
                shown &= match read_value::<u8>(process, address).map_err(|_| ReadError::Visibility(address))? {

                    0 => false,
                    1 => true,
                    _ => return Err(ReadError::Visibility(address)),

                };

            }

        }
        Ok(shown)

    }

    fn link(address: usize, parent: usize, visible: Option<usize>) -> Link {

        Link { address, parent, visible }

    }

    fn is_gui(class: &str) -> bool {

        matches!(
        class,
        "Frame" | "TextLabel" | "TextButton" | "ImageLabel" | "ImageButton" | "ScrollingFrame"
    )

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/actions/interaction.services/action_prompt/inline_tests.rs"]
    mod tests;
}

mod action_status {
    const __actions: [&str; 5] = ["Parry", "Auto Crouch", "Attack", "Skill check", "Actions"];
    const __issues: [&str; 7] = [
        "Input recovery",
        "Avatar",
        "Camera",
        "World depth",
        "Visuals",
        "World",
        "Auto Sprint",
    ];

    #[derive(Debug, Eq, PartialEq)]
    pub(super) enum Failure {
        Observation(std::sync::Arc<str>),
        Input(String),
    }

    impl Failure {
        pub(super) fn input_failed(&self) -> bool {

            matches!(self, Self::Input(_))

        }
    }

    impl From<String> for Failure {
        fn from(error: String) -> Self {

            // only explicitly read-only failures may leave other input enabled.
            Self::Input(error)

        }
    }

    #[derive(Default)]
    pub(super) struct Notes {
        values: [Option<String>; 5],
        failures: [Option<Failure>; 5],
        issues: [Option<String>; 7],
        text: String,
    }

    impl Notes {
        pub(super) fn update(
            &mut self,
            values: [Option<&str>; 5],
            results: [Result<(), Failure>; 5],
            issues: [Option<&str>; 7],
        ) {

            let failures = results.map(Result::err);
            if self.values.iter().zip(values).all(|(old, next)| old.as_deref() == next)
                && self.failures == failures
                && self.issues.iter().zip(issues).all(|(old, next)| old.as_deref() == next)
            {
                return;
            }
            for (old, next) in self.values.iter_mut().zip(values) {
                if old.as_deref() != next {
                    *old = next.map(str::to_owned);
                }
            }
            self.failures = failures;
            for (old, next) in self.issues.iter_mut().zip(issues) {
                if old.as_deref() != next {
                    *old = next.map(str::to_owned);
                }
            }
            self.text.clear();
            for (index, label) in __actions.into_iter().enumerate() {
                match &self.failures[index] {

                    Some(Failure::Observation(error)) => {

                        append(&mut self.text, label, "Observer unavailable: ", error);
                        if let Some(value) = self.values[index].as_deref() {
                            append(&mut self.text, label, "", value);
                        }

                    }
                    Some(Failure::Input(error)) => {
                        append(&mut self.text, label, "Input failed: ", error)
                    }
                    None => {
                        if let Some(value) = self.values[index].as_deref() {
                            append(&mut self.text, label, "", value);
                        }
                    }

                }
            }
            for (label, issue) in __issues.into_iter().zip(&self.issues) {
                if let Some(issue) = issue {
                    append(&mut self.text, label, "", issue);
                }
            }

        }

        pub(super) fn result(&self) -> Result<(), String> {

            for (label, failure) in __actions.into_iter().zip(&self.failures) {
                if let Some(Failure::Input(error)) = failure {
                    return Err(format!("{label} input failed: {error}"));
                }
            }
            Ok(())

        }

        pub(super) fn text(&self) -> &str {

            if self.text.is_empty() {
                "Gameplay automation disabled"
            } else {
                &self.text
            }

        }
    }

    fn append(text: &mut String, label: &str, prefix: &str, value: &str) {

        if !text.is_empty() {
            text.push_str(" | ");
        }
        text.push_str(label);
        text.push_str(": ");
        text.push_str(prefix);
        text.push_str(value);

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/actions/interaction.services/action_status/inline_tests.rs"]
    mod tests;
}

mod action_target {
    use crate::services::players::{PlayerLifeState, PlayerRosterSnapshot, PlayerSnapshot};
    use crate::services::world::{PalletState, WorldEntityKind, WorldSnapshot};
    use crate::settings::ViolenceDistrictSettings;

    use super::action_types::{Action, Offer, Target, current_player, fresh, fresh_state};
    use super::player_role::{ViolenceDistrictRole, detect_player_role};

    const __pallet_input_range_max: f32 = 20.0;

    mod pallet_target {
        use super::*;

        use crate::services::world::{WorldEntitySnapshot, WorldPartGeometry};
        use crate::shared::shared_math::Vec3;

        const __pallet_threat_range: f32 = 16.0;

        pub(super) fn check_threat(
            local: &PlayerSnapshot,
            roster: &PlayerRosterSnapshot,
            pallet: &WorldEntitySnapshot,
            now_ms: u64,
        ) -> Result<(), &'static str> {

            let mut current = false;
            let mut located = false;
            let nearby = roster.players.iter().any(|player| {

                if !current_player(roster, player, now_ms)
                    || !fresh_state(player.state_updated_at_ms, now_ms)
                    || !super::super::player_role::can_act(player)
                    || detect_player_role(player) != ViolenceDistrictRole::Killer
                    || player.key == local.key
                    || player.character_address == local.character_address
                {
                    return false;
                }
                current = true;
                let Some(distance) = player
                    .position
                    .and_then(|point| pallet_distance(point, pallet))
                    .filter(|distance| distance.is_finite())
                else {
                    return false;
                };
                located = true;
                distance <= __pallet_threat_range

            });
            if nearby {
                Ok(())
            } else if !current {
                Err("No current Killer observation")
            } else if !located {
                Err("Current Killer position is unavailable")
            } else {
                Err("Killer is outside the automatic pallet threat range")
            }

        }

        fn pallet_distance(point: Vec3, pallet: &WorldEntitySnapshot) -> Option<f32> {

            if !valid_point(point) {
                return None;
            }
            pallet
                .geometry
                .iter()
                .filter_map(|part| part_distance(point, part))
                .min_by(f32::total_cmp)
                .or_else(|| valid_point(pallet.position).then(|| point.distance(pallet.position)))

        }

        fn part_distance(point: Vec3, part: &WorldPartGeometry) -> Option<f32> {

            if !valid_point(part.position)
                || !part.rotation.data.into_iter().all(f32::is_finite)
                || ![part.size.x, part.size.y, part.size.z].into_iter().all(|value| value.is_finite() && value > 0.0)
            {
                return None;
            }
            let offset = Vec3 {
                x: point.x - part.position.x,
                y: point.y - part.position.y,
                z: point.z - part.position.z,
            };
            let local = Vec3 {
                x: offset.x * part.rotation.data[0]
                    + offset.y * part.rotation.data[3]
                    + offset.z * part.rotation.data[6],
                y: offset.x * part.rotation.data[1]
                    + offset.y * part.rotation.data[4]
                    + offset.z * part.rotation.data[7],
                z: offset.x * part.rotation.data[2]
                    + offset.y * part.rotation.data[5]
                    + offset.z * part.rotation.data[8],
            };
            let delta = Vec3 {
                x: (local.x.abs() - part.size.x * 0.5).max(0.0),
                y: (local.y.abs() - part.size.y * 0.5).max(0.0),
                z: (local.z.abs() - part.size.z * 0.5).max(0.0),
            };
            Some(delta.distance(Vec3::default()))

        }

        fn valid_point(point: Vec3) -> bool {

            [point.x, point.y, point.z].into_iter().all(f32::is_finite)

        }
    }

    impl Action {
        pub(super) fn check_local(self, local: &PlayerSnapshot, now_ms: u64) -> Result<(), &'static str> {

            self.check_state(local, now_ms, false)

        }

        pub(super) fn check_outcome(self, local: &PlayerSnapshot, now_ms: u64) -> Result<(), &'static str> {

            self.check_state(local, now_ms, true)

        }

        pub(super) fn check_offer_local(
            self,
            offer: Offer,
            local: &PlayerSnapshot,
            now_ms: u64,
        ) -> Result<(), &'static str> {

            if offer.source {
                self.check_local(local, now_ms)
            } else {
                self.check_prompt(local, now_ms)
            }

        }

        pub(super) fn check_offer_outcome(
            self,
            offer: Offer,
            local: &PlayerSnapshot,
            now_ms: u64,
        ) -> Result<(), &'static str> {

            if offer.source {
                self.check_outcome(local, now_ms)
            } else {
                self.check_prompt(local, now_ms)
            }

        }

        fn check_state(self, local: &PlayerSnapshot, now_ms: u64, outcome: bool) -> Result<(), &'static str> {

            if !fresh(local.updated_at_ms, now_ms) {
                return Err("Local motion snapshot is unavailable or stale");
            }
            if !fresh_state(local.state_updated_at_ms, now_ms) {
                return Err("Local state snapshot is unavailable or stale");
            }
            if local.key.player_address == 0 || local.key.generation == 0 || local.character_address == 0 {
                return Err("Current character is unavailable");
            }
            let recovering = matches!(
            (self, local.life_state),
            (Self::SelfHeal, PlayerLifeState::Downed)
                | (Self::SelfRescue, PlayerLifeState::Hooked)
                | (Self::Wiggle, PlayerLifeState::Carried)
        );
            if !local.health.is_finite() || (local.health <= 0.0 && !recovering) {
                return Err("Current health is unavailable or depleted");
            }
            let role = detect_player_role(local);
            let killer_action =
                matches!(self, Self::Carry | Self::Hook | Self::Lunge | Self::Kick | Self::Break | Self::Destroy)
                    || (self == Self::Vault && role == ViolenceDistrictRole::Killer);
            if killer_action && role != ViolenceDistrictRole::Killer {
                return Err("Requires the Killer role");
            }
            if !killer_action && role != ViolenceDistrictRole::Survivor {
                return Err("Requires the Survivor role");
            }
            let ordinary = super::player_role::can_act(local);
            let recovered =
                matches!(
            local.life_state,
            PlayerLifeState::Alive | PlayerLifeState::Injured | PlayerLifeState::Downed
        );
            let eligible = match self {

                Self::SelfRescue => {
                    local.life_state == PlayerLifeState::Hooked || (outcome && recovered)
                }
                Self::Wiggle => local.life_state == PlayerLifeState::Carried || (outcome && recovered),
                Self::SelfHeal => {
                    matches!(
                    local.life_state,
                    PlayerLifeState::Injured | PlayerLifeState::Downed
                )
                        || (outcome && local.life_state == PlayerLifeState::Alive)
                }
                _ => ordinary,

            };
            if eligible {
                Ok(())
            } else {
                Err(match self {

                    Self::SelfHeal => "Current life state does not allow self healing",
                    Self::SelfRescue => "Current life state does not allow self unhooking",
                    Self::Wiggle => "Current life state does not allow wiggling",
                    _ => "Current life state does not allow this action",

                })
            }

        }

        pub(super) fn candidate(
            self,
            local: &PlayerSnapshot,
            roster: &PlayerRosterSnapshot,
            world: Option<&WorldSnapshot>,
            settings: &ViolenceDistrictSettings,
            now_ms: u64,
            current: Option<Target>,
        ) -> Result<Target, &'static str> {

            self.candidate_with_fallback(local, roster, world, settings, now_ms, current, None)

        }

        pub(super) fn check_prompt(self, local: &PlayerSnapshot, now_ms: u64) -> Result<(), &'static str> {

            if matches!(self, Self::Kick | Self::Break | Self::Destroy) {

                self.check_local(local, now_ms)?;
                if local.control.carrying != Some(false)
                    || local.control.stunned == Some(true)
                    || local.control.immobile == Some(true)
                {
                    return Err("Requires a free, active Killer without a carried survivor");
                }

            }
            if !fresh(local.updated_at_ms, now_ms) {
                return Err("Local motion snapshot is unavailable or stale");
            }
            if local.state_updated_at_ms > now_ms {
                return Err("Local state snapshot is unavailable or stale");
            }
            if local.key.player_address == 0 || local.key.generation == 0 || local.character_address == 0 {
                return Err("Current character is unavailable");
            }
            let recovering = matches!(self, Self::SelfHeal | Self::SelfRescue | Self::Wiggle);
            if !local.health.is_finite() || (local.health <= 0.0 && !recovering) {
                return Err("Current health is unavailable or depleted");
            }
            let role = detect_player_role(local);
            if role != ViolenceDistrictRole::Unknown
                || local.team_name.as_deref().is_some_and(|name| !name.trim().is_empty())
            {

                let killer_action =
                    matches!(self, Self::Carry | Self::Hook | Self::Lunge | Self::Kick | Self::Break | Self::Destroy)
                        || (self == Self::Vault && role == ViolenceDistrictRole::Killer);
                if killer_action && role != ViolenceDistrictRole::Killer {
                    return Err("Requires the Killer role");
                }
                if !killer_action && role != ViolenceDistrictRole::Survivor {
                    return Err("Requires the Survivor role");
                }

            }
            if fresh_state(local.state_updated_at_ms, now_ms)
                && matches!(
                local.life_state,
                PlayerLifeState::Downed | PlayerLifeState::Carried | PlayerLifeState::Hooked
            )
            {
                return self.check_state(local, now_ms, false);
            }
            Ok(())

        }

        pub(super) fn offered_candidate(
            self,
            offer: Offer,
            local: &PlayerSnapshot,
            roster: &PlayerRosterSnapshot,
            world: Option<&WorldSnapshot>,
            settings: &ViolenceDistrictSettings,
            now_ms: u64,
        ) -> Result<Target, &'static str> {

            let fallback = (!offer.source && !matches!(self, Self::Pallet | Self::Kick | Self::Break | Self::Destroy))
                .then_some(Target::Prompt(offer.prompt, offer.generation));
            self.candidate_with_fallback(local, roster, world, settings, now_ms, None, fallback)

        }

        fn candidate_with_fallback(
            self,
            local: &PlayerSnapshot,
            roster: &PlayerRosterSnapshot,
            world: Option<&WorldSnapshot>,
            settings: &ViolenceDistrictSettings,
            now_ms: u64,
            current: Option<Target>,
            fallback: Option<Target>,
        ) -> Result<Target, &'static str> {

            if matches!(self, Self::SelfHeal | Self::SelfRescue | Self::Wiggle) {
                return Ok(Target::Player(local.key, local.character_address));
            }
            if let Some(Target::Prompt(_, _)) = current
                && !matches!(self, Self::Pallet | Self::Kick | Self::Break | Self::Destroy)
            {
                return Ok(current.unwrap());
            }
            let Some(position) = local.position else {
                return fallback.ok_or("Current player position is unavailable");
            };
            if ![position.x, position.y, position.z].into_iter().all(f32::is_finite) {
                return fallback.ok_or("Current player position is invalid");
            }
            let configured_range = self.range(settings);
            let range = if self == Self::Pallet && fallback.is_none() {
                configured_range.min(__pallet_input_range_max)
            } else {
                configured_range
            };
            if !range.is_finite() || !(1.0..=50.0).contains(&range) {
                return Err("Configured action range is invalid");
            }
            if matches!(self, Self::Heal | Self::Rescue | Self::Carry) {

                let player = roster
                    .players
                    .iter()
                    .filter(|player| {
                        current_player(roster, player, now_ms)
                            && player.key != local.key
                            && player.character_address != local.character_address
                            && detect_player_role(player) == ViolenceDistrictRole::Survivor
                            && player.health.is_finite()
                            && (player.health > 0.0
                                || matches!(
                                (self, player.life_state),
                                (Self::Heal | Self::Carry, PlayerLifeState::Downed)
                            ))
                            && fresh_state(player.state_updated_at_ms, now_ms)
                            && player
                                .position
                                .is_some_and(|point| position.distance(point) <= range)
                            && match self {

                                Self::Heal => matches!(
                                player.life_state,
                                PlayerLifeState::Injured | PlayerLifeState::Downed
                            ),
                                Self::Rescue => player.life_state == PlayerLifeState::Hooked,
                                Self::Carry => player.life_state == PlayerLifeState::Downed,
                                _ => false,

                            }
                    })
                    .min_by(|left, right| {

                        let left_current = current == Some(Target::Player(left.key, left.character_address));
                        let right_current = current == Some(Target::Player(right.key, right.character_address));
                        right_current
                            .cmp(&left_current)
                            .then_with(|| {
                                position
                                    .distance(left.position.unwrap())
                                    .total_cmp(&position.distance(right.position.unwrap()))
                            })
                            .then_with(|| left.character_address.cmp(&right.character_address))

                    });
                let Some(player) = player else {
                    return fallback.ok_or("No eligible player target within the configured range");
                };
                return Ok(Target::Player(player.key, player.character_address));

            }
            let Some(world) = world.filter(|snapshot| snapshot.fresh(now_ms)) else {
                return fallback.ok_or("World snapshot is unavailable or stale");
            };
            let kind = match self {

                Self::Repair | Self::Kick => WorldEntityKind::Generator,
                Self::Pallet | Self::Slide | Self::Break => WorldEntityKind::Pallet,
                Self::Vault => WorldEntityKind::Window,
                Self::Gate => WorldEntityKind::ExitGate,
                Self::Hook => WorldEntityKind::Hook,
                _ => return Err("This action does not use a world target"),

            };
            let mut matching = false;
            let mut nearby = false;
            let entity = world
                .entities
                .iter()
                .filter(|entity| {

                    if entity.kind != kind {
                        return false;
                    }
                    matching = true;
                    if !(position.distance(entity.position) <= range) {
                        return false;
                    }
                    nearby = true;
                    match self {

                        Self::Repair => entity
                            .generator_progress
                            .is_none_or(|progress| progress < 1.0),
                        Self::Pallet => entity.pallet_state == Some(PalletState::Available),
                        Self::Slide => entity.pallet_state == Some(PalletState::Dropped),
                        Self::Break => entity.pallet_state == Some(PalletState::Dropped),
                        Self::Kick => entity.generator_progress.is_some_and(|progress| {
                            progress.is_finite() && progress > 0.0 && progress < 1.0
                        }),
                        _ => true,

                    }

                })
                .min_by(|left, right| {

                    let left_current = current == Some(Target::World(left.key));
                    let right_current = current == Some(Target::World(right.key));
                    right_current
                        .cmp(&left_current)
                        .then_with(|| {
                            position
                                .distance(left.position)
                                .total_cmp(&position.distance(right.position))
                        })
                        .then_with(|| left.key.address.cmp(&right.key.address))

                });
            let Some(entity) = entity else {

                let reason = if !matching {
                    "No matching entity in the current world"
                } else if !nearby {
                    "No matching world target within the configured range"
                } else {
                    match self {

                        Self::Repair => "No unfinished generator within Generator Range",
                        Self::Pallet => "No available pallet within Pallet Range",
                        Self::Slide => "No dropped pallet within Vault Range",
                        _ => "No eligible world target within the configured range",

                    }
                };
                return fallback.ok_or(reason);

            };
            if self == Self::Pallet {
                pallet_target::check_threat(local, roster, entity, now_ms)?;
            }
            // this is an attempt candidate; the custom prompt does not prove which target the game chose.
            Ok(Target::World(entity.key))

        }
    }
}

mod action_types {
    use crate::services::players::{PlayerKey, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot};
    use crate::services::world::{WorldEntityKey, WorldSnapshot};
    use crate::settings::{ViolenceDistrictBinding, ViolenceDistrictInputMode, ViolenceDistrictSettings};

    #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
    pub(super) enum Action {
        Repair,
        Heal,
        SelfHeal,
        Rescue,
        SelfRescue,
        Pallet,
        Slide,
        Vault,
        Gate,
        Carry,
        Hook,
        Kick,
        Break,
        Destroy,
        Wiggle,
        Lunge,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
    pub(super) enum Target {
        Player(PlayerKey, usize),
        World(WorldEntityKey),
        Prompt(usize, u64),
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(super) struct Offer {
        pub action: Action,
        pub prompt: usize,
        pub generation: u64,
        pub key: Option<u16>,
        pub mode: Option<ViolenceDistrictInputMode>,
        pub source: bool,
    }

    impl Action {
        pub(super) fn prompt(name: &str) -> Option<Self> {

            Some(match name {

                "GeneratorRepair" => Self::Repair,
                "PlayerHeal" => Self::Heal,
                "SelfHeal" | "Recover" => Self::SelfHeal,
                "FreePlayer" => Self::Rescue,
                "FreeYourself" => Self::SelfRescue,
                "PalletDropPromptGui" => Self::Pallet,
                "PalletSlidePromptGui" => Self::Slide,
                "VaultPromptGui" => Self::Vault,
                "Exit" => Self::Gate,
                "Carry" => Self::Carry,
                "Hook" => Self::Hook,
                "Destroy" | "Destroy2" => Self::Destroy,
                "Wiggle" | "WigglePromptGui" => Self::Wiggle,
                _ => return None,

            })

        }

        pub(super) fn progress(text: &str) -> Option<Self> {

            Some(match text.trim().trim_end_matches('.').trim().to_ascii_uppercase().as_str() {

                "REPAIR" | "REPAIRING" | "REPAIRING GENERATOR" => Self::Repair,
                "HEALING" | "HEALING PLAYER" => Self::Heal,
                "SELF HEALING" | "RECOVERING" => Self::SelfHeal,
                "UNHOOKING" | "RESCUING" => Self::Rescue,
                "FREEING YOURSELF" | "SELF RESCUE" => Self::SelfRescue,
                "OPENING EXIT" | "OPENING EXIT GATE" | "OPENING GATE" => Self::Gate,
                "PICKING UP" | "CARRYING" => Self::Carry,
                "HOOKING" => Self::Hook,
                "DESTROYING" => Self::Destroy,
                "WIGGLE" | "WIGGLING" => Self::Wiggle,
                _ => return None,

            })

        }

        pub(super) fn enabled(self, settings: &ViolenceDistrictSettings) -> bool {

            match self {

                Self::Repair => settings.world.auto_generator,
                Self::Heal => settings.world.auto_heal_teammates,
                Self::SelfHeal => settings.world.auto_self_heal,
                Self::Rescue => settings.world.auto_unhook,
                Self::SelfRescue => settings.world.auto_self_unhook,
                Self::Pallet => settings.world.auto_pallet,
                Self::Slide | Self::Vault => settings.world.auto_vault,
                Self::Gate => settings.world.auto_open_exit_gate,
                Self::Carry => settings.combat.auto_carry,
                Self::Hook => settings.combat.auto_hook,
                Self::Kick => settings.combat.auto_kick,
                Self::Break => settings.combat.auto_break,
                Self::Destroy => false,
                Self::Wiggle => settings.player.auto_wiggle,
                Self::Lunge => settings.combat.lunge_assist,

            }

        }

        pub(super) fn binding(self, settings: &ViolenceDistrictSettings) -> ViolenceDistrictBinding {

            match self {

                Self::Repair => settings.bindings.repair,
                Self::Heal => settings.bindings.heal,
                Self::SelfHeal => settings.bindings.self_heal,
                Self::Rescue => settings.bindings.rescue,
                Self::SelfRescue => settings.bindings.self_rescue,
                Self::Pallet => settings.bindings.pallet,
                Self::Slide | Self::Vault => settings.bindings.vault,
                Self::Gate => settings.bindings.gate,
                Self::Carry => settings.bindings.carry,
                Self::Hook => settings.bindings.hook,
                Self::Kick => settings.bindings.kick,
                Self::Break => settings.bindings.break_pallet,
                Self::Destroy => ViolenceDistrictBinding::default(),
                Self::Wiggle => settings.bindings.wiggle,
                Self::Lunge => settings.bindings.lunge,

            }

        }

        pub(super) fn range(self, settings: &ViolenceDistrictSettings) -> f32 {

            match self {

                Self::Repair | Self::Kick => settings.world.generator_range,
                Self::Heal | Self::SelfHeal => settings.world.heal_range,
                Self::Rescue | Self::SelfRescue | Self::Carry | Self::Hook => {
                    settings.world.unhook_range
                }
                Self::Pallet | Self::Break => settings.world.pallet_range,
                Self::Destroy => 0.0,
                Self::Slide | Self::Vault => settings.world.vault_range,
                Self::Gate => settings.world.exit_gate_range,
                Self::Lunge => settings.combat.lunge_distance,
                Self::Wiggle => 0.0,

            }

        }

        pub(super) fn resolve_binding(
            self,
            settings: &ViolenceDistrictSettings,
            offer: Offer,
        ) -> ViolenceDistrictBinding {

            let configured = self.binding(settings);
            let mut binding = match (offer.key, offer.mode) {

                (Some(key), Some(mode)) if (1..=254).contains(&key) && mode != ViolenceDistrictInputMode::Prompt => {
                    ViolenceDistrictBinding { key, mode, hold_ms: configured.hold_ms }
                }
                _ => configured,

            };
            if !offer.source
                && (matches!(self, Self::Heal | Self::SelfHeal) || (self == Self::Repair && offer.key == Some(0x01)))
                && configured.key == 0
                && binding.key == 0
                && (offer.key.is_none() || offer.key == Some(0x01))
            {

                let mode = offer.mode.unwrap_or(ViolenceDistrictInputMode::Hold);
                if mode != ViolenceDistrictInputMode::Prompt {
                    binding = ViolenceDistrictBinding {
                        key: offer.key.unwrap_or(0x01),
                        mode,
                        hold_ms: configured.hold_ms,
                    };
                }

            }
            if offer.source && matches!(self, Self::Pallet | Self::Carry | Self::Hook) {

                if binding.key == 0 {
                    binding.key = 0x20;
                }
                if binding.mode == ViolenceDistrictInputMode::Prompt {
                    binding.mode = ViolenceDistrictInputMode::Press;
                }

            }
            if offer.source && self == Self::SelfRescue {

                if binding.key == 0 {
                    binding.key = 0x01;
                }
                if binding.mode == ViolenceDistrictInputMode::Prompt {
                    binding.mode = ViolenceDistrictInputMode::Press;
                }

            }
            if self == Self::Lunge && binding.mode == ViolenceDistrictInputMode::Hold {
                binding.mode = ViolenceDistrictInputMode::Timed;
            }
            binding

        }

        pub(super) fn check_binding(
            self,
            settings: &ViolenceDistrictSettings,
            offer: Offer,
        ) -> Result<ViolenceDistrictBinding, &'static str> {

            let binding = self.resolve_binding(settings, offer);
            if !(1..=254).contains(&binding.key) {
                return Err("Action key is invalid; set its binding to match the game");
            }
            if binding.mode == ViolenceDistrictInputMode::Prompt {
                return Err("Action input mode is unreadable; select Press, Hold, or Timed Hold");
            }
            if !(15..=10_000).contains(&binding.hold_ms) {
                return Err("Configured action hold duration is invalid");
            }
            Ok(binding)

        }

        pub(super) fn priority(self) -> u8 {

            match self {

                Self::SelfRescue => 0,
                Self::Wiggle => 1,
                Self::Pallet => 2,
                Self::Slide | Self::Vault => 3,
                Self::Rescue => 4,
                Self::Hook => 5,
                Self::Carry => 6,
                Self::SelfHeal => 7,
                Self::Heal => 8,
                Self::Gate => 9,
                Self::Repair => 10,
                Self::Lunge => 11,
                Self::Break => 9,
                Self::Kick => 10,
                Self::Destroy => u8::MAX,

            }

        }

        pub(super) fn press_ms(self) -> u16 {

            match self {

                Self::Pallet => 50,
                Self::Hook => 40,
                Self::Carry => 30,
                _ => 30,

            }

        }

        pub(super) fn repeat_press(self) -> Option<(u64, u64)> {

            match self {

                Self::Pallet => Some((1_500, 1_700)),
                Self::Carry => Some((60, 1_200)),
                Self::Hook => Some((80, 800)),
                Self::Wiggle => Some((100, u64::MAX)),
                _ => None,

            }

        }

        pub(super) fn eligible(self, local: &PlayerSnapshot, now_ms: u64) -> bool {

            self.check_local(local, now_ms).is_ok()

        }

        pub(super) fn target(
            self,
            local: &PlayerSnapshot,
            roster: &PlayerRosterSnapshot,
            world: Option<&WorldSnapshot>,
            settings: &ViolenceDistrictSettings,
            now_ms: u64,
            current: Option<Target>,
        ) -> Option<Target> {

            self.candidate(local, roster, world, settings, now_ms, current).ok()

        }

        pub(super) fn continues(self, progress: Option<Self>) -> bool {

            progress == Some(self)
                || (self == Self::SelfHeal && progress == Some(Self::Heal))
                || (matches!(self, Self::Kick | Self::Break) && progress == Some(Self::Destroy))

        }
    }

    pub(super) fn current_player(roster: &PlayerRosterSnapshot, player: &PlayerSnapshot, now_ms: u64) -> bool {

        roster.status == PlayerRosterStatus::Ready
            && roster.sequence != 0
            && fresh(roster.updated_at_ms, now_ms)
            && player.sequence == roster.sequence
            && player.updated_at_ms == roster.updated_at_ms
            && player.key.player_address != 0
            && player.key.generation != 0
            && player.character_address != 0

    }

    pub(super) fn fresh(timestamp: u64, now_ms: u64) -> bool {

        timestamp != 0 && timestamp <= now_ms && now_ms - timestamp <= 100

    }

    pub(super) fn fresh_state(timestamp: u64, now_ms: u64) -> bool {

        timestamp != 0 && timestamp <= now_ms && now_ms - timestamp <= 500

    }

    pub(super) fn any_action(settings: &ViolenceDistrictSettings) -> bool {

        settings.combat.lunge_assist || prompt_actions(settings)

    }

    pub(super) fn prompt_actions(settings: &ViolenceDistrictSettings) -> bool {

        [
            Action::Repair,
            Action::Heal,
            Action::SelfHeal,
            Action::Rescue,
            Action::SelfRescue,
            Action::Pallet,
            Action::Vault,
            Action::Gate,
            Action::Carry,
            Action::Hook,
            Action::Kick,
            Action::Break,
            Action::Wiggle,
        ]
        .into_iter()
        .any(|action| action.enabled(settings))

    }

    pub(super) fn check_action(action: Action) -> bool {

        matches!(
        action,
        Action::Repair | Action::Heal | Action::SelfHeal | Action::Wiggle
    )

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/actions/interaction.services/action_types/inline_tests.rs"]
    mod tests;
}

mod actions {
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use crate::games::game_runtime::{GameFrameSource, GameModifierHost, GameNotificationRequest};
    use crate::services::players::{PlayerKey, PlayerRosterSnapshot, PlayerSnapshot};
    use crate::services::world::{WorldEntityKey, WorldEntityKind, WorldSnapshot};
    use crate::settings::{ViolenceDistrictBinding, ViolenceDistrictInputMode as Mode, ViolenceDistrictSettings};
    use crate::shared::shared_math::Vec3;

    use super::action_feedback::Feedback;
    use super::action_observer::{__max_age, ActionObserver, Issue, Observation};
    use super::action_status::Failure;
    pub(super) use super::action_types::any_action;
    use super::action_types::{Action, Offer, Target, check_action, fresh, prompt_actions};
    use super::gate_power::Power;

    const __ack_timeout: Duration = Duration::from_secs(2);

    mod action_maintain {
        use super::*;

        impl Active {
            pub(super) fn expires_at(&self) -> Instant {

                self.started
                    + __ack_timeout
                    + if self.binding.mode == Mode::Timed {
                        Duration::from_millis(u64::from(self.binding.hold_ms))
                    } else {
                        Duration::ZERO
                    }

            }
        }

        impl ActionRuntime {
            pub(super) fn ready(&self, offer: Offer, now: Instant) -> bool {

                if self.uncertain.get(&offer.action).is_some_and(|attempt| {
                    attempt.offer.prompt == offer.prompt && attempt.offer.generation == offer.generation
                }) {
                    return false;
                }
                if offer.action == Action::SelfRescue
                    && self.consumed.get(&offer.action).is_some_and(|(previous, _)| {
                        previous.prompt == offer.prompt && previous.generation == offer.generation
                    })
                {
                    return false;
                }
                self.consumed.get(&offer.action).is_none_or(|(previous, started)| {
                    previous.prompt != offer.prompt
                        || previous.generation != offer.generation
                        || now.saturating_duration_since(*started) >= __ack_timeout
                })

            }

            pub(super) fn maintain(
                &mut self,
                host: &mut dyn GameModifierHost,
                settings: &ViolenceDistrictSettings,
                local: &PlayerSnapshot,
                roster: &PlayerRosterSnapshot,
                world: Option<&WorldSnapshot>,
                view: Option<&(GameFrameSource, Instant)>,
                sample: Option<&Observation>,
                now: Instant,
                now_ms: u64,
            ) -> Result<(), String> {

                if self.outcome_until.is_some() {
                    return self.poll_outcome(host, settings, local, roster, world, sample, now, now_ms);
                }
                let active = self.active.as_mut().unwrap();
                if sample.is_none()
                    || (active.offer.action == Action::Lunge && sample.is_some_and(|sample| !sample.ui_readable))
                {

                    self.note = "Cancelled: current action prompt data became unreadable or stale";
                    return self.cancel(host);

                }
                let action = active.offer.action;
                let feedback_verified = active.offer.source
                    || (matches!(action, Action::SelfHeal | Action::SelfRescue | Action::Wiggle)
                        && active.token.target == Target::Player(local.key, local.character_address));
                let progressing = action.continues(sample.and_then(|sample| sample.progress));
                let exact_offer = sample.is_some_and(|sample| {
                    sample.offers.iter().any(|offer| {
                        offer.action == action
                            && offer.prompt == active.offer.prompt
                            && offer.generation == active.offer.generation
                    })
                });
                let replaced = sample.is_some_and(|sample| {
                    sample.offers.iter().any(|offer| offer.action == action) && !exact_offer && !progressing
                });
                let binding_matches = action.binding(settings) == active.configured
                    && action.check_binding(settings, active.offer) == Ok(active.binding)
                    && sample.is_none_or(|sample| {
                        sample
                            .offers
                            .iter()
                            .filter(|offer| {
                                offer.action == action
                                    && offer.prompt == active.offer.prompt
                                    && offer.generation == active.offer.generation
                            })
                            .all(|offer| action.check_binding(settings, *offer) == Ok(active.binding))
                    });
                if !action.enabled(settings)
                    || action.check_offer_outcome(active.offer, local, now_ms).is_err()
                    || !binding_matches
                    || replaced
                {

                    self.note = "Cancelled: the action, prompt generation, binding, or current player state changed";
                    return self.cancel(host);

                }
                let check_visible = sample.is_some_and(|sample| sample.skill_check_visible);
                if sample.is_some_and(|sample| sample.progress_visible && !progressing)
                    || (check_visible && !check_action(active.offer.action))
                {

                    self.note = "Action released: another game action or skill check owns the input";
                    return self.cancel(host);

                }
                let checking = check_visible
                    && check_action(active.offer.action)
                    && sample.is_some_and(|sample| sample.progress.is_none() || progressing);
                if checking {
                    active.check_released = true;
                }
                let resume_gap = active.check_released
                    && !check_visible
                    && sample.is_some_and(|sample| sample.progress.is_none() && !sample.progress_visible);
                let ended = active.acknowledged && !progressing && !checking && !resume_gap;
                active.acknowledged |= progressing || checking;
                if progressing
                    && let Target::World(key) = active.token.target
                    && let Some(traversal) = self.traversals.get_mut(&key)
                {
                    traversal.retry_at = None;
                }
                self.note = if progressing {
                    "The game reports the current action in progress"
                } else if active.hold.is_some() {
                    "Holding the current action input; waiting for game acknowledgment"
                } else {
                    "Input submitted; waiting for the game transition"
                };
                if feedback_verified
                    && let Some(result) =
                        active.feedback.observe(action, active.token.target, local, roster, world, now_ms)
                {

                    self.cancel(host)?;
                    self.note = result;
                    self.last_result = Some(result);
                    return Ok(());

                }
                if ended {

                    if feedback_verified
                        && active.feedback.can_observe(action)
                        && action.enabled(settings)
                        && action.check_offer_local(active.offer, local, now_ms).is_ok()
                        && action.resolve_binding(settings, active.offer) == active.binding
                    {
                        return self.wait_outcome(host, now);
                    }
                    self.cancel(host)?;
                    self.note = "The game action ended; completion was not confirmed";
                    self.last_result = Some(self.note);
                    return Ok(());

                }
                if !active.acknowledged && now >= active.expires_at() {

                    let offer = active.offer;
                    let target = active.token.target;
                    self.cancel(host)?;
                    if matches!(action, Action::Slide | Action::Vault)
                        && let Target::World(key) = target
                    {
                        self.traversals.remove(&key);
                    }
                    self.record_unknown(settings, offer, now);
                    return Ok(());

                }
                let target = if progressing && !feedback_verified {
                    Some(active.token.target)
                } else if action == Action::Lunge {
                    lunge_target(local, roster, view, settings, now, now_ms)
                } else {
                    action.target(local, roster, world, settings, now_ms, Some(active.token.target))
                };
                let offer_gone = action != Action::Lunge && !exact_offer && !progressing && !checking;
                if feedback_verified
                    && active.feedback.can_observe(action)
                    && offer_gone
                    && action.enabled(settings)
                    && action.check_offer_local(active.offer, local, now_ms).is_ok()
                    && binding_matches
                {
                    return self.wait_outcome(host, now);
                }
                if !action.enabled(settings)
                    || action.check_offer_local(active.offer, local, now_ms).is_err()
                    || !binding_matches
                    || target != Some(active.token.target)
                    || offer_gone
                {

                    self.note = "Cancelled: the offered action, target, binding, or player state changed";
                    return self.cancel(host);

                }
                let preempting = if !check_visible {
                    sample.and_then(|sample| {
                        self.offered(settings, local, roster, world, sample, now, now_ms)
                    }).filter(
                        |(offer, target)| {
                            offer.action.priority() < action.priority() && !matches!(target, Target::Prompt(_, _))
                        },
                    )
                } else {
                    None
                };
                if preempting.is_some() {

                    let active = self.active.as_mut().unwrap();
                    if let Some(hold) = active.hold {

                        host.end_hold(hold)?;
                        active.hold = None;

                    }
                    active.check_released = false;
                    let previous = self.active.take();
                    self.note = "Current action released; waiting for the higher-priority action input";
                    let now = Instant::now().max(now);
                    let now_ms = crate::shared::time::unix_ms();
                    let result = if let Some((offer, target)) = sample
                        .and_then(|sample| {
                            self.offered(settings, local, roster, world, sample, now, now_ms)
                        })
                        .filter(|(offer, target)| {
                            offer.action.priority() < action.priority() && !matches!(target, Target::Prompt(_, _))
                        }) {

                        let feedback = Feedback::capture(target, local, roster, world, now_ms);
                        self.start_offered(host, settings, offer, target, feedback, world, now)

                    } else {
                        Ok(())
                    };
                    // retain the observed action, not its released hold, until replacement is accepted.
                    if self.active.is_none() {
                        self.active = previous;
                    }
                    return result;

                }
                let active = self.active.as_mut().unwrap();
                if check_visible && active.binding.key == 0x20 {

                    if let Some(hold) = active.hold {

                        host.end_hold(hold)?;
                        active.hold = None;
                        active.check_released = true;

                    }
                    self.note = "Space released for the current skill check";
                    return Ok(());

                }
                if active.check_released && !check_visible {

                    active.check_released = false;
                    if !progressing {

                        active.acknowledged = false;
                        if active.binding.mode != Mode::Timed {
                            active.started = now;
                        }

                    }
                    if active.hold.is_none()
                        && (active.binding.mode == Mode::Hold
                            || (active.binding.mode == Mode::Timed
                                && now.saturating_duration_since(active.started)
                                    < Duration::from_millis(u64::from(active.binding.hold_ms))))
                    {
                        match host.begin_hold(active.binding.key) {

                            Ok(Some(hold)) => {

                                let submitted_at = Instant::now().max(now);
                                active.hold = Some(hold);
                                active.acknowledged = progressing;
                                // a timed hold keeps its original deadline across the skill check.
                                if active.binding.mode == Mode::Hold {
                                    active.started = submitted_at;
                                }
                                self.consumed.insert(action, (active.token, submitted_at));

                            }
                            Ok(None) => return self.cancel(host),
                            Err(error) => {

                                let offer = active.offer;
                                self.record_unknown(settings, offer, now);
                                return Err(error);

                            }

                        }
                    }

                }
                let active = self.active.as_mut().unwrap();
                if active.binding.mode == Mode::Press
                    && let Some((interval_ms, window_ms)) = action.repeat_press()
                    && now.saturating_duration_since(active.started) < Duration::from_millis(window_ms)
                    && now.saturating_duration_since(active.last_press) >= Duration::from_millis(interval_ms)
                {
                    match host.press_key(active.binding.key, action.press_ms()) {

                        Ok(true) => {

                            active.last_press = Instant::now().max(now);
                            self.note = "Repeating the current action input while the offer remains valid";

                        }
                        Ok(false) => {}
                        Err(error) => {

                            let offer = active.offer;
                            self.record_unknown(settings, offer, now);
                            return Err(error);

                        }

                    }
                }
                if let Some(hold) = active.hold {
                    if active.binding.mode == Mode::Timed
                        && now.saturating_duration_since(active.started)
                            >= Duration::from_millis(u64::from(active.binding.hold_ms))
                    {

                        host.end_hold(hold)?;
                        self.active.as_mut().unwrap().hold = None;
                        if action == Action::Lunge {
                            self.active = None;
                        }

                    } else if !host.renew_hold(hold)? {
                        self.cancel(host)?;
                    }
                } else if action == Action::Lunge {
                    self.active = None;
                }
                Ok(())

            }

            fn wait_outcome(&mut self, host: &mut dyn GameModifierHost, now: Instant) -> Result<(), String> {

                let active = self.active.as_mut().unwrap();
                if let Some(hold) = active.hold {
                    host.end_hold(hold)?;
                }
                active.hold = None;
                active.check_released = false;
                self.outcome_until = Some(if active.acknowledged {
                    now + __ack_timeout
                } else {
                    active.expires_at()
                });
                self.note = "Action input released; waiting for a delayed game state update";
                Ok(())

            }

            fn poll_outcome(
                &mut self,
                host: &mut dyn GameModifierHost,
                settings: &ViolenceDistrictSettings,
                local: &PlayerSnapshot,
                roster: &PlayerRosterSnapshot,
                world: Option<&WorldSnapshot>,
                sample: Option<&Observation>,
                now: Instant,
                now_ms: u64,
            ) -> Result<(), String> {

                let active = self.active.as_ref().unwrap();
                let offer = active.offer;
                let target = active.token.target;
                // input is released; delayed feedback depends on target state, not unrelated UI reads.
                let Some(sample) = sample.filter(|sample| {
                    sample.fresh(now) && sample.player == local.key && sample.character == local.character_address
                }) else {

                    self.note = "Cancelled: delayed outcome data became unreadable, stale, or changed identity";
                    return self.cancel(host);

                };
                if !offer.action.enabled(settings)
                    || offer.action.check_offer_outcome(offer, local, now_ms).is_err()
                    || offer.action.binding(settings) != active.configured
                    || offer.action.check_binding(settings, offer) != Ok(active.binding)
                    || sample.offers.iter().any(|next| {
                        next.action == offer.action
                            && (next.prompt != offer.prompt
                                || next.generation != offer.generation
                                || offer.action.check_binding(settings, *next) != Ok(active.binding))
                    })
                {

                    self.note = "Cancelled: the action, binding, player snapshot, or prompt generation changed";
                    return self.cancel(host);

                }
                if now >= self.outcome_until.unwrap() {

                    self.cancel(host)?;
                    self.note = "Unknown outcome: no delayed game state update before the action timeout";
                    self.last_result = Some(self.note);
                    return Ok(());

                }
                if let Some(result) =
                    self.active.as_mut().unwrap().feedback.observe(offer.action, target, local, roster, world, now_ms)
                {

                    self.cancel(host)?;
                    self.note = result;
                    self.last_result = Some(result);
                    return Ok(());

                }
                if offer.action.check_offer_local(offer, local, now_ms).is_err()
                    || (sample.reliable
                        && sample.offers.iter().any(|next| {
                            next.action.priority() < offer.action.priority()
                                && self.offer_target(*next, settings, local, roster, world, now, now_ms).is_ok()
                        }))
                {

                    self.note = "Outcome wait ended: player state changed or another action is available";
                    return self.cancel(host);

                }
                self.note = "Action input released; waiting for a delayed game state update";
                Ok(())

            }
        }

        pub(super) fn lunge_target(
            local: &PlayerSnapshot,
            roster: &PlayerRosterSnapshot,
            view: Option<&(GameFrameSource, Instant)>,
            settings: &ViolenceDistrictSettings,
            now: Instant,
            now_ms: u64,
        ) -> Option<Target> {

            Action::Lunge.check_local(local, now_ms).ok()?;
            let (view, observed_at) = view?;
            if Instant::now().max(now).checked_duration_since(*observed_at).is_none_or(|age| age > __max_age)
                || view
                    .local_player
                    .as_deref()
                    .is_none_or(|player| {
                        player.key != local.key || player.character_address != local.character_address
                    })
            {
                return None;
            }
            let mut combat = settings.combat;
            combat.attack_range = combat.lunge_distance;
            let target =
                super::super::attack::select_range(local, roster, view, combat, settings.combat.attack_range, now_ms)?;
            Some(Target::Player(target.player.key, target.player.character_address))

        }
    }
    mod action_reasons {
        use super::*;

        impl ActionRuntime {
            pub(super) fn offered(
                &self,
                settings: &ViolenceDistrictSettings,
                local: &PlayerSnapshot,
                roster: &PlayerRosterSnapshot,
                world: Option<&WorldSnapshot>,
                sample: &Observation,
                now: Instant,
                now_ms: u64,
            ) -> Option<(Offer, Target)> {

                self.offered_for(settings, local, roster, world, sample, now, now_ms, None)

            }

            pub(super) fn offered_for(
                &self,
                settings: &ViolenceDistrictSettings,
                local: &PlayerSnapshot,
                roster: &PlayerRosterSnapshot,
                world: Option<&WorldSnapshot>,
                sample: &Observation,
                now: Instant,
                now_ms: u64,
                progress: Option<Action>,
            ) -> Option<(Offer, Target)> {

                if !sample.reliable
                    || !sample.fresh(now)
                    || sample.player != local.key
                    || sample.character != local.character_address
                    || (sample.progress_visible && sample.progress.is_none())
                {
                    return None;
                }
                sample
                    .offers
                    .iter()
                    .filter(|offer| progress.is_none_or(|progress| offer.action.continues(Some(progress))))
                    .filter_map(|offer| {

                        let target = self.offer_target(*offer, settings, local, roster, world, now, now_ms).ok()?;
                        Some((*offer, target))

                    })
                    .min_by_key(|(offer, _)| (offer.action.priority(), offer.prompt))

            }

            pub(super) fn offer_target(
                &self,
                offer: Offer,
                settings: &ViolenceDistrictSettings,
                local: &PlayerSnapshot,
                roster: &PlayerRosterSnapshot,
                world: Option<&WorldSnapshot>,
                now: Instant,
                now_ms: u64,
            ) -> Result<Target, &'static str> {

                if !offer.action.enabled(settings) {
                    return Err("Action is disabled");
                }
                if offer.action == Action::Repair && self.repair_moving {
                    return Err("Manual movement has priority; release WASD to repair");
                }
                if offer.source
                    && !matches!(
                offer.action,
                Action::SelfHeal | Action::SelfRescue | Action::Wiggle
            )
                    && (local.control.stunned == Some(true) || local.control.immobile == Some(true))
                {
                    return Err("VD reports that the current character is stunned or immobile");
                }
                if (offer.action == Action::Carry && local.control.carrying == Some(true))
                    || (offer.action == Action::Hook && local.control.carrying == Some(false))
                {
                    return Err("VD carry state does not allow this action");
                }
                offer.action.check_offer_local(offer, local, now_ms)?;
                offer.action.check_binding(settings, offer)?;
                if !self.ready(offer, now) {
                    return Err(
                        if self.uncertain.get(&offer.action).is_some_and(|attempt| {
                            attempt.offer.prompt == offer.prompt && attempt.offer.generation == offer.generation
                        }) {
                            "Input outcome unknown; waiting for a new prompt or binding"
                        } else {
                            "Input already submitted; waiting for the retry interval"
                        },
                    );
                }
                let target = offer.action.offered_candidate(offer, local, roster, world, settings, now_ms)?;
                if let Target::World(key) = target
                    && self.traversals.contains_key(&key)
                {
                    return Err("Traversal is already latched; waiting for exit or retry");
                }
                Ok(target)

            }

            pub(super) fn report_idle(
                &mut self,
                settings: &ViolenceDistrictSettings,
                local: &PlayerSnapshot,
                roster: &PlayerRosterSnapshot,
                world: Option<&WorldSnapshot>,
                view: Option<&(GameFrameSource, Instant)>,
                now: Instant,
                now_ms: u64,
            ) {

                let reasons = collect(self, settings, local, roster, world, view, self.observed.as_ref(), now, now_ms);
                self.reasons.update(self.note, reasons);
                self.show_reasons = true;

            }

            pub(super) fn lunge_ready(&self, settings: &ViolenceDistrictSettings, now: Instant) -> bool {

                self.last_lunge
                    .max(self.uncertain.get(&Action::Lunge).map(|attempt| attempt.at))
                    .is_none_or(|last| {
                        now.saturating_duration_since(last)
                            >= Duration::from_millis(u64::from(settings.combat.attack_interval_ms))
                    })

            }
        }

        const __rows: [(Action, &str); 15] = [
            (Action::SelfRescue, "Self Unhook"),
            (Action::Wiggle, "Wiggle"),
            (Action::Pallet, "Pallet"),
            (Action::Slide, "Pallet Slide"),
            (Action::Vault, "Vault"),
            (Action::Rescue, "Unhook"),
            (Action::Hook, "Hook"),
            (Action::Kick, "Generator Kick"),
            (Action::Break, "Pallet Break"),
            (Action::Carry, "Carry"),
            (Action::SelfHeal, "Self Heal"),
            (Action::Heal, "Teammate Heal"),
            (Action::Gate, "Exit Gate"),
            (Action::Repair, "Generator"),
            (Action::Lunge, "Lunge"),
        ];

        #[derive(Default)]
        pub(super) struct Reasons {
            phase: &'static str,
            values: [Option<&'static str>; __rows.len()],
            text: String,
        }

        impl Reasons {
            pub(super) fn update(&mut self, phase: &'static str, values: [Option<&'static str>; __rows.len()]) {

                if self.phase == phase && self.values == values {
                    return;
                }
                self.phase = phase;
                self.values = values;
                self.text.clear();
                if !phase.is_empty() {
                    self.text.push_str(phase);
                }
                for ((_, name), reason) in __rows.iter().zip(values) {

                    let Some(reason) = reason else {
                        continue;
                    };
                    if !self.text.is_empty() {
                        self.text.push_str(" | ");
                    }
                    self.text.push_str(name);
                    self.text.push_str(": ");
                    self.text.push_str(reason);

                }

            }

            pub(super) fn text(&self) -> &str {

                &self.text

            }
        }

        pub(super) fn collect(
            runtime: &ActionRuntime,
            settings: &ViolenceDistrictSettings,
            local: &PlayerSnapshot,
            roster: &PlayerRosterSnapshot,
            world: Option<&WorldSnapshot>,
            view: Option<&(GameFrameSource, Instant)>,
            sample: Option<&Observation>,
            now: Instant,
            now_ms: u64,
        ) -> [Option<&'static str>; __rows.len()] {

            std::array::from_fn(|index| {

                let action = __rows[index].0;
                if !action.enabled(settings) {
                    return None;
                }
                if action == Action::Repair && runtime.repair_moving {
                    return Some("Manual movement has priority; release WASD to repair");
                }
                if action == Action::Lunge {

                    if let Err(reason) = action.check_local(local, now_ms) {
                        return Some(reason);
                    }
                    let offer = Offer {
                        action,
                        prompt: local.character_address,
                        generation: now_ms,
                        key: None,
                        mode: None,
                        source: true,
                    };
                    if let Err(reason) = action.check_binding(settings, offer) {
                        return Some(reason);
                    }
                    return Some(if !runtime.lunge_ready(settings, now) {
                        "Waiting for the configured attack interval"
                    } else if lunge_target(local, roster, view, settings, now, now_ms).is_none() {
                        "Current lunge target is unavailable or ineligible"
                    } else {
                        "Candidate ready; no input has been submitted"
                    });

                }
                let Some(sample) = sample else {
                    return Some("Current action prompts are unavailable or stale");
                };
                if sample.player != local.key || sample.character != local.character_address {
                    return Some("Action prompts belong to another player or character");
                }
                if !sample.fresh(now) {
                    return Some("Current action prompts are unavailable or stale");
                }
                if !sample.reliable {
                    return Some("Action UI snapshot is unreliable");
                }
                if sample.skill_check_visible {
                    return Some("Skill check owns the current input");
                }
                if sample.progress_visible {
                    return Some("A game action already owns the current input");
                }
                let mut rejected = None;
                for offer in sample.offers.iter().filter(|offer| offer.action == action) {
                    match runtime.offer_target(*offer, settings, local, roster, world, now, now_ms) {

                        Ok(_) => return Some("Candidate ready; no input has been submitted"),
                        Err(reason) => {
                            rejected.get_or_insert(reason);
                        }

                    }
                }
                if rejected.is_some() {
                    return rejected;
                }
                if matches!(action, Action::Kick | Action::Break)
                    && let Some(reason) = sample.issues.iter().find_map(|issue| {
                        if let Issue::Destroy(reason) = issue {
                            Some(*reason)
                        } else {
                            None
                        }
                    })
                {
                    return Some(reason);
                }
                if let Err(reason) = action.check_local(local, now_ms) {
                    return Some(reason);
                }
                if sample
                    .issues
                    .iter()
                    .any(|issue| matches!(issue, Issue::Prompt { action: failed, .. } if *failed == action))
                {
                    return Some("Action prompt could not be read");
                }
                if sample.issues.iter().any(|issue| matches!(issue, Issue::Mapping(_) | Issue::PromptRoot(_))) {
                    return Some("Action prompt discovery is incomplete");
                }
                Some(if action == Action::SelfHeal {
                    "No visible self-heal or recovery prompt"
                } else {
                    "No visible action prompt"
                })

            })

        }
    }
    mod action_source {
        use crate::services::players::{PlayerLifeState, PlayerRosterSnapshot, PlayerSnapshot};
        use crate::services::world::WorldSnapshot;
        use crate::settings::ViolenceDistrictSettings;

        use super::super::action_observer::Observation;
        use super::super::action_types::{Action, Offer, Target, current_player};
        use super::super::gate_power::Gate;
        use super::super::player_role::{ViolenceDistrictRole, detect_player_role};

        const __source_actions: [Action; 11] = [
            Action::Repair,
            Action::Heal,
            Action::SelfHeal,
            Action::Rescue,
            Action::SelfRescue,
            Action::Pallet,
            Action::Slide,
            Action::Vault,
            Action::Gate,
            Action::Carry,
            Action::Hook,
        ];

        mod destroy {
            use crate::services::players::PlayerSnapshot;
            use crate::services::world::{WorldEntityKind, WorldSnapshot};
            use crate::settings::ViolenceDistrictSettings;

            use super::{Action, Observation};

            pub(super) fn resolve(
                sample: &mut Observation,
                settings: &ViolenceDistrictSettings,
                local: &PlayerSnapshot,
                world: Option<&WorldSnapshot>,
                now_ms: u64,
            ) {

                if !sample
                    .offers
                    .iter()
                    .any(|offer| matches!(offer.action, Action::Destroy | Action::Kick | Action::Break))
                {
                    return;
                }
                let action = if sample.reliable && sample.ui_readable {
                    match classify(settings, local, world, now_ms) {

                        Ok(action) => Some(action),
                        Err(reason) => {

                            let mut issues = sample.issues.to_vec();
                            issues.push(super::super::super::action_observer::Issue::Destroy(reason));
                            sample.issues = issues.into();
                            None

                        }

                    }
                } else {
                    None
                };
                sample.offers = sample
                    .offers
                    .iter()
                    .filter_map(|offer| {

                        if !matches!(offer.action, Action::Destroy | Action::Kick | Action::Break) {
                            return Some(*offer);
                        }
                        let mut offer = *offer;
                        offer.action = action?;
                        Some(offer)

                    })
                    .collect();

            }

            fn classify(
                settings: &ViolenceDistrictSettings,
                local: &PlayerSnapshot,
                world: Option<&WorldSnapshot>,
                now_ms: u64,
            ) -> Result<Action, &'static str> {

                Action::Destroy.check_prompt(local, now_ms)?;
                let world = world
                    .filter(|world| world.fresh(now_ms) && world.sequence != 0)
                    .ok_or("Destroy prompt needs current world objects")?;
                let position = local.position.ok_or("Destroy prompt needs a current local position")?;
                if ![position.x, position.y, position.z].into_iter().all(f32::is_finite) {
                    return Err("Destroy prompt needs a finite local position");
                }
                let mut selected = None;
                for entity in world.entities.iter() {

                    if entity.pallet_state == Some(crate::services::world::PalletState::Destroyed) {
                        continue;
                    }
                    let action = match entity.kind {

                        WorldEntityKind::Generator => Action::Kick,
                        WorldEntityKind::Pallet => Action::Break,
                        _ => continue,

                    };
                    let range = action.range(settings);
                    if !range.is_finite() || !(1.0..=50.0).contains(&range) {
                        return Err("Destroy action range is invalid");
                    }
                    if position.distance(entity.position) > range {
                        continue;
                    }
                    // destroy and destroy2 do not identify the object type by themselves.
                    if entity.key.address == 0
                        || entity.key.generation == 0
                        || ![entity.position.x, entity.position.y, entity.position.z].into_iter().all(f32::is_finite)
                        || selected.is_some_and(|previous| previous != action)
                    {
                        return Err("Destroy target is invalid or both generator and pallet are nearby");
                    }
                    selected = Some(action);

                }
                let action = selected.ok_or("No generator or pallet identifies this destroy prompt")?;
                if !action.enabled(settings) {
                    return Err("The action matching this destroy target is disabled");
                }
                Ok(action)

            }
        }

        pub(super) fn add_source_offers(
            sample: &mut Observation,
            settings: &ViolenceDistrictSettings,
            local: &PlayerSnapshot,
            roster: &PlayerRosterSnapshot,
            world: Option<&WorldSnapshot>,
            now_ms: u64,
        ) {

            destroy::resolve(sample, settings, local, world, now_ms);
            let was_reliable = sample.reliable && sample.ui_readable;
            let mut offers = if was_reliable {
                sample.offers.iter().copied().filter(|offer| !offer.source).collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            if sample.skill_check_visible || sample.progress_visible {

                sample.offers = offers.into();
                sample.reliable = was_reliable;
                return;

            }
            let original_len = offers.len();
            for action in __source_actions {

                if !action.enabled(settings)
                    || action.check_local(local, now_ms).is_err()
                    || offers
                        .iter()
                        .any(|offer| {
                            offer.action == action && action.check_binding(settings, *offer).is_ok()
                        })
                {
                    continue;
                }
                let Some(target) = action.target(local, roster, world, settings, now_ms, None) else {
                    continue;
                };
                if !source_target_confirmed(action, target, local, roster, settings, sample.gates.as_ref(), now_ms) {
                    continue;
                }
                let Some((prompt, generation)) = source_identity(target) else {
                    continue;
                };
                let source = Offer {
                    action,
                    prompt,
                    generation,
                    key: None,
                    mode: None,
                    source: true,
                };
                if offers.iter().any(|offer| offer.action == action) {

                    let Ok(binding) = action.check_binding(settings, source) else {
                        continue;
                    };
                    if offers.iter().any(|offer| {
                        offer.action == action
                            && (offer.key.is_some_and(|key| key != binding.key)
                                || offer.mode.is_some_and(|mode| mode != binding.mode))
                    }) {
                        continue;
                    }
                    // an empty icon must not suppress independently confirmed state.
                    offers.retain(|offer| offer.action != action);

                }
                offers.push(source);

            }
            offers.sort_by_key(|offer| (offer.action.priority(), offer.prompt, offer.generation));
            sample.offers = offers.into();
            sample.reliable = was_reliable || sample.offers.len() > original_len;

        }

        fn source_target_confirmed(
            action: Action,
            target: Target,
            local: &PlayerSnapshot,
            roster: &PlayerRosterSnapshot,
            settings: &ViolenceDistrictSettings,
            gates: &[Gate],
            now_ms: u64,
        ) -> bool {

            match action {

                Action::SelfHeal => {
                    target == Target::Player(local.key, local.character_address)
                        && matches!(
                    local.life_state,
                    PlayerLifeState::Injured | PlayerLifeState::Downed
                )
                }
                Action::SelfRescue => {
                    target == Target::Player(local.key, local.character_address)
                        && local.life_state == PlayerLifeState::Hooked
                }
                Action::Heal | Action::Rescue | Action::Carry => {

                    let Target::Player(key, character) = target else {
                        return false;
                    };
                    roster
                        .players
                        .iter()
                        .find(|player| {
                            current_player(roster, player, now_ms)
                                && player.key == key
                                && player.character_address == character
                        })
                        .is_some_and(|player| match action {

                            Action::Heal => matches!(
                        player.life_state,
                        PlayerLifeState::Injured | PlayerLifeState::Downed
                    ),
                            Action::Rescue => player.life_state == PlayerLifeState::Hooked,
                            Action::Carry => player.life_state == PlayerLifeState::Downed,
                            _ => false,

                        })

                }
                Action::Hook => {

                    if !matches!(target, Target::World(_)) || local.control.carrying != Some(true) {
                        return false;
                    }
                    let Some(carried_user_id) = local.control.carried_user_id else {
                        return false;
                    };
                    let Some(position) = local.position else {
                        return false;
                    };
                    roster.players.iter().any(|player| {
                        current_player(roster, player, now_ms)
                            && player.key != local.key
                            && detect_player_role(player) == ViolenceDistrictRole::Survivor
                            && player.life_state == PlayerLifeState::Carried
                            && player.user_id == Some(carried_user_id)
                            && super::super::action_types::fresh_state(player.state_updated_at_ms, now_ms)
                            && player.position.is_some_and(|point| position.distance(point) <= action.range(settings))
                    })

                }
                Action::Gate => {

                    let Target::World(key) = target else {
                        return false;
                    };
                    gates.iter().any(|gate| gate.key == key && gate.powered == Some(true))

                }
                Action::Repair | Action::Pallet | Action::Slide | Action::Vault => true,
                Action::Wiggle | Action::Lunge | Action::Kick | Action::Break | Action::Destroy => false,

            }

        }

        fn source_identity(target: Target) -> Option<(usize, u64)> {

            match target {

                Target::Player(key, character) => Some((character, key.generation)),
                Target::World(key) => Some((key.address, key.generation)),
                Target::Prompt(_, _) => None,

            }

        }
    }
    mod action_update {
        use super::*;

        use crate::services::players::PlayerLifeState;
        use super::super::action_types::fresh_state;

        impl ActionRuntime {
            pub(super) fn update_actions(
                &mut self,
                host: &mut dyn GameModifierHost,
                settings: &ViolenceDistrictSettings,
                world: Option<&WorldSnapshot>,
                view: Option<&(GameFrameSource, Instant)>,
                input_allowed: bool,
                now: Instant,
                observation_error: &mut Option<Arc<str>>,
            ) -> Result<(), String> {

                self.show_reasons = false;
                let read_prompts = prompt_actions(settings)
                    || settings.world.auto_heal_skill_check
                    || settings.world.auto_skill_check
                    || settings.player.auto_sprint
                    || settings.combat.auto_attack
                    || settings.combat.auto_parry
                    || settings.combat.lunge_assist
                    || settings.alerts.exit_gates_powered
                    || (settings.visuals.fade_during_interactions
                        && (settings.visuals.esp
                            || settings.visuals.generators
                            || settings.visuals.pallets
                            || settings.visuals.windows
                            || settings.visuals.exit_gates
                            || settings.visuals.hooks
                            || settings.visuals.hatch));
                if !read_prompts && !settings.combat.lunge_assist {
                    return self.reset(host);
                }
                self.consumed.retain(|action, _| action.enabled(settings));
                self.uncertain
                    .retain(|action, attempt| {
                        action.enabled(settings) && action.binding(settings) == attempt.binding
                    });
                self.note = "Waiting for the current player";
                let Some(local) = host.local_snapshot() else {

                    self.power.clear();
                    return self.cancel(host);

                };
                let identity = (local.key, local.character_address);
                if self.identity != Some(identity) {

                    self.reset(host)?;
                    self.identity = Some(identity);

                }
                let now_ms = crate::shared::time::unix_ms();
                self.refresh_self_rescue_latch(&local, now_ms);
                if fresh(local.updated_at_ms, now_ms)
                    && let Some(position) = local.position
                {
                    self.traversals.retain(|key, traversal| {
                        traversal.offer.action.enabled(settings)
                            && position.distance(traversal.point) <= traversal.offer.action.range(settings) + 1.0
                            && world
                                .filter(|world| world.fresh(now_ms))
                                .is_none_or(|world| world.entities.iter().any(|entity| entity.key == *key))
                    });
                }
                self.note = self.last_result.unwrap_or("Waiting for an enabled action prompt");
                if self.observer.as_ref().is_some_and(ActionObserver::stopped) {

                    self.observer = None;
                    self.observed = None;
                    self.power.clear();

                }
                if read_prompts && self.observer.is_none() {
                    match host.clone_reader().and_then(ActionObserver::spawn) {

                        Ok(observer) => self.observer = Some(observer),
                        Err(error) => {

                            self.observed = None;
                            self.power.clear();
                            *observation_error = Some(error.into());

                        }

                    }
                }
                if !read_prompts {

                    self.observer = None;
                    self.observed = None;

                }
                if world.map_or(0, |world| world.sequence) != self.world_sequence {

                    self.world_sequence = world.map_or(0, |world| world.sequence);
                    self.gate_keys = world
                        .map(|world| {
                            world
                                .entities
                                .iter()
                                .filter(|entity| entity.kind == WorldEntityKind::ExitGate)
                                .take(32)
                                .map(|entity| entity.key)
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default()
                        .into();

                }
                if let Some(sample) = self.observer.as_ref().and_then(|observer| {
                    observer.refresh(
                        local.key,
                        local.character_address,
                        Arc::clone(&self.gate_keys),
                        settings.player.auto_sprint,
                    )
                }) {
                    self.observed = Some(sample);
                }
                let sampled_at = Instant::now();
                let sample = self.observed.clone().filter(|sample| {
                    sample.player == local.key
                        && sample.character == local.character_address
                        && sample.fresh(sampled_at)
                });
                let power_sample = sample
                    .as_ref()
                    .filter(|_| {
                        settings.alerts.exit_gates_powered && world.is_some_and(|world| world.fresh(now_ms))
                    });
                self.power.update(
                    power_sample.map(|sample| sample.gates.as_ref()),
                    &self.gate_keys,
                    self.world_sequence,
                    power_sample.map_or(0, |sample| sample.observed_at_ms),
                );
                let roster = host.player_roster();
                let now = Instant::now().max(now);
                let now_ms = crate::shared::time::unix_ms();
                let sample = sample
                    .or_else(|| {
                        prompt_actions(settings).then(|| Observation {
                            player: local.key,
                            character: local.character_address,
                            offers: Arc::from([]),
                            issues: Arc::from([]),
                            progress: None,
                            progress_visible: false,
                            skill_check_visible: false,
                            reliable: false,
                            ui_readable: false,
                            sprint: Default::default(),
                            observed_at: now,
                            observed_at_ms: now_ms,
                            read_span: Duration::ZERO,
                            gates: Arc::from([]),
                        })
                    })
                    .map(|mut sample| {

                        add_source_offers(&mut sample, settings, &local, &roster, world, now_ms);
                        sample

                    });
                if let Some(sample) = sample.as_ref() {

                    self.observed = Some(sample.clone());
                    self.uncertain.retain(|_, attempt| {
                        attempt.offer.action == Action::Lunge
                            || attempt.offer.action == Action::SelfRescue
                            || !attempt.offer.source
                            || sample.offers.iter().any(|offer| {
                                offer.action == attempt.offer.action
                                    && offer.prompt == attempt.offer.prompt
                                    && offer.generation == attempt.offer.generation
                            })
                    });

                }
                if let Some(error) =
                    self.update_issues(sample.as_ref().filter(|sample| sample.fresh(now)), settings, read_prompts)
                {
                    *observation_error = Some(error);
                }
                if !input_allowed {
                    return self.pause(host);
                }
                self.repair_moving = host.movement_pressed();
                if self.repair_moving
                    && self.active.as_ref().is_some_and(|active| active.offer.action == Action::Repair)
                {

                    self.cancel(host)?;
                    self.consumed.remove(&Action::Repair);
                    self.uncertain.remove(&Action::Repair);
                    self.last_result = None;
                    self.note = "Repair paused for manual movement";

                }
                let sample =
                    sample.filter(|sample| {
                        (sample.reliable || self.outcome_until.is_some()) && sample.fresh(now)
                    });
                if let Some(sample) = sample.as_ref().filter(|sample| sample.reliable) {
                    self.retry_traversals(sample, now);
                }
                if self.active.is_some() {

                    let was_waiting = self.outcome_until.is_some();
                    self.maintain(host, settings, &local, &roster, world, view, sample.as_ref(), now, now_ms)?;
                    if self.active.is_some() || !was_waiting {
                        return Ok(());
                    }

                }
                if sample.as_ref().is_some_and(|sample| sample.skill_check_visible) {

                    self.note = "Skill check owns the current input; interaction attempts wait for it to finish";
                    return Ok(());

                }
                let progress =
                    sample.as_ref().filter(|sample| sample.progress_visible).and_then(|sample| sample.progress);
                let offered = sample.as_ref().and_then(|sample| match progress {

                    Some(progress) => self.offered_for(
                        settings,
                        &local,
                        &roster,
                        world,
                        sample,
                        now,
                        now_ms,
                        Some(progress),
                    ),
                    None => self.offered(settings, &local, &roster, world, sample, now, now_ms),

                });
                if sample.as_ref().is_some_and(|sample| sample.progress_visible) && offered.is_none() {

                    self.note = "A game action is already in progress; no matching enabled automation can own it";
                    return Ok(());

                }
                if let Some((offer, target)) = offered {

                    let feedback = Feedback::capture(target, &local, &roster, world, now_ms);
                    self.start_offered(host, settings, offer, target, feedback, world, now)?;

                } else if settings.combat.lunge_assist
                    && self.idle_input(now)
                    && self.lunge_ready(settings, now)
                    && let Some(target) = lunge_target(&local, &roster, view, settings, now, now_ms)
                {

                    let offer = Offer {
                        action: Action::Lunge,
                        prompt: local.character_address,
                        generation: now_ms,
                        key: None,
                        mode: None,
                        source: true,
                    };
                    let feedback = Feedback::capture(target, &local, &roster, world, now_ms);
                    self.start(host, settings, offer, target, feedback, now)?;

                } else {

                    if sample.is_none() && read_prompts {
                        self.note = "Waiting for readable current action prompts; lunge uses its own target data";
                    }
                    self.report_idle(settings, &local, &roster, world, view, now, now_ms);

                }
                Ok(())

            }

            pub(super) fn refresh_self_rescue_latch(&mut self, local: &PlayerSnapshot, now_ms: u64) {

                if fresh(local.updated_at_ms, now_ms)
                    && fresh_state(local.state_updated_at_ms, now_ms)
                    && local.life_state != PlayerLifeState::Hooked
                    && local.life_state != PlayerLifeState::Unknown
                {

                    self.consumed.remove(&Action::SelfRescue);
                    self.uncertain.remove(&Action::SelfRescue);

                }

            }
        }
    }
    use action_maintain::lunge_target;
    use action_source::add_source_offers;

    #[derive(Clone, Copy, Eq, PartialEq)]
    struct Token {
        prompt: usize,
        generation: u64,
        target: Target,
    }

    struct Active {
        offer: Offer,
        token: Token,
        binding: ViolenceDistrictBinding,
        configured: ViolenceDistrictBinding,
        hold: Option<u64>,
        started: Instant,
        last_press: Instant,
        acknowledged: bool,
        check_released: bool,
        feedback: Feedback,
    }

    struct Traversal {
        offer: Offer,
        point: Vec3,
        retry_at: Option<Instant>,
    }

    struct Uncertain {
        offer: Offer,
        binding: ViolenceDistrictBinding,
        at: Instant,
    }

    #[derive(Default)]
    pub(super) struct ActionRuntime {
        note: &'static str,
        reasons: action_reasons::Reasons,
        show_reasons: bool,
        last_result: Option<&'static str>,
        observer: Option<ActionObserver>,
        observed: Option<Observation>,
        read_issues: Arc<[Issue]>,
        read_error: Option<Arc<str>>,
        identity: Option<(PlayerKey, usize)>,
        active: Option<Active>,
        outcome_until: Option<Instant>,
        consumed: HashMap<Action, (Token, Instant)>,
        uncertain: HashMap<Action, Uncertain>,
        traversals: HashMap<WorldEntityKey, Traversal>,
        gate_keys: Arc<[WorldEntityKey]>,
        world_sequence: u64,
        power: Power,
        last_lunge: Option<Instant>,
        repair_moving: bool,
    }

    impl ActionRuntime {
        #[cfg(test)]
        pub(super) fn observe_for_test(&mut self, sample: Option<Observation>) {

            if let Some(sample) = sample {

                self.identity.get_or_insert((sample.player, sample.character));
                self.observer = Some(ActionObserver::sample_for_test(sample.clone()));
                self.observed = Some(sample);

            } else {

                self.observer = None;
                self.observed = None;

            }

        }

        pub(super) fn update(
            &mut self,
            host: &mut dyn GameModifierHost,
            settings: &ViolenceDistrictSettings,
            world: Option<&WorldSnapshot>,
            view: Option<&(GameFrameSource, Instant)>,
            input_allowed: bool,
            now: Instant,
        ) -> Result<(), Failure> {

            let mut observation_error = None;
            let result = self.update_actions(host, settings, world, view, input_allowed, now, &mut observation_error);
            match (result, observation_error) {

                (Err(error), Some(observation)) => Err(Failure::Input(format!(
                "Observer unavailable: {observation}; input failed: {error}"
            ))),
                (Err(error), None) => Err(Failure::Input(error)),
                (Ok(()), Some(error)) => Err(Failure::Observation(error)),
                (Ok(()), None) => Ok(()),

            }

        }

        fn update_issues(
            &mut self,
            sample: Option<&Observation>,
            settings: &ViolenceDistrictSettings,
            read_prompts: bool,
        ) -> Option<Arc<str>> {

            use std::fmt::Write;

            let issues = sample.map_or(&[][..], |sample| sample.issues.as_ref());
            let relevant = issues.iter().filter(|issue| match issue {

                Issue::Prompt { action, .. } => action.enabled(settings),
                Issue::GatePower(_) => {
                    settings.alerts.exit_gates_powered || Action::Gate.enabled(settings)
                }
                _ => read_prompts,

            });
            if !self.read_issues.iter().eq(relevant.clone()) {

                self.read_issues = relevant.copied().collect::<Vec<_>>().into();
                self.read_error = if self.read_issues.is_empty() {
                    None
                } else {

                    let mut note = String::new();
                    for issue in self.read_issues.iter() {

                        if !note.is_empty() {
                            note.push_str("; ");
                        }
                        let _ = write!(note, "{issue}");

                    }
                    Some(note.into())

                };

            }
            self.read_error.clone()

        }

        fn start_offered(
            &mut self,
            host: &mut dyn GameModifierHost,
            settings: &ViolenceDistrictSettings,
            offer: Offer,
            target: Target,
            feedback: Feedback,
            world: Option<&WorldSnapshot>,
            now: Instant,
        ) -> Result<(), String> {

            if self.start(host, settings, offer, target, feedback, now)?
                && matches!(offer.action, Action::Slide | Action::Vault)
                && let Target::World(key) = target
                && let Some(entity) = world.and_then(|world| world.entities.iter().find(|entity| entity.key == key))
            {
                self.traversals.insert(
                    key,
                    Traversal {
                        offer,
                        point: entity.position,
                        retry_at: self.active.as_ref().map(Active::expires_at),
                    },
                );
            }
            Ok(())

        }

        fn start(
            &mut self,
            host: &mut dyn GameModifierHost,
            settings: &ViolenceDistrictSettings,
            offer: Offer,
            target: Target,
            mut feedback: Feedback,
            now: Instant,
        ) -> Result<bool, String> {

            self.show_reasons = false;
            let token = Token { prompt: offer.prompt, generation: offer.generation, target };
            if !self.ready(offer, now) {

                self.note = if self.uncertain.get(&offer.action).is_some_and(|attempt| {
                    attempt.offer.prompt == offer.prompt && attempt.offer.generation == offer.generation
                }) {
                    "Input outcome is unknown; waiting for a new prompt or binding"
                } else {
                    "Input was submitted; waiting before another offered attempt"
                };
                return Ok(false);

            }
            let binding = match offer.action.check_binding(settings, offer) {

                Ok(binding) => binding,
                Err(reason) => {

                    self.note = reason;
                    return Ok(false);

                }

            };
            let input = match binding.mode {

                Mode::Press => host.press_key(binding.key, offer.action.press_ms()).map(|sent| (sent, None)),
                Mode::Hold | Mode::Timed => host.begin_hold(binding.key).map(|hold| (hold.is_some(), hold)),
                Mode::Prompt => return Ok(false),

            };
            let (sent, hold) = match input {

                Ok(input) => input,
                Err(error) => {

                    self.record_unknown(settings, offer, now);
                    return Err(error);

                }

            };
            if !sent {

                self.note = "Input was not submitted; waiting for the key or input channel";
                return Ok(false);

            }
            let submitted_at = Instant::now().max(now);
            self.uncertain.remove(&offer.action);
            self.consumed.insert(offer.action, (token, submitted_at));
            if offer.action == Action::Lunge {
                self.last_lunge = Some(submitted_at);
            }
            feedback.submitted(crate::shared::time::unix_ms());
            self.outcome_until = None;
            self.active = Some(Active {
                offer,
                token,
                binding,
                configured: offer.action.binding(settings),
                hold,
                started: submitted_at,
                last_press: submitted_at,
                acknowledged: false,
                check_released: false,
                feedback,
            });
            self.last_result = None;
            self.note = "Input submitted; game outcome is not confirmed";
            Ok(true)

        }

        fn record_unknown(&mut self, settings: &ViolenceDistrictSettings, offer: Offer, now: Instant) {

            self.uncertain.insert(
                offer.action,
                Uncertain {
                    offer,
                    binding: offer.action.binding(settings),
                    at: Instant::now().max(now),
                },
            );
            self.note = if offer.action == Action::Lunge {
                "Input outcome is unknown; waiting for recovery and the next attack interval"
            } else {
                "Input outcome is unknown; waiting for a new prompt or binding"
            };
            self.last_result = Some(self.note);

        }

        fn retry_traversals(&mut self, sample: &Observation, now: Instant) {

            self.traversals.retain(|_, traversal| {
                traversal.retry_at.is_none_or(|at| now < at) || !sample.offers.contains(&traversal.offer)
            });

        }

        pub(super) fn pause(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {

            self.show_reasons = false;
            self.repair_moving = false;
            self.note = "Paused: game input is not focused or is disabled";
            self.cancel(host)

        }

        pub(super) fn cancel(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {

            if let Some(hold) = self.active.as_ref().and_then(|active| active.hold) {
                host.end_hold(hold)?;
            }
            self.active = None;
            self.outcome_until = None;
            Ok(())

        }

        pub(super) fn reset(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {

            self.cancel(host)?;
            *self = Self::default();
            Ok(())

        }

        pub(super) fn busy(&self) -> bool {

            self.active.is_some() && self.outcome_until.is_none()

        }

        pub(super) fn hud_busy(&self, local: &PlayerSnapshot, now: Instant) -> bool {

            self.identity == Some((local.key, local.character_address))
                && self.observed.as_ref().is_some_and(|sample| {
                    self.identity == Some((sample.player, sample.character))
                        && sample.ui_readable
                        && sample.fresh(now)
                        && (sample.progress_visible || sample.skill_check_visible)
                })

        }

        pub(super) fn idle_input(&self, now: Instant) -> bool {

            !self.busy()
                && self.observed.as_ref().is_some_and(|sample| {
                    self.identity == Some((sample.player, sample.character))
                        && sample.ui_readable
                        && sample.fresh(now)
                        && !sample.progress_visible
                        && !sample.skill_check_visible
                })

        }

        pub(super) fn parry_input(&self, local: &PlayerSnapshot, now: Instant) -> bool {

            self.identity == Some((local.key, local.character_address)) && self.idle_input(now)

        }

        pub(super) fn sprint_state(&self, now: Instant) -> super::sprint::State {

            self.observed
                .as_ref()
                .filter(|sample| {
                    self.identity == Some((sample.player, sample.character)) && sample.fresh(now)
                })
                .map(|sample| sample.sprint)
                .unwrap_or_default()

        }

        pub(super) fn note(&self) -> &str {

            if self.show_reasons && !self.reasons.text().is_empty() {
                return self.reasons.text();
            }
            if self.note.is_empty() {
                "World actions disabled"
            } else {
                self.note
            }

        }

        pub(super) fn context(&self, now: Instant) -> Option<Action> {

            let sample = self.observed.as_ref().filter(|sample| sample.reliable && sample.fresh(now))?;
            let active =
                self.active.as_ref().filter(|_| self.outcome_until.is_none()).map(|active| active.offer.action);
            if active.is_some_and(|action| action.continues(sample.progress)) {
                return active;
            }
            sample.progress.or(active)

        }

        pub(super) fn qte_allowed(&self) -> bool {

            self.outcome_until.is_some()
                || self.active.as_ref().is_none_or(|active| {
                    (active.hold.is_none() || active.binding.key != 0x20) && check_action(active.offer.action)
                })

        }

        pub(super) fn take_notice(&mut self) -> Option<GameNotificationRequest> {

            self.power.take_notice()

        }

        pub(super) fn has_notice(&self) -> bool {

            self.power.has_notice()

        }
    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/actions/interaction.services/actions/inline_tests.rs"]
    mod tests;
}

mod interaction_state {
    use crate::process::ProcessIo;
    use crate::sdk::Instance;

    use super::action_prompt::Progress;
    use super::action_types::Action;

    const __flags: [(&str, Action); 7] = [
        ("isRepairing", Action::Repair),
        ("isHealing", Action::Heal),
        ("isUnhooking", Action::Rescue),
        ("isExiting", Action::Gate),
        ("isDroppingPallet", Action::Pallet),
        ("isSliding", Action::Slide),
        ("isVaulting", Action::Vault),
    ];

    pub(super) fn find(process: &dyn ProcessIo, character: usize) -> Option<usize> {

        let children = Instance::new(process, character).children().ok()?;
        if children.len() > 256 {
            return None;
        }
        let mut candidates = children.iter().filter(|child| {
            child.name().ok().as_deref() == Some("CheckInterractable")
                && child.class().ok().as_deref() == Some("LocalScript")
        });
        let candidate = candidates.next()?;
        candidates.next().is_none().then_some(candidate.address)

    }

    pub(super) fn read(process: &dyn ProcessIo, character: usize, address: usize) -> Option<Progress> {

        let instance = Instance::new(process, address);
        if instance.parent().ok()??.address != character
            || instance.name().ok().as_deref() != Some("CheckInterractable")
            || instance.class().ok().as_deref() != Some("LocalScript")
        {
            return None;
        }
        let attributes = instance.typed_attributes().ok()??;
        let progress = classify(|name| {
            if attributes.get(name).is_none() {
                Ok(None)
            } else {
                attributes.boolean(name).map(Some).ok_or(())
            }
        })?;
        (instance.parent().ok()??.address == character).then_some(progress)

    }

    fn classify(mut read: impl FnMut(&str) -> Result<Option<bool>, ()>) -> Option<Progress> {

        let action = read("action").ok()?;
        let mut active = None;
        for (name, action) in __flags {

            if read(name).ok()? != Some(true) {
                continue;
            }
            if active.is_some() {
                return Some(Progress::Active(None));
            }
            active = Some(action);

        }
        if action == Some(true) {
            Some(Progress::Active(None))
        } else {
            Some(active.map_or(Progress::Hidden, |action| Progress::Active(Some(action))))
        }

    }

    pub(super) fn merge(ui: Progress, activity: Option<Progress>) -> Progress {

        let Some(Progress::Active(action)) = activity else {
            return ui;
        };
        match ui {

            Progress::Active(Some(current)) if action.is_some_and(|action| current.continues(Some(action))) => {
                ui
            }
            Progress::Active(_) => Progress::Active(None),
            _ => Progress::Active(action),

        }

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/actions/interaction.services/interaction_state/inline_tests.rs"]
    mod tests;
}
