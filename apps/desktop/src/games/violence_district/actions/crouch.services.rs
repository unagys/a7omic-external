mod crouch {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use crate::games::game_runtime::GameModifierHost;
    use crate::services::players::{PlayerKey, PlayerSnapshot};
    use crate::settings::ViolenceDistrictPlayerSettings;

    use super::action_status::Failure;
    use super::crouch_observer::{Attack, CrouchObserver, Observation, State};
    mod target {
        use std::sync::Arc;

        use crate::services::players::{PlayerRosterSnapshot, PlayerSnapshot};

        use super::super::crouch_observer::ThreatRequest;
        use super::super::player_role::{self, ViolenceDistrictRole};

        pub(super) fn local_ready(local: &PlayerSnapshot, now_ms: u64) -> bool {

            local.sequence != 0
                && super::super::action_types::fresh(local.updated_at_ms, now_ms)
                && player_role::detect_player_role(local) == ViolenceDistrictRole::Survivor
                && player_role::can_act(local)
                && local.control.stunned != Some(true)
                && local.control.immobile != Some(true)
                && super::super::action_types::fresh_state(local.state_updated_at_ms, now_ms)

        }

        pub(super) fn threats(
            local: &PlayerSnapshot,
            roster: &PlayerRosterSnapshot,
            distance: f32,
            now_ms: u64,
        ) -> Arc<[ThreatRequest]> {

            if !distance.is_finite() || !(1.0..=50.0).contains(&distance) {
                return Arc::from([]);
            }
            let Some(local_position) = local
                .position
                .filter(|position| {
                    position.x.is_finite() && position.y.is_finite() && position.z.is_finite()
                })
            else {
                return Arc::from([]);
            };
            let mut threats = roster
                .players
                .iter()
                .filter(|player| {
                    player.key != local.key && player.character_address != local.character_address
                })
                .filter(|player| {
                    super::super::action_types::current_player(roster, player, now_ms)
                        && super::super::action_types::fresh_state(player.state_updated_at_ms, now_ms)
                        && player_role::detect_player_role(player) == ViolenceDistrictRole::Killer
                        && player_role::can_act(player)
                })
                .filter_map(|player| {

                    let position = player.position.filter(|position| {
                        position.x.is_finite() && position.y.is_finite() && position.z.is_finite()
                    })?;
                    let actual_distance = local_position.distance(position);
                    (actual_distance.is_finite() && actual_distance > 0.0 && actual_distance <= distance).then_some(
                        ThreatRequest {
                            player: player.key,
                            character: player.character_address,
                            distance: actual_distance,
                        },
                    )

                })
                .collect::<Vec<_>>();
            threats.sort_by(|left, right| left.distance.total_cmp(&right.distance));
            threats.into()

        }
    }
    mod response {
        use super::{Attack, Crouch, GameModifierHost, PlayerSnapshot, State};

        impl Crouch {
            pub(super) fn respond(
                &mut self,
                host: &mut dyn GameModifierHost,
                local: &PlayerSnapshot,
                key: u16,
                attack: Option<Attack>,
                state: State,
            ) -> Result<(), String> {

                // hold mode cannot toggle a manual crouch off; its result still needs observation.
                if state.toggle.is_none() || (state.toggle == Some(true) && state.crouching.is_none()) {

                    self.note = Some("Waiting for VD crouch mode and Crouchingserver state");
                    self.release_hold(host)?;
                    return Ok(());

                }
                let Some(attack) = attack else {

                    self.note = Some("Waiting for the supported nearby Abyss attack");
                    return self.stop(host, Some(state), true);

                };
                self.threat_active = true;
                if state.toggle == Some(true) {
                    self.update_toggle(host, local, key, attack, state)
                } else {
                    self.update_hold(host, local, key, state)
                }

            }
        }
    }
    use target::{local_ready, threats};

    const __toggle_press_ms: u16 = 24;
    const __toggle_ack_timeout: Duration = Duration::from_millis(500);

    #[derive(Clone, Copy)]
    struct Hold {
        token: u64,
        player: PlayerKey,
        character: usize,
        key: u16,
    }

    #[derive(Clone, Copy, Eq, PartialEq)]
    enum TogglePhase {
        Starting,
        Active,
        Releasing,
    }

    #[derive(Clone, Copy)]
    struct Toggle {
        player: PlayerKey,
        character: usize,
        key: u16,
        phase: TogglePhase,
        submitted_at: Instant,
    }

    #[derive(Default)]
    pub(super) struct Crouch {
        observer: Option<CrouchObserver>,
        observed: Option<Observation>,
        identity: Option<(PlayerKey, usize)>,
        hold: Option<Hold>,
        toggle: Option<Toggle>,
        consumed: Option<Attack>,
        threat_active: bool,
        note: Option<&'static str>,
    }

    impl Crouch {
        pub(super) fn note(&self) -> Option<&'static str> {

            self.note

        }

        pub(super) fn active(&self) -> bool {

            self.hold.is_some() || self.toggle.is_some()

        }

        pub(super) fn busy(&self) -> bool {

            self.threat_active && self.active()

        }

        pub(super) fn update(
            &mut self,
            host: &mut dyn GameModifierHost,
            settings: ViolenceDistrictPlayerSettings,
            input_allowed: bool,
            now: Instant,
        ) -> Result<(), Failure> {

            self.threat_active = false;
            let Some(local) = host.local_snapshot() else {

                self.note = settings.auto_crouch.then_some("Waiting for a current active Survivor");
                self.identity = None;
                self.observed = None;
                self.toggle = None;
                self.consumed = None;
                return self.release_hold(host).map_err(Failure::Input);

            };
            let identity = (local.key, local.character_address);
            if self.identity != Some(identity) {

                self.release_hold(host).map_err(Failure::Input)?;
                self.identity = Some(identity);
                self.observed = None;
                self.toggle = None;
                self.consumed = None;

            }
            if !settings.auto_crouch && !self.active() {

                self.observer = None;
                self.observed = None;
                self.note = None;
                return Ok(());

            }
            if self.observer.as_ref().is_some_and(CrouchObserver::stopped) {

                self.observer = None;
                self.observed = None;

            }
            if self.observer.is_none() {
                self.observer = Some(
                    host.clone_reader()
                        .and_then(CrouchObserver::spawn)
                        .map_err(|error| Failure::Observation(error.into()))?,
                );
            }
            let roster = host.player_roster();
            let now_ms = crate::shared::time::unix_ms();
            let local_ready = local_ready(&local, now_ms);
            let threats = if settings.auto_crouch && local_ready {
                threats(&local, &roster, settings.crouch_distance, now_ms)
            } else {
                Arc::from([])
            };
            let requested_threats = Arc::clone(&threats);
            if let Some(sample) = self
                .observer
                .as_ref()
                .and_then(|observer| observer.refresh(local.key, local.character_address, threats))
            {
                self.observed = Some(sample);
            }
            let sampled_at = Instant::now().max(now);
            let sample = self.observed.as_ref().filter(|sample| {
                sample.player == local.key && sample.character == local.character_address && sample.fresh(sampled_at)
            });
            if !settings.auto_crouch {

                self.note = Some("Disabled; releasing owned crouch input");
                let result = self.stop(host, sample.map(|sample| sample.state), input_allowed);
                if !self.active() {

                    self.observer = None;
                    self.observed = None;
                    self.note = None;

                }
                return result.map_err(Failure::Input);

            }
            if !input_allowed {

                self.note = Some("Paused: another action or game focus owns input");
                self.release_hold(host).map_err(Failure::Input)?;
                return Ok(());

            }
            if !(8..=254).contains(&settings.crouch_key) {

                self.note = Some("Crouch key is invalid; match the in-game keyboard binding");
                return self.stop(host, sample.map(|sample| sample.state), true).map_err(Failure::Input);

            }
            if !local_ready {

                self.note = Some("Waiting for a current active Survivor");
                return self.stop(host, sample.map(|sample| sample.state), true).map_err(Failure::Input);

            }
            let Some(sample) = sample else {

                self.note = Some("Waiting for fresh crouch and Abyss animation state");
                self.release_hold(host).map_err(Failure::Input)?;
                return Ok(());

            };
            if !sample.reliable {

                self.note = Some("Waiting for readable nearby Killer animation state");
                self.release_hold(host).map_err(Failure::Input)?;
                return Ok(());

            }
            let attack = sample.attack.filter(|attack| {
                requested_threats.iter().any(|threat| {
                    threat.player == attack.player && threat.character == attack.character
                })
            });
            self.respond(host, &local, settings.crouch_key, attack, sample.state).map_err(Failure::Input)

        }

        pub(super) fn reset(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {

            let state = self.observed.as_ref().and_then(|sample| sample.fresh(Instant::now()).then_some(sample.state));
            let result = self.stop(host, state, true);
            self.observer = None;
            self.observed = None;
            self.identity = None;
            self.hold = None;
            self.toggle = None;
            self.consumed = None;
            self.threat_active = false;
            self.note = None;
            result

        }

        fn update_hold(
            &mut self,
            host: &mut dyn GameModifierHost,
            local: &PlayerSnapshot,
            key: u16,
            state: State,
        ) -> Result<(), String> {

            if self.toggle.is_some() {

                self.stop(host, Some(state), true)?;
                if self.toggle.is_some() {

                    self.note = Some("Waiting for the owned toggle crouch to release");
                    return Ok(());

                }

            }
            if let Some(hold) = self.hold {

                if hold.player == local.key
                    && hold.character == local.character_address
                    && hold.key == key
                    && host.renew_hold(hold.token)?
                {

                    self.note = Some(if state.crouching == Some(true) {
                        "VD reports crouching; holding the configured crouch key"
                    } else {
                        "Crouch key held; VD has not reported crouching"
                    });
                    return Ok(());

                }
                self.release_hold(host)?;

            }
            if state.crouching == Some(true) {

                self.note = Some("Already crouching; preserving manual crouch state");
                return Ok(());

            }
            if let Some(token) = host.begin_movement_hold(key)? {

                self.hold = Some(Hold {
                    token,
                    player: local.key,
                    character: local.character_address,
                    key,
                });
                self.note = Some("Crouch key held; game result is unconfirmed");

            } else {
                self.note = Some("Waiting for the crouch key or input channel to be released");
            }
            Ok(())

        }

        fn update_toggle(
            &mut self,
            host: &mut dyn GameModifierHost,
            local: &PlayerSnapshot,
            key: u16,
            attack: Attack,
            state: State,
        ) -> Result<(), String> {

            self.release_hold(host)?;
            if let Some(toggle) = self.toggle.as_mut() {
                if toggle.player != local.key || toggle.character != local.character_address || toggle.key != key {
                    self.toggle = None;
                } else if state.crouching == Some(true) {

                    if toggle.phase == TogglePhase::Starting {
                        toggle.phase = TogglePhase::Active;
                    }
                    self.note = Some("VD reports crouching in toggle mode");
                    return Ok(());

                } else if toggle.phase == TogglePhase::Starting && toggle.submitted_at.elapsed() < __toggle_ack_timeout
                {

                    self.note = Some("Toggle crouch input submitted; waiting for VD state");
                    return Ok(());

                } else {

                    let starting = toggle.phase == TogglePhase::Starting;
                    self.toggle = None;
                    self.note = Some(if starting {
                        "Unknown crouch outcome: VD did not acknowledge the toggle input"
                    } else {
                        "VD reports uncrouched; preserving the manual change"
                    });
                    return Ok(());

                }
            }
            if state.crouching == Some(true) {

                self.note = Some("Already crouching; preserving manual crouch state");
                return Ok(());

            }
            if self.consumed == Some(attack) {

                self.note = Some("Toggle crouch already attempted for this Abyss attack");
                return Ok(());

            }
            self.consumed = Some(attack);
            match host.press_key(key, __toggle_press_ms) {

                Ok(true) => {

                    self.toggle = Some(Toggle {
                        player: local.key,
                        character: local.character_address,
                        key,
                        phase: TogglePhase::Starting,
                        submitted_at: Instant::now(),
                    });
                    self.note = Some("Toggle crouch input submitted; waiting for VD state");
                    Ok(())

                }
                Ok(false) => {

                    self.note = Some("Crouch input was rejected or its key is already held");
                    Ok(())

                }
                Err(error) => Err(error),

            }

        }

        fn stop(
            &mut self,
            host: &mut dyn GameModifierHost,
            state: Option<State>,
            input_allowed: bool,
        ) -> Result<(), String> {

            self.threat_active = false;
            self.release_hold(host)?;
            let Some(mut toggle) = self.toggle else {
                return Ok(());
            };
            match state.and_then(|state| state.crouching) {

                Some(false)
                    if toggle.phase == TogglePhase::Starting
                        && toggle.submitted_at.elapsed() < __toggle_ack_timeout =>
                {
                    // a late crouch acknowledgement still needs its release edge.
                    self.note = Some("Waiting for the submitted crouch state before release");
                }
                Some(false) => {
                    self.toggle = None;
                }
                Some(true) if input_allowed && toggle.phase != TogglePhase::Releasing => {

                    toggle.phase = TogglePhase::Releasing;
                    self.toggle = Some(toggle);
                    match host.press_key(toggle.key, __toggle_press_ms) {

                        Ok(true) => {
                            self.note = Some("Toggle crouch release submitted; waiting for VD state");
                        }
                        Ok(false) => {

                            self.toggle = None;
                            self.note = Some("Crouch release left to the currently held manual key");

                        }
                        Err(error) => return Err(error),

                    }

                }
                Some(true) => {}
                None => {

                    self.toggle = None;
                    self.note = Some("Crouch state is unavailable; no toggle release was guessed");

                }

            }
            Ok(())

        }

        fn release_hold(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {

            if let Some(hold) = self.hold {

                host.end_hold(hold.token)?;
                self.hold = None;

            }
            Ok(())

        }
    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/actions/crouch.services/crouch/inline_tests.rs"]
    mod tests;
}

mod crouch_observer {
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use crate::offsets;
    use crate::process::{ProcessIo, TargetProcess, read_value};
    use crate::sdk::Instance;
    use crate::services::players::PlayerKey;
    use crate::shared::latest_slot::LatestSlot;

    use super::animations::{AnimationReader, AnimationSample};

    const __abyss_attack: u64 = 80_411_309_607_666;
    const __clock_age: Duration = Duration::from_millis(50);
    const __max_threats: usize = 8;

    #[derive(Clone, Copy, Debug)]
    pub(super) struct ThreatRequest {
        pub(super) player: PlayerKey,
        pub(super) character: usize,
        pub(super) distance: f32,
    }

    #[derive(Clone)]
    struct Request {
        player: PlayerKey,
        character: usize,
        threats: Arc<[ThreatRequest]>,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(super) struct Attack {
        pub(super) player: PlayerKey,
        pub(super) character: usize,
        pub(super) generation: u64,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub(super) struct State {
        pub(super) toggle: Option<bool>,
        pub(super) crouching: Option<bool>,
    }

    #[derive(Clone, Debug)]
    pub(super) struct Observation {
        pub(super) player: PlayerKey,
        pub(super) character: usize,
        pub(super) attack: Option<Attack>,
        pub(super) state: State,
        pub(super) reliable: bool,
        pub(super) observed_at: Instant,
        pub(super) read_span: Duration,
    }

    impl Observation {
        pub(super) fn fresh(&self, now: Instant) -> bool {

            now.checked_duration_since(self.observed_at)
                .and_then(|age| age.checked_add(self.read_span))
                .is_some_and(|age| age <= __clock_age)

        }
    }

    #[derive(Default)]
    struct Mailbox {
        request: LatestSlot<Request>,
        result: LatestSlot<Observation>,
    }

    #[derive(Default)]
    struct Actor {
        reader: AnimationReader,
        tracks: HashMap<usize, TrackState>,
        generation: u64,
    }

    #[derive(Clone, Copy, Debug, Default)]
    struct TrackState {
        node: usize,
        animation: usize,
        id: u64,
        generation: u64,
        last_playing: bool,
        last_time_position: f32,
        last_advance: Option<Instant>,
    }

    pub(super) struct CrouchObserver {
        mailbox: Arc<Mailbox>,
        running: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    }

    impl CrouchObserver {
        pub(super) fn spawn(process: TargetProcess) -> Result<Self, String> {

            let mailbox = Arc::new(Mailbox::default());
            let worker = Arc::clone(&mailbox);
            let running = Arc::new(AtomicBool::new(true));
            let alive = Arc::clone(&running);
            let thread = thread::Builder::new()
                .name("a7omic-vd-crouch".into())
                .spawn(move || {

                    let mut identity = None;
                    let mut actors = HashMap::<(PlayerKey, usize), Actor>::new();
                    while alive.load(Ordering::Acquire) {

                        let Some(request) = worker.request.wait(Duration::from_millis(50)) else {
                            continue;
                        };
                        let next_identity = (request.player, request.character);
                        if identity != Some(next_identity) {

                            identity = Some(next_identity);
                            actors.clear();

                        }
                        if !current_character(&process, request.player, request.character) {

                            actors.clear();
                            continue;

                        }
                        actors.retain(|identity, _| {
                            request
                                .threats
                                .iter()
                                .take(__max_threats)
                                .any(|threat| *identity == (threat.player, threat.character))
                        });
                        let sample_started = Instant::now();
                        let state = read_state(&process, request.player, request.character);
                        let mut reliable = true;
                        let mut attack = None;
                        let mut best_distance = f32::INFINITY;
                        for threat in request.threats.iter().take(__max_threats) {

                            if !current_character(&process, threat.player, threat.character) {

                                reliable = false;
                                actors.remove(&(threat.player, threat.character));
                                continue;

                            }
                            let actor =
                                actors.entry((threat.player, threat.character)).or_default();
                            let Some(tracks) = actor.reader.read(&process, threat.character) else {

                                reliable = false;
                                *actor = Actor::default();
                                continue;

                            };
                            actor.tracks.retain(|address, _| {
                                tracks.iter().any(|track| track.address == *address)
                            });
                            let Some(generation) = sample_attack(&tracks, actor, Instant::now())
                            else {
                                continue;
                            };
                            if threat.distance < best_distance {

                                best_distance = threat.distance;
                                attack = Some(Attack {
                                    player: threat.player,
                                    character: threat.character,
                                    generation,
                                });

                            }

                        }
                        if !current_character(&process, request.player, request.character) {

                            actors.clear();
                            continue;

                        }
                        let observed_at = Instant::now();
                        let read_span = observed_at.saturating_duration_since(sample_started);
                        worker.result.publish(Observation {
                            player: request.player,
                            character: request.character,
                            attack,
                            state,
                            reliable: reliable && read_span <= __clock_age,
                            observed_at,
                            read_span,
                        });

                    }

                })
                .map_err(|error| format!("VD crouch observer could not start: {error}"))?;
            Ok(Self { mailbox, running, thread: Some(thread) })

        }

        pub(super) fn refresh(
            &self,
            player: PlayerKey,
            character: usize,
            threats: Arc<[ThreatRequest]>,
        ) -> Option<Observation> {

            self.mailbox.request.publish(Request { player, character, threats });
            self.mailbox.result.take().filter(|sample| sample.player == player && sample.character == character)

        }

        pub(super) fn stopped(&self) -> bool {

            self.thread.as_ref().is_some_and(JoinHandle::is_finished)

        }
    }

    impl Drop for CrouchObserver {
        fn drop(&mut self) {

            self.running.store(false, Ordering::Release);
            self.mailbox.request.wake();
            self.thread.take();

        }
    }

    fn sample_attack(tracks: &[AnimationSample], actor: &mut Actor, now: Instant) -> Option<u64> {

        let mut active = None;
        for track in tracks {

            let state = actor.tracks.entry(track.address).or_default();
            let same = state.node == track.node && state.animation == track.animation && state.id == track.id;
            let clock_was_active =
                state.last_advance.is_some_and(|last| now.saturating_duration_since(last) <= __clock_age);
            let restarted = !same
                || track.time_position + 0.03 < state.last_time_position
                || (track.playing && !state.last_playing && !clock_was_active);
            if restarted {

                actor.generation = actor.generation.wrapping_add(1).max(1);
                state.generation = actor.generation;
                state.last_advance = None;

            }
            if same && track.time_position > state.last_time_position {
                state.last_advance = Some(now);
            }
            let advancing = state.last_advance.is_some_and(|last| now.saturating_duration_since(last) <= __clock_age);
            state.node = track.node;
            state.animation = track.animation;
            state.id = track.id;
            state.last_playing = track.playing;
            state.last_time_position = track.time_position;
            if track.id == __abyss_attack
                && !track.looped
                && state.generation != 0
                && (track.playing || advancing)
                && track.time_position.is_finite()
                && track.time_position >= 0.0
                && track.speed.is_finite()
                && track.speed > 0.0
                && active.is_none_or(|generation| state.generation > generation)
            {
                active = Some(state.generation);
            }

        }
        active

    }

    fn read_state(process: &dyn ProcessIo, player: PlayerKey, character: usize) -> State {

        let player = Instance::new(process, player.player_address).typed_attributes().ok().flatten();
        let character = Instance::new(process, character).typed_attributes().ok().flatten();
        let server = character.as_ref().and_then(|attributes| attributes.boolean("Crouchingserver"));
        let local = character.as_ref().and_then(|attributes| attributes.boolean("Crouching"));
        let crouching = match (server, local) {

            (Some(server), Some(local)) if server != local => None,
            (Some(server), _) => Some(server),
            (None, local) => local,

        };
        State {
            toggle: player.and_then(|attributes| attributes.boolean("crouchtoggle")),
            crouching,
        }

    }

    fn current_character(process: &dyn ProcessIo, player: PlayerKey, character: usize) -> bool {

        player.player_address != 0
            && player.generation != 0
            && character != 0
            && read_value::<usize>(process, player.player_address + offsets::player::__model_instance)
                .is_ok_and(|current| current == character)

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/actions/crouch.services/crouch_observer/inline_tests.rs"]
    mod tests;
}
