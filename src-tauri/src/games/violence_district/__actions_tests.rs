use super::super::__gate_power::Gate;
use super::*;
use crate::process::{ProcessError, ProcessIo, ProcessMemory, ProcessWrite, TargetProcess};
use crate::services::players::{PlayerLifeState, PlayerRosterStatus};
use crate::services::world::{PalletState, WorldEntitySnapshot};
use crate::shared::frame::DepthMesh;
use crate::shared::shared_math::Mat3;

#[path = "__action_outcome_tests.rs"]
mod outcomes;

struct NoMemory;

impl ProcessIo for NoMemory {
    fn read_bytes(&self, _address: usize, _buffer: &mut [u8]) -> Result<(), ProcessError> {
        panic!("action maintenance must use its existing snapshots")
    }
}

impl ProcessWrite for NoMemory {
    fn write_bytes(&self, _address: usize, _buffer: &[u8]) -> Result<(), ProcessError> {
        panic!("action maintenance must not write process memory")
    }
}

#[derive(Debug, PartialEq)]
enum Input {
    Press(u16),
    Hold(u16),
    Release(u64),
    Renew(u64),
}

#[derive(Default)]
struct Host {
    fail_release: bool,
    fail_input: bool,
    released: Vec<u64>,
    reject_input: bool,
    submitted_at: Option<Instant>,
    inputs: Vec<Input>,
}

impl GameModifierHost for Host {
    fn process(&self) -> &dyn ProcessMemory {
        &NoMemory
    }
    fn data_model(&self) -> usize {
        0
    }
    fn workspace(&self) -> usize {
        0
    }
    fn clone_reader(&self) -> Result<TargetProcess, String> {
        panic!("no discovery in this fixture")
    }
    fn renew_hold(&mut self, token: u64) -> Result<bool, String> {
        self.inputs.push(Input::Renew(token));
        Ok(true)
    }

    fn press_key(&mut self, key: u16, _release_ms: u16) -> Result<bool, String> {
        self.inputs.push(Input::Press(key));
        if self.fail_input {
            return Err("input receipt unavailable".into());
        }
        if self.reject_input {
            return Ok(false);
        }
        self.submitted_at = Some(Instant::now());
        Ok(true)
    }

    fn begin_hold(&mut self, key: u16) -> Result<Option<u64>, String> {
        self.inputs.push(Input::Hold(key));
        if self.fail_input {
            return Err("input receipt unavailable".into());
        }
        if self.reject_input {
            return Ok(None);
        }
        self.submitted_at = Some(Instant::now());
        Ok(Some(42))
    }

    fn end_hold(&mut self, token: u64) -> Result<(), String> {
        self.inputs.push(Input::Release(token));
        if self.fail_release {
            return Err("release failed".into());
        }
        self.released.push(token);
        Ok(())
    }

    fn refresh_world_depth(
        &mut self,
        _ignored: Arc<[usize]>,
        _now: Instant,
    ) -> Result<Arc<[DepthMesh]>, String> {
        panic!("action maintenance must not refresh world geometry")
    }
}

fn fixture(
    now: Instant,
) -> (
    ActionRuntime,
    ViolenceDistrictSettings,
    PlayerSnapshot,
    WorldSnapshot,
    Offer,
) {
    let at_ms = crate::shared::time::unix_ms();
    let local = PlayerSnapshot {
        key: PlayerKey {
            player_address: 0x1000,
            generation: 1,
        },
        character_address: 0x2000,
        team_name: Some("Survivors".into()),
        life_state: PlayerLifeState::Alive,
        health: 100.0,
        max_health: 100.0,
        position: Some(Vec3::default()),
        state_updated_at_ms: at_ms,
        updated_at_ms: at_ms,
        ..Default::default()
    };
    let key = WorldEntityKey {
        address: 0x3000,
        generation: 1,
    };
    let point = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 2.0,
    };
    let world = WorldSnapshot {
        sequence: 1,
        updated_at_ms: at_ms,
        entities: Arc::from([WorldEntitySnapshot {
            key,
            kind: WorldEntityKind::Window,
            name: "Window".into(),
            position: point,
            distance: 2.0,
            geometry: Arc::from([]),
            occlusion_parts: Arc::from([]),
            generator_progress: None,
            pallet_state: None,
        }]),
    };
    let mut settings = ViolenceDistrictSettings::default();
    settings.world.auto_vault = true;
    let offer = Offer {
        action: Action::Vault,
        prompt: 0x4000,
        generation: 1,
        key: Some(0x20),
        mode: Some(Mode::Hold),
        source: false,
    };
    let token = Token {
        prompt: offer.prompt,
        generation: offer.generation,
        target: Target::World(key),
    };
    let mut runtime = ActionRuntime::default();
    runtime.active = Some(Active {
        offer,
        token,
        binding: offer.action.resolve_binding(&settings, offer),
        hold: Some(42),
        started: now,
        last_press: now,
        acknowledged: false,
        check_released: false,
        feedback: Feedback::capture(
            token.target,
            &local,
            &PlayerRosterSnapshot::default(),
            Some(&world),
            at_ms,
        ),
    });
    runtime.traversals.insert(
        key,
        Traversal {
            offer,
            point,
            retry_at: Some(now + __ACK_TIMEOUT),
        },
    );
    runtime.consumed.insert(offer.action, (token, now));
    (runtime, settings, local, world, offer)
}

fn sample(local: &PlayerSnapshot, offers: &[Offer], now: Instant) -> Observation {
    Observation {
        player: local.key,
        character: local.character_address,
        offers: offers.to_vec().into(),
        issues: Arc::from([]),
        progress: None,
        progress_visible: false,
        skill_check_visible: false,
        reliable: true,
        observed_at: now,
        observed_at_ms: local.updated_at_ms,
        read_span: Duration::ZERO,
        gates: Arc::from([]),
    }
}

