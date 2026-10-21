use super::*;
use crate::settings::AssistCueMode;
use crate::process::ProcessError;

#[derive(Clone, Default)]
struct Memory {
    bytes: Arc<Mutex<HashMap<usize, u8>>>,
    reads: Arc<Mutex<Vec<(usize, usize)>>>,
    fail: Arc<Mutex<Option<usize>>>,
}

impl Memory {
    fn bytes(&self, address: usize, bytes: &[u8]) {

        self.bytes.lock().extend(bytes.iter().enumerate().map(|(index, byte)| (address + index, *byte)));

    }

    fn pointer(&self, address: usize, value: usize) {

        self.bytes(address, &value.to_ne_bytes());

    }

    fn string(&self, address: usize, text: &str) {

        self.bytes(address, &[0; 32]);
        self.pointer(address + crate::offsets::misc::string_length(), text.len());
        let data = if text.len() >= 16 {

            self.pointer(address, address + 0x10000);
            address + 0x10000

        } else {
            address
        };
        self.bytes(data, text.as_bytes());

    }

    fn fixture(&self) -> (PlayerSnapshot, RequestScope) {

        self.pointer(0x1000 + crate::offsets::instance::parent(), 0x2000);
        self.pointer(0x2000 + crate::offsets::instance::parent(), 0x3000);
        self.pointer(0x4000 + crate::offsets::player::model_instance(), 0x1000);
        self.pointer(0x1000 + 0x38, 0x5000);
        self.pointer(0x5000, 0x6000);
        self.pointer(0x5008, 0x6010);
        self.pointer(0x6000, 0x7000);
        self.pointer(0x7000, 0x8000);
        self.pointer(0x7008, 0x8000 + 3 * 0x58);
        self.bytes(0x8000, &vec![0; 3 * 0x58]);
        for (index, name) in ["Ability", "SingularityInOrbit", "PassiveLock_Singularity"].iter().enumerate() {

            let key = 0x9000 + index * 0x1000;
            let slot = 0x8000 + index * 0x58;
            self.pointer(slot, key);
            self.string(key + 8, name);
            self.pointer(slot + 0x10, if index == 0 { 0xc000 } else { 0xd000 });
            if index == 0 {
                self.string(slot + 0x18, "Dribble");
            }

        }
        let player = PlayerSnapshot {
            key: PlayerKey { player_address: 0x4000, generation: 1 },
            character_address: 0x1000,
            name: "caster".into(),
            health: 100.0,
            updated_at_ms: crate::shared::time::unix_ms(),
            equipped_ability: Some("Dribble".into()),
            ..Default::default()
        };
        let scope = RequestScope {
            local: (1, 10),
            workspace: 0x3000,
            alive: 0x2000,
            singularity: true,
            dribble: true,
            response: SingularityResponse::AutoParry,
        };
        (player, scope)

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.reads.lock().push((address, buffer.len()));
        if self.fail.lock().is_some_and(|failed| (address..address + buffer.len()).contains(&failed)) {
            return Err(ProcessError::NotFound);
        }
        let bytes = self.bytes.lock();
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = *bytes.get(&(address + index)).ok_or(ProcessError::NotFound)?;
        }
        Ok(())

    }
}

fn settings(response: SingularityResponse) -> AssistSettings {

    let mut settings = AssistSettings {
        singularity_detection: true,
        singularity_response: response,
        dribble_detection: true,
        cue_mode: AssistCueMode::Off,
        ..Default::default()
    };
    settings.binding.enabled = true;
    settings

}

fn cast(ability: Option<&str>, orbit: Option<bool>, locked: Option<bool>) -> Cast {

    Cast {
        player: DetectedPlayer { player_address: 4, generation: 1, character_address: 40 },
        name: "caster".into(),
        ability_missing: false,
        ability: ability.map(str::to_owned),
        orbit,
        locked,
    }

}

fn sample(casts: Vec<Cast>) -> Sample {

    Sample {
        epoch: 1,
        at: Instant::now(),
        unix_ms: crate::shared::time::unix_ms(),
        casts,
    }

}

fn ball(local: bool) -> BallTelemetryDto {

    BallTelemetryDto {
        ball_id: Some("ball".into()),
        target: Some(if local { "local" } else { "caster" }.into()),
        local_alive: true,
        local_target: local,
        real_ball: true,
        snapshot_consistent: true,
        observation_age_ms: Some(1.0),
        closing_speed: Some(500.0),
        timing_candidate: Some(true),
        block_cooldown_known: true,
        block_cooldown_active: false,
        block_input_active: Some(false),
        conservative_tti_ms: Some(100.0),
        preferred_lead_ms: Some(120.0),
        send_deadline_ms: Some(200.0),
        pass_generation: if local { 2 } else { 1 },
        ..Default::default()
    }

}

