use super::*;
use crate::games::bladeball::combat::{action_ledger::ActionLedger, rally::RallyTracker, CombatOwner};
use crate::settings::{AppSettings, AssistCueMode, FeatureMode, SettingsPatch};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

fn ball(tti: f32, cooldown: f32) -> BallTelemetryDto {

    BallTelemetryDto {
        ball_id: Some("0000000000000064".into()),
        local_player: Some("local".into()),
        target: Some("local".into()),
        real_ball: true,
        local_target: true,
        local_alive: true,
        snapshot_consistent: true,
        pass_phase: "tracking".into(),
        pass_generation: 1,
        conservative_tti_ms: Some(tti),
        send_deadline_ms: Some(120.0),
        required_lead_ms: Some(70.0),
        observation_age_ms: Some(5.0),
        closing_speed: Some(600.0),
        timing_candidate: Some(true),
        block_cooldown_known: true,
        block_cooldown_active: cooldown > 0.0,
        block_cooldown_remaining_ms: Some(cooldown),
        block_input_active: Some(false),
        cooldown_rescue_key: Some(0x52),
        ..Default::default()
    }

}

#[test]
fn distant_fast_ball_uses_contact_time_and_measured_cooldown() {

    let mut incoming = ball(170.0, 160.0);
    incoming.distance = Some(102.0);
    let settings = AssistSettings::default();
    assert_eq!(
        decision(&incoming, &settings, Some(true), 1000.0 / 480.0).1,
        Some(0x52)
    );
    incoming.block_cooldown_remaining_ms = Some(50.0);
    assert_eq!(
        decision(&incoming, &settings, Some(true), 1000.0 / 480.0).1,
        None
    );
    incoming.conservative_tti_ms = Some(500.0);
    incoming.block_cooldown_remaining_ms = Some(600.0);
    assert_eq!(
        decision(&incoming, &settings, Some(true), 1000.0 / 480.0).1,
        None
    );
    let late = AssistSettings { rescue_lead_ms: 0, ..settings };
    incoming.conservative_tti_ms = Some(72.0);
    assert_eq!(
        decision(&incoming, &late, Some(true), 1000.0 / 480.0).1,
        Some(0x52)
    );
    assert_eq!(decision(&incoming, &late, Some(true), 0.0).0, Cue::Unknown);
    assert_eq!(decision(&incoming, &late, Some(true), f32::NAN).1, None);
    let mut service = AssistService { refresh_hz: 480.0, ..Default::default() };
    service.state.hard_lead_ms = Some(70.0);
    assert_eq!(service.hard_margin(), Some(70.0 + 1000.0 / 480.0));
    service.refresh_hz = 240.0;
    assert_eq!(service.hard_margin(), Some(70.0 + 1000.0 / 240.0));

}

#[test]
fn manual_returns_advance_only_after_a_verified_departure() {

    use crate::shared::math::Vec3;
    let mut watch = PassWatch::default();
    let mut incoming = ball(100.0, 160.0);
    assert_eq!(watch.observe((1, 10), &incoming), 1);
    for _ in 0..100 {
        assert_eq!(watch.observe((1, 10), &incoming), 1);
    }
    assert_eq!(watch.observe((1, 10), &Default::default()), 1);
    incoming.local_target = false;
    incoming.target = Some("other".into());
    incoming.observation_age_ms = Some(51.0);
    assert_eq!(watch.observe((1, 10), &incoming), 1);
    incoming.local_target = true;
    incoming.target = Some("local".into());
    incoming.observation_age_ms = Some(5.0);
    assert_eq!(watch.observe((1, 10), &incoming), 1);
    incoming.local_target = false;
    incoming.target = Some("other".into());
    assert_eq!(watch.observe((1, 10), &incoming), 1);
    incoming.local_target = true;
    incoming.target = Some("local".into());
    incoming.predictive_return = true;
    assert_eq!(watch.observe((1, 10), &incoming), 1);
    incoming.predictive_return = false;
    assert_eq!(watch.observe((1, 10), &incoming), 2);
    assert_eq!(watch.observe((1, 10), &incoming), 2);
    incoming.relative_position = Some(Vec3 { x: 60.0, y: 0.0, z: 0.0 });
    incoming.reported_velocity_valid = true;
    incoming.velocity = Some(Vec3 { x: 600.0, y: 0.0, z: 0.0 });
    incoming.observed_ball_velocity = incoming.velocity;
    assert_eq!(watch.observe((1, 10), &incoming), 2);
    incoming.velocity.as_mut().unwrap().x = -600.0;
    incoming.observed_ball_velocity = incoming.velocity;
    assert_eq!(watch.observe((1, 10), &incoming), 3);
    assert_eq!(watch.observe((1, 11), &incoming), 4);
    incoming.ball_id = Some("replacement".into());
    assert_eq!(watch.observe((1, 11), &incoming), 5);

}