fn priority_fixture(
    action: Action,
    mode: Mode,
    now: Instant,
) -> (
    ActionRuntime,
    ViolenceDistrictSettings,
    PlayerSnapshot,
    PlayerRosterSnapshot,
    WorldSnapshot,
    [Offer; 2],
) {
    let (_, mut settings, mut local, mut world, offer) = fixture(now);
    local.life_state = PlayerLifeState::Injured;
    local.health = 50.0;
    local.sequence = 1;
    settings.world.auto_generator = true;
    settings.world.auto_heal_teammates = true;
    settings.world.auto_self_heal = true;
    settings.world.auto_pallet = true;
    let mut teammate = local.clone();
    teammate.key.player_address = 0x5000;
    teammate.character_address = 0x6000;
    teammate.position = Some(Vec3 {
        x: 2.0,
        y: 0.0,
        z: 0.0,
    });
    let mut killer = teammate.clone();
    killer.key.player_address = 0x7000;
    killer.character_address = 0x8000;
    killer.team_name = Some("Killer".into());
    killer.life_state = PlayerLifeState::Alive;
    killer.health = 100.0;
    killer.position = Some(Vec3 {
        x: 0.0,
        y: 0.0,
        z: 3.0,
    });
    killer.part_rotations.insert(
        "HumanoidRootPart".into(),
        Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        },
    );
    let roster = PlayerRosterSnapshot {
        sequence: 1,
        updated_at_ms: local.updated_at_ms,
        status: PlayerRosterStatus::Ready,
        players: Arc::from([teammate.clone(), killer]),
        error: None,
    };
    let mut entities = world.entities.to_vec();
    entities[0].kind = WorldEntityKind::Generator;
    entities[0].name = "Generator".into();
    entities[0].generator_progress = Some(0.5);
    let mut pallet = entities[0].clone();
    pallet.key.address = 0x9000;
    pallet.kind = WorldEntityKind::Pallet;
    pallet.name = "Pallet".into();
    pallet.generator_progress = None;
    pallet.pallet_state = Some(PalletState::Available);
    entities.push(pallet);
    world.entities = entities.into();
    let active_offer = Offer {
        action,
        mode: Some(mode),
        ..offer
    };
    let pallet_offer = Offer {
        action: Action::Pallet,
        prompt: 0xa000,
        mode: Some(Mode::Press),
        ..offer
    };
    let target = match action {
        Action::Repair => Target::World(world.entities[0].key),
        Action::Heal => Target::Player(teammate.key, teammate.character_address),
        Action::SelfHeal => Target::Player(local.key, local.character_address),
        _ => panic!("unsupported action fixture"),
    };
    let token = Token {
        prompt: active_offer.prompt,
        generation: active_offer.generation,
        target,
    };
    let mut runtime = ActionRuntime::default();
    runtime.active = Some(Active {
        offer: active_offer,
        token,
        binding: action.resolve_binding(&settings, active_offer),
        hold: (mode != Mode::Press).then_some(42),
        started: now,
        last_press: now,
        acknowledged: true,
        check_released: false,
        feedback: Feedback::capture(target, &local, &roster, Some(&world), local.updated_at_ms),
    });
    runtime.consumed.insert(action, (token, now));
    (
        runtime,
        settings,
        local,
        roster,
        world,
        [active_offer, pallet_offer],
    )
}

#[test]
fn an_enabled_continuous_action_can_adopt_matching_live_progress() {
    for action in [Action::Repair, Action::Heal, Action::SelfHeal] {
        let now = Instant::now();
        let (mut runtime, settings, local, roster, world, offers) =
            priority_fixture(action, Mode::Hold, now);
        runtime.active = None;
        runtime.consumed.clear();
        let observation = sample(&local, &offers, now);
        let progress = if action == Action::SelfHeal {
            Action::Heal
        } else {
            action
        };
        let selected = runtime.offered_for(
            &settings,
            &local,
            &roster,
            Some(&world),
            &observation,
            now,
            local.updated_at_ms,
            Some(progress),
        );
        assert_eq!(selected.map(|(offer, _)| offer.action), Some(action));
    }
}

#[test]
fn active_continuous_action_survives_the_progress_prompt_handoff() {
    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) =
        priority_fixture(Action::Repair, Mode::Hold, now);
    let continuation = Offer {
        prompt: 0xb000,
        generation: offers[0].generation + 1,
        ..offers[0]
    };
    let mut observation = sample(&local, &[continuation], now);
    observation.progress = Some(Action::Repair);
    observation.progress_visible = true;
    let mut host = Host::default();

    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();

    assert_eq!(runtime.active.as_ref().unwrap().offer, offers[0]);
    assert!(runtime.active.as_ref().unwrap().acknowledged);
    assert_eq!(host.inputs, [Input::Renew(42)]);
}

#[test]
fn pallet_preempts_active_repair_and_healing_after_releasing_owned_input() {
    for action in [Action::Repair, Action::Heal, Action::SelfHeal] {
        for mode in [Mode::Press, Mode::Hold, Mode::Timed] {
            let now = Instant::now();
            let (mut runtime, settings, local, roster, world, offers) =
                priority_fixture(action, mode, now);
            let mut observation = sample(&local, &offers, now);
            observation.progress = Some(action);
            observation.progress_visible = true;
            let mut host = Host::default();
            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&observation),
                    now,
                    local.updated_at_ms,
                )
                .unwrap();
            assert_eq!(
                runtime.active.as_ref().unwrap().offer.action,
                Action::Pallet
            );
            assert_eq!(
                runtime.active.as_ref().unwrap().token.target,
                Target::World(world.entities[1].key)
            );
            let expected = if mode == Mode::Press {
                vec![Input::Press(0x20)]
            } else {
                vec![Input::Release(42), Input::Press(0x20)]
            };
            assert_eq!(host.inputs, expected, "{action:?} {mode:?}");
            assert!(runtime.consumed.contains_key(&action));
            assert!(runtime.consumed.contains_key(&Action::Pallet));
        }
    }
}

