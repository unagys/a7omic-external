use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::offsets;
use crate::process::{ProcessIo, TargetProcess, read_value};
use crate::services::players::PlayerKey;
use crate::shared::latest_slot::LatestSlot;

use super::__animations::{AnimationReader, AnimationSample};
use super::__parry::AttackAnimation;

const __START_WINDOW: f32 = 0.16;
const __MAX_ATTACK_TIME: f32 = 0.85;
const __CLOCK_AGE: Duration = Duration::from_millis(50);
const __NON_ATTACKS: &[u64] = &[
    96355067685976,
    105374834496520,
    106871536134254,
    110355011987939,
    113255068724446,
    117042998468241,
    118907603246885,
    122812055447896,
    129784271201071,
    135002183282873,
];

// a recorded swing identifies the asset, not its contact window.
const __ATTACKS: &[AttackProfile] = &[
    AttackProfile {
        id: 74968262036854,
        contact_time: None,
    },
    AttackProfile {
        id: 78432063483146,
        contact_time: None,
    },
    AttackProfile {
        id: 78935059863801,
        contact_time: None,
    },
    AttackProfile {
        id: 80411309607666,
        contact_time: None,
    },
    AttackProfile {
        id: 82666958311998,
        contact_time: None,
    },
    AttackProfile {
        id: 98163597193511,
        contact_time: None,
    },
    AttackProfile {
        id: 111920872708571,
        contact_time: None,
    },
    AttackProfile {
        id: 121216847022485,
        contact_time: None,
    },
    AttackProfile {
        id: 130593238885843,
        contact_time: None,
    },
    AttackProfile {
        id: 132817836308238,
        contact_time: None,
    },
    AttackProfile {
        id: 133963973694098,
        contact_time: None,
    },
    AttackProfile {
        id: 138720291317243,
        contact_time: None,
    },
    AttackProfile {
        id: 139369275981139,
        contact_time: None,
    },
];

struct AttackProfile {
    id: u64,
    contact_time: Option<f32>,
}

