use super::*;

pub(super) struct Reader {
    started_at: Instant,
    generation: u64,
    active: bool,
    check: usize,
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
            last_discovery: None,
            mapping: GeneratorSkillCheckMapping::default(),
            player: PlayerKey::default(),
            character: 0,
        }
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
                .is_none_or(|last| now.saturating_duration_since(last) >= __DISCOVERY_INTERVAL)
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
        if reliable {
            let active = candidate.is_some();
            let check = candidate.map_or(0, |candidate| candidate.check);
            if active && (!self.active || self.check != check) {
                self.generation = self.generation.wrapping_add(1).max(1);
            }
            self.active = active;
            self.check = check;
        } else {
            self.clear_active_check();
        }
        GeneratorSkillCheckObservation {
            player: self.player,
            character: self.character,
            active: self.active,
            generation: self.generation,
            goal_degrees: rotations.map(|(goal, _)| goal),
            line_degrees: rotations.map(|(_, line)| line),
            mapped: reliable && candidate.is_some() && rotations.is_some(),
            observed_at: Some(observed_at),
            sample_us: observed_at
                .saturating_duration_since(self.started_at)
                .as_micros()
                .min(u64::MAX as u128) as u64,
            read_span_us: read_span.as_micros().min(u64::MAX as u128) as u64,
        }
    }

    fn unavailable(&mut self) -> GeneratorSkillCheckObservation {
        self.mapping = GeneratorSkillCheckMapping::default();
        self.last_discovery = None;
        self.clear_active_check();
        GeneratorSkillCheckObservation {
            player: self.player,
            character: self.character,
            active: self.active,
            generation: self.generation,
            ..Default::default()
        }
    }

    fn clear_active_check(&mut self) {

        self.active = false;
        self.check = 0;

    }
}