#[test]
fn a_failed_action_release_cannot_submit_the_preempting_pallet() {
    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) =
        priority_fixture(Action::Repair, Mode::Hold, now);
    let mut observation = sample(&local, &offers, now);
    observation.progress = Some(Action::Repair);
    observation.progress_visible = true;
    let mut host = Host {
        fail_release: true,
        ..Default::default()
    };
    assert_eq!(
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&observation),
                now,
                local.updated_at_ms
            )
            .unwrap_err(),
        "release failed"
    );
    assert_eq!(
        runtime.active.as_ref().unwrap().offer.action,
        Action::Repair
    );
    assert_eq!(runtime.active.as_ref().unwrap().hold, Some(42));
    assert_eq!(host.inputs, [Input::Release(42)]);
    assert!(!runtime.consumed.contains_key(&Action::Pallet));
}

#[test]
fn pallet_preemption_keeps_role_target_readiness_and_skill_check_guards() {
    for blocked in 0..6 {
        let now = Instant::now();
        let (mut runtime, mut settings, local, mut roster, mut world, offers) =
            priority_fixture(Action::Repair, Mode::Hold, now);
        let mut observation = sample(&local, &offers, now);
        observation.progress = Some(Action::Repair);
        observation.progress_visible = true;
        match blocked {
            0 => settings.world.auto_pallet = false,
            1 => roster.status = PlayerRosterStatus::Stale,
            2 => Arc::make_mut(&mut roster.players)[1].team_name = Some("Spectator".into()),
            3 => Arc::make_mut(&mut world.entities)[1].pallet_state = Some(PalletState::Dropped),
            4 => observation.skill_check_visible = true,
            _ => {
                runtime.consumed.insert(
                    Action::Pallet,
                    (
                        Token {
                            prompt: offers[1].prompt,
                            generation: offers[1].generation,
                            target: Target::World(world.entities[1].key),
                        },
                        now,
                    ),
                );
            }
        }
        let mut host = Host::default();
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&observation),
                now,
                local.updated_at_ms,
            )
            .unwrap();
        assert_eq!(
            runtime.active.as_ref().unwrap().offer.action,
            Action::Repair,
            "case {blocked}"
        );
        assert!(
            !host
                .inputs
                .iter()
                .any(|input| matches!(input, Input::Press(_) | Input::Hold(_))),
            "case {blocked}"
        );
    }
}

#[test]
fn a_rejected_pallet_keeps_action_context_until_a_later_input_is_accepted() {
    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) =
        priority_fixture(Action::Repair, Mode::Hold, now);
    let mut observation = sample(&local, &offers, now);
    observation.progress = Some(Action::Repair);
    observation.progress_visible = true;
    let mut host = Host {
        reject_input: true,
        ..Default::default()
    };
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert_eq!(
        runtime.active.as_ref().unwrap().offer.action,
        Action::Repair
    );
    assert!(runtime.active.as_ref().unwrap().hold.is_none());
    assert_eq!(host.inputs, [Input::Release(42), Input::Press(0x20)]);
    assert!(runtime.consumed.contains_key(&Action::Repair));
    assert!(!runtime.consumed.contains_key(&Action::Pallet));
    assert!(runtime.note().contains("waiting"));
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert_eq!(
        runtime.active.as_ref().unwrap().offer.action,
        Action::Repair
    );
    assert!(runtime.active.as_ref().unwrap().hold.is_none());
    host.reject_input = false;
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert_eq!(
        runtime.active.as_ref().unwrap().offer.action,
        Action::Pallet
    );
    assert_eq!(
        host.inputs,
        [
            Input::Release(42),
            Input::Press(0x20),
            Input::Press(0x20),
            Input::Press(0x20)
        ]
    );
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert_eq!(
        host.inputs.len(),
        4,
        "the accepted pallet must not be submitted again"
    );
    assert!(runtime.consumed.contains_key(&Action::Pallet));
}

#[test]
fn lower_priority_offers_do_not_interrupt_self_healing() {
    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, mut offers) =
        priority_fixture(Action::SelfHeal, Mode::Hold, now);
    offers[1].action = Action::Repair;
    let mut observation = sample(&local, &offers, now);
    observation.progress = Some(Action::SelfHeal);
    observation.progress_visible = true;
    let mut host = Host::default();
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert_eq!(
        runtime.active.as_ref().unwrap().offer.action,
        Action::SelfHeal
    );
    assert_eq!(host.inputs, [Input::Renew(42)]);
}

#[test]
fn an_unacknowledged_action_can_yield_without_waiting_for_its_timeout() {
    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) =
        priority_fixture(Action::Repair, Mode::Hold, now);
    runtime.active.as_mut().unwrap().acknowledged = false;
    let observation = sample(&local, &offers, now);
    let mut host = Host::default();
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert_eq!(
        runtime.active.as_ref().unwrap().offer.action,
        Action::Pallet
    );
    assert_eq!(host.inputs, [Input::Release(42), Input::Press(0x20)]);
}

#[test]
fn a_preempting_vault_keeps_its_traversal_latch() {
    let now = Instant::now();
    let (mut runtime, mut settings, local, roster, mut world, mut offers) =
        priority_fixture(Action::Repair, Mode::Hold, now);
    settings.world.auto_vault = true;
    offers[1].action = Action::Vault;
    Arc::make_mut(&mut world.entities)[1].kind = WorldEntityKind::Window;
    Arc::make_mut(&mut world.entities)[1].pallet_state = None;
    let mut observation = sample(&local, &offers, now);
    observation.progress = Some(Action::Repair);
    observation.progress_visible = true;
    let mut host = Host::default();
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    let active = runtime.active.as_ref().unwrap();
    assert_eq!(active.offer.action, Action::Vault);
    let traversal = &runtime.traversals[&world.entities[1].key];
    assert_eq!(traversal.offer, offers[1]);
    assert_eq!(traversal.retry_at, Some(active.expires_at()));
    assert_eq!(host.inputs, [Input::Release(42), Input::Press(0x20)]);
}