#[derive(Clone, Copy, Debug)]
struct AnimationRequest {
    player: PlayerKey,
    character: usize,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AnimationObservation {
    pub(crate) player: PlayerKey,
    pub(crate) character: usize,
    pub(crate) animation: AttackAnimation,
    pub(crate) contact_time: Option<f32>,
    pub(crate) observed_at: Instant,
    pub(crate) read_span: Duration,
}

impl AnimationObservation {
    pub(super) fn fresh(&self, now: Instant) -> bool {
        now.checked_duration_since(self.observed_at)
            .and_then(|age| age.checked_add(self.read_span))
            .is_some_and(|age| age <= __CLOCK_AGE)
    }
}

#[derive(Debug, Default)]
struct AnimationMailbox {
    request: LatestSlot<AnimationRequest>,
    result: LatestSlot<Option<AnimationObservation>>,
}

#[derive(Clone, Copy, Debug, Default)]
struct TrackState {
    node: usize,
    animation: usize,
    animation_id: u64,
    generation: u64,
    last_playing: bool,
    last_time_position: f32,
    valid_start: bool,
    last_advance: Option<Instant>,
}

pub(crate) struct ParryObserver {
    mailbox: Arc<AnimationMailbox>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ParryObserver {
    pub(crate) fn spawn(process: TargetProcess) -> Result<Self, String> {
        let mailbox = Arc::new(AnimationMailbox::default());
        let worker_mailbox = Arc::clone(&mailbox);
        let running = Arc::new(AtomicBool::new(true));
        let worker_running = Arc::clone(&running);
        let thread = thread::Builder::new()
            .name("a7omic-violence-parry".to_string())
            .spawn(move || {
                let mut character = 0;
                let mut player = PlayerKey::default();
                let mut reader = AnimationReader::default();
                let mut states: HashMap<usize, TrackState> = HashMap::new();
                let mut generation = 0_u64;

                while worker_running.load(Ordering::Acquire) {
                    let Some(request) = worker_mailbox.request.wait(Duration::from_millis(50))
                    else {
                        continue;
                    };
                    if request.character != character || request.player != player {
                        character = request.character;
                        player = request.player;
                        reader = AnimationReader::default();
                        states.clear();
                    }
                    if !current_character(&process, player, character) {
                        states.clear();
                        reader = AnimationReader::default();
                        worker_mailbox.result.publish(None);
                        continue;
                    }
                    let sample_started = Instant::now();
                    let Some(tracks) = reader.read(&process, character) else {
                        states.clear();
                        worker_mailbox.result.publish(None);
                        continue;
                    };
                    states
                        .retain(|address, _| tracks.iter().any(|track| track.address == *address));
                    let observation = sample_tracks(
                        &tracks,
                        &mut states,
                        &mut generation,
                        player,
                        character,
                        Instant::now(),
                    );
                    let current = current_character(&process, player, character);
                    let observed_at = Instant::now();
                    let read_span = observed_at.saturating_duration_since(sample_started);
                    let observation = observation
                        .filter(|_| current && read_span <= __CLOCK_AGE)
                        .map(|mut observation| {
                            observation.observed_at = observed_at;
                            observation.read_span = read_span;
                            observation
                        });
                    if !current || read_span > __CLOCK_AGE {
                        states.clear();
                    }
                    worker_mailbox.result.publish(observation);
                }
            })
            .map_err(|error| {
                format!("violence district parry observer could not start: {error}")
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
    ) -> Option<AnimationObservation> {
        self.mailbox
            .request
            .publish(AnimationRequest { player, character });
        self.mailbox.result.take().flatten().filter(|observation| {
            observation.player == player && observation.character == character
        })
    }

    pub(crate) fn stopped(&self) -> bool {
        self.thread.as_ref().is_some_and(JoinHandle::is_finished)
    }
}

#[cfg(test)]
impl ParryObserver {
    pub(super) fn stopped_for_test() -> Self {

        let thread = thread::spawn(|| {});
        while !thread.is_finished() {
            thread::yield_now();
        }
        Self {
            mailbox: Arc::new(AnimationMailbox::default()),
            running: Arc::new(AtomicBool::new(false)),
            thread: Some(thread),
        }
    }
}

impl Drop for ParryObserver {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.mailbox.request.wake();
        // discovery must never block the control frame during cancellation.
        self.thread.take();
    }
}

fn sample_tracks(
    tracks: &[AnimationSample],
    states: &mut HashMap<usize, TrackState>,
    generation: &mut u64,
    player: PlayerKey,
    character: usize,
    now: Instant,
) -> Option<AnimationObservation> {
    let mut best = None;
    for track in tracks {
        let AnimationSample {
            id: animation_id,
            playing,
            looped,
            time_position,
            speed,
            ..
        } = *track;
        let state = states.entry(track.address).or_default();
        let same_track = state.node == track.node
            && state.animation == track.animation
            && state.animation_id == animation_id;
        let clock_was_active = state
            .last_advance
            .is_some_and(|last| now.saturating_duration_since(last) <= __CLOCK_AGE);
        let restarted = !same_track
            || time_position + 0.03 < state.last_time_position
            || (playing && !state.last_playing && !clock_was_active);
        if restarted {
            *generation = generation.wrapping_add(1).max(1);
            state.generation = *generation;
            state.valid_start = time_position <= __START_WINDOW;
            state.last_advance = None;
        }
        if same_track && time_position > state.last_time_position {
            state.last_advance = Some(now);
        }
        // recorded attack clocks advanced while the raw playing flag was false.
        let advancing = state
            .last_advance
            .is_some_and(|last| now.saturating_duration_since(last) <= __CLOCK_AGE);
        state.node = track.node;
        state.animation = track.animation;
        state.animation_id = animation_id;
        state.last_playing = playing;
        state.last_time_position = time_position;

        let profile = __ATTACKS.iter().find(|profile| profile.id == animation_id);
        if __NON_ATTACKS.contains(&animation_id) || (profile.is_none() && !track.named_attack) {
            continue;
        }
        if (!playing && !advancing)
            || looped
            || !state.valid_start
            || state.generation == 0
            || !speed.is_finite()
            || speed <= 0.0
            || time_position < 0.0
            || time_position > __MAX_ATTACK_TIME
        {
            continue;
        }
        let observation = AnimationObservation {
            player,
            character,
            animation: AttackAnimation {
                id: animation_id,
                playing: playing || advancing,
                time_position,
                speed,
                started_generation: state.generation,
            },
            contact_time: profile.and_then(|profile| profile.contact_time),
            observed_at: now,
            read_span: Duration::ZERO,
        };
        if best.as_ref().is_none_or(|current: &AnimationObservation| {
            observation.animation.started_generation > current.animation.started_generation
        }) {
            best = Some(observation);
        }
    }
    best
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

#[cfg(test)]
#[path = "__parry_observer_tests.rs"]
mod tests;