fn arm(detection: &mut Detection, state: &mut AssistState) {

    detection.apply(
        &sample(vec![cast(Some("Singularity"), Some(true), Some(true))]),
        &ball(false),
        &settings(SingularityResponse::AutoParry),
        state,
    );
    assert!(detection.release.is_some());

}

fn release(detection: &mut Detection, state: &mut AssistState) {

    detection.apply(
        &sample(vec![cast(Some(""), Some(false), Some(false))]),
        &ball(true),
        &settings(SingularityResponse::AutoParry),
        state,
    );

}

#[test]
fn empty_ability_while_orbit_remains_does_not_release() {

    let mut detection = Detection::default();
    let mut state = AssistState::default();
    arm(&mut detection, &mut state);
    for (orbit, locked) in [(true, true), (false, true), (true, false)] {

        detection.apply(
            &sample(vec![cast(Some(""), Some(orbit), Some(locked))]),
            &ball(true),
            &settings(SingularityResponse::AutoParry),
            &mut state,
        );
        assert!(!detection.parry(&ball(true), crate::shared::time::unix_ms()));

    }
    release(&mut detection, &mut state);
    assert!(detection.parry(&ball(true), crate::shared::time::unix_ms()));

}

#[test]
fn one_release_is_consumed_once_even_over_repeated_incoming_frames() {

    let mut detection = Detection::default();
    let mut state = AssistState::default();
    arm(&mut detection, &mut state);
    release(&mut detection, &mut state);
    assert!(detection.parry(&ball(true), crate::shared::time::unix_ms()));
    detection.consume();
    for _ in 0..100 {

        release(&mut detection, &mut state);
        assert!(!detection.parry(&ball(true), crate::shared::time::unix_ms()));

    }

}

#[test]
fn activation_unknown_activation_does_not_duplicate_warning() {

    let mut detection = Detection::default();
    let mut state = AssistState::default();
    let settings = settings(SingularityResponse::Sound);
    let active = sample(vec![cast(Some("Singularity"), Some(true), Some(true))]);
    assert!(detection.apply(&active, &ball(false), &settings, &mut state));
    assert!(!detection.apply(&sample(vec![cast(None, None, None)]), &ball(false), &settings, &mut state));
    assert!(!detection.apply(&sample(Vec::new()), &ball(false), &settings, &mut state));
    assert!(!detection.apply(&active, &ball(false), &settings, &mut state));
    detection.apply(&sample(vec![cast(Some(""), Some(false), Some(false))]), &ball(false), &settings, &mut state);
    assert!(detection.apply(&active, &ball(false), &settings, &mut state));

}

#[test]
fn flash_ends_at_300_ms_and_repeated_samples_do_not_extend_it() {

    let mut detection = Detection::default();
    let mut state = AssistState::default();
    let settings = settings(SingularityResponse::WhiteFlash);
    let active = sample(vec![cast(Some("Singularity"), Some(true), Some(true))]);
    assert!(detection.apply(&active, &ball(false), &settings, &mut state));
    let at = state.singularity_flash_at_ms.unwrap();
    for _ in 0..100 {
        assert!(!detection.apply(&active, &ball(false), &settings, &mut state));
    }
    assert_eq!(state.singularity_flash_at_ms, Some(at));
    let mut commands = Vec::new();
    crate::games::bladeball::assist::draw_flash(&mut commands, 1920.0, 1080.0, &state, &settings, at + 299);
    assert_eq!(commands.len(), 1);
    commands.clear();
    crate::games::bladeball::assist::draw_flash(&mut commands, 1920.0, 1080.0, &state, &settings, at + 300);
    assert!(commands.is_empty());

}

#[test]
fn dribble_marks_only_exact_active_string_and_clears_unknown_or_disabled() {

    let mut detection = Detection::default();
    let mut state = AssistState::default();
    let mut settings = settings(SingularityResponse::Sound);
    detection.apply(&sample(vec![cast(Some("Dribble"), None, None)]), &ball(false), &settings, &mut state);
    assert_eq!(state.dribblers.len(), 1);
    for ability in [Some(""), Some("Singularity"), None] {

        detection.apply(&sample(vec![cast(ability, None, None)]), &ball(false), &settings, &mut state);
        assert!(state.dribblers.is_empty());

    }
    settings.dribble_detection = false;
    detection.apply(&sample(vec![cast(Some("Dribble"), None, None)]), &ball(false), &settings, &mut state);
    assert!(state.dribblers.is_empty());

}