#[test]
fn a_disappearing_prompt_does_not_rearm_a_submitted_traversal() {
    let now = Instant::now();
    let (mut runtime, settings, local, world, offer) = fixture(now);
    let mut host = Host::default();
    let hidden = sample(&local, &[], now);
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &PlayerRosterSnapshot::default(),
            Some(&world),
            None,
            Some(&hidden),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(!runtime.busy());
    assert_eq!(host.released, [42]);
    assert_eq!(runtime.traversals.len(), 1);
    let new_prompt = sample(
        &local,
        &[Offer {
            generation: 2,
            ..offer
        }],
        now + __ACK_TIMEOUT,
    );
    runtime.retry_traversals(&new_prompt, now + __ACK_TIMEOUT);
    assert_eq!(
        runtime.traversals.len(),
        1,
        "a new prompt must not cause a return vault"
    );
}

#[test]
fn a_cancelled_attempt_can_retry_the_same_offer_only_after_its_timeout() {
    let now = Instant::now();
    let (mut runtime, settings, local, world, offer) = fixture(now);
    let mut host = Host::default();
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &PlayerRosterSnapshot::default(),
            Some(&world),
            None,
            None,
            now,
            local.updated_at_ms,
        )
        .unwrap();
    let visible = sample(&local, &[offer], now);
    runtime.retry_traversals(&visible, now + __ACK_TIMEOUT - Duration::from_micros(1));
    assert_eq!(runtime.traversals.len(), 1);
    runtime.retry_traversals(&visible, now + __ACK_TIMEOUT);
    assert!(runtime.traversals.is_empty());
    assert_eq!(host.released, [42]);
}

#[test]
fn an_unacknowledged_visible_attempt_releases_and_waits_for_a_new_generation() {
    let now = Instant::now();
    let (mut runtime, settings, local, world, offer) = fixture(now);
    let mut host = Host::default();
    let visible = sample(&local, &[offer], now + __ACK_TIMEOUT);
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &PlayerRosterSnapshot::default(),
            Some(&world),
            None,
            Some(&visible),
            now + __ACK_TIMEOUT,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(!runtime.busy());
    assert!(runtime.traversals.is_empty());
    assert_eq!(host.released, [42]);
    assert_eq!(
        runtime.last_result,
        Some("Input outcome is unknown; waiting for a new prompt or binding")
    );
    assert!(!runtime.ready(offer, now + __ACK_TIMEOUT * 2));
    assert!(runtime.ready(
        Offer {
            generation: offer.generation + 1,
            ..offer
        },
        now + __ACK_TIMEOUT * 2
    ));
}

#[test]
fn an_unacknowledged_direct_continuous_action_releases_instead_of_holding_forever() {
    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, _) =
        priority_fixture(Action::SelfHeal, Mode::Hold, now);
    let active = runtime.active.as_mut().unwrap();
    active.offer.prompt = local.character_address;
    active.offer.generation = local.key.generation;
    active.offer.source = true;
    active.token.prompt = active.offer.prompt;
    active.token.generation = active.offer.generation;
    active.acknowledged = false;
    let offer = active.offer;
    let visible = sample(&local, &[offer], now + __ACK_TIMEOUT);
    let mut host = Host::default();

    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&visible),
            now + __ACK_TIMEOUT,
            local.updated_at_ms,
        )
        .unwrap();

    assert!(!runtime.busy());
    assert_eq!(host.released, [42]);
    assert_eq!(host.inputs, [Input::Release(42)]);
    assert!(runtime.uncertain.contains_key(&Action::SelfHeal));
}

#[test]
fn an_acknowledged_traversal_keeps_its_range_latch_after_the_action_ends() {
    let now = Instant::now();
    let (mut runtime, settings, local, world, offer) = fixture(now);
    let mut host = Host::default();
    let mut progressing = sample(&local, &[offer], now);
    progressing.progress = Some(Action::Vault);
    progressing.progress_visible = true;
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &PlayerRosterSnapshot::default(),
            Some(&world),
            None,
            Some(&progressing),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    let ended = sample(&local, &[offer], now);
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &PlayerRosterSnapshot::default(),
            Some(&world),
            None,
            Some(&ended),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    runtime.retry_traversals(&ended, now + __ACK_TIMEOUT);
    assert_eq!(runtime.traversals.len(), 1);
    assert_eq!(host.released, [42]);
    runtime.reset(&mut host).unwrap();
    assert!(runtime.traversals.is_empty());
}

#[test]
fn a_failed_release_keeps_both_input_ownership_and_the_traversal_latch() {
    let now = Instant::now();
    let (mut runtime, _, _, _, _) = fixture(now);
    let mut host = Host {
        fail_release: true,
        ..Default::default()
    };
    assert!(runtime.cancel(&mut host).is_err());
    assert_eq!(runtime.active.as_ref().unwrap().hold, Some(42));
    assert_eq!(runtime.traversals.len(), 1);
    host.fail_release = false;
    runtime.cancel(&mut host).unwrap();
    assert!(runtime.active.is_none());
    assert_eq!(runtime.traversals.len(), 1);
    assert_eq!(host.released, [42]);
}

#[test]
fn a_timed_traversal_includes_its_hold_in_the_retry_deadline() {
    let now = Instant::now();
    let (mut runtime, _, _, _, _) = fixture(now);
    let active = runtime.active.as_mut().unwrap();
    active.binding.mode = Mode::Timed;
    active.binding.hold_ms = 3_000;
    assert_eq!(
        active.expires_at(),
        now + __ACK_TIMEOUT + Duration::from_millis(3_000)
    );
}

