mod animations {
    use std::collections::HashMap;

    use crate::offsets;
    use crate::process::{ProcessIo, read_value};
    use crate::sdk::{Instance, read_string};

    // this ring layout was verified on this client, not promised by the offset publisher.
    const __ring_version: &str = "version-e7d81637d42c4b23";
    const __max_tracks: usize = 64;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) struct AnimationSample {
        pub(crate) address: usize,
        pub(crate) node: usize,
        pub(crate) animation: usize,
        pub(crate) id: u64,
        pub(crate) playing: bool,
        pub(crate) looped: bool,
        pub(crate) time_position: f32,
        pub(crate) speed: f32,
        pub(crate) named_attack: bool,
    }

    #[derive(Default)]
    pub(crate) struct AnimationReader {
        owner: Option<(usize, usize, usize)>,
        names: HashMap<(usize, usize, usize, u64), bool>,
    }

    impl AnimationReader {
        pub(crate) fn read(&mut self, process: &dyn ProcessIo, character: usize) -> Option<Vec<AnimationSample>> {

            if offsets::__client_version != __ring_version || !pointer(character) {

                self.owner = None;
                self.names.clear();
                return None;

            }
            if self.owner.is_none_or(|owner| owner.0 != character || !owns_animator(process, owner)) {

                self.owner = None;
                self.names.clear();
                let humanoid = Instance::new(process, character).find_class("Humanoid").ok().flatten()?;
                let animator = humanoid.find_class("Animator").ok().flatten()?;
                let owner = (character, humanoid.address, animator.address);
                if !owns_animator(process, owner) {
                    return None;
                }
                self.owner = Some(owner);

            }
            let owner = self.owner?;
            let mut tracks = read_registry(process, owner.2)?;
            self.names.retain(|key, _| {
                tracks.iter().any(|track| *key == (track.address, track.node, track.animation, track.id))
            });
            for track in &mut tracks {

                if track.looped {
                    continue;
                }
                let key = (track.address, track.node, track.animation, track.id);
                if let Some(named) = self.names.get(&key) {

                    track.named_attack = *named;
                    continue;

                }
                let track_name = Instance::new(process, track.address).name().ok();
                let asset_name = Instance::new(process, track.animation).name().ok();
                track.named_attack =
                    track_name.as_deref().is_some_and(attack_name) || asset_name.as_deref().is_some_and(attack_name);
                if track.named_attack || (track_name.is_some() && asset_name.is_some()) {
                    self.names.insert(key, track.named_attack);
                }

            }
            if !owns_animator(process, owner) {

                self.owner = None;
                self.names.clear();
                return None;

            }
            Some(tracks)

        }
    }

    fn read_registry(process: &dyn ProcessIo, animator: usize) -> Option<Vec<AnimationSample>> {

        let sentinel = read_pointer(process, animator + offsets::animator::__active_animations)?;
        let ends = read_value::<[usize; 2]>(process, sentinel).ok()?;
        if !ends.into_iter().all(pointer) {
            return None;
        }
        let mut nodes = Vec::with_capacity(8);
        let mut tracks = Vec::with_capacity(8);
        let mut current = ends[0];
        let mut previous = sentinel;
        while current != sentinel {

            if nodes.len() == __max_tracks || nodes.iter().any(|(address, _)| *address == current) {
                return None;
            }
            let links = read_value::<[usize; 3]>(process, current).ok()?;
            if !links.into_iter().all(pointer)
                || links[1] != previous
                || read_pointer(process, links[0] + 8)? != current
            {
                return None;
            }
            let value = links[2];
            match Instance::new(process, value).class().ok()?.as_str() {

                "AnimationTrack" => {

                    if tracks.iter().any(|track: &AnimationSample| track.address == value) {
                        return None;
                    }
                    tracks.push(read_track(process, animator, current, value)?);

                }
                "AnimationStreamTrack" => {}
                _ => return None,

            }
            nodes.push((current, links));
            previous = current;
            current = links[0];

        }
        if previous != ends[1] {
            return None;
        }
        // a successful read can still span a removal or allocator reuse.
        for (address, links) in nodes {
            if read_value::<[usize; 3]>(process, address).ok()? != links {
                return None;
            }
        }
        if read_value::<[usize; 2]>(process, sentinel).ok()? != ends
            || read_pointer(process, animator + offsets::animator::__active_animations)? != sentinel
        {
            return None;
        }
        Some(tracks)

    }

    fn read_track(process: &dyn ProcessIo, animator: usize, node: usize, address: usize) -> Option<AnimationSample> {

        if read_pointer(process, address + offsets::animation_track::__animator)? != animator {
            return None;
        }
        let animation = read_pointer(process, address + offsets::animation_track::__animation)?;
        if Instance::new(process, animation).class().ok()? != "Animation" {
            return None;
        }
        let content = read_string(process, animation + offsets::misc::__animation_id).ok()?;
        let id = animation_id(&content)?;
        let playing = read_bool(process, address + offsets::animation_track::__is_playing)?;
        let looped = read_bool(process, address + offsets::animation_track::__looped)?;
        let time_position = read_value::<f32>(process, address + offsets::animation_track::__time_position).ok()?;
        let speed = read_value::<f32>(process, address + offsets::animation_track::__speed).ok()?;
        if !time_position.is_finite()
            || time_position < 0.0
            || !speed.is_finite()
            || read_pointer(process, address + offsets::animation_track::__animator)? != animator
            || read_pointer(process, address + offsets::animation_track::__animation)? != animation
            || read_bool(process, address + offsets::animation_track::__is_playing)? != playing
            || read_bool(process, address + offsets::animation_track::__looped)? != looped
            || Instance::new(process, address).class().ok()? != "AnimationTrack"
        {
            return None;
        }
        Some(AnimationSample {
            address,
            node,
            animation,
            id,
            playing,
            looped,
            time_position,
            speed,
            named_attack: false,
        })

    }

    fn attack_name(name: &str) -> bool {

        name.trim().eq_ignore_ascii_case("attack")

    }

    fn animation_id(content: &str) -> Option<u64> {

        let digits = content
            .strip_prefix("rbxassetid://")
            .or_else(|| content.strip_prefix("http://www.roblox.com/asset/?id="))
            .or_else(|| content.strip_prefix("https://www.roblox.com/asset/?id="))?;
        if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        digits.parse().ok().filter(|id| *id != 0)

    }

    fn owns_animator(process: &dyn ProcessIo, owner: (usize, usize, usize)) -> bool {

        let (character, humanoid, animator) = owner;
        [character, humanoid, animator].into_iter().all(pointer)
            && Instance::new(process, character).class().is_ok_and(|class| class == "Model")
            && Instance::new(process, humanoid).class().is_ok_and(|class| class == "Humanoid")
            && Instance::new(process, animator).class().is_ok_and(|class| class == "Animator")
            && read_pointer(process, humanoid + offsets::instance::__parent) == Some(character)
            && read_pointer(process, animator + offsets::instance::__parent) == Some(humanoid)

    }

    fn read_bool(process: &dyn ProcessIo, address: usize) -> Option<bool> {

        match read_value::<u8>(process, address).ok()? {

            0 => Some(false),
            1 => Some(true),
            _ => None,

        }

    }

    fn read_pointer(process: &dyn ProcessIo, address: usize) -> Option<usize> {

        read_value(process, address).ok().filter(|value| pointer(*value))

    }

    fn pointer(value: usize) -> bool {

        (0x1000..0x0000_8000_0000_0000).contains(&value) && value % 8 == 0

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/visuals/effects.services/animations/inline_tests.rs"]
    mod tests;
}