#[test]
fn receipts_survive_missing_data_without_suppressing_manual_parry_cues() {

    let now = Instant::now();
    let io = Hotbar::default();
    let mut sample = HotbarCache::default().sample(&io, (1, 10), now).unwrap();
    sample.progressing = true;
    sample.ready_at = Some(now + Duration::from_millis(160));
    let mailbox = Arc::new(ReaderMailbox::default());
    mailbox.state.lock().result = Some((sample.clone(), 0));
    let mut service = AssistService {
        reader: Some(HotbarWorker { mailbox: mailbox.clone(), thread: None, scope: Some((1, 10)) }),
        refresh_hz: 480.0,
        ..Default::default()
    };
    let settings = AssistSettings::default();
    let mut incoming = ball(100.0, 160.0);
    assert_eq!(
        service.observe((1, 10), &mut incoming, &settings, Some(1), now),
        Some(0x52)
    );
    for result in ["submitted", "unknown"] {

        service.state.rescue_result = result.into();
        let mut missing = BallTelemetryDto { local_alive: true, ..Default::default() };
        assert_eq!(
            service.observe((1, 10), &mut missing, &settings, None, now),
            None
        );
        assert_eq!(
            service.observe((1, 10), &mut incoming, &settings, Some(42), now),
            None
        );
        assert_eq!(service.state.rescue_result, result);

    }
    service.state.rescue_result = "not_inserted".into();
    service.zero_failures = 2;
    assert_eq!(
        service.observe((1, 10), &mut incoming, &settings, Some(43), now),
        None
    );
    service.state.rescue_result = "submitted".into();
    sample.block_value = block_ready;
    sample.progressing = false;
    sample.ready_at = None;
    mailbox.state.lock().result = Some((sample, 0));
    service.observe((1, 10), &mut incoming, &settings, Some(43), now);
    assert_eq!(service.state.status, Cue::Parry);
    assert_eq!(service.sounds & 2, 2);
    incoming.pass_generation += 1;
    service.observe((1, 10), &mut incoming, &settings, Some(44), now);
    assert!(service.state.rescue_result.is_empty());
    assert_eq!(service.zero_failures, 0);

}

#[test]
fn enabling_sound_mid_window_does_not_replay_the_elapsed_cue() {

    let now = Instant::now();
    let io = Hotbar::default();
    io.block.set(block_ready);
    let sample = HotbarCache::default().sample(&io, (1, 10), now).unwrap();
    let reader = Arc::new(ReaderMailbox::default());
    reader.state.lock().result = Some((sample, 0));
    let audio = Arc::new(AudioMailbox::default());
    let mut service = AssistService {
        reader: Some(HotbarWorker { mailbox: reader, thread: None, scope: Some((1, 10)) }),
        audio: Some(AudioWorker { mailbox: audio.clone(), thread: None }),
        refresh_hz: 480.0,
        threat: Some(((1, 10), "0000000000000064".into(), 1)),
        cue_mode: Some(AssistCueMode::Off),
        ..Default::default()
    };
    let settings = AssistSettings { cue_mode: AssistCueMode::Sound, ..Default::default() };
    service.observe((1, 10), &mut ball(100.0, 0.0), &settings, Some(1), now);
    assert_eq!(service.state.status, Cue::Parry);
    assert_eq!(service.sounds & 3, 3);
    assert!(audio.state.lock().pending.is_none());
    service.sound(Cue::Parry, &settings, 2.0);
    assert!(audio.state.lock().pending.is_none());

}

#[test]
fn checked_key_pulse_cancels_without_authorizing_or_inserting_input() {

    let mut input = output::WindowsInput::default();
    let result = input
        .send_checked(
            InputRequest::KeyPulse {
                key: output::PhysicalKey { scan_code: 19, extended: false },
                target_hwnd: 0,
            },
            &|| false,
        )
        .unwrap();
    assert!(result.is_none());

}

#[test]
fn unavailable_ability_unknown_cooldown_and_manual_input_fail_closed() {

    let mut incoming = ball(100.0, 180.0);
    let settings = AssistSettings::default();
    assert_eq!(decision(&incoming, &settings, Some(false), 2.0).1, None);
    assert_eq!(decision(&incoming, &settings, None, 2.0).0, Cue::Unknown);
    incoming.cooldown_rescue_key = None;
    assert_eq!(
        decision(&incoming, &settings, Some(true), 2.0).0,
        Cue::Unknown
    );
    incoming.cooldown_rescue_key = Some(0x52);
    incoming.block_cooldown_remaining_ms = None;
    assert_eq!(
        decision(&incoming, &settings, Some(true), 2.0).0,
        Cue::Unknown
    );
    incoming.block_cooldown_known = false;
    assert_eq!(decision(&incoming, &settings, Some(true), 2.0).1, None);
    incoming = ball(100.0, 0.0);
    assert_eq!(decision(&incoming, &settings, None, 2.0).0, Cue::Unknown);
    assert!(!input_clear(0x52, 0x46, true));
    assert!(!input_clear(0x46, 0x46, false));
    assert!(input_clear(0x52, 0x46, false));
    incoming = ball(100.0, 180.0);
    incoming.block_input_active = Some(true);
    assert_eq!(decision(&incoming, &settings, Some(true), 2.0).1, None);

}