#[test]
fn accepted_inputs_start_the_hold_and_retry_clocks_at_submission() {
    for mode in [Mode::Press, Mode::Hold, Mode::Timed] {
        let control_tick = Instant::now() - Duration::from_secs(10);
        let (_, settings, local, world, mut offer) = fixture(control_tick);
        offer.mode = Some(mode);
        let target = Target::World(world.entities[0].key);
        let feedback = Feedback::capture(
            target,
            &local,
            &PlayerRosterSnapshot::default(),
            Some(&world),
            local.updated_at_ms,
        );
        let mut runtime = ActionRuntime::default();
        let mut host = Host::default();
        assert!(
            runtime
                .start(&mut host, &settings, offer, target, feedback, control_tick)
                .unwrap()
        );
        let submitted_at = host.submitted_at.unwrap();
        let active = runtime.active.as_ref().unwrap();
        let hold = if mode == Mode::Timed {
            Duration::from_millis(u64::from(active.binding.hold_ms))
        } else {
            Duration::ZERO
        };
        assert!(active.started >= submitted_at);
        assert_eq!(runtime.consumed[&offer.action].1, active.started);
        assert!(active.expires_at() >= submitted_at + __ACK_TIMEOUT + hold);
        assert!(!runtime.ready(offer, control_tick + __ACK_TIMEOUT));
        assert_eq!(active.hold, (mode != Mode::Press).then_some(42));
    }
}

#[test]
fn invalid_prompt_input_never_reaches_the_host() {
    let now = Instant::now();
    let (_, settings, local, world, original) = fixture(now);
    for (key, mode) in [
        (Some(0), Some(Mode::Hold)),
        (Some(0x20), Some(Mode::Prompt)),
        (Some(255), Some(Mode::Press)),
    ] {
        let offer = Offer {
            key,
            mode,
            ..original
        };
        let target = Target::World(world.entities[0].key);
        let feedback = Feedback::capture(
            target,
            &local,
            &PlayerRosterSnapshot::default(),
            Some(&world),
            local.updated_at_ms,
        );
        let mut runtime = ActionRuntime::default();
        let mut host = Host::default();
        assert!(
            !runtime
                .start(&mut host, &settings, offer, target, feedback, now)
                .unwrap()
        );
        assert!(host.inputs.is_empty());
        assert!(runtime.active.is_none());
        assert!(runtime.consumed.is_empty());
    }
}

#[test]
fn generic_healing_progress_keeps_the_owned_self_heal_context() {
    let now = Instant::now();
    let (mut runtime, _, local, _, _, offers) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
    let mut observation = sample(&local, &offers[..1], now);
    observation.progress = Some(Action::Heal);
    observation.progress_visible = true;
    runtime.observed = Some(observation);
    assert_eq!(runtime.context(now), Some(Action::SelfHeal));
    runtime.outcome_until = Some(now + __ACK_TIMEOUT);
    assert_eq!(runtime.context(now), Some(Action::Heal));
}

#[test]
fn the_lunge_interval_uses_the_same_accepted_input_clock_as_its_hold() {
    let control_tick = Instant::now() - Duration::from_secs(10);
    let (_, mut settings, local, _, mut offer) = fixture(control_tick);
    settings.combat.lunge_assist = true;
    offer.action = Action::Lunge;
    offer.key = Some(0x01);
    offer.mode = Some(Mode::Timed);
    let target = Target::Player(local.key, local.character_address);
    let feedback = Feedback::capture(
        target,
        &local,
        &PlayerRosterSnapshot::default(),
        None,
        local.updated_at_ms,
    );
    let mut runtime = ActionRuntime::default();
    let mut host = Host::default();
    assert!(
        runtime
            .start(&mut host, &settings, offer, target, feedback, control_tick)
            .unwrap()
    );
    let started = runtime.active.as_ref().unwrap().started;
    assert!(started >= host.submitted_at.unwrap());
    assert_eq!(runtime.last_lunge, Some(started));
}

#[test]
fn rejected_inputs_do_not_start_any_action_clock() {
    for mode in [Mode::Press, Mode::Hold, Mode::Timed] {
        let now = Instant::now();
        let (_, settings, local, world, mut offer) = fixture(now);
        offer.mode = Some(mode);
        let target = Target::World(world.entities[0].key);
        let feedback = Feedback::capture(
            target,
            &local,
            &PlayerRosterSnapshot::default(),
            Some(&world),
            local.updated_at_ms,
        );
        let mut runtime = ActionRuntime::default();
        let mut host = Host {
            reject_input: true,
            ..Default::default()
        };
        assert!(
            !runtime
                .start(&mut host, &settings, offer, target, feedback, now)
                .unwrap()
        );
        assert!(runtime.active.is_none());
        assert!(runtime.consumed.is_empty());
        assert!(runtime.uncertain.is_empty());
        assert!(runtime.last_lunge.is_none());
        assert!(host.submitted_at.is_none());
    }
}

#[test]
fn uncertain_inputs_require_a_new_prompt_before_another_attempt() {
    for mode in [Mode::Press, Mode::Hold, Mode::Timed] {
        let now = Instant::now();
        let (_, settings, local, world, mut offer) = fixture(now);
        offer.mode = Some(mode);
        let target = Target::World(world.entities[0].key);
        let capture = || {
            Feedback::capture(
                target,
                &local,
                &PlayerRosterSnapshot::default(),
                Some(&world),
                local.updated_at_ms,
            )
        };
        let mut runtime = ActionRuntime::default();
        let mut host = Host {
            fail_input: true,
            ..Default::default()
        };
        assert_eq!(
            runtime
                .start(&mut host, &settings, offer, target, capture(), now)
                .unwrap_err(),
            "input receipt unavailable"
        );
        assert!(runtime.active.is_none());
        assert!(runtime.consumed.is_empty());
        assert!(runtime.uncertain.contains_key(&offer.action));
        assert!(runtime.last_lunge.is_none());
        let later = now + Duration::from_secs(8);
        host.fail_input = false;
        assert!(!runtime.ready(offer, later));
        assert!(
            !runtime
                .start(&mut host, &settings, offer, target, capture(), later)
                .unwrap()
        );
        assert_eq!(
            host.inputs.len(),
            1,
            "an unknown input must not be replayed after the acknowledgment timeout"
        );
        let next_offer = Offer {
            generation: offer.generation + 1,
            ..offer
        };
        assert!(
            runtime
                .start(&mut host, &settings, next_offer, target, capture(), later)
                .unwrap()
        );
        assert!(runtime.uncertain.is_empty());
        assert_eq!(runtime.active.as_ref().unwrap().offer, next_offer);
        assert_eq!(host.inputs.len(), 2);
    }
}

