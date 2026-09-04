use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::offsets;
use crate::process::{ProcessIo, TargetProcess, read_value};
use crate::sdk::Instance;
use crate::services::players::PlayerKey;
use crate::shared::latest_slot::LatestSlot;

const __DISCOVERY_INTERVAL: Duration = Duration::from_millis(250);

#[path = "__skill_check_reader.rs"]
mod __skill_check_reader;
use __skill_check_reader::Reader;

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
                    let Some(request) = worker_mailbox.request.wait(Duration::from_millis(10))
                    else {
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

        Ok(Self {
            mailbox,
            running,
            thread: Some(thread),
        })
    }

    pub(crate) fn refresh(
        &self,
        player: PlayerKey,
        character: usize,
    ) -> Option<GeneratorSkillCheckObservation> {
        self.mailbox
            .request
            .publish(GeneratorSkillCheckRequest { player, character });
        self.mailbox.result.take().filter(|observation| {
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
        self.player != 0
            && self.gui != 0
            && self.prompt != 0
            && self.check != 0
            && self.goal != 0
            && self.line != 0
    }
}

impl GeneratorSkillCheckMapping {
    fn has_candidate(self) -> bool {
        self.candidates
            .into_iter()
            .any(|candidate| candidate.complete())
    }
}

fn find_mapping(process: &dyn ProcessIo, player: usize) -> Option<GeneratorSkillCheckMapping> {
    if player == 0 {
        return None;
    }
    let gui = Instance::new(process, player)
        .find_child("PlayerGui")
        .ok()
        .flatten()?;
    let candidates = [
        find_candidate(process, player, gui.address, "SkillCheckPromptGui"),
        find_candidate(process, player, gui.address, "SkillCheckPromptGui-con"),
    ];
    let mapping = GeneratorSkillCheckMapping { candidates };
    mapping.has_candidate().then_some(mapping)
}

fn find_candidate(
    process: &dyn ProcessIo,
    player: usize,
    gui: usize,
    name: &str,
) -> GeneratorSkillCheckCandidate {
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
        if read_value::<usize>(process, child + offsets::instance::PARENT).ok()? != parent {
            return None;
        }
    }
    let prompt_enabled = read_bool(process, candidate.prompt + offsets::gui_object::ENABLED)?;
    let check_visible = read_bool(process, candidate.check + offsets::gui_object::VISIBLE)?;
    let goal_visible = read_bool(process, candidate.goal + offsets::gui_object::VISIBLE)?;
    let line_visible = read_bool(process, candidate.line + offsets::gui_object::VISIBLE)?;
    Some(prompt_enabled && check_visible && goal_visible && line_visible)
}

#[cfg(test)]
#[path = "__skill_check_observer_tests.rs"]
mod visibility_tests;

fn read_rotation(process: &dyn ProcessIo, address: usize) -> Option<f32> {
    read_value::<f32>(process, address + offsets::gui_object::ROTATION)
        .ok()
        .filter(|value| value.is_finite())
}

fn read_rotations(
    process: &dyn ProcessIo,
    candidate: GeneratorSkillCheckCandidate,
) -> Option<(f32, f32)> {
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
        && read_value::<usize>(
            process,
            player.player_address + offsets::player::MODEL_INSTANCE,
        )
        .is_ok_and(|current| current == character)
}

fn read_bool(process: &dyn ProcessIo, address: usize) -> Option<bool> {
    read_value::<u8>(process, address)
        .ok()
        .and_then(|value| match value {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_the_player_rejects_the_previous_qte() {
        let observer = GeneratorSkillCheckObserver {
            mailbox: Arc::new(GeneratorSkillCheckMailbox::default()),
            running: Arc::new(AtomicBool::new(false)),
            thread: None,
        };
        let player = PlayerKey {
            player_address: 0x1000,
            generation: 1,
        };
        assert!(observer.refresh(player, 0x3000).is_none());
        observer
            .mailbox
            .result
            .publish(GeneratorSkillCheckObservation {
                player,
                character: 0x3000,
                active: true,
                generation: 7,
                mapped: true,
                observed_at: Some(Instant::now()),
                ..Default::default()
            });
        let next = PlayerKey {
            player_address: 0x2000,
            generation: 1,
        };
        assert!(observer.refresh(next, 0x3000).is_none());
    }
}