#[test]
fn target_curve_stale_and_inconsistent_samples_never_offer_input() {

    for invalid in 0..8 {

        let mut incoming = ball(100.0, 180.0);
        match invalid {

            0 => {

                incoming.local_target = false;
                incoming.target = Some("other".into());

            }
            1 => incoming.predictive_return = true,
            2 => incoming.observation_age_ms = Some(51.0),
            3 => incoming.curve_rejected = true,
            4 => incoming.curve_hold = Some(true),
            5 => incoming.physical_turn_hold = Some(true),
            6 => incoming.snapshot_consistent = false,
            _ => incoming.closing_speed = Some(-600.0),

        }
        let (cue, input, _) = decision(&incoming, &AssistSettings::default(), Some(true), 2.0);
        assert_eq!(input, None, "case {invalid}");
        assert_ne!(cue, Cue::Parry, "case {invalid}");
        if invalid == 0 {
            assert_eq!(cue, Cue::Idle);
        }

    }

}

#[test]
fn cue_window_and_sound_edges_do_not_replay_on_mode_changes() {

    let settings = AssistSettings::default();
    for (tti, cue) in [
        (1100.0, Cue::Idle),
        (900.0, Cue::Wait),
        (360.0, Cue::Prepare),
        (120.0, Cue::Parry),
    ] {
        assert_eq!(decision(&ball(tti, 0.0), &settings, Some(true), 2.0).0, cue);
    }
    assert_eq!(
        decision(&ball(120.0, 160.0), &settings, Some(true), 2.0).0,
        Cue::Cooldown
    );
    let mut service = AssistService::default();
    let muted = AssistSettings { cue_mode: AssistCueMode::Off, ..settings.clone() };
    service.sound(Cue::Prepare, &muted, 2.0);
    service.sound(Cue::Prepare, &settings, 2.0);
    service.sound(Cue::Parry, &settings, 2.0);
    service.sound(Cue::Parry, &settings, 2.0);
    service.sound(Cue::Ability, &settings, 2.0);
    assert_eq!(service.sounds, 7);
    service.cancel();
    assert_eq!(service.sounds, 7);
    service.reset();
    assert_eq!(service.sounds, 0);
    let prepare = wav(Cue::Prepare, 30);
    assert_eq!(&prepare[..4], b"RIFF");
    assert_eq!(&prepare[8..12], b"WAVE");
    assert_ne!(prepare, wav(Cue::Parry, 30));
    assert_ne!(prepare, wav(Cue::Ability, 30));
    assert!(wav(Cue::Parry, 0)[44..].iter().all(|byte| *byte == 0));

}

struct Hotbar {
    lists: HashMap<usize, Vec<(usize, String, String)>>,
    parents: RefCell<HashMap<usize, usize>>,
    block: Cell<f32>,
    reads: Cell<usize>,
    present: Cell<bool>,
    identity_epoch: Cell<usize>,
    visible: Cell<bool>,
}

impl Default for Hotbar {
    fn default() -> Self {

        let child = |id, name: &str, class: &str| (id, name.into(), class.into());
        Self {
            lists: HashMap::from([
                (1, vec![child(2, "PlayerGui", "PlayerGui")]),
                (2, vec![child(3, "Hotbar", "ScreenGui")]),
                (3, vec![child(4, "Block", "Frame"), child(5, "Ability", "Frame")]),
                (4, vec![child(6, "Gradient", "UIGradient")]),
                (5, vec![
                        child(7, "Gradient", "UIGradient"),
                        child(8, "HotkeyFrame", "Frame"),
                    ]),
                (8, vec![child(9, "Q", "TextLabel")]),
            ]),
            parents: RefCell::new(HashMap::from([(2, 1), (3, 2), (4, 3), (5, 3), (6, 4), (7, 5), (8, 5), (9, 8)])),
            block: Cell::new(-0.5),
            reads: Cell::new(0),
            present: Cell::new(true),
            identity_epoch: Cell::new(0),
            visible: Cell::new(true),
        }

    }
}