#[test]
fn rebinding_or_disabling_an_action_clears_its_uncertain_prompt() {
    for rebind in [false, true] {
        let now = Instant::now();
        let (_, mut settings, local, world, offer) = fixture(now);
        let target = Target::World(world.entities[0].key);
        let feedback = Feedback::capture(
            target,
            &local,
            &PlayerRosterSnapshot::default(),
            Some(&world),
            local.updated_at_ms,
        );
        let mut runtime = ActionRuntime::default();
        let mut host = Host {
            fail_input: true,
            ..Default::default()
        };
        assert!(
            runtime
                .start(&mut host, &settings, offer, target, feedback, now)
                .is_err()
        );
        if rebind {
            settings.bindings.vault.key = 0x45;
        } else {
            settings.world.auto_vault = false;
        }
        let mut observation_error = None;
        runtime
            .update_actions(
                &mut host,
                &settings,
                Some(&world),
                None,
                false,
                now,
                &mut observation_error,
            )
            .unwrap();
        assert!(runtime.uncertain.is_empty());
        assert!(runtime.ready(offer, now));
        assert_eq!(
            host.inputs.len(),
            1,
            "settings cleanup must not dispatch an input"
        );
        assert!(observation_error.is_none());
    }
}

#[test]
fn an_uncertain_hold_resume_cannot_replay_the_same_prompt_after_cleanup() {
    for mode in [Mode::Hold, Mode::Timed] {
        let now = Instant::now();
        let (mut runtime, mut settings, local, roster, world, offers) =
            priority_fixture(Action::Repair, mode, now);
        settings.world.auto_pallet = false;
        let mut observation = sample(&local, &offers, now);
        observation.progress = Some(Action::Repair);
        observation.progress_visible = true;
        observation.skill_check_visible = true;
        let mut host = Host::default();
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&observation),
                now,
                local.updated_at_ms,
            )
            .unwrap();
        assert!(runtime.active.as_ref().unwrap().check_released);
        assert!(runtime.active.as_ref().unwrap().hold.is_none());
        observation.skill_check_visible = false;
        observation.progress = None;
        observation.progress_visible = false;
        host.fail_input = true;
        assert_eq!(
            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&observation),
                    now,
                    local.updated_at_ms
                )
                .unwrap_err(),
            "input receipt unavailable"
        );
        assert_eq!(host.inputs, [Input::Release(42), Input::Hold(0x20)]);
        assert!(runtime.uncertain.contains_key(&Action::Repair));
        runtime.cancel(&mut host).unwrap();
        assert!(!runtime.ready(offers[0], now + Duration::from_secs(8)));
        assert!(runtime.ready(
            Offer {
                generation: offers[0].generation + 1,
                ..offers[0]
            },
            now
        ));
    }
}

#[test]
fn a_valid_hold_resumes_through_the_post_skill_check_progress_gap() {
    for action in [Action::Repair, Action::Heal, Action::SelfHeal] {
        for mode in [Mode::Hold, Mode::Timed] {
            let now = Instant::now();
            let (mut runtime, mut settings, local, roster, world, offers) =
                priority_fixture(action, mode, now);
            settings.world.auto_pallet = false;
            if mode == Mode::Hold {
                runtime.active.as_mut().unwrap().started = now - Duration::from_secs(10);
            }
            let started = runtime.active.as_ref().unwrap().started;
            let mut observation = sample(&local, &offers, now);
            observation.skill_check_visible = true;
            let mut host = Host::default();
            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&observation),
                    now,
                    local.updated_at_ms,
                )
                .unwrap();
            assert!(runtime.active.as_ref().unwrap().check_released);
            assert_eq!(host.inputs, [Input::Release(42)]);
            observation.skill_check_visible = false;
            for _ in 0..2 {
                runtime
                    .maintain(
                        &mut host,
                        &settings,
                        &local,
                        &roster,
                        Some(&world),
                        None,
                        Some(&observation),
                        now,
                        local.updated_at_ms,
                    )
                    .unwrap();
                let active = runtime.active.as_ref().unwrap();
                assert_eq!(active.hold, Some(42));
                assert!(!active.check_released);
                assert!(!active.acknowledged);
                assert!(active.expires_at() > now);
                if mode == Mode::Timed {
                    assert_eq!(active.started, started);
                } else {
                    assert!(active.started >= host.submitted_at.unwrap());
                }
            }
            assert_eq!(
                host.inputs,
                [
                    Input::Release(42),
                    Input::Hold(0x20),
                    Input::Renew(42),
                    Input::Renew(42)
                ]
            );
            assert!(runtime.consumed[&action].1 >= host.submitted_at.unwrap());
            observation.progress = Some(action);
            observation.progress_visible = true;
            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&observation),
                    now,
                    local.updated_at_ms,
                )
                .unwrap();
            assert!(runtime.active.as_ref().unwrap().acknowledged);
        }
    }
}

#[test]
fn a_non_space_hold_survives_a_skill_check_and_its_progress_gap() {
    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) =
        priority_fixture(Action::Repair, Mode::Hold, now);
    let offer = Offer {
        key: Some(0x45),
        ..offers[0]
    };
    let active = runtime.active.as_mut().unwrap();
    active.offer = offer;
    active.binding = Action::Repair.resolve_binding(&settings, offer);
    active.acknowledged = false;
    let mut observation = sample(&local, &[offer], now);
    observation.skill_check_visible = true;
    let mut host = Host::default();

    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.as_ref().unwrap().acknowledged);
    assert!(runtime.active.as_ref().unwrap().check_released);

    observation.skill_check_visible = false;
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();

    let active = runtime.active.as_ref().unwrap();
    assert_eq!(active.hold, Some(42));
    assert!(!active.acknowledged);
    assert!(!active.check_released);
    assert_eq!(host.inputs, [Input::Renew(42), Input::Renew(42)]);
}