#[test]
fn no_orbit_wrong_target_or_multiple_casters_cannot_arm() {

    let settings = settings(SingularityResponse::AutoParry);
    let mut state = AssistState::default();
    let mut detection = Detection::default();
    detection.apply(
        &sample(vec![cast(Some("Singularity"), Some(false), Some(true))]),
        &ball(false),
        &settings,
        &mut state,
    );
    assert!(detection.release.is_none());
    let mut wrong = ball(false);
    wrong.target = Some("other".into());
    let active = cast(Some("Singularity"), Some(true), Some(true));
    detection.apply(&sample(vec![active.clone()]), &wrong, &settings, &mut state);
    assert!(detection.release.is_none());
    let mut other = active.clone();
    other.player.player_address = 5;
    detection.apply(&sample(vec![active, other]), &ball(false), &settings, &mut state);
    assert!(detection.release.is_none());

}

#[test]
fn unknown_ball_replacement_target_and_character_changes_cancel_release() {

    for case in 0..5 {

        let mut detection = Detection::default();
        let mut state = AssistState::default();
        arm(&mut detection, &mut state);
        let mut current = ball(true);
        let mut caster = cast(Some(""), Some(false), Some(false));
        match case {

            0 => caster.orbit = None,
            1 => current.ball_id = Some("other".into()),
            2 => {

                current.local_target = false;
                current.target = Some("other".into());

            }
            3 => caster.player.generation += 1,
            _ => caster.player.character_address += 1,

        }
        detection.apply(&sample(vec![caster]), &current, &settings(SingularityResponse::AutoParry), &mut state);
        assert!(detection.release.is_none());
        release(&mut detection, &mut state);
        assert!(!detection.parry(&ball(true), crate::shared::time::unix_ms()));

    }

}

#[test]
fn later_pass_cannot_use_previous_singularity_release() {

    let mut detection = Detection::default();
    let mut state = AssistState::default();
    arm(&mut detection, &mut state);
    release(&mut detection, &mut state);
    let mut next = ball(true);
    next.pass_generation += 1;
    detection.apply(
        &sample(vec![cast(Some(""), Some(false), Some(false))]),
        &next,
        &settings(SingularityResponse::AutoParry),
        &mut state,
    );
    assert!(detection.release.is_none());

}

#[test]
fn auto_parry_uses_physical_lead_instead_of_early_manual_cue() {

    let mut detection = Detection::default();
    let mut state = AssistState::default();
    arm(&mut detection, &mut state);
    release(&mut detection, &mut state);
    let mut early = ball(true);
    early.conservative_tti_ms = Some(180.0);
    assert!(!detection.parry(&early, crate::shared::time::unix_ms()));
    assert!(!detection.parry(&ball(true), detection.sampled_at_ms + 51));
    early.conservative_tti_ms = Some(100.0);
    early.block_cooldown_active = true;
    assert!(!detection.parry(&early, crate::shared::time::unix_ms()));

}

#[test]
fn focus_or_setting_cancellation_removes_flash_and_marks() {

    let mut detection = Detection::default();
    let mut state = AssistState::default();
    detection.apply(
        &sample(vec![cast(Some("Singularity"), Some(true), Some(true)), cast(Some("Dribble"), None, None)]),
        &ball(false),
        &settings(SingularityResponse::WhiteFlash),
        &mut state,
    );
    detection.clear(&mut state);
    assert!(state.dribblers.is_empty());
    assert!(state.singularity_flash_at_ms.is_none());
    assert!(detection.release.is_none());

}

#[test]
fn legacy_settings_disable_new_detection_and_response_roundtrips() {

    let legacy: AssistSettings = serde_json::from_str("{\"cue_mode\":\"off\"}").unwrap();
    assert!(!legacy.singularity_detection && !legacy.dribble_detection);
    assert_eq!(legacy.singularity_response, SingularityResponse::Sound);
    for response in [
        SingularityResponse::Sound,
        SingularityResponse::WhiteFlash,
        SingularityResponse::AutoParry,
    ] {

        let value = settings(response);
        assert_eq!(serde_json::from_str::<AssistSettings>(&serde_json::to_string(&value).unwrap()).unwrap(), value);

    }
    assert!(serde_json::from_str::<AssistSettings>("{\"singularity_response\":\"always\"}").is_err());

}

#[test]
fn cached_signal_reads_do_not_enumerate_children_or_rediscover_each_tick() {

    let memory = Memory::default();
    let (mut player, scope) = memory.fixture();
    let mut cache = Cache::default();
    for _ in 0..100 {

        player.updated_at_ms = crate::shared::time::unix_ms();
        assert_eq!(cache.read(&memory, &player, scope).ability.as_deref(), Some("Dribble"));

    }
    let reads = memory.reads.lock();
    assert!(reads.len() < 5500, "{} reads", reads.len());
    assert!(reads.iter().filter(|(address, _)| *address == 0x7008).count() <= 205);
    assert!(!reads.iter().any(|(address, _)| *address == 0x1000 + crate::offsets::instance::children_start()));

}

