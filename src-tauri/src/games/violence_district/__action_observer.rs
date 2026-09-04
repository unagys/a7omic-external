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

use super::__action_prompt::{Binding, Mapping, Progress, ReadError};
use super::__action_types::{Action, Offer};
use super::__gate_power::{self, Gate};

const __DISCOVERY: Duration = Duration::from_millis(250);
pub(super) const __MAX_AGE: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Issue {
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
            Self::Mapping(error) => write!(formatter, "current player UI mapping: {error}"),
            Self::PromptRoot(error) => write!(formatter, "action prompt discovery: {error}"),
            Self::Prompt {
                address,
                action,
                error,
            } => write!(formatter, "{action:?} prompt {address:#x}: {error}"),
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
    pub observed_at: Instant,
    pub observed_at_ms: u64,
    pub read_span: Duration,
    pub gates: Arc<[Gate]>,
}

impl Observation {
    pub(super) fn fresh(&self, now: Instant) -> bool {
        now.checked_duration_since(self.observed_at)
            .and_then(|age| age.checked_add(self.read_span))
            .is_some_and(|age| age <= __MAX_AGE)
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
                        now.saturating_duration_since(last) >= __DISCOVERY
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
                        gates = __gate_power::find(&process, &request.gates);
                        gate_keys = Arc::clone(&request.gates);
                        discovery = Some(now);
                    } else if gate_keys.as_ref() != request.gates.as_ref() {
                        gates = __gate_power::find(&process, &request.gates);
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
                    let (progress_visible, progress) = match progress.unwrap_or_default() {
                        Progress::Active(action) => (true, action),
                        Progress::Hidden | Progress::Passive | Progress::RecoveryOffer(_) => {
                            (false, None)
                        }
                    };
                    reliable &= skill_check.is_ok();
                    if let Err(error) = skill_check {
                        issues.push(Issue::SkillCheck(error));
                    }
                    let gates = __gate_power::read(&process, &gates);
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
                        reliable: reliable && read_span <= __MAX_AGE,
                        observed_at,
                        observed_at_ms,
                        read_span,
                        gates,
                    });
                }
            })
            .map_err(|error| format!("VD action observer could not start: {error}"))?;
        Ok(Self {
            mailbox,
            running,
            thread: Some(thread),
        })
    }

    pub(super) fn refresh(
        &self,
        player: PlayerKey,
        character: usize,
        gates: Arc<[WorldEntityKey]>,
    ) -> Option<Observation> {
        self.mailbox.request.publish(Request {
            player,
            character,
            gates,
        });
        self.mailbox
            .result
            .take()
            .filter(|sample| sample.player == player && sample.character == character)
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
    let binding = binding.map_err(|error| Issue::Prompt {
        address,
        action,
        error,
    })?;
    let Some(binding) = binding else {
        if let Some(previous) = active.get_mut(&address) {
            previous.0 = false;
        }
        return Ok(None);
    };
    let previous = active
        .entry(address)
        .or_insert((false, action, Binding::default(), 0));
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
            progress == Some(*address)
                || mapping
                    .prompts
                    .iter()
                    .any(|prompt| prompt.address == *address)
        });
    }
}

fn current(process: &dyn ProcessIo, request: &Request) -> bool {
    request.player.player_address != 0
        && request.player.generation != 0
        && request.character != 0
        && read_value::<usize>(
            process,
            request.player.player_address + offsets::player::MODEL_INSTANCE,
        )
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
#[path = "__action_observer_tests.rs"]
mod tests;