impl HotbarIo for Hotbar {
    fn identity(&self, address: usize) -> Option<(usize, usize)> {

        self.parents
            .borrow()
            .contains_key(&address)
            .then_some((address + 100, address + 200 + self.identity_epoch.get()))

    }

    fn visible(&self, address: usize) -> Option<bool> {

        matches!(address, 4 | 5).then_some(self.visible.get())

    }

    fn children(&self, address: usize) -> Option<Vec<(usize, String, String)>> {

        self.reads.set(self.reads.get() + 1);
        if !self.present.get() {
            return Some(Vec::new());
        }
        self.lists.get(&address).cloned()

    }

    fn parent(&self, address: usize) -> Option<usize> {

        self.parents.borrow().get(&address).copied()

    }

    fn gradient(&self, address: usize) -> Option<f32> {

        match address {

            6 => Some(self.block.get()),
            7 => Some(0.8),
            _ => None,

        }

    }

    fn text(&self, address: usize) -> Option<String> {

        (address == 9).then(|| "R".into())

    }
}

#[test]
fn hotbar_discovery_is_bounded_and_cached_ticks_never_enumerate() {

    let io = Hotbar::default();
    let mut cache = HotbarCache::default();
    let now = Instant::now();
    let sample = cache.sample(&io, (1, 10), now).unwrap();
    assert_eq!(sample.remaining(now), None);
    assert_eq!(sample.key, Some(0x52));
    assert_eq!(io.reads.get(), 6);
    for millis in 1..100 {
        cache.sample(&io, (1, 10), now + Duration::from_millis(millis));
    }
    assert_eq!(io.reads.get(), 6);
    io.parents.borrow_mut().insert(9, 99);
    assert!(
        cache
            .sample(&io, (1, 10), now + Duration::from_millis(100))
            .is_none()
    );
    assert_eq!(io.reads.get(), 12);
    for millis in 101..350 {
        cache.sample(&io, (1, 10), now + Duration::from_millis(millis));
    }
    assert_eq!(io.reads.get(), 12);
    io.parents.borrow_mut().insert(9, 8);
    assert!(
        cache
            .sample(&io, (1, 10), now + Duration::from_millis(350))
            .is_some()
    );
    assert_eq!(io.reads.get(), 18);
    io.identity_epoch.set(1);
    let replaced = cache.sample(&io, (1, 10), now + Duration::from_millis(351)).unwrap();
    assert_eq!(replaced.remaining(now + Duration::from_millis(351)), None);
    assert_eq!(io.reads.get(), 24);
    io.visible.set(false);
    assert!(
        cache
            .sample(&io, (1, 10), now + Duration::from_millis(352))
            .is_none()
    );
    assert!(!replaced.revalidate(&io, now + Duration::from_millis(352)));
    assert_eq!(io.reads.get(), 24);
    io.visible.set(true);
    io.present.set(false);
    let mut missing = HotbarCache::default();
    for millis in 0..250 {
        assert!(
            missing
                .sample(&io, (1, 11), now + Duration::from_millis(millis))
                .is_none()
        );
    }
    assert_eq!(io.reads.get(), 25);

}

#[test]
fn static_cooldown_is_unknown_and_respawn_discards_estimates() {

    let io = Hotbar::default();
    let now = Instant::now();
    let mut cache = HotbarCache::default();
    for millis in [0, 10, 20, 30, 40, 50, 60] {

        io.block.set(-0.5 + millis as f32 / 100.0);
        cache.sample(&io, (1, 10), now + Duration::from_millis(millis));

    }
    let sample = cache.sample(&io, (1, 10), now + Duration::from_millis(61)).unwrap();
    assert!(
        sample
            .remaining(now + Duration::from_millis(61))
            .is_some_and(|remaining| remaining > 0.0)
    );
    assert!(!sample.revalidate(&io, now + Duration::from_millis(112)));
    let stopped = cache.sample(&io, (1, 10), now + Duration::from_millis(115)).unwrap();
    assert_eq!(stopped.remaining(now + Duration::from_millis(115)), None);
    let respawn = cache.sample(&io, (1, 11), now + Duration::from_millis(116)).unwrap();
    assert_eq!(respawn.remaining(now + Duration::from_millis(116)), None);
    io.block.set(0.4);
    let ready = cache.sample(&io, (1, 11), now + Duration::from_millis(117)).unwrap();
    assert_eq!(ready.remaining(now + Duration::from_millis(117)), Some(0.0));

}

struct ReadCounter(Arc<std::sync::atomic::AtomicUsize>);

impl ProcessIo for ReadCounter {
    fn read_bytes(&self, _address: usize, _buffer: &mut [u8]) -> Result<(), crate::process::ProcessError> {

        self.0.fetch_add(1, Ordering::Relaxed);
        Err(crate::process::ProcessError::NotFound)

    }
}