#[test]
fn a_post_skill_check_resume_rechecks_the_offer_and_never_extends_a_timed_hold() {
    for blocked in 0..6 {
        let now = Instant::now();
        let (mut runtime, mut settings, mut local, roster, world, offers) =
            priority_fixture(Action::Repair, Mode::Timed, now);
        settings.world.auto_pallet = false;
        runtime.active.as_mut().unwrap().hold = None;
        runtime.active.as_mut().unwrap().check_released = true;
        let mut observation = sample(&local, &offers, now);
        match blocked {
            0 => observation.offers = Arc::from([]),
            1 => settings.world.auto_generator = false,
            2 => settings.bindings.repair.key = 0x45,
            3 => local.life_state = PlayerLifeState::Downed,
            4 => runtime.active.as_mut().unwrap().started = now - Duration::from_millis(501),
            _ => {
                observation.progress = Some(Action::Heal);
                observation.progress_visible = true;
            }
        }
        let mut host = Host::default();
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&observation),
                now,
                local.updated_at_ms,
            )
            .unwrap();
        assert!(
            host.inputs.is_empty(),
            "case {blocked} must not reacquire Space"
        );
        assert!(
            runtime
                .active
                .as_ref()
                .is_none_or(|active| active.hold.is_none())
        );
    }
}

#[test]
fn only_relevant_read_issues_refresh_the_cached_action_error() {
    use super::super::__action_prompt::ReadError;

    let now = Instant::now();
    let (_, mut settings, local, _, _) = fixture(now);
    settings.world.auto_pallet = true;
    settings.world.auto_self_heal = false;
    let mut observation = sample(&local, &[], now);
    observation.issues = Arc::from([
        Issue::Prompt {
            address: 0x3000,
            action: Action::Pallet,
            error: ReadError::Text(0x3010),
        },
        Issue::Prompt {
            address: 0x4000,
            action: Action::SelfHeal,
            error: ReadError::Visibility(0x4010),
        },
        Issue::Progress(ReadError::Parent(0x5010)),
    ]);
    let mut runtime = ActionRuntime::default();
    let first = runtime
        .update_issues(Some(&observation), &settings, true)
        .unwrap();
    assert!(first.contains("Pallet prompt 0x3000"));
    assert!(first.contains("action progress:"));
    assert!(!first.contains("SelfHeal"));
    assert_eq!(runtime.read_issues.len(), 2);
    let unchanged = runtime
        .update_issues(Some(&observation), &settings, true)
        .unwrap();
    assert!(Arc::ptr_eq(&first, &unchanged));
    settings.world.auto_self_heal = true;
    let changed = runtime
        .update_issues(Some(&observation), &settings, true)
        .unwrap();
    assert!(changed.contains("SelfHeal prompt 0x4000"));
    assert!(!Arc::ptr_eq(&first, &changed));
    assert_eq!(runtime.read_issues.len(), 3);
    assert!(runtime.update_issues(None, &settings, true).is_none());
    assert!(runtime.read_issues.is_empty());
    settings.world.auto_pallet = false;
    settings.world.auto_self_heal = false;
    assert!(
        runtime
            .update_issues(Some(&observation), &settings, false)
            .is_none()
    );
    assert!(runtime.read_issues.is_empty());
}

#[test]
fn gate_power_errors_follow_enabled_consumers_and_clear_after_recovery() {
    let now = Instant::now();
    let (_, mut settings, local, _, _) = fixture(now);
    let mut observation = sample(&local, &[], now);
    observation.issues = Arc::from([Issue::GatePower(WorldEntityKey {
        address: 0x6000,
        generation: 1,
    })]);
    let mut runtime = ActionRuntime::default();

    settings.alerts.exit_gates_powered = false;
    settings.world.auto_open_exit_gate = false;
    assert!(
        runtime
            .update_issues(Some(&observation), &settings, true)
            .is_none()
    );
    settings.alerts.exit_gates_powered = true;
    let error = runtime
        .update_issues(Some(&observation), &settings, false)
        .unwrap();
    assert!(error.contains("exit gate 0x6000: power state unavailable"));

    settings.alerts.exit_gates_powered = false;
    settings.world.auto_open_exit_gate = true;
    assert!(
        runtime
            .update_issues(Some(&observation), &settings, true)
            .is_some()
    );

    observation.issues = Arc::from([]);
    assert!(
        runtime
            .update_issues(Some(&observation), &settings, false)
            .is_none()
    );
    assert!(runtime.read_issues.is_empty());
}

#[test]
fn a_broken_pallet_prompt_does_not_erase_a_valid_self_heal_offer() {
    use super::super::__action_prompt::ReadError;

    let now = Instant::now();
    let (_, settings, local, roster, world, offers) =
        priority_fixture(Action::SelfHeal, Mode::Hold, now);
    let mut observation = sample(&local, &offers[..1], now);
    observation.issues = Arc::from([Issue::Prompt {
        address: offers[1].prompt,
        action: Action::Pallet,
        error: ReadError::Text(0xa010),
    }]);
    let mut runtime = ActionRuntime::default();
    assert!(
        runtime
            .update_issues(Some(&observation), &settings, true)
            .unwrap()
            .contains("Pallet prompt")
    );
    assert_eq!(
        runtime.offered(
            &settings,
            &local,
            &roster,
            Some(&world),
            &observation,
            now,
            local.updated_at_ms
        ),
        Some((
            offers[0],
            Target::Player(local.key, local.character_address)
        ))
    );
    observation.reliable = false;
    assert!(
        runtime
            .offered(
                &settings,
                &local,
                &roster,
                Some(&world),
                &observation,
                now,
                local.updated_at_ms
            )
            .is_none()
    );
}