mod alerts {
    use std::collections::HashMap;

    use crate::services::players::{PlayerKey, PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot};
    use crate::services::world::{WorldEntityKey, WorldEntityKind, WorldSnapshot};
    use crate::settings::ViolenceDistrictAlertSettings;

    use super::player_role::{ViolenceDistrictRole, detect_player_role};

    const __player_max_gap_ms: u64 = 1_000;
    const __world_max_gap_ms: u64 = 1_000;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum GeneratorState {
        Incomplete,
        Complete,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(super) struct GeneratorCompletedToken {
        pub(super) key: WorldEntityKey,
        pub(super) sequence: u64,
        pub(super) observed_at_ms: u64,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(super) struct PlayerAlertToken {
        pub(super) key: PlayerKey,
        pub(super) sequence: u64,
        pub(super) observed_at_ms: u64,
    }

    #[derive(Default)]
    struct NearbyState {
        local: Option<(PlayerKey, usize)>,
        ranges: Option<(f32, f32)>,
        killers: HashMap<PlayerKey, (usize, bool)>,
        sequence: u64,
        updated_at_ms: u64,
        pending: Option<PlayerAlertToken>,
    }

    #[derive(Default)]
    pub(super) struct AlertState {
        nearby: NearbyState,
        baseline_ready: bool,
        generators: HashMap<WorldEntityKey, GeneratorState>,
        last_sequence: u64,
        last_updated_at_ms: u64,
        pending_generators: HashMap<WorldEntityKey, GeneratorCompletedToken>,
        survivor_baseline_ready: bool,
        survivors: HashMap<PlayerKey, PlayerLifeState>,
        last_player_sequence: u64,
        last_player_updated_at_ms: u64,
        pending_survivors: HashMap<PlayerKey, PlayerAlertToken>,
    }

    impl AlertState {
        pub(super) fn update_nearby(
            &mut self,
            settings: ViolenceDistrictAlertSettings,
            local: Option<&PlayerSnapshot>,
            roster: &PlayerRosterSnapshot,
            now_ms: u64,
        ) {

            let local = local.filter(|local| {
                detect_player_role(local) == ViolenceDistrictRole::Survivor
                    && local.key.player_address != 0
                    && local.key.generation != 0
                    && local.character_address != 0
                    && local.health.is_finite()
                    && local.health > 0.0
                    && fresh_time(local.updated_at_ms, now_ms)
            });
            if !settings.killer_nearby
                || local.is_none()
                || !settings.killer_nearby_range.is_finite()
                || !(1.0..=1_000.0).contains(&settings.killer_nearby_range)
                || !settings.killer_nearby_rearm_range.is_finite()
                || !(settings.killer_nearby_range..=1_000.0).contains(&settings.killer_nearby_rearm_range)
                || !matches!(
                    roster.status,
                    PlayerRosterStatus::Ready | PlayerRosterStatus::Empty
                )
                || roster.sequence == 0
                || !fresh_time(roster.updated_at_ms, now_ms)
            {

                self.clear_nearby();
                return;

            }
            let local = local.unwrap();
            let identity = (local.key, local.character_address);
            let ranges = (settings.killer_nearby_range, settings.killer_nearby_rearm_range);
            let state = &mut self.nearby;
            if state.local != Some(identity)
                || state.ranges != Some(ranges)
                || roster.sequence < state.sequence
                || roster.updated_at_ms < state.updated_at_ms
                || (state.updated_at_ms != 0 && roster.updated_at_ms - state.updated_at_ms > __player_max_gap_ms)
            {

                *state = NearbyState::default();
                state.local = Some(identity);
                state.ranges = Some(ranges);

            }
            if roster.sequence == state.sequence {

                if roster.updated_at_ms != state.updated_at_ms {
                    *state = NearbyState::default();
                }
                return;

            }

            let previous = std::mem::take(&mut state.killers);
            let mut next = HashMap::with_capacity(previous.len());
            let mut entered: Option<PlayerKey> = None;
            for killer in roster.players.iter().filter(|player| {
                detect_player_role(player) == ViolenceDistrictRole::Killer
                    && super::action_types::current_player(roster, player, now_ms)
                    && player.distance.is_finite()
                    && player.distance >= 0.0
            }) {

                let old = previous
                    .get(&killer.key)
                    .filter(|(character, _)| *character == killer.character_address)
                    .map(|(_, inside)| *inside);
                let inside = match old {

                    Some(true) => killer.distance < ranges.1,
                    _ => killer.distance <= ranges.0,

                };
                if old == Some(false) && inside {
                    if entered.is_none_or(|key| {
                        (killer.key.player_address, killer.key.generation) < (key.player_address, key.generation)
                    }) {
                        entered = Some(killer.key);
                    }
                }
                next.insert(killer.key, (killer.character_address, inside));

            }
            if state.pending.is_some_and(|token| {
                next.get(&token.key).is_none_or(|(character, inside)| {
                    !inside || previous.get(&token.key).is_none_or(|(old, _)| old != character)
                })
            }) {
                state.pending = None;
            }
            if state.pending.is_none() {
                state.pending = entered.map(|key| PlayerAlertToken {
                    key,
                    sequence: roster.sequence,
                    observed_at_ms: roster.updated_at_ms,
                });
            }
            state.killers = next;
            state.sequence = roster.sequence;
            state.updated_at_ms = roster.updated_at_ms;

        }

        pub(super) fn clear_nearby(&mut self) {

            self.nearby = NearbyState::default();

        }

        pub(super) fn take_killer_nearby(&mut self) -> Option<PlayerAlertToken> {

            self.nearby.pending.take()

        }

        pub(super) fn update(&mut self, settings: ViolenceDistrictAlertSettings, world: &WorldSnapshot, now_ms: u64) {

            if !settings.generator_completed {

                self.clear_generators();
                return;

            }
            if world.sequence < self.last_sequence || world.updated_at_ms < self.last_updated_at_ms {

                self.clear_generators();
                return;

            }
            if world.sequence == self.last_sequence {

                if world.updated_at_ms != self.last_updated_at_ms {
                    self.clear_generators();
                } else if !snapshot_is_fresh(world, now_ms) {
                    self.invalidate_generators();
                }
                return;

            }

            if self.last_updated_at_ms != 0 && world.updated_at_ms - self.last_updated_at_ms > __world_max_gap_ms {
                self.invalidate_generators();
            }
            self.last_sequence = world.sequence;
            self.last_updated_at_ms = world.updated_at_ms;
            if !snapshot_is_fresh(world, now_ms) {

                self.invalidate_generators();
                return;

            }

            let previous = std::mem::take(&mut self.generators);
            let mut next = HashMap::with_capacity(previous.len().max(world.entities.len()));
            for entity in world.entities.iter() {

                if entity.kind != WorldEntityKind::Generator || entity.key.address == 0 || entity.key.generation == 0 {
                    continue;
                }
                let Some(progress) = entity.generator_progress else {
                    continue;
                };
                if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
                    continue;
                }

                let old = previous.get(&entity.key).copied();
                let state = if progress == 1.0 {

                    if self.baseline_ready && old == Some(GeneratorState::Incomplete) {
                        self.pending_generators.entry(entity.key).or_insert(GeneratorCompletedToken {
                            key: entity.key,
                            sequence: world.sequence,
                            observed_at_ms: world.updated_at_ms,
                        });
                    }
                    GeneratorState::Complete

                } else {
                    GeneratorState::Incomplete
                };
                next.insert(entity.key, state);

            }

            self.generators = next;
            self.baseline_ready = true;
            self.pending_generators.retain(|key, token| {
                token.sequence <= world.sequence
                    && token.observed_at_ms <= world.updated_at_ms
                    && self.generators.get(key) == Some(&GeneratorState::Complete)
            });

        }

        pub(super) fn update_players(
            &mut self,
            settings: ViolenceDistrictAlertSettings,
            roster: &PlayerRosterSnapshot,
        ) {

            if !settings.survivor_downed {

                self.clear_survivors();
                return;

            }
            if roster.status != PlayerRosterStatus::Ready || roster.sequence == 0 || roster.updated_at_ms == 0 {

                self.clear_survivors();
                return;

            }
            if roster.sequence < self.last_player_sequence || roster.updated_at_ms < self.last_player_updated_at_ms {

                self.clear_survivors();
                return;

            }
            if roster.sequence == self.last_player_sequence {

                if roster.updated_at_ms != self.last_player_updated_at_ms {
                    self.clear_survivors();
                }
                return;

            }
            if self.last_player_updated_at_ms != 0
                && roster.updated_at_ms - self.last_player_updated_at_ms > __player_max_gap_ms
            {
                self.invalidate_survivors();
            }

            self.last_player_sequence = roster.sequence;
            self.last_player_updated_at_ms = roster.updated_at_ms;
            let previous = std::mem::take(&mut self.survivors);
            let mut next = HashMap::with_capacity(previous.len().max(roster.players.len()));
            for player in roster.players.iter() {

                if detect_player_role(player) != ViolenceDistrictRole::Survivor
                    || player.key.player_address == 0
                    || player.key.generation == 0
                    || player.character_address == 0
                    || !fresh_time(player.state_updated_at_ms, roster.updated_at_ms)
                    || player.life_state == PlayerLifeState::Unknown
                {
                    continue;
                }
                let current = player.life_state;
                if self.survivor_baseline_ready
                    && matches!(
                        previous.get(&player.key),
                        Some(PlayerLifeState::Alive | PlayerLifeState::Injured)
                    )
                    && current == PlayerLifeState::Downed
                {
                    self.pending_survivors.entry(player.key).or_insert(PlayerAlertToken {
                        key: player.key,
                        sequence: roster.sequence,
                        observed_at_ms: roster.updated_at_ms,
                    });
                }
                next.insert(player.key, current);

            }

            self.survivors = next;
            self.survivor_baseline_ready = true;
            self.pending_survivors.retain(|key, token| {
                token.sequence <= roster.sequence
                    && token.observed_at_ms <= roster.updated_at_ms
                    && self.survivors.get(key) == Some(&PlayerLifeState::Downed)
            });

        }

        pub(super) fn clear(&mut self) {

            *self = Self::default();

        }

        pub(super) fn clear_generators(&mut self) {

            self.baseline_ready = false;
            self.generators.clear();
            self.last_sequence = 0;
            self.last_updated_at_ms = 0;
            self.pending_generators.clear();

        }

        pub(super) fn clear_survivors(&mut self) {

            self.survivor_baseline_ready = false;
            self.survivors.clear();
            self.last_player_sequence = 0;
            self.last_player_updated_at_ms = 0;
            self.pending_survivors.clear();

        }

        pub(super) fn has_notice(&self) -> bool {

            self.nearby.pending.is_some() || !self.pending_generators.is_empty() || !self.pending_survivors.is_empty()

        }

        pub(super) fn take_generator_completed(&mut self) -> Option<GeneratorCompletedToken> {

            let key = self
                .pending_generators
                .iter()
                .min_by_key(|(key, token)| {
                    (
                        token.observed_at_ms,
                        token.sequence,
                        key.address,
                        key.generation,
                    )
                })
                .map(|(key, _)| *key)?;
            self.pending_generators.remove(&key)

        }

        pub(super) fn take_survivor_downed(&mut self) -> Option<PlayerAlertToken> {

            let key = self
                .pending_survivors
                .iter()
                .min_by_key(|(key, token)| {
                    (
                        token.observed_at_ms,
                        token.sequence,
                        key.player_address,
                        key.generation,
                    )
                })
                .map(|(key, _)| *key)?;
            self.pending_survivors.remove(&key)

        }

        fn invalidate_generators(&mut self) {

            self.baseline_ready = false;
            self.generators.clear();
            self.pending_generators.clear();

        }

        fn invalidate_survivors(&mut self) {

            self.survivor_baseline_ready = false;
            self.survivors.clear();
            self.pending_survivors.clear();

        }
    }

    fn fresh_time(updated_at_ms: u64, now_ms: u64) -> bool {

        updated_at_ms != 0 && updated_at_ms <= now_ms && now_ms - updated_at_ms <= __player_max_gap_ms

    }

    pub(super) fn snapshot_is_fresh(world: &WorldSnapshot, now_ms: u64) -> bool {

        world.fresh(now_ms)

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/visuals/effects.services/alerts/inline_tests.rs"]
    mod tests;
}