struct InputCounter(Arc<std::sync::atomic::AtomicUsize>);

impl InputSink for InputCounter {
    fn send_input(&mut self, _request: InputRequest) -> Result<InputDispatchReceipt, String> {

        self.0.fetch_add(1, Ordering::Relaxed);
        Err("unexpected input".into())

    }
}

impl crate::services::input::InputSink for InputCounter {
    fn send_input(
        &mut self,
        _request: crate::services::input::InputRequest,
    ) -> Result<crate::services::input::InputDispatchReceipt, String> {

        self.0.fetch_add(1, Ordering::Relaxed);
        Err("unexpected automatic input".into())

    }
}

#[test]
fn disabled_assist_worker_never_reads_memory() {

    let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut worker = HotbarWorker::start(Box::new(ReadCounter(reads.clone()))).unwrap();
    worker.cancel();
    drop(worker);
    assert_eq!(reads.load(Ordering::Relaxed), 0);

}

#[test]
fn detection_without_parry_never_requests_hotbar() {

    use crate::settings::SingularityResponse;

    for (singularity, dribble, response) in [
        (false, true, SingularityResponse::AutoParry),
        (true, false, SingularityResponse::Sound),
        (true, true, SingularityResponse::WhiteFlash),
    ] {

        let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let reader = HotbarWorker::start(Box::new(ReadCounter(reads.clone()))).unwrap();
        let mut service = AssistService {
            reader: Some(reader),
            refresh_hz: 480.0,
            ..Default::default()
        };
        let settings = AssistSettings {
            cooldown_protection: false,
            cue_mode: AssistCueMode::Off,
            singularity_detection: singularity,
            dribble_detection: dribble,
            singularity_response: response,
            ..Default::default()
        };
        let now = Instant::now();
        let mut requests = 0;
        for tick in 0..1_000 {

            service.observe((1, 10), &mut ball(100.0, 0.0), &settings, Some(1), now + Duration::from_millis(tick));
            requests += usize::from(service.reader.as_ref().unwrap().scope.is_some());

        }
        drop(service.reader.take());
        assert!(service.active);
        assert!(service.sample.is_none());
        assert_eq!(requests, 0, "hotbar requests with {settings:?}");
        assert_eq!(reads.load(Ordering::Relaxed), 0);

    }

}

#[test]
fn cue_cooldown_and_singularity_parry_keep_hotbar_validation() {

    use crate::settings::SingularityResponse;

    let now = Instant::now();
    for (cue, cooldown, singularity, response) in [
        (AssistCueMode::Sound, false, false, SingularityResponse::Sound),
        (AssistCueMode::Off, true, false, SingularityResponse::Sound),
        (AssistCueMode::Off, false, true, SingularityResponse::AutoParry),
    ] {

        let io = Hotbar::default();
        io.block.set(block_ready);
        let sample = HotbarCache::default().sample(&io, (1, 10), now).unwrap();
        let mailbox = Arc::new(ReaderMailbox::default());
        mailbox.state.lock().result = Some((sample, 0));
        let mut service = AssistService {
            reader: Some(HotbarWorker { mailbox, thread: None, scope: Some((1, 10)) }),
            refresh_hz: 480.0,
            ..Default::default()
        };
        let settings = AssistSettings {
            cooldown_protection: cooldown,
            cue_mode: cue,
            singularity_detection: singularity,
            singularity_response: response,
            ..Default::default()
        };
        service.observe((1, 10), &mut ball(100.0, 0.0), &settings, Some(1), now);
        assert!(service.active);
        assert!(service.sample.is_some(), "missing hotbar validation with {settings:?}");
        assert_eq!(service.reader.as_ref().unwrap().scope, Some((1, 10)));

    }

}

#[test]
fn disabling_hotbar_features_discards_an_outstanding_sample() {

    let now = Instant::now();
    let io = Hotbar::default();
    let sample = HotbarCache::default().sample(&io, (1, 10), now).unwrap();
    let mailbox = Arc::new(ReaderMailbox::default());
    mailbox.state.lock().result = Some((sample, 0));
    let mut service = AssistService {
        reader: Some(HotbarWorker { mailbox: mailbox.clone(), thread: None, scope: Some((1, 10)) }),
        refresh_hz: 480.0,
        ..Default::default()
    };
    service.observe((1, 10), &mut ball(100.0, 0.0), &AssistSettings::default(), Some(1), now);
    assert!(service.sample.is_some());
    let settings = AssistSettings {
        cooldown_protection: false,
        cue_mode: AssistCueMode::Off,
        singularity_detection: false,
        dribble_detection: true,
        ..Default::default()
    };
    for tick in 1..100 {
        service.observe((1, 10), &mut ball(100.0, 0.0), &settings, Some(1), now + Duration::from_millis(tick));
    }
    assert!(service.active);
    assert!(service.sample.is_none());
    assert_eq!(service.reader.as_ref().unwrap().scope, None);
    assert!(mailbox.state.lock().result.is_none());

}