#[test]
fn passive_recovery_state_supplies_a_direct_self_heal_offer() {
    let now = Instant::now();
    let (_, mut settings, mut local, roster, world, _) =
        priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_pallet = false;
    local.life_state = PlayerLifeState::Downed;
    local.health = 0.0;
    let mut observation = sample(&local, &[], now);

    add_source_offers(
        &mut observation,
        &settings,
        &local,
        &roster,
        Some(&world),
        local.updated_at_ms,
    );

    assert_eq!(observation.offers.len(), 1);
    assert_eq!(observation.offers[0].action, Action::SelfHeal);
    assert_eq!(observation.offers[0].prompt, local.character_address);
    assert_eq!(observation.offers[0].generation, local.key.generation);
    assert!(observation.offers[0].source);
}

#[test]
fn exact_pallet_and_nearby_killer_supply_a_direct_drop_offer() {
    let now = Instant::now();
    let (_, mut settings, local, roster, world, _) =
        priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_self_heal = false;
    let mut observation = sample(&local, &[], now);

    add_source_offers(
        &mut observation,
        &settings,
        &local,
        &roster,
        Some(&world),
        local.updated_at_ms,
    );

    let offer = observation
        .offers
        .iter()
        .find(|offer| offer.action == Action::Pallet)
        .copied()
        .unwrap();
    assert_eq!(offer.prompt, 0x9000);
    assert_eq!(offer.generation, 1);
    assert!(offer.source);
}

#[test]
fn exact_source_offer_survives_an_unreadable_prompt_mapping() {
    let now = Instant::now();
    let (_, mut settings, local, roster, world, _) =
        priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_self_heal = false;
    let stale_prompt = Offer {
        action: Action::Repair,
        prompt: 0xdead,
        generation: 99,
        key: Some(0x45),
        mode: Some(Mode::Hold),
        source: false,
    };
    let mut observation = sample(&local, &[stale_prompt], now);
    observation.reliable = false;

    add_source_offers(
        &mut observation,
        &settings,
        &local,
        &roster,
        Some(&world),
        local.updated_at_ms,
    );

    assert!(observation.reliable);
    assert_eq!(observation.offers.len(), 1);
    assert_eq!(observation.offers[0].action, Action::Pallet);
    assert_eq!(observation.offers[0].prompt, 0x9000);
    assert!(observation.offers[0].source);
}

#[test]
fn direct_healing_requires_a_confirmed_typed_state() {
    let now = Instant::now();
    let (_, mut settings, mut local, mut roster, world, _) =
        priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_pallet = false;
    local.life_state = PlayerLifeState::Unknown;
    local.health = 0.0;
    Arc::make_mut(&mut roster.players)[0].life_state = PlayerLifeState::Unknown;
    Arc::make_mut(&mut roster.players)[0].health = 0.0;
    let mut observation = sample(&local, &[], now);

    add_source_offers(
        &mut observation,
        &settings,
        &local,
        &roster,
        Some(&world),
        local.updated_at_ms,
    );

    assert!(observation.offers.is_empty());
}

#[test]
fn direct_hook_requires_a_current_carried_survivor() {
    let now = Instant::now();
    let (_, mut settings, mut local, mut roster, mut world, _) =
        priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_self_heal = false;
    settings.world.auto_pallet = false;
    settings.combat.auto_hook = true;
    local.team_name = Some("Killer".into());
    local.life_state = PlayerLifeState::Alive;
    local.health = 100.0;
    Arc::make_mut(&mut roster.players)[0].life_state = PlayerLifeState::Downed;
    Arc::make_mut(&mut roster.players)[1] = local.clone();
    let hook = &mut Arc::make_mut(&mut world.entities)[0];
    hook.kind = WorldEntityKind::Hook;
    hook.name = "Hook".into();
    hook.position = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 2.0,
    };
    let mut observation = sample(&local, &[], now);

    add_source_offers(
        &mut observation,
        &settings,
        &local,
        &roster,
        Some(&world),
        local.updated_at_ms,
    );
    assert!(observation.offers.is_empty());

    Arc::make_mut(&mut roster.players)[0].life_state = PlayerLifeState::Carried;
    add_source_offers(
        &mut observation,
        &settings,
        &local,
        &roster,
        Some(&world),
        local.updated_at_ms,
    );
    assert_eq!(observation.offers.len(), 1);
    assert_eq!(observation.offers[0].action, Action::Hook);
}

#[test]
fn direct_gate_requires_the_exact_powered_gate_signal() {
    let now = Instant::now();
    let (_, mut settings, local, roster, mut world, _) =
        priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_self_heal = false;
    settings.world.auto_pallet = false;
    settings.world.auto_vault = false;
    settings.world.auto_open_exit_gate = true;
    let gate = &mut Arc::make_mut(&mut world.entities)[0];
    gate.kind = WorldEntityKind::ExitGate;
    gate.name = "Gate".into();
    gate.position = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 2.0,
    };
    let mut observation = sample(&local, &[], now);
    observation.gates = Arc::from([Gate {
        key: gate.key,
        value: 0x5000,
        powered: Some(false),
    }]);

    add_source_offers(
        &mut observation,
        &settings,
        &local,
        &roster,
        Some(&world),
        local.updated_at_ms,
    );
    assert!(observation.offers.is_empty());

    Arc::make_mut(&mut observation.gates)[0].powered = Some(true);
    add_source_offers(
        &mut observation,
        &settings,
        &local,
        &roster,
        Some(&world),
        local.updated_at_ms,
    );
    assert_eq!(observation.offers.len(), 1);
    assert_eq!(observation.offers[0].action, Action::Gate);
}

#[path = "__action_reason_tests.rs"]
mod __action_reason_tests;
