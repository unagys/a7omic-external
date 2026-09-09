mod __parry {
    use std::time::{Duration, Instant};

    const __reaction_start_limit: f32 = 0.16;
    const __reaction_expiry: Duration = Duration::from_millis(50);

    type AttackGeneration = (usize, u64, u64);

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) struct AttackAnimation {
        pub(crate) id: u64,
        pub(crate) playing: bool,
        pub(crate) time_position: f32,
        pub(crate) speed: f32,
        pub(crate) started_generation: u64,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) struct ParryFrame {
        pub(crate) animation: Option<AttackAnimation>,
        pub(crate) closing_speed: f32,
        pub(crate) contact_time: Option<f32>,
        pub(crate) dagger_equipped: bool,
        pub(crate) distance: f32,
        pub(crate) facing_dot: f32,
        pub(crate) input_allowed: bool,
        pub(crate) local_is_survivor: bool,
        pub(crate) max_distance: f32,
        pub(crate) network_lead_ms: f32,
        pub(crate) now: Instant,
        pub(crate) reaction_delay_ms: f32,
        pub(crate) threat: usize,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub(crate) enum ParryDecision {
        Fire,
        #[default]
        Hold,
    }

    #[derive(Default)]
    pub(crate) struct ParryEngine {
        consumed: Option<AttackGeneration>,
        cancelled: Option<AttackGeneration>,
        current: Option<AttackGeneration>,
        latest_generation: u64,
        pending: Option<Reaction>,
    }

    struct Reaction {
        due: Instant,
        delay_ms: f32,
        start_position: f32,
        wait_for_motion: bool,
    }

    impl ParryEngine {
        pub(crate) fn update(&mut self, frame: ParryFrame) -> ParryDecision {
            let Some(animation) = frame.animation else {
                self.cancel();
                return ParryDecision::Hold;
            };
            let generation = (frame.threat, animation.id, animation.started_generation);
            if animation.started_generation < self.latest_generation
                || (animation.started_generation == self.latest_generation
                    && self.current.is_some_and(|current| current != generation))
            {
                return ParryDecision::Hold;
            }
            self.latest_generation = animation.started_generation;
            if self.current != Some(generation) {
                self.pending = None;
                self.current = Some(generation);
            }
            if self.consumed == Some(generation) || self.cancelled == Some(generation) {
                return ParryDecision::Hold;
            }
            if !frame.input_allowed
                || !frame.local_is_survivor
                || !frame.dagger_equipped
                || frame.threat == 0
                || animation.id == 0
                || animation.started_generation == 0
                || !animation.playing
                || !animation.time_position.is_finite()
                || animation.time_position < 0.0
                || !animation.speed.is_finite()
                || animation.speed <= 0.0
                || !frame.reaction_delay_ms.is_finite()
                || frame.reaction_delay_ms < 0.0
                || frame.reaction_delay_ms > 500.0
                || !frame.network_lead_ms.is_finite()
                || frame.network_lead_ms < 0.0
                || !frame.distance.is_finite()
                || !frame.max_distance.is_finite()
                || frame.distance <= 0.0
                || frame.distance > frame.max_distance
                || !frame.facing_dot.is_finite()
                || frame.facing_dot < 0.35
            {
                self.cancel();
                return ParryDecision::Hold;
            }

            let Some(contact_time) = frame.contact_time else {
                return self.react(frame, animation);
            };

            if !contact_time.is_finite()
                || contact_time <= 0.0
                || !frame.closing_speed.is_finite()
                || (frame.closing_speed <= 0.5 && frame.distance > frame.max_distance * 0.55)
            {
                self.cancel();
                return ParryDecision::Hold;
            }
            let remaining_ms = (contact_time - animation.time_position) / animation.speed * 1_000.0;
            let lead_ms = (frame.network_lead_ms - frame.reaction_delay_ms).max(0.0);
            if !remaining_ms.is_finite() || remaining_ms > lead_ms || remaining_ms < -45.0 {
                return ParryDecision::Hold;
            }

            ParryDecision::Fire
        }

        fn react(&mut self, frame: ParryFrame, animation: AttackAnimation) -> ParryDecision {
            if self.pending.is_none() {
                if animation.time_position > __reaction_start_limit {
                    self.cancel();
                    return ParryDecision::Hold;
                }
                let delay_ms = frame.reaction_delay_ms;
                // there is no contact model here, so ping cannot move this deadline.
                self.pending = Some(Reaction {
                    due: frame.now + Duration::from_secs_f32(delay_ms / 1_000.0),
                    delay_ms: frame.reaction_delay_ms,
                    start_position: animation.time_position,
                    wait_for_motion: delay_ms > 0.0,
                });
            }
            let pending = self.pending.as_ref().unwrap();
            if pending.delay_ms != frame.reaction_delay_ms
                || frame.now > pending.due + __reaction_expiry
            {
                self.cancel();
                return ParryDecision::Hold;
            }
            if frame.now < pending.due
                || (pending.wait_for_motion && animation.time_position <= pending.start_position)
            {
                return ParryDecision::Hold;
            }
            ParryDecision::Fire
        }

        pub(crate) fn commit(&mut self, threat: usize, animation: AttackAnimation) {
            self.consumed = Some((threat, animation.id, animation.started_generation));
            self.pending = None;
        }

        pub(crate) fn reset(&mut self) {
            *self = Self::default();
        }

        pub(crate) fn cancel(&mut self) {
            self.cancelled = self.current;
            self.pending = None;
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn an_older_attack_cannot_rearm_after_a_newer_swing() {
            let mut engine = ParryEngine::default();
            let mut first = frame(0.02);
            first.contact_time = None;
            assert_eq!(engine.update(first), ParryDecision::Fire);
            engine.commit(first.threat, first.animation.unwrap());
            let mut next = first;
            next.animation.as_mut().unwrap().started_generation += 1;
            assert_eq!(engine.update(next), ParryDecision::Fire);
            engine.commit(next.threat, next.animation.unwrap());
            assert_eq!(engine.update(first), ParryDecision::Hold);
        }

        #[test]
        fn uncalibrated_swing_reacts_once_after_the_configured_delay() {
            let mut engine = ParryEngine::default();
            let mut current = frame(0.02);
            current.contact_time = None;
            current.closing_speed = 0.0;
            current.distance = 15.0;
            current.reaction_delay_ms = 40.0;
            current.network_lead_ms = 250.0;
            assert_eq!(engine.update(current), ParryDecision::Hold);
            current.now += Duration::from_millis(39);
            current.animation.as_mut().unwrap().time_position = 0.059;
            assert_eq!(engine.update(current), ParryDecision::Hold);
            current.now += Duration::from_millis(1);
            current.animation.as_mut().unwrap().time_position = 0.06;
            assert_eq!(engine.update(current), ParryDecision::Fire);
            assert_eq!(engine.update(current), ParryDecision::Fire);
            engine.commit(current.threat, current.animation.unwrap());
            assert_eq!(engine.update(current), ParryDecision::Hold);
        }

        #[test]
        fn a_cancelled_or_expired_reaction_cannot_replay_the_same_swing() {
            for interruption in 0..5 {
                let mut engine = ParryEngine::default();
                let mut current = frame(0.02);
                current.contact_time = None;
                current.reaction_delay_ms = 40.0;
                current.network_lead_ms = 0.0;
                assert_eq!(engine.update(current), ParryDecision::Hold);
                let mut interrupted = current;
                match interruption {
                    0 => interrupted.input_allowed = false,
                    1 => interrupted.dagger_equipped = false,
                    2 => interrupted.facing_dot = -1.0,
                    3 => interrupted.now += Duration::from_millis(100),
                    _ => engine.cancel(),
                }
                assert_eq!(engine.update(interrupted), ParryDecision::Hold);
                current.now += Duration::from_millis(40);
                current.animation.as_mut().unwrap().time_position = 0.06;
                assert_eq!(engine.update(current), ParryDecision::Hold);
                current.animation.as_mut().unwrap().started_generation += 1;
                current.animation.as_mut().unwrap().time_position = 0.02;
                assert_eq!(engine.update(current), ParryDecision::Hold);
                current.now += Duration::from_millis(40);
                current.animation.as_mut().unwrap().time_position = 0.06;
                assert_eq!(engine.update(current), ParryDecision::Fire);
            }
        }

        #[test]
        fn late_or_stopped_swing_does_not_start_a_reaction() {
            let mut current = frame(0.4);
            current.contact_time = None;
            assert_eq!(ParryEngine::default().update(current), ParryDecision::Hold);
            current.animation.as_mut().unwrap().time_position = 0.02;
            current.animation.as_mut().unwrap().playing = false;
            assert_eq!(ParryEngine::default().update(current), ParryDecision::Hold);
        }

        #[test]
        fn reaction_only_swings_ignore_changing_timing_lead() {
            let mut engine = ParryEngine::default();
            let mut current = frame(0.02);
            current.contact_time = None;
            current.reaction_delay_ms = 40.0;
            current.network_lead_ms = 20.0;
            assert_eq!(engine.update(current), ParryDecision::Hold);
            current.now += Duration::from_millis(39);
            current.animation.as_mut().unwrap().time_position = 0.059;
            current.network_lead_ms = 350.0;
            assert_eq!(engine.update(current), ParryDecision::Hold);
            current.now += Duration::from_millis(1);
            current.animation.as_mut().unwrap().time_position = 0.06;
            assert_eq!(engine.update(current), ParryDecision::Fire);
            engine.commit(current.threat, current.animation.unwrap());
            assert_eq!(engine.update(current), ParryDecision::Hold);
        }

        fn frame(time_position: f32) -> ParryFrame {
            ParryFrame {
                animation: Some(AttackAnimation {
                    id: 91,
                    playing: true,
                    time_position,
                    speed: 1.0,
                    started_generation: 7,
                }),
                closing_speed: 4.0,
                contact_time: Some(0.5),
                dagger_equipped: true,
                distance: 7.0,
                facing_dot: 0.95,
                input_allowed: true,
                local_is_survivor: true,
                max_distance: 18.0,
                network_lead_ms: 85.0,
                now: Instant::now(),
                reaction_delay_ms: 0.0,
                threat: 0xBEEF,
            }
        }

        #[test]
        fn fires_once_when_attack_reaches_the_predicted_contact_window() {
            let mut engine = ParryEngine::default();

            assert_eq!(engine.update(frame(0.39)), ParryDecision::Hold);
            assert_eq!(engine.update(frame(0.42)), ParryDecision::Fire);
            engine.commit(frame(0.42).threat, frame(0.42).animation.unwrap());
            assert_eq!(engine.update(frame(0.46)), ParryDecision::Hold);
        }

        #[test]
        fn canceled_or_misaligned_attack_never_fires() {
            let mut engine = ParryEngine::default();
            let mut canceled = frame(0.44);
            canceled.animation.as_mut().unwrap().playing = false;
            assert_eq!(engine.update(canceled), ParryDecision::Hold);

            let mut facing_away = frame(0.44);
            facing_away.facing_dot = -0.2;
            assert_eq!(engine.update(facing_away), ParryDecision::Hold);
        }

        #[test]
        fn a_new_animation_generation_rearms_the_parry() {
            let mut engine = ParryEngine::default();
            assert_eq!(engine.update(frame(0.44)), ParryDecision::Fire);
            engine.commit(frame(0.44).threat, frame(0.44).animation.unwrap());

            let mut next = frame(0.44);
            next.animation.as_mut().unwrap().started_generation = 8;
            assert_eq!(engine.update(next), ParryDecision::Fire);
        }

        #[test]
        fn failed_submission_does_not_consume_the_attack() {
            let mut engine = ParryEngine::default();
            let current = frame(0.44);
            assert_eq!(engine.update(current), ParryDecision::Fire);
            assert_eq!(engine.update(current), ParryDecision::Fire);
            engine.commit(current.threat, current.animation.unwrap());
            assert_eq!(engine.update(current), ParryDecision::Hold);
        }

        #[test]
        fn invalid_attack_and_timing_evidence_never_fires() {
            let mut invalid = Vec::new();
            for field in 0..6 {
                let mut current = frame(0.44);
                match field {
                    0 => current.animation.as_mut().unwrap().id = 0,
                    1 => current.animation.as_mut().unwrap().started_generation = 0,
                    2 => current.network_lead_ms = f32::NAN,
                    3 => current.network_lead_ms = f32::INFINITY,
                    4 => current.reaction_delay_ms = f32::NAN,
                    _ => current.reaction_delay_ms = -1.0,
                }
                invalid.push(current);
            }
            for current in invalid {
                assert_eq!(ParryEngine::default().update(current), ParryDecision::Hold);
            }
        }
    }
}

mod __parry_observer {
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

    const __start_window: f32 = 0.16;
    const __max_attack_time: f32 = 0.85;
    const __clock_age: Duration = Duration::from_millis(50);
    const __non_attacks: &[u64] = &[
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
    const __attacks: &[AttackProfile] = &[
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
                .is_some_and(|age| age <= __clock_age)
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
                        states.retain(|address, _| {
                            tracks.iter().any(|track| track.address == *address)
                        });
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
                            .filter(|_| current && read_span <= __clock_age)
                            .map(|mut observation| {
                                observation.observed_at = observed_at;
                                observation.read_span = read_span;
                                observation
                            });
                        if !current || read_span > __clock_age {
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
                .is_some_and(|last| now.saturating_duration_since(last) <= __clock_age);
            let restarted = !same_track
                || time_position + 0.03 < state.last_time_position
                || (playing && !state.last_playing && !clock_was_active);
            if restarted {
                *generation = generation.wrapping_add(1).max(1);
                state.generation = *generation;
                state.valid_start = time_position <= __start_window;
                state.last_advance = None;
            }
            if same_track && time_position > state.last_time_position {
                state.last_advance = Some(now);
            }
            // recorded attack clocks advanced while the raw playing flag was false.
            let advancing = state
                .last_advance
                .is_some_and(|last| now.saturating_duration_since(last) <= __clock_age);
            state.node = track.node;
            state.animation = track.animation;
            state.animation_id = animation_id;
            state.last_playing = playing;
            state.last_time_position = time_position;

            let profile = __attacks.iter().find(|profile| profile.id == animation_id);
            if __non_attacks.contains(&animation_id) || (profile.is_none() && !track.named_attack) {
                continue;
            }
            if (!playing && !advancing)
                || looped
                || !state.valid_start
                || state.generation == 0
                || !speed.is_finite()
                || speed <= 0.0
                || time_position < 0.0
                || time_position > __max_attack_time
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
                player.player_address + offsets::player::__model_instance,
            )
            .is_ok_and(|current| current == character)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn changing_the_killer_rejects_the_previous_observation() {
            let observer = ParryObserver {
                mailbox: Arc::new(AnimationMailbox::default()),
                running: Arc::new(AtomicBool::new(false)),
                thread: None,
            };
            let player = PlayerKey {
                player_address: 0x8000,
                generation: 1,
            };
            assert!(observer.refresh(player, 0x1000).is_none());
            observer.mailbox.result.publish(Some(AnimationObservation {
                player,
                character: 0x1000,
                animation: AttackAnimation {
                    id: 91,
                    playing: true,
                    time_position: 0.4,
                    speed: 1.0,
                    started_generation: 7,
                },
                contact_time: None,
                observed_at: Instant::now(),
                read_span: Duration::ZERO,
            }));
            assert!(observer.refresh(player, 0x2000).is_none());
        }

        #[test]
        fn recorded_swings_are_recognized_without_classifying_idle_lunge_hold_or_run_as_attacks() {
            let track = AnimationSample {
                address: 0x1000,
                node: 0x2000,
                animation: 0x3000,
                id: 139369275981139,
                playing: true,
                looped: false,
                time_position: 0.020833336,
                speed: 1.0,
                named_attack: false,
            };
            let player = PlayerKey {
                player_address: 0x4000,
                generation: 1,
            };
            let mut states = HashMap::new();
            let mut generation = 0;
            for profile in __attacks {
                let observed = sample_tracks(
                    &[AnimationSample {
                        id: profile.id,
                        ..track
                    }],
                    &mut states,
                    &mut generation,
                    player,
                    0x5000,
                    Instant::now(),
                )
                .expect("every recorded direct attack must be recognized at its first sample");
                assert_eq!(observed.animation.id, profile.id);
                assert_eq!(observed.contact_time, None);
            }
            for id in __non_attacks {
                assert!(
                    sample_tracks(
                        &[AnimationSample { id: *id, ..track }],
                        &mut states,
                        &mut generation,
                        player,
                        0x5000,
                        Instant::now()
                    )
                    .is_none()
                );
            }
        }

        #[test]
        fn unknown_non_looped_tracks_are_not_attacks() {
            let track = AnimationSample {
                address: 0x1000,
                node: 0x2000,
                animation: 0x3000,
                id: 112166042383605,
                playing: true,
                looped: false,
                time_position: 0.01,
                speed: 1.0,
                named_attack: false,
            };
            let mut states = HashMap::new();
            let mut generation = 0;
            let player = PlayerKey {
                player_address: 0x4000,
                generation: 1,
            };
            assert!(
                sample_tracks(
                    &[track],
                    &mut states,
                    &mut generation,
                    player,
                    0x5000,
                    Instant::now()
                )
                .is_none()
            );
            assert!(
                sample_tracks(
                    &[AnimationSample {
                        time_position: 0.42,
                        ..track
                    }],
                    &mut states,
                    &mut generation,
                    player,
                    0x5000,
                    Instant::now()
                )
                .is_none()
            );
        }

        #[test]
        fn recorded_clock_advance_can_identify_a_swing_without_inventing_the_raw_flag() {
            let mut track = AnimationSample {
                address: 0x1000,
                node: 0x2000,
                animation: 0x3000,
                id: 139369275981139,
                playing: false,
                looped: false,
                time_position: 0.020833336,
                speed: 1.0,
                named_attack: false,
            };
            let player = PlayerKey {
                player_address: 0x4000,
                generation: 1,
            };
            let mut states = HashMap::new();
            let mut generation = 0;
            let start = Instant::now();
            assert!(
                sample_tracks(
                    &[track],
                    &mut states,
                    &mut generation,
                    player,
                    0x5000,
                    start
                )
                .is_none()
            );
            track.time_position = 0.054166667;
            let observed = sample_tracks(
                &[track],
                &mut states,
                &mut generation,
                player,
                0x5000,
                start + Duration::from_millis(31),
            )
            .unwrap();
            assert!(!track.playing);
            assert!(observed.animation.playing);
            assert_eq!(observed.contact_time, None);
            for elapsed in [32, 36, 40] {
                let repeated = sample_tracks(
                    &[track],
                    &mut states,
                    &mut generation,
                    player,
                    0x5000,
                    start + Duration::from_millis(elapsed),
                )
                .unwrap();
                assert_eq!(
                    repeated.animation.started_generation,
                    observed.animation.started_generation
                );
            }
            assert!(
                sample_tracks(
                    &[track],
                    &mut states,
                    &mut generation,
                    player,
                    0x5000,
                    start + Duration::from_millis(82)
                )
                .is_none()
            );
            track.time_position = 0.06666667;
            let resumed = sample_tracks(
                &[track],
                &mut states,
                &mut generation,
                player,
                0x5000,
                start + Duration::from_millis(85),
            )
            .unwrap();
            assert_eq!(
                resumed.animation.started_generation,
                observed.animation.started_generation
            );
        }

        #[test]
        fn exact_attack_named_candidates_still_exclude_recorded_idle_and_hold_assets() {
            let track = AnimationSample {
                address: 0x1000,
                node: 0x2000,
                animation: 0x3000,
                id: 12345,
                playing: true,
                looped: false,
                time_position: 0.02,
                speed: 1.0,
                named_attack: true,
            };
            let player = PlayerKey {
                player_address: 0x4000,
                generation: 1,
            };
            let mut states = HashMap::new();
            let mut generation = 0;
            assert!(
                sample_tracks(
                    &[track],
                    &mut states,
                    &mut generation,
                    player,
                    0x5000,
                    Instant::now()
                )
                .is_some()
            );
            for id in __non_attacks {
                assert!(
                    sample_tracks(
                        &[AnimationSample { id: *id, ..track }],
                        &mut states,
                        &mut generation,
                        player,
                        0x5000,
                        Instant::now()
                    )
                    .is_none()
                );
            }
        }

        #[test]
        fn a_stale_read_gap_rearms_the_same_attack_track_with_a_new_generation() {
            let track = AnimationSample {
                address: 0x1000,
                node: 0x2000,
                animation: 0x3000,
                id: 139369275981139,
                playing: true,
                looped: false,
                time_position: 0.02,
                speed: 1.0,
                named_attack: false,
            };
            let player = PlayerKey {
                player_address: 0x4000,
                generation: 1,
            };
            let mut states = HashMap::new();
            let mut generation = 0;
            let start = Instant::now();
            let first = sample_tracks(
                &[track],
                &mut states,
                &mut generation,
                player,
                0x5000,
                start,
            )
            .expect("the first sample must start the attack track");

            // the worker clears this state after a failed or over-age read.
            states.clear();
            let resumed = sample_tracks(
                &[AnimationSample {
                    time_position: 0.08,
                    ..track
                }],
                &mut states,
                &mut generation,
                player,
                0x5000,
                start + Duration::from_millis(30),
            )
            .expect("the same attack must re-arm after stale state is cleared");
            assert!(resumed.animation.started_generation > first.animation.started_generation);
        }

        #[test]
        fn parry_sample_age_includes_the_read_span_and_rejects_future_times() {
            let now = Instant::now();
            let mut observation = AnimationObservation {
                player: PlayerKey {
                    player_address: 0x4000,
                    generation: 1,
                },
                character: 0x5000,
                animation: AttackAnimation {
                    id: 1,
                    playing: true,
                    time_position: 0.02,
                    speed: 1.0,
                    started_generation: 1,
                },
                contact_time: None,
                observed_at: now,
                read_span: Duration::from_millis(40),
            };
            assert!(observation.fresh(now + Duration::from_millis(10)));
            assert!(!observation.fresh(now + Duration::from_millis(10) + Duration::from_micros(1)));
            assert!(!observation.fresh(now - Duration::from_micros(1)));
            observation.read_span = __clock_age + Duration::from_micros(1);
            assert!(!observation.fresh(now));
            observation.read_span = Duration::MAX;
            assert!(!observation.fresh(now + Duration::from_micros(1)));
        }
    }
}

mod __parry_runtime {
    use super::__action_status::Failure;
    use super::*;

    const __parry_input: u16 = 0x02;

    fn parry_press() -> (u16, u16) {
        (__parry_input, __parry_key_hold_ms)
    }

    impl Runtime {
        pub(super) fn update_parry(
            &mut self,
            host: &mut dyn GameModifierHost,
            settings: ViolenceDistrictCombatSettings,
            input_allowed: bool,
            now: Instant,
        ) -> Result<(), Failure> {
            let now = Instant::now().max(now);
            self.parry_note = settings
                .auto_parry
                .then_some("Waiting for the current survivor");
            if !settings.auto_parry {
                self.parry.cancel();
                return Ok(());
            }
            if !input_allowed {
                self.parry_note = Some("Paused: game input is not focused or is disabled");
                self.parry.cancel();
                return Ok(());
            }
            let Some(local) = host.local_snapshot() else {
                self.parry.cancel();
                return Ok(());
            };
            let identity = (local.key, local.character_address, settings.parry_key);
            if self.parry_local != Some(identity) {
                if self
                    .parry_local
                    .is_none_or(|previous| previous.0 != identity.0 || previous.1 != identity.1)
                {
                    self.last_parry = None;
                }
                self.parry.cancel();
                self.parry_local = Some(identity);
            }
            let local_is_survivor = self::player_role::detect_player_role(&local)
                == self::player_role::ViolenceDistrictRole::Survivor;
            let now_ms = crate::shared::time::unix_ms();
            if !local_is_survivor || !local_state_fresh(&local, now_ms) {
                self.parry_note = Some("Waiting for a fresh survivor without known incapacity");
                self.parry.cancel();
                return Ok(());
            }
            let Some(local_position) = local.position else {
                self.parry_note = Some("Waiting for the current player position");
                self.parry.cancel();
                return Ok(());
            };
            let dagger_equipped = local.equipped_tool.as_deref() == Some("Parrying Dagger");
            if !dagger_equipped {
                self.parry_note = Some("Equip Parrying Dagger; item cooldown is not observed");
                self.parry.cancel();
                return Ok(());
            }
            if !self.actions.parry_input(&local, Instant::now().max(now)) {
                self.parry_note =
                    Some("Waiting for current VD interaction state to allow parrying");
                self.parry.cancel();
                return Ok(());
            }
            let roster = host.player_roster();
            self.parry_note = Some("Waiting for the current Killer snapshot and target");
            if roster.updated_at_ms > now_ms
                || now_ms - roster.updated_at_ms > __parry_player_max_age.as_millis() as u64
            {
                self.parry.cancel();
                return Ok(());
            }
            let Some((source, sampled_at)) = self.target_view.as_ref() else {
                self.parry.cancel();
                return Ok(());
            };
            if Instant::now()
                .max(now)
                .checked_duration_since(*sampled_at)
                .is_none_or(|age| age > __parry_view_max_age)
                || source.local_player.as_deref().is_none_or(|observed| {
                    observed.key != local.key
                        || observed.character_address != local.character_address
                })
            {
                self.parry.cancel();
                return Ok(());
            }
            let Some(target) = __targeting::select(
                &local,
                &roster,
                source.view_projection,
                source.bounds,
                settings,
                now_ms,
            ) else {
                self.parry.cancel();
                return Ok(());
            };
            let threat = target.player;
            let cooling_down = self.last_parry.is_some_and(|last| {
                now.saturating_duration_since(last)
                    < Duration::from_millis(u64::from(settings.parry_cooldown_ms))
            });
            self.parry_note = Some(if cooling_down {
                "Input submitted; game result is unconfirmed"
            } else {
                "Waiting for a supported Killer swing"
            });
            if self
                .parry_observer
                .as_ref()
                .is_some_and(ParryObserver::stopped)
            {
                self.parry_observer = None;
                self.parry.reset();
            }
            if self.parry_observer.is_none() {
                self.parry_observer = Some(
                    host.clone_reader()
                        .and_then(ParryObserver::spawn)
                        .map_err(|error| {
                            self.parry.cancel();
                            Failure::Observation(error.into())
                        })?,
                );
            }
            let Some(observation) = self
                .parry_observer
                .as_ref()
                .and_then(|observer| observer.refresh(threat.key, threat.character_address))
            else {
                return Ok(());
            };
            let sampled_at = Instant::now();
            if !observation.fresh(sampled_at) {
                self.parry.cancel();
                return Ok(());
            }
            if cooling_down {
                return Ok(());
            }
            let facing_dot = if settings.require_facing {
                killer_facing_dot(threat, local_position).unwrap_or(-1.0)
            } else {
                1.0
            };
            let closing_speed = if settings.prediction {
                killer_closing_speed(threat, local_position).unwrap_or(0.0)
            } else {
                1.0
            };
            let network_lead_ms = input_lead(settings, host.ping_ms());
            let decision = self.parry.update(ParryFrame {
                animation: Some(observation.animation),
                closing_speed,
                contact_time: observation.contact_time,
                dagger_equipped,
                distance: target.distance,
                facing_dot,
                input_allowed,
                local_is_survivor,
                max_distance: settings.parry_distance,
                network_lead_ms,
                now: sampled_at,
                reaction_delay_ms: f32::from(settings.reaction_delay_ms),
                threat: threat.character_address,
            });
            if decision == ParryDecision::Fire {
                self.actions.cancel(host)?;
                if !observation.fresh(Instant::now().max(now)) {
                    self.parry.cancel();
                    self.parry_note = Some("Waiting for a fresh Killer swing after input release");
                    return Ok(());
                }
                let (key, release_ms) = parry_press();
                match host.press_key(key, release_ms) {
                    Ok(true) => {
                        self.parry
                            .commit(threat.character_address, observation.animation);
                        // local submission spacing, not the item's server cooldown.
                        self.last_parry = Some(Instant::now().max(now));
                        self.parry_note = Some("Input submitted; game result is unconfirmed");
                    }
                    Ok(false) => {
                        self.parry.cancel();
                        self.parry_note = Some("Input was rejected or its key is already held");
                    }
                    Err(error) => {
                        self.parry.cancel();
                        return Err(Failure::Input(error));
                    }
                }
            }

            Ok(())
        }
    }

    fn input_lead(settings: ViolenceDistrictCombatSettings, ping_ms: Option<f32>) -> f32 {
        let prediction = if settings.prediction {
            let ping_ms = ping_ms
                .filter(|ping| ping.is_finite())
                .unwrap_or(0.0)
                .clamp(0.0, 1_000.0);
            (settings.prediction_strength.clamp(0.0, 100.0) / 100.0) * ping_ms * 0.5
        } else {
            0.0
        };
        let mode_lead = match settings.parry_mode {
            ViolenceDistrictParryMode::Legit => 5.0,
            ViolenceDistrictParryMode::Normal => 18.0,
            ViolenceDistrictParryMode::Aggressive => 35.0,
        };
        8.0 + prediction + mode_lead
    }

    fn local_state_fresh(local: &PlayerSnapshot, now_ms: u64) -> bool {
        local.control.stunned != Some(true)
            && local.control.immobile != Some(true)
            && matches!(
                local.life_state,
                PlayerLifeState::Alive | PlayerLifeState::Injured
            )
            && local.state_updated_at_ms != 0
            && local.state_updated_at_ms <= now_ms
            && now_ms - local.state_updated_at_ms <= __parry_player_max_age.as_millis() as u64
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn timing_controls_change_input_lead_and_prediction_off_really_removes_ping() {
            let mut settings = ViolenceDistrictCombatSettings::default();
            settings.prediction = false;
            settings.parry_mode = ViolenceDistrictParryMode::Legit;
            assert_eq!(input_lead(settings, Some(80.0)), 13.0);
            settings.parry_mode = ViolenceDistrictParryMode::Normal;
            assert_eq!(input_lead(settings, Some(80.0)), 26.0);
            settings.parry_mode = ViolenceDistrictParryMode::Aggressive;
            assert_eq!(input_lead(settings, Some(80.0)), 43.0);
            settings.prediction = true;
            settings.prediction_strength = 50.0;
            assert_eq!(input_lead(settings, Some(80.0)), 63.0);
            assert_eq!(input_lead(settings, Some(f32::NAN)), 43.0);
        }

        #[test]
        fn parry_requires_known_active_survivor_state() {
            let now_ms = 1_000;
            for life_state in [
                PlayerLifeState::Alive,
                PlayerLifeState::Injured,
                PlayerLifeState::Downed,
                PlayerLifeState::Carried,
                PlayerLifeState::Hooked,
                PlayerLifeState::Unknown,
            ] {
                let local = PlayerSnapshot {
                    life_state,
                    state_updated_at_ms: now_ms,
                    ..Default::default()
                };
                assert_eq!(
                    local_state_fresh(&local, now_ms),
                    matches!(
                        life_state,
                        PlayerLifeState::Alive | PlayerLifeState::Injured
                    )
                );
            }
            for state_updated_at_ms in [0, 899, 1_001] {
                let local = PlayerSnapshot {
                    life_state: PlayerLifeState::Alive,
                    state_updated_at_ms,
                    updated_at_ms: now_ms,
                    ..Default::default()
                };
                assert!(!local_state_fresh(&local, now_ms));
            }
        }

        #[test]
        fn parry_output_is_always_right_mouse_and_not_the_activation_key() {
            let mut settings = ViolenceDistrictCombatSettings::default();
            settings.parry_key = 0x46;
            let (key, release_ms) = parry_press();
            assert_eq!(key, 0x02);
            assert_ne!(key, settings.parry_key);
            assert_eq!(release_ms, __parry_key_hold_ms);
        }
    }
}