#[test]
fn revoked_settings_cancel_before_input_insertion() {

    let io = Hotbar::default();
    let now = Instant::now();
    let mut cache = HotbarCache::default();
    let mut sample = cache.sample(&io, (1, 10), now).unwrap();
    sample.progressing = true;
    sample.ready_at = Some(now + Duration::from_millis(160));
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let process = ReadCounter(reads.clone());
    let mut service = AssistService {
        sample: Some(sample),
        input: Some(Box::new(InputCounter(calls.clone()))),
        refresh_hz: 480.0,
        state: AssistState {
            tti_ms: Some(100.0),
            deadline_ms: Some(120.0),
            hard_lead_ms: Some(70.0),
            updated_at_ms: crate::shared::time::unix_ms(),
            ..Default::default()
        },
        ..Default::default()
    };
    let guard: Arc<dyn Fn() -> bool + Send + Sync> = Arc::new(|| false);
    assert!(
        service
            .dispatch(&process, 0x52, 0x46, Some(&guard), &|| true, now)
            .unwrap()
            .is_none()
    );
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    assert_eq!(reads.load(Ordering::Relaxed), 0);

}

#[test]
fn replacement_target_and_outbound_motion_fail_dispatch_validation() {

    let previous = ball(100.0, 180.0);
    let mut current = super::super::auto_parry::BallState {
        address: 100,
        name: "ball".into(),
        target: "local".into(),
        from: None,
        position: crate::shared::math::Vec3 { x: 60.0, y: 0.0, z: 0.0 },
        reported_velocity: crate::shared::math::Vec3 { x: -600.0, y: 0.0, z: 0.0 },
        reported_velocity_valid: true,
        command_velocity: None,
        radius: 1.5,
        snapshot_consistent: true,
    };
    assert!(same_threat(&previous, &current, Default::default()));
    current.address = 101;
    assert!(!same_threat(&previous, &current, Default::default()));
    current.address = 100;
    current.target = "other".into();
    assert!(!same_threat(&previous, &current, Default::default()));
    current.target = "local".into();
    current.reported_velocity.x = 600.0;
    assert!(!same_threat(&previous, &current, Default::default()));
    current.reported_velocity.x = -600.0;
    current.snapshot_consistent = false;
    assert!(!same_threat(&previous, &current, Default::default()));

}

#[test]
fn observation_produces_timing_in_both_modes_without_auto_parry_intent() {

    use crate::games::bladeball::auto_parry::{FeatureActivity, PassPhase, tests::generation};
    use crate::shared::math::Vec3;
    let now = Instant::now();
    for external2_mode in [false, true] {

        let (process, mut engine) = generation::return_fixture(now, 100.0, 1, 1.0);
        engine.motion.reset();
        engine.pass_phase = PassPhase::Tracking;
        engine.fired_generation = None;
        engine.contact_armed = true;
        let activity = FeatureActivity {
            assist: true,
            cue_advance_ms: 100,
            external2_mode,
            ..Default::default()
        };
        let mut observed = false;
        for frame in 0..8 {

            let at = now + Duration::from_millis(frame * 10);
            let cached = engine.cache.ball.as_mut().unwrap();
            cached.validated_at = at;
            cached.target_resolved_at = at;
            cached.linear_velocity_scanned_at = at;
            engine.cache.player.as_mut().unwrap().validated_at = at;
            process.set(0x8000 + offsets::primitive::position(), Vec3 { x: 100.0 - frame as f32, y: 0.0, z: 0.0 });
            let telemetry = engine
                .evaluate(
                    &process,
                    0x1000,
                    0x2000,
                    Some(15.0),
                    Some(60.0),
                    &crate::settings::AutoParrySettings::default(),
                    activity,
                    2.0,
                    at,
                )
                .unwrap();
            assert!(!engine.has_intent());
            assert!(!telemetry.would_fire);
            observed |= telemetry.conservative_tti_ms.is_some()
                && telemetry.send_deadline_ms.is_some()
                && telemetry.timing_candidate == Some(true);

        }
        assert!(
            observed,
            "mode {external2_mode} did not publish usable timing"
        );

    }

}