#[test]
fn missing_or_malformed_catalog_retries_are_bounded() {

    let memory = Memory::default();
    let (mut player, scope) = memory.fixture();
    memory.pointer(0x7008, 0);
    let mut cache = Cache::default();
    for _ in 0..100 {

        player.updated_at_ms = crate::shared::time::unix_ms();
        let cast = cache.read(&memory, &player, scope);
        assert!(cast.ability.is_none() && !cast.ability_missing && cast.orbit.is_none());

    }
    assert_eq!(memory.reads.lock().iter().filter(|(address, _)| *address == 0x1038).count(), 1);

}

#[test]
fn incomplete_catalog_is_unknown_and_removed_keys_are_verified_absent() {

    let memory = Memory::default();
    let (player, scope) = memory.fixture();
    let mut cache = Cache::default();
    assert_eq!(cache.read(&memory, &player, scope).ability.as_deref(), Some("Dribble"));
    *memory.fail.lock() = Some(0x8000 + 0x58);
    let unknown = cache.read(&memory, &player, scope);
    assert!(unknown.ability.is_none() && !unknown.ability_missing && unknown.orbit.is_none());
    *memory.fail.lock() = None;
    cache.retry = None;
    memory.pointer(0x8000, 0);
    memory.pointer(0x8000 + 0x58, 0);
    let removed = cache.read(&memory, &player, scope);
    assert!(removed.ability.is_none() && removed.ability_missing);
    assert_eq!(removed.orbit, Some(false));

}

#[test]
fn changed_types_detached_models_and_disabled_singularity_do_not_supply_release_evidence() {

    let memory = Memory::default();
    let (player, mut scope) = memory.fixture();
    let mut cache = Cache::default();
    cache.read(&memory, &player, scope);
    memory.pointer(0x8000 + 0x58 + 0x10, 0xe000);
    assert!(cache.read(&memory, &player, scope).orbit.is_none());
    scope.singularity = false;
    memory.reads.lock().clear();
    let cast = cache.read(&memory, &player, scope);
    assert_eq!(cast.ability.as_deref(), Some("Dribble"));
    assert!(cast.orbit.is_none() && cast.locked.is_none());
    assert!(!memory.reads.lock().iter().any(|(address, _)| *address == 0x8000 + 0x58 + 0x18));
    memory.pointer(0x1000 + crate::offsets::instance::parent(), 0);
    assert!(cache.read(&memory, &player, scope).ability.is_none());

}

#[test]
fn disabled_signal_worker_never_reads_and_over_bound_rosters_are_rejected() {

    let memory = Memory::default();
    let mut worker = SignalWorker::start(Box::new(memory.clone())).unwrap();
    let mut detection = Detection::default();
    let mut state = AssistState::default();
    for _ in 0..100 {
        detection.observe(
            Some(&mut worker),
            (1, 10),
            30,
            20,
            Arc::from([]),
            &ball(false),
            &AssistSettings::default(),
            &mut state,
            Instant::now(),
        );
    }
    let (_, scope) = memory.fixture();
    memory.reads.lock().clear();
    assert!(worker.request(scope, Arc::from(vec![PlayerSnapshot::default(); 65]), Instant::now()).is_none());
    assert!(worker.mailbox.0.lock().pending.is_none());
    assert!(memory.reads.lock().is_empty());

}

struct InputCounter(Arc<Mutex<usize>>);

impl crate::services::input::output::InputSink for InputCounter {
    fn send_input(
        &mut self,
        _request: crate::services::input::output::InputRequest,
    ) -> Result<crate::services::input::output::InputDispatchReceipt, String> {

        *self.0.lock() += 1;
        Err("unexpected input".into())

    }
}

#[test]
fn revoked_guard_cancels_singularity_without_reading_or_inserting_input() {

    let mut detection = Detection::default();
    let mut state = AssistState::default();
    arm(&mut detection, &mut state);
    release(&mut detection, &mut state);
    let calls = Arc::new(Mutex::new(0));
    let memory = Memory::default();
    let mut service = crate::games::bladeball::assist::AssistService {
        active: true,
        detection,
        state,
        input: Some(Box::new(InputCounter(Arc::clone(&calls)))),
        ..Default::default()
    };
    let guard: Arc<dyn Fn() -> bool + Send + Sync> = Arc::new(|| false);
    assert!(service.dispatch_parry(&memory, 0x46, &ball(true), Some(&guard), &|| true).unwrap().is_none());
    assert_eq!(*calls.lock(), 0);
    assert!(memory.reads.lock().is_empty());
    assert!(!service.singularity_parry(&ball(true)));

}