#[test]
fn assist_blocks_parry_spam_and_camera_even_with_stale_automatic_settings() {

    use crate::games::bladeball::auto_parry::tests::generation;
    use crate::games::bladeball::combat::{CombatActivity, CombatEngine, CombatGuards};
    use crate::settings::CombatLogicMode;
    let now = Instant::now();
    for mode in [CombatLogicMode::Modern, CombatLogicMode::External2] {
        for assist in [false, true] {

            let (process, observation) = generation::return_fixture(now, 20.0, 1, 1.0);
            let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let mut engine = CombatEngine::with_input(Box::new(InputCounter(calls.clone())), observation, now);
            let mut settings = AppSettings { combat_logic_mode: mode, ..Default::default() };
            settings.assist.binding.enabled = true;
            settings.auto_parry.enabled = true;
            settings.auto_parry.auto_curve_enabled = true;
            settings.auto_spam.enabled = true;
            settings.manual_spam.enabled = true;
            settings.triggerbot.enabled = true;
            settings.ability_triggerbot.enabled = true;
            let update = engine
                .update(
                    &process,
                    0x1000,
                    0x2000,
                    Some(15.0),
                    Some(60.0),
                    &settings,
                    CombatActivity {
                        assist,
                        auto_parry: true,
                        auto_curve: true,
                        humanizer: true,
                        auto_spam: true,
                        manual_spam: true,
                        triggerbot: true,
                        ability_triggerbot: true,
                    },
                    CombatGuards::default(),
                    &Default::default(),
                    Some(10.0),
                    true,
                    2.0,
                    now,
                )
                .unwrap();
            assert_eq!(calls.load(Ordering::Relaxed), 0);
            assert_eq!(update.combat.owner, CombatOwner::None);
            assert!(!update.combat.auto_parry_armed);
            assert_eq!(
                update.combat.activity,
                CombatActivity {
                    assist,
                    ..Default::default()
                }
            );
            assert!(!update.ball.would_fire);

        }
    }

}

#[test]
fn cue_advance_is_bounded_by_shared_hard_and_acceptance_leads() {

    let envelope = timing::evaluate(timing::TimingContext {
        hard_lead: 0.070,
        closing_speed: 600.0,
        physical_speed: 600.0,
        acceleration: 0.0,
        observation_age_ms: 5.0,
        replication_interval_ms: 16.0,
        confidence: 1.0,
        derived_speed: 600.0,
        command_speed: 600.0,
        lag_ball: false,
        clash: false,
        geometry_radius: 6.0,
        ping_ms: Some(15.0),
        humanizer_active: false,
        humanizer_offset_studs: 0.0,
        proximity_lead: 0.0,
    });
    for advance in [0, 100, 200] {

        let deadline = cue_deadline(envelope, advance);
        assert!(deadline >= envelope.hard_lead && deadline <= envelope.acceptance_lead);

    }
    assert_eq!(cue_deadline(envelope, 200), envelope.acceptance_lead);

}

#[test]
fn stale_motion_cancels_pending_sound_without_replaying_consumed_edges() {

    let mailbox = Arc::new(AudioMailbox::default());
    let mut service = AssistService {
        audio: Some(AudioWorker { mailbox: mailbox.clone(), thread: None }),
        refresh_hz: 480.0,
        threat: Some(((1, 10), "0000000000000064".into(), 1)),
        ..Default::default()
    };
    let settings = AssistSettings::default();
    service.sound(Cue::Parry, &settings, 2.0);
    assert!(mailbox.state.lock().pending.is_some());
    let mut stale = ball(100.0, 0.0);
    stale.observation_age_ms = Some(51.0);
    service.observe((1, 10), &mut stale, &settings, Some(1), Instant::now());
    assert_eq!(service.state.status, Cue::Unknown);
    assert!(mailbox.state.lock().pending.is_none());
    assert!(mailbox.state.lock().cancel);
    service.sound(Cue::Prepare, &settings, 2.0);
    service.sound(Cue::Parry, &settings, 2.0);
    assert!(mailbox.state.lock().pending.is_none());

}

#[test]
fn ledger_deduplicates_complete_partial_and_unknown_submissions() {

    let now = Instant::now();
    let rally = RallyTracker::default().observe(&ball(100.0, 180.0), now);
    let receipt = output::KeyPulseReceipt {
        sequence: 1,
        complete: true,
        key: output::PhysicalKey { scan_code: 19, extended: false },
        target_hwnd: 123,
    };
    for result in [
        Ok(Some(receipt)),
        Ok(Some(output::KeyPulseReceipt { complete: false, ..receipt })),
        Err("SendInput transferred 1/2 key pulse events; emergency key-up completed".into()),
        Err("opaque failure".into()),
    ] {

        let mut ledger = ActionLedger::default();
        let reservation = ledger.reserve_assist(&rally).unwrap();
        ledger.finish_assist(reservation, &result);
        assert!(ledger.reserve_assist(&rally).is_err());

    }
    let mut ledger = ActionLedger::default();
    let reservation = ledger.reserve_assist(&rally).unwrap();
    ledger.finish_assist(reservation, &Ok(None));
    let reservation = ledger.reserve_assist(&rally).unwrap();
    ledger.finish_assist(reservation, &Err("SendInput transferred 0/2 key pulse events".into()));
    let retry = ledger.reserve_assist(&rally).unwrap();
    ledger.finish_assist(retry, &Err("SendInput transferred 0/2 key pulse events".into()));
    assert!(ledger.reserve_assist(&rally).is_err());

}

#[test]
fn settings_preserve_tuning_and_disable_automatic_input_after_assist() {

    let old: AppSettings = serde_json::from_str("{}").unwrap();
    assert!(!old.assist.binding.enabled);
    assert_eq!(old.assist.binding.keybind, 0);
    assert_eq!(old.assist.binding.mode, FeatureMode::Toggle);
    assert_eq!(old.assist.cue_mode, AssistCueMode::Both);
    let mut settings = AppSettings::default();
    settings.auto_parry.enabled = true;
    settings.auto_parry.accuracy = 1.25;
    settings.auto_parry.auto_curve_enabled = true;
    settings.triggerbot.enabled = true;
    settings.auto_spam.enabled = true;
    settings.manual_spam.enabled = true;
    settings
        .apply(
            serde_json::from_str::<SettingsPatch>(
                r#"{"assist":{"binding":{"enabled":true,"keybind":72,"mode":"hold"},"cue_advance_ms":135}}"#,
            )
            .unwrap(),
        )
        .unwrap();
    assert!(!settings.automatic_input_enabled());
    assert_eq!(settings.auto_parry.accuracy, 1.25);
    for key in ["auto_parry", "auto_spam", "manual_spam", "triggerbot", "ability_triggerbot"] {

        let patch = serde_json::from_value::<SettingsPatch>(serde_json::json!({key: {"enabled": true}})).unwrap();
        assert!(settings.apply(patch).is_err());
        assert!(!settings.automatic_input_enabled());

    }
    let json = serde_json::to_string(&settings).unwrap();
    let persisted: AppSettings = serde_json::from_str(&json).unwrap();
    assert_eq!(settings, persisted);
    settings
        .apply(serde_json::from_str::<SettingsPatch>(r#"{"assist":{"binding":{"enabled":false}}}"#).unwrap())
        .unwrap();
    assert!(!settings.automatic_input_enabled());
    assert_eq!(settings.assist.cue_advance_ms, 135);
    assert_eq!(settings.assist.binding.keybind, 72);
    assert!(
        settings
            .apply(
                serde_json::from_str::<SettingsPatch>(r#"{"assist":{"cue_advance_ms":201}}"#)
                    .unwrap()
            )
            .is_err()
    );

}

#[test]
fn scoped_configs_save_assist_and_normalize_legacy_automatic_flags() {

    use crate::configs::BladeBallConfig;
    let mut settings = AppSettings::default();
    settings.assist.binding.enabled = true;
    settings.assist.binding.keybind = 72;
    settings.assist.cue_mode = AssistCueMode::Visual;
    settings.assist.rescue_lead_ms = 225;
    let saved = serde_json::to_value(BladeBallConfig::from_settings(&settings)).unwrap();
    assert_eq!(saved["assist"]["binding"]["enabled"], true);
    let config: BladeBallConfig = serde_json::from_value(saved).unwrap();
    let mut restored = AppSettings::default();
    config.apply_to(&mut restored);
    assert_eq!(settings.assist, restored.assist);
    let old: BladeBallConfig = serde_json::from_str("{}").unwrap();
    old.apply_to(&mut restored);
    assert!(!restored.assist.binding.enabled);
    let conflicting: BladeBallConfig = serde_json::from_str(r#"{"assist":{"binding":{"enabled":true}},"auto_parry":{"enabled":true,"auto_curve_enabled":true,"preparry_enabled":true,"kill_pre_parry":true},"auto_spam":{"enabled":true},"manual_spam":{"enabled":true}}"#).unwrap();
    conflicting.apply_to(&mut restored);
    assert!(restored.assist.binding.enabled);
    assert!(!restored.automatic_input_enabled());

}

#[test]
fn each_display_frame_uses_the_latest_cue_and_stale_data_is_unknown() {

    let settings = AssistSettings {
        binding: crate::settings::BoundFeatureSettings { enabled: true, ..Default::default() },
        ..Default::default()
    };
    let state = AssistState { status: Cue::Parry, updated_at_ms: 100, ..Default::default() };
    let mut commands = Vec::new();
    draw(&mut commands, 1920.0, 1080.0, &state, &settings, 151);
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::TextLine { segments, .. } if segments[0].text == "UNKNOWN")));
    commands.clear();
    draw(&mut commands, 1920.0, 1080.0, &state, &AssistSettings { cue_mode: AssistCueMode::Sound, ..settings }, 100);
    assert!(commands.is_empty());

}
