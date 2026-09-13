mod __action_feedback {
use crate::services::players::{PlayerLifeState, PlayerRosterSnapshot, PlayerSnapshot};
use crate::services::world::{PalletState, WorldEntityKind, WorldSnapshot};

use super::__action_types::{Action, Target, current_player, fresh_state};
use super::player_role::{ViolenceDistrictRole, detect_player_role};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Value {
    Player(PlayerLifeState),
    Generator(Option<f32>, Option<u32>),
    Pallet(PalletState),
}

#[derive(Clone, Copy)]
struct Sample {
    value: Value,
    at_ms: u64,
}

pub(super) struct Feedback {
    previous: Option<Sample>,
    submitted_at_ms: u64,
    hook_victim: Option<Target>,
}

impl Feedback {
    pub(super) fn capture(
        target: Target,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        now_ms: u64,
    ) -> Self {
        let hook_victim = hook_victim(target, local, roster, world, now_ms);
        Self {
            previous: hook_victim
                .map(|target| read(target, local, roster, world, now_ms))
                .unwrap_or_else(|| read(target, local, roster, world, now_ms)),
            submitted_at_ms: now_ms,
            hook_victim,
        }
    }

    pub(super) fn submitted(&mut self, at_ms: u64) {
        self.submitted_at_ms = at_ms;
    }

    pub(super) fn can_observe(&self, action: Action) -> bool {
        match (action, self.previous.map(|sample| sample.value)) {
            (Action::Repair, Some(Value::Generator(Some(_), _)))
            | (Action::Kick, Some(Value::Generator(_, _)))
            | (Action::Pallet, Some(Value::Pallet(_)))
            | (Action::Break, Some(Value::Pallet(PalletState::Dropped)))
            | (
                Action::Heal
                | Action::SelfHeal
                | Action::Rescue
                | Action::SelfRescue
                | Action::Wiggle
                | Action::Carry
                | Action::Lunge,
                Some(Value::Player(_)),
            ) => true,
            (Action::Hook, Some(Value::Player(_))) if self.hook_victim.is_some() => true,
            _ => false,
        }
    }

    pub(super) fn observe(
        &mut self,
        action: Action,
        target: Target,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        now_ms: u64,
    ) -> Option<&'static str> {
        let current = self
            .hook_victim
            .filter(|_| action == Action::Hook)
            .map(|target| read(target, local, roster, world, now_ms))
            .unwrap_or_else(|| read(target, local, roster, world, now_ms));
        let previous = self.previous;
        self.previous = current;
        let (previous, current) = (previous?, current?);
        if current.at_ms < previous.at_ms
            || (current.at_ms == previous.at_ms && current.value != previous.value)
        {
            self.previous = None;
            return None;
        }
        let max_gap = if matches!(current.value, Value::Player(_)) {
            100
        } else {
            1_000
        };
        if current.at_ms <= previous.at_ms
            || current.at_ms <= self.submitted_at_ms
            || current.at_ms - previous.at_ms > max_gap
        {
            return None;
        }
        changed(action, previous.value, current.value)
    }
}

fn hook_victim(
    target: Target,
    local: &PlayerSnapshot,
    roster: &PlayerRosterSnapshot,
    world: Option<&WorldSnapshot>,
    now_ms: u64,
) -> Option<Target> {
    let Target::World(key) = target else {
        return None;
    };
    let world = world.filter(|world| world.fresh(now_ms))?;
    if !world
        .entities
        .iter()
        .any(|entity| entity.key == key && entity.kind == WorldEntityKind::Hook)
    {
        return None;
    }
    if detect_player_role(local) != ViolenceDistrictRole::Killer
        || local.control.carrying != Some(true)
        || !fresh_state(local.state_updated_at_ms, now_ms)
    {
        return None;
    }
    let carried_user_id = local.control.carried_user_id?;

    let mut candidates = roster.players.iter().filter(|player| {
        player.key != local.key
            && player.character_address != local.character_address
            && current_player(roster, player, now_ms)
            && detect_player_role(player) == ViolenceDistrictRole::Survivor
            && player.life_state == PlayerLifeState::Carried
            && player.user_id == Some(carried_user_id)
            && fresh_state(player.state_updated_at_ms, now_ms)
    });
    let player = candidates.next()?;
    candidates
        .next()
        .is_none()
        .then_some(Target::Player(player.key, player.character_address))
}

fn read(
    target: Target,
    local: &PlayerSnapshot,
    roster: &PlayerRosterSnapshot,
    world: Option<&WorldSnapshot>,
    now_ms: u64,
) -> Option<Sample> {
    match target {
        Target::Player(key, character) => {
            let player = if local.key == key {
                local
            } else {
                roster
                    .players
                    .iter()
                    .find(|player| player.key == key && current_player(roster, player, now_ms))?
            };
            if key.player_address == 0
                || key.generation == 0
                || character == 0
                || player.character_address != character
                || !fresh_state(player.state_updated_at_ms, now_ms)
                || player.life_state == PlayerLifeState::Unknown
            {
                return None;
            }
            Some(Sample {
                value: Value::Player(player.life_state),
                at_ms: player.state_updated_at_ms,
            })
        }
        Target::World(key) => {
            let world = world.filter(|world| world.fresh(now_ms))?;
            if key.address == 0 || key.generation == 0 {
                return None;
            }
            let entity = world.entities.iter().find(|entity| entity.key == key)?;
            let value = match entity.kind {
                WorldEntityKind::Generator => {
                    let progress = entity
                        .generator_progress
                        .filter(|value| value.is_finite() && (0.0..=1.0).contains(value));
                    let kicks = entity.generator_activity.kicks;
                    if progress.is_none() && kicks.is_none() {
                        return None;
                    }
                    Value::Generator(progress, kicks)
                }
                WorldEntityKind::Pallet => Value::Pallet(entity.pallet_state?),
                _ => return None,
            };
            Some(Sample {
                value,
                at_ms: world.updated_at_ms,
            })
        }
        Target::Prompt(_, _) => None,
    }
}

fn changed(action: Action, previous: Value, current: Value) -> Option<&'static str> {
    use PlayerLifeState::{Alive, Carried, Downed, Hooked, Injured};
    use Value::{Generator, Pallet, Player};
    match (action, previous, current) {
        (Action::Heal | Action::SelfHeal, Player(Injured | Downed), Player(Alive)) => {
            Some("Selected player became healthy; healing attribution is unconfirmed")
        }
        (Action::Heal | Action::SelfHeal, Player(Downed), Player(Injured)) => {
            Some("Selected player recovered from downed; healing attribution is unconfirmed")
        }
        (Action::Rescue | Action::SelfRescue, Player(Hooked), Player(Alive | Injured | Downed)) => {
            Some("Selected player left the hook; rescue attribution is unconfirmed")
        }
        (Action::Wiggle, Player(Carried), Player(Alive | Injured | Downed)) => {
            Some("Local player is no longer carried; wiggle attribution is unconfirmed")
        }
        (Action::Carry, Player(Downed), Player(Carried)) => {
            Some("Selected survivor became carried; carrier ownership is unconfirmed")
        }
        (Action::Hook, Player(Carried), Player(Hooked)) => {
            Some("Selected survivor became hooked; hook attribution is unconfirmed")
        }
        (Action::Lunge, Player(Alive | Injured), Player(Downed)) => {
            Some("Selected survivor became downed; hit attribution is unconfirmed")
        }
        (Action::Repair, Generator(Some(before), _), Generator(Some(after), _)) if before < 1.0 && after == 1.0 => {
            Some("Selected generator completed; local contribution is unconfirmed")
        }
        (Action::Kick, Generator(_, Some(before)), Generator(_, Some(after))) if after > before => {
            Some("Selected generator kick count increased; local kick attribution is unconfirmed")
        }
        (Action::Kick, Generator(Some(before), _), Generator(Some(after), _)) if after < before => {
            Some("Selected generator lost progress; kick attribution is unconfirmed")
        }
        (Action::Pallet, Pallet(PalletState::Available), Pallet(PalletState::Dropped)) => {
            Some("Selected pallet became dropped; input attribution is unconfirmed")
        }
        (Action::Break, Pallet(PalletState::Dropped), Pallet(PalletState::Destroyed)) => {
            Some("Selected pallet Destroyed flag became true; local break attribution is unconfirmed")
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
use std::sync::Arc;

use crate::services::players::{PlayerKey, PlayerRosterStatus};
use crate::services::world::{WorldEntityKey, WorldEntitySnapshot};
use crate::shared::shared_math::Vec3;

use super::*;

fn player(state: PlayerLifeState, at_ms: u64) -> PlayerSnapshot {
    PlayerSnapshot {
        key: PlayerKey {
            player_address: 0x1000,
            generation: 1,
        },
        character_address: 0x2000,
        life_state: state,
        state_updated_at_ms: at_ms,
        ..Default::default()
    }
}

fn target(player: &PlayerSnapshot) -> Target {
    Target::Player(player.key, player.character_address)
}

fn world(kind: WorldEntityKind, at_ms: u64) -> WorldSnapshot {
    WorldSnapshot {
        sequence: at_ms,
        updated_at_ms: at_ms,
        entities: Arc::from([WorldEntitySnapshot {
            key: WorldEntityKey {
                address: 0x3000,
                generation: 1,
            },
            kind,
            name: String::new(),
            position: Vec3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            distance: 1.0,
            geometry: Arc::from([]),
            occlusion_parts: Arc::from([]),
            generator_activity: Default::default(),
            generator_progress: (kind == WorldEntityKind::Generator).then_some(0.5),
            pallet_state: (kind == WorldEntityKind::Pallet).then_some(PalletState::Available),
        }]),
    }
}

#[test]
fn an_already_finished_state_does_not_complete_a_new_attempt() {
    let roster = PlayerRosterSnapshot::default();
    let mut local = player(PlayerLifeState::Alive, 1_000);
    let key = target(&local);
    for action in [
        Action::Heal,
        Action::SelfHeal,
        Action::Rescue,
        Action::SelfRescue,
        Action::Wiggle,
    ] {
        let mut feedback = Feedback::capture(key, &local, &roster, None, 1_000);
        local.state_updated_at_ms = 1_010;
        assert!(
            feedback
                .observe(action, key, &local, &roster, None, 1_010)
                .is_none()
        );
        local.state_updated_at_ms = 1_000;
    }
}

#[test]
fn feedback_requires_a_new_sample_after_input_submission() {
    let roster = PlayerRosterSnapshot::default();
    let mut local = player(PlayerLifeState::Injured, 1_000);
    let key = target(&local);
    let mut feedback = Feedback::capture(key, &local, &roster, None, 1_005);
    local.life_state = PlayerLifeState::Alive;
    local.state_updated_at_ms = 1_004;
    assert!(
        feedback
            .observe(Action::Heal, key, &local, &roster, None, 1_010)
            .is_none()
    );
    local.life_state = PlayerLifeState::Injured;
    local.state_updated_at_ms = 1_011;
    assert!(
        feedback
            .observe(Action::Heal, key, &local, &roster, None, 1_011)
            .is_none()
    );
    local.life_state = PlayerLifeState::Alive;
    local.state_updated_at_ms = 1_012;
    assert_eq!(
        feedback.observe(Action::Heal, key, &local, &roster, None, 1_012),
        Some("Selected player became healthy; healing attribution is unconfirmed")
    );
    assert!(
        feedback
            .observe(Action::Heal, key, &local, &roster, None, 1_012)
            .is_none()
    );
}

#[test]
fn unknown_stale_or_replaced_players_break_the_transition_baseline() {
    let roster = PlayerRosterSnapshot::default();
    for gap in 0..3 {
        let mut local = player(PlayerLifeState::Carried, 1_000);
        let key = target(&local);
        let mut feedback = Feedback::capture(key, &local, &roster, None, 1_000);
        match gap {
            0 => local.life_state = PlayerLifeState::Unknown,
            1 => local.state_updated_at_ms = 800,
            _ => local.character_address += 1,
        }
        assert!(
            feedback
                .observe(Action::Wiggle, key, &local, &roster, None, 1_010)
                .is_none()
        );
        local = player(PlayerLifeState::Injured, 1_020);
        assert!(
            feedback
                .observe(Action::Wiggle, key, &local, &roster, None, 1_020)
                .is_none()
        );
    }
}

#[test]
fn each_player_action_observes_its_own_state_transition() {
    let roster = PlayerRosterSnapshot::default();
    let transitions = [
        (
            Action::Heal,
            PlayerLifeState::Injured,
            PlayerLifeState::Alive,
        ),
        (
            Action::SelfHeal,
            PlayerLifeState::Downed,
            PlayerLifeState::Alive,
        ),
        (
            Action::Rescue,
            PlayerLifeState::Hooked,
            PlayerLifeState::Injured,
        ),
        (
            Action::SelfRescue,
            PlayerLifeState::Hooked,
            PlayerLifeState::Downed,
        ),
        (
            Action::Wiggle,
            PlayerLifeState::Carried,
            PlayerLifeState::Downed,
        ),
        (
            Action::Carry,
            PlayerLifeState::Downed,
            PlayerLifeState::Carried,
        ),
        (
            Action::Lunge,
            PlayerLifeState::Injured,
            PlayerLifeState::Downed,
        ),
    ];
    for (action, before, after) in transitions {
        let mut local = player(before, 1_000);
        let key = target(&local);
        let mut feedback = Feedback::capture(key, &local, &roster, None, 1_000);
        local.life_state = after;
        local.state_updated_at_ms = 1_010;
        assert!(
            feedback
                .observe(action, key, &local, &roster, None, 1_010)
                .is_some_and(|result| result.contains("unconfirmed")),
            "{action:?}"
        );
    }
}

#[test]
fn hook_feedback_requires_the_local_killers_carried_survivor() {
    let local = PlayerSnapshot {
        team_name: Some("Killer".to_string()),
        control: crate::services::players::PlayerControlState {
            carrying: Some(true),
            carried_user_id: Some(123),
            ..Default::default()
        },
        ..player(PlayerLifeState::Alive, 1_000)
    };
    let survivor = PlayerSnapshot {
        key: PlayerKey {
            player_address: 0x4000,
            generation: 1,
        },
        character_address: 0x5000,
        user_id: Some(123),
        team_name: Some("Survivors".to_string()),
        sequence: 1,
        updated_at_ms: 1_000,
        ..player(PlayerLifeState::Carried, 1_000)
    };
    let world = world(WorldEntityKind::Hook, 1_000);
    let target = Target::World(world.entities[0].key);
    let baseline = PlayerRosterSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        status: PlayerRosterStatus::Ready,
        error: None,
        players: Arc::from([survivor]),
    };
    let mut feedback = Feedback::capture(target, &local, &baseline, Some(&world), 1_000);
    assert!(feedback.can_observe(Action::Hook));

    let mut hooked = baseline.clone();
    hooked.sequence = 2;
    hooked.updated_at_ms = 1_010;
    let survivor = &mut Arc::make_mut(&mut hooked.players)[0];
    survivor.sequence = 2;
    survivor.updated_at_ms = 1_010;
    survivor.state_updated_at_ms = 1_010;
    survivor.life_state = PlayerLifeState::Hooked;
    assert_eq!(
        feedback.observe(Action::Hook, target, &local, &hooked, Some(&world), 1_010),
        Some("Selected survivor became hooked; hook attribution is unconfirmed")
    );

    let second = PlayerSnapshot {
        key: PlayerKey {
            player_address: 0x6000,
            generation: 1,
        },
        character_address: 0x7000,
        user_id: Some(456),
        team_name: Some("Survivors".to_string()),
        sequence: 1,
        updated_at_ms: 1_000,
        ..player(PlayerLifeState::Carried, 1_000)
    };
    let mut ambiguous = PlayerRosterSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        status: PlayerRosterStatus::Ready,
        error: None,
        players: Arc::from([baseline.players[0].clone(), second]),
    };
    let feedback = Feedback::capture(target, &local, &ambiguous, Some(&world), 1_000);
    assert!(feedback.can_observe(Action::Hook));
    Arc::make_mut(&mut ambiguous.players)[1].user_id = Some(123);
    let feedback = Feedback::capture(target, &local, &ambiguous, Some(&world), 1_000);
    assert!(!feedback.can_observe(Action::Hook));
}

#[test]
fn recovery_to_injured_is_observed_without_claiming_full_health() {
    let roster = PlayerRosterSnapshot::default();
    for action in [Action::Heal, Action::SelfHeal] {
        let mut local = player(PlayerLifeState::Downed, 1_000);
        let key = target(&local);
        let mut feedback = Feedback::capture(key, &local, &roster, None, 1_000);
        local.life_state = PlayerLifeState::Injured;
        local.state_updated_at_ms = 1_020;
        assert_eq!(
            feedback.observe(action, key, &local, &roster, None, 1_020),
            Some("Selected player recovered from downed; healing attribution is unconfirmed")
        );
        assert!(
            feedback
                .observe(action, key, &local, &roster, None, 1_020)
                .is_none()
        );
    }
}

#[test]
fn out_of_order_or_conflicting_samples_cannot_reintroduce_an_old_state() {
    let roster = PlayerRosterSnapshot::default();
    for at_ms in [999, 1_000] {
        let mut local = player(PlayerLifeState::Alive, 1_000);
        let key = target(&local);
        let mut feedback = Feedback::capture(key, &local, &roster, None, 1_000);
        local.life_state = PlayerLifeState::Injured;
        local.state_updated_at_ms = at_ms;
        assert!(
            feedback
                .observe(Action::Heal, key, &local, &roster, None, 1_010)
                .is_none()
        );
        local = player(PlayerLifeState::Alive, 1_020);
        assert!(
            feedback
                .observe(Action::Heal, key, &local, &roster, None, 1_020)
                .is_none()
        );
    }
}

#[test]
fn generator_and_pallet_feedback_require_same_identity_transitions() {
    let local = player(PlayerLifeState::Alive, 1_000);
    let roster = PlayerRosterSnapshot::default();
    for (kind, action) in [
        (WorldEntityKind::Generator, Action::Repair),
        (WorldEntityKind::Pallet, Action::Pallet),
    ] {
        let mut snapshot = world(kind, 1_000);
        let key = Target::World(snapshot.entities[0].key);
        let mut feedback = Feedback::capture(key, &local, &roster, Some(&snapshot), 1_000);
        snapshot.updated_at_ms = 1_010;
        snapshot.sequence += 1;
        let entity = &mut Arc::make_mut(&mut snapshot.entities)[0];
        entity.generator_progress = (kind == WorldEntityKind::Generator).then_some(1.0);
        entity.pallet_state = (kind == WorldEntityKind::Pallet).then_some(PalletState::Dropped);
        assert!(
            feedback
                .observe(action, key, &local, &roster, Some(&snapshot), 1_010)
                .is_some()
        );
        assert!(
            feedback
                .observe(action, key, &local, &roster, Some(&snapshot), 1_011)
                .is_none()
        );

        let baseline = world(kind, 1_000);
        let mut replaced = Feedback::capture(key, &local, &roster, Some(&baseline), 1_000);
        Arc::make_mut(&mut snapshot.entities)[0].key.generation += 1;
        assert!(
            replaced
                .observe(action, key, &local, &roster, Some(&snapshot), 1_010)
                .is_none()
        );
    }
}

#[test]
fn invalid_progress_and_long_observation_gaps_do_not_confirm_completion() {
    let local = player(PlayerLifeState::Alive, 1_000);
    let roster = PlayerRosterSnapshot::default();
    for progress in [f32::NAN, -1.0, 2.0, 1.0] {
        let mut snapshot = world(WorldEntityKind::Generator, 1_000);
        let key = Target::World(snapshot.entities[0].key);
        let mut feedback = Feedback::capture(key, &local, &roster, Some(&snapshot), 1_000);
        snapshot.updated_at_ms = if progress == 1.0 { 2_001 } else { 1_010 };
        snapshot.sequence += 1;
        Arc::make_mut(&mut snapshot.entities)[0].generator_progress = Some(progress);
        assert!(
            feedback
                .observe(
                    Action::Repair,
                    key,
                    &local,
                    &roster,
                    Some(&snapshot),
                    snapshot.updated_at_ms
                )
                .is_none()
        );
    }
}

#[test]
fn remote_feedback_requires_a_current_coherent_roster_and_rebases_after_a_gap() {
    let local = player(PlayerLifeState::Alive, 1_000);
    let mut remote = player(PlayerLifeState::Injured, 1_000);
    remote.key.player_address = 0x3000;
    remote.character_address = 0x4000;
    remote.sequence = 1;
    remote.updated_at_ms = 1_000;
    let key = target(&remote);
    let baseline = PlayerRosterSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        status: PlayerRosterStatus::Ready,
        error: None,
        players: Arc::from([remote]),
    };
    let mut ready = baseline.clone();
    ready.sequence = 2;
    ready.updated_at_ms = 1_010;
    let remote = &mut Arc::make_mut(&mut ready.players)[0];
    remote.sequence = 2;
    remote.updated_at_ms = 1_010;
    remote.state_updated_at_ms = 1_010;
    remote.life_state = PlayerLifeState::Alive;
    let mut valid = Feedback::capture(key, &local, &baseline, None, 1_000);
    assert!(
        valid
            .observe(Action::Heal, key, &local, &ready, None, 1_010)
            .is_some()
    );
    for change in 0..4 {
        let mut feedback = Feedback::capture(key, &local, &baseline, None, 1_000);
        let mut invalid = ready.clone();
        match change {
            0 => invalid.status = PlayerRosterStatus::Stale,
            1 => invalid.sequence = 0,
            2 => Arc::make_mut(&mut invalid.players)[0].sequence = 1,
            _ => Arc::make_mut(&mut invalid.players)[0].updated_at_ms = 1_009,
        }
        assert!(
            feedback
                .observe(Action::Heal, key, &local, &invalid, None, 1_010)
                .is_none()
        );
        assert!(
            feedback
                .observe(Action::Heal, key, &local, &ready, None, 1_010)
                .is_none()
        );
    }
}

}

}

mod __action_observer {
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

const __discovery: Duration = Duration::from_millis(250);
pub(super) const __max_age: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Issue {
    Destroy(&'static str),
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
            Self::Destroy(reason) => write!(formatter, "destroy action: {reason}"),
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
    sprint: bool,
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
    pub ui_readable: bool,
    pub sprint: super::__sprint::State,
    pub observed_at: Instant,
    pub observed_at_ms: u64,
    pub read_span: Duration,
    pub gates: Arc<[Gate]>,
}

impl Observation {
    pub(super) fn fresh(&self, now: Instant) -> bool {
        now.checked_duration_since(self.observed_at)
            .and_then(|age| age.checked_add(self.read_span))
            .is_some_and(|age| age <= __max_age)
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
    #[cfg(test)]
    pub(super) fn sample_for_test(sample: Observation) -> Self {

        let mailbox = Arc::new(Mailbox::default());
        mailbox.result.publish(sample);
        Self {
            mailbox,
            running: Arc::new(AtomicBool::new(false)),
            thread: None,
        }

    }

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
                let mut interaction = None;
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
                        now.saturating_duration_since(last) >= __discovery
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
                        interaction = super::__interaction_state::find(&process, request.character);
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
                    let activity = interaction.and_then(|address| {
                        let value =
                            super::__interaction_state::read(&process, request.character, address);
                        if value.is_none() {
                            reliable = false;
                            issues.push(Issue::Progress(ReadError::Changed(address)));
                        }
                        value
                    });
                    let progress =
                        super::__interaction_state::merge(progress.unwrap_or_default(), activity);
                    let (progress_visible, progress) = match progress {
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
                    let sprint = if request.sprint {
                        let player =
                            crate::sdk::Instance::new(&process, request.player.player_address)
                                .typed_attributes()
                                .ok()
                                .flatten();
                        let character = crate::sdk::Instance::new(&process, request.character)
                            .typed_attributes()
                            .ok()
                            .flatten();
                        super::__sprint::State {
                            toggle: player.and_then(|attributes| attributes.boolean("runtoggle")),
                            running: character
                                .and_then(|attributes| attributes.boolean("IsRunning")),
                        }
                    } else {
                        super::__sprint::State::default()
                    };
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
                        reliable: reliable && read_span <= __max_age,
                        ui_readable: reliable && read_span <= __max_age,
                        sprint,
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
        sprint: bool,
    ) -> Option<Observation> {
        self.mailbox.request.publish(Request {
            player,
            character,
            gates,
            sprint,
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
            request.player.player_address + offsets::player::__model_instance,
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
mod tests {
use super::*;

#[test]
#[ignore = "reads the current verified VD interaction UI without submitting input"]
fn read_live_vd_action_observer() {
    let process = TargetProcess::attach(crate::auth_services::AuthService::new(
        crate::auth::AuthControl::default(),
    ))
    .expect("attach verified target");
    let fake: usize = process
        .read(process.module_base + offsets::fake_data_model::__pointer)
        .unwrap();
    let model: usize = process
        .read(fake + offsets::fake_data_model::__real_data_model)
        .unwrap();
    let players = crate::sdk::Instance::new(&process, model)
        .find_class("Players")
        .unwrap()
        .unwrap();
    let player: usize = process
        .read(players.address + offsets::player::__local_player)
        .unwrap();
    let character: usize = process
        .read(player + offsets::player::__model_instance)
        .unwrap();
    assert_ne!(character, 0, "current character is unavailable");
    let key = PlayerKey {
        player_address: player,
        generation: 1,
    };
    let observer = ActionObserver::spawn(process.try_clone_reader().unwrap()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut samples = Vec::new();
    while Instant::now() < deadline {
        if let Some(sample) = observer.refresh(key, character, Arc::from([]), true) {
            samples.push(serde_json::json!({
                "readable": sample.ui_readable,
                "fresh": sample.fresh(Instant::now()),
                "read_us": sample.read_span.as_micros(),
                "progress": format!("{:?}", sample.progress),
                "progress_visible": sample.progress_visible,
                "skill_check_visible": sample.skill_check_visible,
                "sprint_toggle": sample.sprint.toggle,
                "running": sample.sprint.running,
                "offers": sample.offers.iter().map(|offer| format!("{:?}", offer)).collect::<Vec<_>>(),
                "issues": sample.issues.iter().map(ToString::to_string).collect::<Vec<_>>(),
            }));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(current(
        &process,
        &Request {
            player: key,
            character,
            gates: Arc::from([]),
            sprint: true
        }
    ));
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("work/vd_silent_fix_observer.json");
    std::fs::write(&path, serde_json::to_vec_pretty(&samples).unwrap()).unwrap();
    eprintln!(
        "action observer: {} samples, {} readable, receipt={}",
        samples.len(),
        samples
            .iter()
            .filter(|sample| sample["readable"] == true)
            .count(),
        path.display()
    );
    assert!(
        !samples.is_empty(),
        "the observer published no current samples"
    );
    assert!(
        samples.iter().any(|sample| sample["readable"] == true),
        "current interaction UI was never readable; inspect the receipt"
    );
}

fn observation(now: Instant, read_span: Duration) -> Observation {
    Observation {
        player: PlayerKey {
            player_address: 0x1000,
            generation: 1,
        },
        character: 0x2000,
        offers: Arc::from([]),
        issues: Arc::from([]),
        progress: None,
        progress_visible: false,
        skill_check_visible: false,
        reliable: true,
        ui_readable: true,
        sprint: Default::default(),
        observed_at: now,
        observed_at_ms: 1_000,
        read_span,
        gates: Arc::from([]),
    }
}

#[test]
fn observation_age_includes_the_complete_read_span() {
    let now = Instant::now();
    let sample = observation(now, Duration::from_millis(40));
    assert!(sample.fresh(now + Duration::from_millis(10)));
    assert!(!sample.fresh(now + Duration::from_millis(10) + Duration::from_micros(1)));
    assert!(!observation(now, __max_age + Duration::from_micros(1)).fresh(now));
}

#[test]
fn future_or_overflowing_action_samples_are_not_fresh() {
    let now = Instant::now();
    assert!(!observation(now + Duration::from_micros(1), Duration::ZERO).fresh(now));
    assert!(!observation(now, Duration::MAX).fresh(now + Duration::from_micros(1)));
}

#[test]
fn a_prompt_reused_for_recovery_gets_a_new_action_generation() {
    let mut active = HashMap::new();
    let mut generation = 0;
    let binding = Binding {
        key: Some(0x01),
        mode: None,
        action: None,
    };
    let heal = read_offer(
        0x3000,
        Action::Heal,
        Ok(Some(binding)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    let recover = read_offer(
        0x3000,
        Action::SelfHeal,
        Ok(Some(binding)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    assert_ne!(heal.generation, recover.generation);
}

#[test]
fn a_recovery_progress_signal_can_supply_a_self_heal_offer() {
    let mut active = HashMap::new();
    let mut generation = 0;
    let binding = Binding {
        action: Some(Action::SelfHeal),
        ..Default::default()
    };
    let offer = read_offer(
        0x4000,
        Action::SelfHeal,
        Ok(Some(binding)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        offer,
        Offer {
            action: Action::SelfHeal,
            prompt: 0x4000,
            generation: 1,
            key: None,
            mode: None,
            source: false,
        }
    );
}

#[test]
fn only_actions_with_a_sustained_progress_ui_are_continuous() {
    for action in [
        Action::Repair,
        Action::Heal,
        Action::SelfHeal,
        Action::Rescue,
        Action::Gate,
        Action::Wiggle,
    ] {
        assert!(
            continuous(action),
            "{action:?} must be adoptable after automation is enabled"
        );
    }
    for action in [
        Action::SelfRescue,
        Action::Pallet,
        Action::Slide,
        Action::Vault,
        Action::Carry,
        Action::Hook,
        Action::Lunge,
    ] {
        assert!(
            !continuous(action),
            "{action:?} must not be synthesized from generic progress"
        );
    }
}

#[test]
fn an_unreadable_prompt_is_reported_without_discarding_an_independent_offer() {
    let mut active = HashMap::new();
    let mut generation = 0;
    let error = ReadError::Text(0x3010);
    assert_eq!(
        read_offer(
            0x3000,
            Action::Pallet,
            Err(error),
            &mut active,
            &mut generation
        ),
        Err(Issue::Prompt {
            address: 0x3000,
            action: Action::Pallet,
            error
        })
    );
    assert!(active.is_empty());
    assert_eq!(generation, 0);
    let binding = Binding {
        key: Some(0x45),
        mode: Some(crate::settings::ViolenceDistrictInputMode::Hold),
        action: None,
    };
    let offer = read_offer(
        0x4000,
        Action::SelfHeal,
        Ok(Some(binding)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        offer,
        Offer {
            action: Action::SelfHeal,
            prompt: 0x4000,
            generation: 1,
            key: binding.key,
            mode: binding.mode,
            source: false,
        }
    );
    assert_eq!(active.len(), 1);
    assert!(!active.contains_key(&0x3000));
}

#[test]
fn a_read_error_cannot_rearm_the_same_visible_prompt_generation() {
    let mut active = HashMap::new();
    let mut generation = 0;
    let binding = Binding {
        key: Some(0x20),
        mode: Some(crate::settings::ViolenceDistrictInputMode::Press),
        action: None,
    };
    let first = read_offer(
        0x3000,
        Action::Pallet,
        Ok(Some(binding)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    let retained = active[&0x3000];
    assert!(
        read_offer(
            0x3000,
            Action::Pallet,
            Err(ReadError::Text(0x3010)),
            &mut active,
            &mut generation
        )
        .is_err()
    );
    assert_eq!(active[&0x3000], retained);
    assert_eq!(generation, first.generation);
    assert_eq!(
        read_offer(
            0x3000,
            Action::Pallet,
            Ok(Some(binding)),
            &mut active,
            &mut generation
        ),
        Ok(Some(first))
    );
    assert_eq!(
        read_offer(
            0x3000,
            Action::Pallet,
            Ok(None),
            &mut active,
            &mut generation
        ),
        Ok(None)
    );
    let shown_again = read_offer(
        0x3000,
        Action::Pallet,
        Ok(Some(binding)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    assert_ne!(shown_again.generation, first.generation);
    let changed = Binding {
        key: Some(0x45),
        ..binding
    };
    let rebound = read_offer(
        0x3000,
        Action::Pallet,
        Ok(Some(changed)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    assert_ne!(rebound.generation, shown_again.generation);
    assert_eq!(rebound.key, changed.key);
}

#[test]
fn read_issues_keep_the_action_stage_and_field_address() {
    assert_eq!(
        Issue::Mapping(ReadError::Name(0x2010)).to_string(),
        "current player UI mapping: instance name is unreadable at 0x2010"
    );
    assert_eq!(
        Issue::PromptRoot(ReadError::Discovery(0x3000)).to_string(),
        "action prompt discovery: UI discovery is incomplete at 0x3000"
    );
    assert_eq!(
        Issue::Prompt {
            address: 0x3000,
            action: Action::SelfHeal,
            error: ReadError::Text(0x3010)
        }
        .to_string(),
        "SelfHeal prompt 0x3000: text is unreadable at 0x3010"
    );
    assert_eq!(
        Issue::Progress(ReadError::Parent(0x4010)).to_string(),
        "action progress: ancestry is unreadable or changed at 0x4010"
    );
    assert_eq!(
        Issue::SkillCheck(ReadError::Visibility(0x5010)).to_string(),
        "skill-check visibility: visibility is unreadable or invalid at 0x5010"
    );
}

#[test]
fn incomplete_prompt_discovery_cannot_erase_the_uncertain_generation() {
    let mut active = HashMap::new();
    let mut generation = 0;
    let binding = Binding {
        key: Some(0x20),
        mode: None,
        action: None,
    };
    let first = read_offer(
        0x3000,
        Action::Pallet,
        Ok(Some(binding)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    let mut mapping = Mapping::default();
    mapping.prompt_error = Some(ReadError::Name(0x3010));
    retain_prompts(&mapping, &mut active);
    assert_eq!(active.len(), 1);
    assert_eq!(
        read_offer(
            0x3000,
            Action::Pallet,
            Ok(Some(binding)),
            &mut active,
            &mut generation
        ),
        Ok(Some(first))
    );
    mapping.prompt_error = None;
    retain_prompts(&mapping, &mut active);
    assert!(
        active.is_empty(),
        "only complete discovery can prove that this prompt was removed"
    );
    let returned = read_offer(
        0x3000,
        Action::Pallet,
        Ok(Some(binding)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    assert_ne!(returned.generation, first.generation);
}

}

}

mod __action_prompt {
use crate::offsets;
use crate::process::{ProcessIo, read_value};
use crate::sdk::{Instance, read_string};
use crate::settings::ViolenceDistrictInputMode;

use super::__action_types::Action;

mod input {
use super::{Action, Binding, ViolenceDistrictInputMode};

pub(super) fn plain(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut tag = false;
    for character in text.chars() {
        match character {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => result.push(character),
            _ => {}
        }
    }
    result
}

pub(super) fn parse_binding(text: &str, key_label: bool) -> Binding {
    let upper = text.trim().to_ascii_uppercase();
    let (mode, label) = if upper == "HOLD" {
        (Some(ViolenceDistrictInputMode::Hold), "")
    } else if matches!(upper.as_str(), "PRESS" | "TAP") {
        (Some(ViolenceDistrictInputMode::Press), "")
    } else if let Some(label) = upper.strip_prefix("HOLD ") {
        (Some(ViolenceDistrictInputMode::Hold), label)
    } else if let Some(label) = upper
        .strip_prefix("PRESS ")
        .or_else(|| upper.strip_prefix("TAP "))
    {
        (Some(ViolenceDistrictInputMode::Press), label)
    } else {
        (None, upper.as_str())
    };
    let label = label.split(" TO ").next().unwrap_or(label).trim();
    let action = (upper.contains("RECOVER")
        || upper.contains("SELF HEAL")
        || upper.contains("SELF-HEAL")
        || upper.contains("HEAL YOURSELF"))
    .then_some(Action::SelfHeal);
    let bracketed = (label.starts_with('[') && label.ends_with(']'))
        || (label.starts_with('(') && label.ends_with(')'));
    let key = match label.trim_matches(['[', ']', '(', ')']) {
        "SPACE" | "SPACEBAR" => Some(0x20),
        "LMB" | "MOUSE1" | "MOUSE 1" | "LEFT MOUSE" | "MOUSEBUTTON1" => Some(0x01),
        "RMB" | "MOUSE2" | "MOUSE 2" | "RIGHT MOUSE" | "MOUSEBUTTON2" => Some(0x02),
        "SHIFT" | "LEFT SHIFT" => Some(0xA0),
        "CTRL" | "LEFT CTRL" => Some(0xA2),
        value
            if (key_label || bracketed || mode.is_some())
                && value.len() == 1
                && value.as_bytes()[0].is_ascii_alphanumeric() =>
        {
            Some(u16::from(value.as_bytes()[0]))
        }
        _ => None,
    };
    Binding { key, mode, action }
}

pub(super) fn parse_input_image(image: &str) -> Binding {
    // observed on the current game's visible self-rescue prompt.
    let key = match image.trim() {
        "rbxassetid://123571635310131" => Some(0x01),
        _ => None,
    };
    Binding {
        key,
        mode: None,
        action: None,
    }
}
}
use input::{parse_binding, parse_input_image, plain};

mod prompt_read {
use std::collections::VecDeque;

use crate::offsets;
use crate::process::ProcessIo;
use crate::sdk::Instance;

use super::{Label, Link, ReadError, class, is_gui, link};

pub(super) fn find_labels(
    process: &dyn ProcessIo,
    root: usize,
    chain: &[Link],
) -> Result<Vec<Label>, ReadError> {
    let mut queue = VecDeque::from([(root, chain.to_vec(), 0)]);
    let mut labels = Vec::new();
    let mut visited = 0;
    while let Some((address, chain, depth)) = queue.pop_front() {
        visited += 1;
        if visited > 96 {
            return Err(ReadError::Discovery(root));
        }
        let instance = Instance::new(process, address);
        let instance_class = class(instance)?;
        if matches!(instance_class.as_str(), "TextLabel" | "TextButton") {
            let name = instance
                .name()
                .map_err(|_| ReadError::Name(address + offsets::instance::__name_container))?;
            let key_label = matches!(
                name.to_ascii_lowercase().as_str(),
                "key" | "keycode" | "keybind" | "inputkey" | "keyboardkey"
            );
            labels.push(Label {
                address,
                chain: chain.clone(),
                key_label,
                image: false,
            });
        } else if matches!(instance_class.as_str(), "ImageLabel" | "ImageButton") {
            labels.push(Label {
                address,
                chain: chain.clone(),
                key_label: false,
                image: true,
            });
        }
        let children = instance
            .children_complete(24)
            .map_err(|_| ReadError::Discovery(address))?;
        for child in children {
            if !is_gui(&class(child)?) {
                continue;
            }
            if depth >= 4 {
                return Err(ReadError::Discovery(child.address));
            }
            let mut child_chain = chain.clone();
            child_chain.push(link(
                child.address,
                address,
                Some(offsets::gui_object::__visible),
            ));
            queue.push_back((child.address, child_chain, depth + 1));
        }
    }
    Ok(labels)
}
}
use prompt_read::find_labels;

pub(crate) mod round {
use super::*;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Round {
    pub(crate) generators: Option<u32>,
    pub(crate) seconds: Option<u32>,

}

impl Round {
    pub(crate) fn label(self) -> Option<String> {

        match (self.generators, self.seconds) {
            (Some(count), Some(seconds)) => Some(format!(
                "Generators {count} · {:02}:{:02}",
                seconds / 60,
                seconds % 60
            )),
            (Some(count), None) => Some(format!("Generators {count} · Time unknown")),
            (None, Some(seconds)) => Some(format!(
                "Generators unknown · {:02}:{:02}",
                seconds / 60,
                seconds % 60
            )),
            (None, None) => None,
        }
    }

}

pub(crate) fn read(process: &dyn ProcessIo, data_model: usize, character: usize) -> Option<Round> {

    let players = Instance::new(process, data_model)
        .find_class("Players")
        .ok()??;
    let local =
        read_value::<usize>(process, players.address + offsets::player::__local_player).ok()?;
    let player = Instance::new(process, local);
    if local == 0
        || character == 0
        || player.class().ok()? != "Player"
        || player.parent().ok()??.address != players.address
        || player.model().ok()??.address != character
    {
        return None;
    }
    let result = read_player(process, player).ok()?;
    if read_value::<usize>(process, players.address + offsets::player::__local_player).ok()? != local
        || player.model().ok()??.address != character
        || players.parent().ok()??.address != data_model
    {
        return None;
    }
    Some(result)

}

pub(super) fn read_player(
    process: &dyn ProcessIo,
    player: Instance<'_>,
) -> Result<Round, ReadError> {

    let gui = player_gui(player)?;
    let root = child(gui, "Survivor")?;
    expect_class(root, "ScreenGui")?;
    let chain = [
        link(gui.address, player.address, None),
        link(
            root.address,
            gui.address,
            Some(offsets::gui_object::__enabled),
        ),
    ];
    if !visible(process, &chain)? {
        return Ok(Round::default());
    }
    let generators = text(process, root, "Gen", "Gencount", &chain)
        .ok()
        .flatten()
        .and_then(|text| count(&text));
    let seconds = text(process, root, "time", "TimerLabel", &chain)
        .ok()
        .flatten()
        .and_then(|text| timer(&text));
    if !visible(process, &chain)? {
        return Err(ReadError::Changed(root.address));
    }
    expect_class(root, "ScreenGui")?;
    if root.name().ok().as_deref() != Some("Survivor") {
        return Err(ReadError::Changed(root.address));
    }
    Ok(Round {
        generators,
        seconds,
    })

}

fn text(
    process: &dyn ProcessIo,
    root: Instance<'_>,
    group_name: &'static str,
    name: &'static str,
    chain: &[Link],
) -> Result<Option<String>, ReadError> {

    let group = child(root, group_name)?;
    gui_class(group)?;
    let label = child(group, name)?;
    expect_class(label, "TextLabel")?;
    let mut chain = chain.to_vec();
    chain.push(link(
        group.address,
        root.address,
        Some(offsets::gui_object::__visible),
    ));
    chain.push(link(
        label.address,
        group.address,
        Some(offsets::gui_object::__visible),
    ));
    if !visible(process, &chain)? {
        return Ok(None);
    }
    let address = label.address + offsets::gui_object::__text;
    let value = read_string(process, address).map_err(|_| ReadError::Text(address))?;
    if !visible(process, &chain)?
        || label.name().ok().as_deref() != Some(name)
        || group.name().ok().as_deref() != Some(group_name)
    {
        return Err(ReadError::Changed(label.address));
    }
    expect_class(label, "TextLabel")?;
    gui_class(group)?;
    Ok(Some(value))

}

fn count(text: &str) -> Option<u32> {

    let text = text.trim();
    (!text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()

}

fn timer(text: &str) -> Option<u32> {

    let (minutes, seconds) = text.trim().split_once(':')?;
    if minutes.is_empty()
        || seconds.len() != 2
        || !minutes
            .bytes()
            .chain(seconds.bytes())
            .all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let seconds = count(seconds).filter(|seconds| *seconds < 60)?;
    count(minutes)?.checked_mul(60)?.checked_add(seconds)

}
}

const __ui_children: usize = 256;

#[derive(Clone, Copy)]
struct Link {
    address: usize,
    parent: usize,
    visible: Option<usize>,
}

#[derive(Clone)]
struct Label {
    address: usize,
    chain: Vec<Link>,
    key_label: bool,
    image: bool,
}

pub(super) struct Prompt {
    pub address: usize,
    pub action: Action,
    chain: Vec<Link>,
    labels: Vec<Label>,
    label_error: Option<ReadError>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ReadError {
    Parent(usize),
    Visibility(usize),
    Text(usize),
    Image(usize),
    Name(usize),
    Class(usize),
    KeyConflict(usize),
    ModeConflict(usize),
    Changed(usize),
    Discovery(usize),
    Missing { parent: usize, name: &'static str },
    Duplicate { parent: usize, name: &'static str },
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Self::Parent(address) => write!(
                formatter,
                "ancestry is unreadable or changed at {address:#x}"
            ),
            Self::Visibility(address) => write!(
                formatter,
                "visibility is unreadable or invalid at {address:#x}"
            ),
            Self::Text(address) => write!(formatter, "text is unreadable at {address:#x}"),
            Self::Image(address) => write!(formatter, "input icon is unreadable at {address:#x}"),
            Self::Name(address) => write!(formatter, "instance name is unreadable at {address:#x}"),
            Self::Class(address) => write!(
                formatter,
                "instance class is unreadable or incompatible at {address:#x}"
            ),
            Self::KeyConflict(address) => {
                write!(formatter, "visible key labels disagree at {address:#x}")
            }
            Self::ModeConflict(address) => write!(
                formatter,
                "visible press/hold labels disagree at {address:#x}"
            ),
            Self::Changed(address) => write!(
                formatter,
                "visibility changed during the read at {address:#x}"
            ),
            Self::Discovery(address) => {
                write!(formatter, "UI discovery is incomplete at {address:#x}")
            }
            Self::Missing { parent, name } => {
                write!(formatter, "required {name} is missing under {parent:#x}")
            }
            Self::Duplicate { parent, name } => write!(
                formatter,
                "multiple {name} instances exist under {parent:#x}"
            ),
        }
    }
}

pub(super) struct Mapping {
    pub prompts: Vec<Prompt>,
    pub prompt_error: Option<ReadError>,
    progress: Result<Option<Label>, ReadError>,
    progress_inputs: Result<Vec<Label>, ReadError>,
    checks: Result<Vec<Vec<Link>>, ReadError>,
}

impl Default for Mapping {
    fn default() -> Self {
        Self {
            prompts: Vec::new(),
            prompt_error: None,
            progress: Ok(None),
            progress_inputs: Ok(Vec::new()),
            checks: Ok(Vec::new()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Binding {
    pub key: Option<u16>,
    pub mode: Option<ViolenceDistrictInputMode>,
    pub action: Option<Action>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum Progress {
    #[default]
    Hidden,
    Passive,
    RecoveryOffer(usize),
    Active(Option<Action>),
}

impl Progress {
    pub(super) fn offer_action(self, action: Action) -> Action {
        if matches!(self, Self::RecoveryOffer(_)) && action == Action::Heal {
            Action::SelfHeal
        } else {
            action
        }
    }
}

impl Mapping {
    pub(super) fn find(process: &dyn ProcessIo, player: usize) -> Result<Self, ReadError> {
        let gui = player_gui(Instance::new(process, player))?;
        let gui_link = link(gui.address, player, None);
        let roots = named_children(gui)?;
        let mut mapping = Self::default();
        if let Err(error) = mapping.find_prompts(process, gui, gui_link, &roots) {
            mapping.prompt_error.get_or_insert(error);
        }
        mapping.progress = find_progress(gui, gui_link, &roots);
        mapping.progress_inputs = find_progress_inputs(process, gui, gui_link, &roots);
        mapping.checks = find_checks(gui, gui_link, &roots);
        Ok(mapping)
    }

    fn find_prompts(
        &mut self,
        process: &dyn ProcessIo,
        gui: Instance<'_>,
        gui_link: Link,
        roots: &[(Instance<'_>, String)],
    ) -> Result<(), ReadError> {
        let Some(root) = named(roots, gui.address, "pcprompts")? else {
            return Ok(());
        };
        expect_class(root, "ScreenGui")?;
        let frame = child(root, "Frame")?;
        gui_class(frame)?;
        let chain = vec![
            gui_link,
            link(
                root.address,
                gui.address,
                Some(offsets::gui_object::__enabled),
            ),
            link(
                frame.address,
                root.address,
                Some(offsets::gui_object::__visible),
            ),
        ];
        for child in frame
            .children_complete(__ui_children)
            .map_err(|_| ReadError::Discovery(frame.address))?
        {
            let name = match child.name() {
                Ok(name) => name,
                Err(_) => {
                    self.prompt_error.get_or_insert(ReadError::Name(
                        child.address + offsets::instance::__name_container,
                    ));
                    continue;
                }
            };
            let Some(action) = Action::prompt(&name) else {
                continue;
            };
            let class = gui_class(child);
            let mut chain = chain.clone();
            chain.push(link(
                child.address,
                frame.address,
                class.is_ok().then_some(offsets::gui_object::__visible),
            ));
            let (labels, label_error) =
                match class.and_then(|()| find_labels(process, child.address, &chain)) {
                    Ok(labels) => (labels, None),
                    Err(error) => (Vec::new(), Some(error)),
                };
            self.prompts.push(Prompt {
                address: child.address,
                action,
                labels,
                label_error,
                chain,
            });
        }
        Ok(())
    }

    pub(super) fn progress(&self, process: &dyn ProcessIo) -> Result<Progress, ReadError> {
        let Some(label) = self.progress.as_ref().map_err(|error| *error)? else {
            return Ok(Progress::Hidden);
        };
        if !visible(process, &label.chain)? {
            return Ok(Progress::Hidden);
        }
        let address = label.address + offsets::gui_object::__text;
        let text = read_string(process, address).map_err(|_| ReadError::Text(address))?;
        if !visible(process, &label.chain)? {
            return Err(ReadError::Changed(label.address));
        }
        let text = plain(&text);
        if text.trim().eq_ignore_ascii_case("RECOVER") {
            return Ok(Progress::RecoveryOffer(label.address));
        }
        if passive_progress(&text) {
            return Ok(Progress::Passive);
        }
        Ok(Progress::Active(Action::progress(&text)))
    }

    pub(super) fn skill_check_visible(&self, process: &dyn ProcessIo) -> Result<bool, ReadError> {
        let mut active = false;
        for chain in self.checks.as_ref().map_err(|error| *error)? {
            active |= visible(process, chain)?;
        }
        Ok(active)
    }

    pub(super) fn progress_address(&self) -> Option<usize> {
        self.progress
            .as_ref()
            .ok()
            .and_then(|label| label.as_ref())
            .map(|label| label.address)
    }

    pub(super) fn progress_binding(&self, process: &dyn ProcessIo) -> Result<Binding, ReadError> {
        read_labels(
            process,
            self.progress_inputs.as_ref().map_err(|error| *error)?,
        )
    }
}

fn passive_progress(text: &str) -> bool {
    let text = text
        .trim()
        .trim_end_matches('.')
        .trim()
        .to_ascii_uppercase();
    matches!(text.as_str(), "ANTI CAMP" | "ANTI-CAMP" | "FIND HELP")
}

fn player_gui(player: Instance<'_>) -> Result<Instance<'_>, ReadError> {
    let mut found = None;
    for child in player
        .children_complete(__ui_children)
        .map_err(|_| ReadError::Discovery(player.address))?
    {
        if class(child)? != "PlayerGui" {
            continue;
        }
        if found.is_some() {
            return Err(ReadError::Duplicate {
                parent: player.address,
                name: "PlayerGui",
            });
        }
        found = Some(child);
    }
    found.ok_or(ReadError::Missing {
        parent: player.address,
        name: "PlayerGui",
    })
}

fn named_children(parent: Instance<'_>) -> Result<Vec<(Instance<'_>, String)>, ReadError> {
    parent
        .children_complete(__ui_children)
        .map_err(|_| ReadError::Discovery(parent.address))?
        .into_iter()
        .map(|child| {
            child
                .name()
                .map(|name| (child, name))
                .map_err(|_| ReadError::Name(child.address + offsets::instance::__name_container))
        })
        .collect()
}

fn named<'a>(
    children: &[(Instance<'a>, String)],
    parent: usize,
    name: &'static str,
) -> Result<Option<Instance<'a>>, ReadError> {
    let mut found = None;
    for (child, candidate) in children {
        if candidate != name {
            continue;
        }
        if found.is_some() {
            return Err(ReadError::Duplicate { parent, name });
        }
        found = Some(*child);
    }
    Ok(found)
}

fn child<'a>(parent: Instance<'a>, name: &'static str) -> Result<Instance<'a>, ReadError> {
    named(&named_children(parent)?, parent.address, name)?.ok_or(ReadError::Missing {
        parent: parent.address,
        name,
    })
}

fn class(instance: Instance<'_>) -> Result<String, ReadError> {
    instance
        .class()
        .map_err(|_| ReadError::Class(instance.address + offsets::instance::__class_descriptor))
        .and_then(|class| {
            if class.is_empty() {
                Err(ReadError::Class(
                    instance.address + offsets::instance::__class_descriptor,
                ))
            } else {
                Ok(class)
            }
        })
}

fn expect_class(instance: Instance<'_>, expected: &str) -> Result<(), ReadError> {
    if class(instance)? == expected {
        Ok(())
    } else {
        Err(ReadError::Class(
            instance.address + offsets::instance::__class_descriptor,
        ))
    }
}

fn gui_class(instance: Instance<'_>) -> Result<(), ReadError> {
    if is_gui(&class(instance)?) {
        Ok(())
    } else {
        Err(ReadError::Class(
            instance.address + offsets::instance::__class_descriptor,
        ))
    }
}

fn find_progress(
    gui: Instance<'_>,
    gui_link: Link,
    roots: &[(Instance<'_>, String)],
) -> Result<Option<Label>, ReadError> {
    let Some(root) = named(roots, gui.address, "ProgressPromptGui")? else {
        return Ok(None);
    };
    expect_class(root, "ScreenGui")?;
    let frame = child(root, "Frame")?;
    gui_class(frame)?;
    let label = child(frame, "TextLabel")?;
    expect_class(label, "TextLabel")?;
    Ok(Some(Label {
        address: label.address,
        key_label: false,
        image: false,
        chain: vec![
            gui_link,
            link(
                root.address,
                gui.address,
                Some(offsets::gui_object::__enabled),
            ),
            link(
                frame.address,
                root.address,
                Some(offsets::gui_object::__visible),
            ),
            link(
                label.address,
                frame.address,
                Some(offsets::gui_object::__visible),
            ),
        ],
    }))
}

fn find_progress_inputs(
    process: &dyn ProcessIo,
    gui: Instance<'_>,
    gui_link: Link,
    roots: &[(Instance<'_>, String)],
) -> Result<Vec<Label>, ReadError> {
    let Some(root) = named(roots, gui.address, "ProgressPromptGui")? else {
        return Ok(Vec::new());
    };
    expect_class(root, "ScreenGui")?;
    let chain = vec![
        gui_link,
        link(
            root.address,
            gui.address,
            Some(offsets::gui_object::__enabled),
        ),
    ];
    find_labels(process, root.address, &chain)
}

fn find_checks(
    gui: Instance<'_>,
    gui_link: Link,
    roots: &[(Instance<'_>, String)],
) -> Result<Vec<Vec<Link>>, ReadError> {
    let mut checks = Vec::new();
    for name in ["SkillCheckPromptGui", "SkillCheckPromptGui-con"] {
        let Some(root) = named(roots, gui.address, name)? else {
            continue;
        };
        expect_class(root, "ScreenGui")?;
        let check = child(root, "Check")?;
        gui_class(check)?;
        checks.push(vec![
            gui_link,
            link(
                root.address,
                gui.address,
                Some(offsets::gui_object::__enabled),
            ),
            link(
                check.address,
                root.address,
                Some(offsets::gui_object::__visible),
            ),
        ]);
    }
    Ok(checks)
}

impl Prompt {
    pub(super) fn read(&self, process: &dyn ProcessIo) -> Result<Option<Binding>, ReadError> {
        if !visible(process, &self.chain)? {
            return Ok(None);
        }
        if let Some(error) = self.label_error {
            return Err(error);
        }
        let binding = read_labels(process, &self.labels)?;
        if !visible(process, &self.chain)? {
            return Err(ReadError::Changed(self.address));
        }
        Ok(Some(binding))
    }
}

fn read_labels(process: &dyn ProcessIo, labels: &[Label]) -> Result<Binding, ReadError> {
    let mut binding = Binding::default();
    for label in labels {
        if !visible(process, &label.chain)? {
            continue;
        }
        let address = label.address
            + if label.image {
                offsets::gui_object::__image
            } else {
                offsets::gui_object::__text
            };
        let text = read_string(process, address).map_err(|_| {
            if label.image {
                ReadError::Image(address)
            } else {
                ReadError::Text(address)
            }
        })?;
        if !visible(process, &label.chain)? {
            return Err(ReadError::Changed(label.address));
        }
        let candidate = if label.image {
            parse_input_image(&text)
        } else {
            parse_binding(&plain(&text), label.key_label)
        };
        if let Some(key) = candidate.key {
            if binding.key.is_some_and(|current| current != key) {
                return Err(ReadError::KeyConflict(label.address));
            }
            binding.key = Some(key);
        }
        if let Some(mode) = candidate.mode {
            if binding.mode.is_some_and(|current| current != mode) {
                return Err(ReadError::ModeConflict(label.address));
            }
            binding.mode = Some(mode);
        }
        binding.action = binding.action.or(candidate.action);
    }
    Ok(binding)
}

fn visible(process: &dyn ProcessIo, chain: &[Link]) -> Result<bool, ReadError> {
    let mut shown = true;
    for item in chain {
        let address = item.address + offsets::instance::__parent;
        if read_value::<usize>(process, address).map_err(|_| ReadError::Parent(address))?
            != item.parent
        {
            return Err(ReadError::Parent(address));
        }
        if let Some(offset) = item.visible {
            let address = item.address + offset;
            shown &= match read_value::<u8>(process, address)
                .map_err(|_| ReadError::Visibility(address))?
            {
                0 => false,
                1 => true,
                _ => return Err(ReadError::Visibility(address)),
            };
        }
    }
    Ok(shown)
}

fn link(address: usize, parent: usize, visible: Option<usize>) -> Link {
    Link {
        address,
        parent,
        visible,
    }
}

fn is_gui(class: &str) -> bool {
    matches!(
        class,
        "Frame" | "TextLabel" | "TextButton" | "ImageLabel" | "ImageButton" | "ScrollingFrame"
    )
}

#[cfg(test)]
mod tests {
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use bytemuck::{Pod, bytes_of};

use crate::process::ProcessError;

use super::*;

mod round_tests {
use super::*;

fn memory() -> Memory {

    let mut memory = Memory::default();
    for (address, parent, name, class) in [
        (0x10000, 0x8000, "Local", "Player"),
        (0x20000, 0x10000, "PlayerGui", "PlayerGui"),
        (0x30000, 0x20000, "Survivor", "ScreenGui"),
        (0x40000, 0x30000, "Gen", "Frame"),
        (0x50000, 0x40000, "Gencount", "TextLabel"),
        (0x60000, 0x30000, "time", "Frame"),
        (0x70000, 0x60000, "TimerLabel", "TextLabel"),
    ] {
        memory.node(address, parent, name, class);
    }
    for (address, children) in [
        (0x10000, vec![0x20000]),
        (0x20000, vec![0x30000]),
        (0x30000, vec![0x40000, 0x60000]),
        (0x40000, vec![0x50000]),
        (0x60000, vec![0x70000]),
    ] {
        memory.children(address, &children);
    }
    memory.text(0x50000 + offsets::gui_object::__text, "5");
    memory.text(0x70000 + offsets::gui_object::__text, "09:12");
    memory

}

fn sample(memory: &dyn ProcessIo) -> round::Round {

    round::read_player(memory, Instance::new(memory, 0x10000)).unwrap()

}

#[test]
fn live_hud_shapes_supply_counts_and_time_without_a_gate_phase_claim() {

    let mut memory = memory();
    assert_eq!(
        sample(&memory),
        round::Round {
            generators: Some(5),
            seconds: Some(552)
        }
    );
    memory.text(0x50000 + offsets::gui_object::__text, "0");
    memory.text(0x70000 + offsets::gui_object::__text, "00:00");
    assert_eq!(
        sample(&memory).label().as_deref(),
        Some("Generators 0 · 00:00")
    );

}

#[test]
fn malformed_or_overflowing_values_stay_unknown_independently() {

    let mut memory = memory();
    for text in ["", "-1", "5.0", "5/7", "4294967296", "OPEN"] {
        memory.text(0x50000 + offsets::gui_object::__text, text);
        assert_eq!(
            sample(&memory),
            round::Round {
                generators: None,
                seconds: Some(552)
            }
        );
    }
    memory.text(0x50000 + offsets::gui_object::__text, "5");
    for text in [
        "",
        "9:2",
        "00:60",
        "-1:00",
        "01:02:03",
        "4294967295:00",
        "ESCAPE",
    ] {
        memory.text(0x70000 + offsets::gui_object::__text, text);
        assert_eq!(
            sample(&memory),
            round::Round {
                generators: Some(5),
                seconds: None
            }
        );
    }

}

#[test]
fn hidden_root_or_counter_parent_never_leaks_template_values() {

    let mut memory = memory();
    memory.set(0x30000 + offsets::gui_object::__enabled, 0_u8);
    assert_eq!(sample(&memory), round::Round::default());
    memory.set(0x30000 + offsets::gui_object::__enabled, 1_u8);
    memory.set(0x40000 + offsets::gui_object::__visible, 0_u8);
    assert_eq!(sample(&memory).generators, None);
    assert_eq!(sample(&memory).seconds, Some(552));

}

#[test]
fn changed_or_ambiguous_counter_does_not_supply_a_number() {

    let mut memory = memory();
    memory.set(0x50000 + offsets::instance::__parent, 0x60000_usize);
    assert_eq!(sample(&memory).generators, None);
    memory.set(0x50000 + offsets::instance::__parent, 0x40000_usize);
    memory.node(0x80000, 0x40000, "Gencount", "TextLabel");
    memory.children(0x40000, &[0x50000, 0x80000]);
    assert_eq!(sample(&memory).generators, None);
    memory.children(0x40000, &[0x50000]);
    memory.class(0x50000, "StringValue");
    assert_eq!(sample(&memory).generators, None);

}

#[test]
fn counter_hidden_during_read_does_not_survive_in_the_result() {

    let memory = ChangedLabel {
        memory: memory(),
        label: 0x50000,
        text_read: AtomicBool::new(false),
    };
    assert_eq!(
        sample(&memory),
        round::Round {
            generators: None,
            seconds: Some(552)
        }
    );

}

#[test]
#[ignore = "reads the current verified local VD HUD without input"]
fn read_live_round_hud() {

    use crate::process::TargetProcess;

    let process = TargetProcess::attach(crate::auth_services::AuthService::new(
        crate::auth::AuthControl::default(),
    ))
    .expect("attach verified target");
    let fake = read_value::<usize>(
        &process,
        process.module_base + offsets::fake_data_model::__pointer,
    )
    .expect("fake data model");
    let data_model =
        read_value::<usize>(&process, fake + offsets::fake_data_model::__real_data_model)
            .expect("data model");
    let players = Instance::new(&process, data_model)
        .find_class("Players")
        .unwrap()
        .unwrap();
    let local =
        read_value::<usize>(&process, players.address + offsets::player::__local_player).unwrap();
    let player = Instance::new(&process, local);
    let character = player.model().unwrap().unwrap().address;
    let sample = round::read(&process, data_model, character);
    let at_ms = crate::shared::time::unix_ms();
    let receipt = serde_json::json!({
        "at_ms": at_ms,
        "target_pid": process.pid,
        "target_version": process.version,
        "username": player.name().unwrap(),
        "character": format!("{character:#x}"),
        "generators": sample.and_then(|sample| sample.generators),
        "seconds": sample.and_then(|sample| sample.seconds),
        "label": sample.and_then(round::Round::label),
        "player_class": player.class().ok(),
        "player_parent": player.parent().ok().flatten().map(|parent| format!("{:#x}", parent.address)),
        "players": format!("{:#x}", players.address),
        "players_parent": players.parent().ok().flatten().map(|parent| format!("{:#x}", parent.address)),
        "data_model": format!("{data_model:#x}"),
        "hud_result": format!("{:?}", round::read_player(&process, player)),
    });
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join(format!("work/vd_round_reader_live_sep7_{at_ms}.json"));
    std::fs::write(&path, serde_json::to_vec_pretty(&receipt).unwrap()).unwrap();
    eprintln!("round observation receipt={}", path.display());
    let sample = sample.expect("current local round observation");
    assert!(
        sample.generators.is_some() || sample.seconds.is_some(),
        "current HUD must expose at least one value for this live trial"
    );

}

#[test]
fn round_reads_require_the_current_local_player_and_character() {

    let mut memory = memory();
    let data_model = 0x8000000;
    let players = 0x9000000;
    let character = 0xa000000;
    memory.node(data_model, 0, "Game", "DataModel");
    memory.node(players, data_model, "Players", "Players");
    memory.children(data_model, &[players]);
    memory.children(players, &[0x10000]);
    memory.set(0x10000 + offsets::instance::__parent, players);
    memory.set(0x10000 + offsets::player::__model_instance, character);
    memory.set(players + offsets::player::__local_player, 0x10000_usize);
    assert_eq!(round::read(&memory, data_model, character), Some(sample(&memory)));
    memory.set(0x10000 + offsets::player::__model_instance, character + 0x10000);
    assert_eq!(round::read(&memory, data_model, character), None);
    memory.set(0x10000 + offsets::player::__model_instance, character);
    memory.set(players + offsets::player::__local_player, 0_usize);
    assert_eq!(round::read(&memory, data_model, character), None);
    memory.set(players + offsets::player::__local_player, 0x10000_usize);
    memory.set(players + offsets::instance::__parent, 0_usize);
    assert_eq!(round::read(&memory, data_model, character), None);

}

}

#[derive(Default)]
struct Memory(HashMap<usize, u8>);

impl Memory {
    fn set<T: Pod>(&mut self, address: usize, value: T) {
        self.0.extend(
            bytes_of(&value)
                .iter()
                .enumerate()
                .map(|(index, byte)| (address + index, *byte)),
        );
    }

    fn text(&mut self, address: usize, text: &str) {
        let data = if text.len() < 16 {
            address
        } else {
            address + 0x4000
        };
        if data != address {
            self.set(address, data);
        }
        self.0.extend(
            text.bytes()
                .enumerate()
                .map(|(index, byte)| (data + index, byte)),
        );
        self.set(address + offsets::misc::__string_length, text.len() as u64);
    }

    fn node(&mut self, address: usize, parent: usize, name: &str, class: &str) {
        self.class(address, class);
        self.set(address + offsets::instance::__parent, parent);
        self.set(
            address + offsets::instance::__name_container,
            address + 0x3000,
        );
        self.text(address + 0x3000 + offsets::instance::__name, name);
        self.set(address + offsets::instance::__children_start, 0_usize);
        let visibility = if class == "ScreenGui" {
            offsets::gui_object::__enabled
        } else {
            offsets::gui_object::__visible
        };
        self.set(address + visibility, 1_u8);
    }

    fn class(&mut self, address: usize, class: &str) {
        self.set(
            address + offsets::instance::__class_descriptor,
            address + 0x1000,
        );
        self.set(
            address + 0x1000 + offsets::instance::__class_name,
            address + 0x1100,
        );
        self.text(address + 0x1100, class);
    }

    fn children(&mut self, address: usize, children: &[usize]) {
        let list = address + 0x2000;
        let entries = address + 0x8000;
        self.set(address + offsets::instance::__children_start, list);
        self.set(list, entries);
        self.set(
            list + offsets::instance::__children_end,
            entries + children.len() * 0x10,
        );
        for (index, child) in children.iter().enumerate() {
            self.set(entries + index * 0x10, *child);
            self.set(entries + index * 0x10 + 8, 0_usize);
        }
    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        let expected = buffer.len();
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = *self
                .0
                .get(&(address + index))
                .ok_or(ProcessError::PartialTransfer {
                    address,
                    actual: index,
                    expected,
                })?;
        }
        Ok(())
    }
}

fn prompt(memory: &mut Memory, labels: &[(&str, bool)]) -> Prompt {
    let address = 0x10000;
    let parent = 0x5000;
    memory.set(address + offsets::instance::__parent, parent);
    memory.set(address + offsets::gui_object::__visible, 1_u8);
    let chain = vec![link(address, parent, Some(offsets::gui_object::__visible))];
    let labels = labels
        .iter()
        .enumerate()
        .map(|(index, (text, key_label))| {
            let label = 0x20000 + index * 0x10000;
            memory.set(label + offsets::instance::__parent, address);
            memory.set(label + offsets::gui_object::__visible, 1_u8);
            memory.text(label + offsets::gui_object::__text, text);
            let mut label_chain = chain.clone();
            label_chain.push(link(label, address, Some(offsets::gui_object::__visible)));
            Label {
                address: label,
                chain: label_chain,
                key_label: *key_label,
                image: false,
            }
        })
        .collect();
    Prompt {
        address,
        action: Action::Pallet,
        chain,
        labels,
        label_error: None,
    }
}

#[test]
fn readable_visible_labels_supply_the_actual_key_and_hold_mode() {
    let mut memory = Memory::default();
    let prompt = prompt(&mut memory, &[("Hold", false), ("[E]", false)]);
    assert_eq!(
        prompt.read(&memory),
        Ok(Some(Binding {
            key: Some(0x45),
            mode: Some(ViolenceDistrictInputMode::Hold),
            action: None
        }))
    );
}

#[test]
fn recovery_copy_disambiguates_the_shared_heal_prompt() {
    let mut memory = Memory::default();
    let mut prompt = prompt(&mut memory, &[("Hold LMB to recover", false)]);
    prompt.action = Action::Heal;
    assert_eq!(
        prompt.read(&memory).unwrap().unwrap().action,
        Some(Action::SelfHeal)
    );
}

#[test]
fn a_failed_text_read_is_not_an_empty_binding_or_a_hidden_prompt() {
    let mut memory = Memory::default();
    let prompt = prompt(&mut memory, &[("Space", true)]);
    let address = prompt.labels[0].address + offsets::gui_object::__text;
    memory.0.remove(&(address + offsets::misc::__string_length));
    assert_eq!(prompt.read(&memory), Err(ReadError::Text(address)));
}

#[test]
fn hidden_prompts_do_not_offer_fallback_input_after_discovery_failure() {
    let mut memory = Memory::default();
    let mut prompt = prompt(&mut memory, &[]);
    prompt.label_error = Some(ReadError::Discovery(prompt.address));
    assert_eq!(
        prompt.read(&memory),
        Err(ReadError::Discovery(prompt.address))
    );
    memory.set(prompt.address + offsets::gui_object::__visible, 0_u8);
    assert_eq!(prompt.read(&memory), Ok(None));
}

#[test]
fn hidden_label_text_is_ignored_but_visible_binding_conflicts_are_reported() {
    let mut memory = Memory::default();
    let prompt = prompt(&mut memory, &[("E", true), ("Q", true)]);
    assert_eq!(
        prompt.read(&memory),
        Err(ReadError::KeyConflict(prompt.labels[1].address))
    );
    memory.set(
        prompt.labels[0].address + offsets::gui_object::__visible,
        0_u8,
    );
    memory.0.remove(
        &(prompt.labels[0].address + offsets::gui_object::__text + offsets::misc::__string_length),
    );
    assert_eq!(
        prompt.read(&memory),
        Ok(Some(Binding {
            key: Some(0x51),
            mode: None,
            action: None
        }))
    );
    let mut memory = Memory::default();
    let prompt = self::prompt(&mut memory, &[("Hold", false), ("Press", false)]);
    assert_eq!(
        prompt.read(&memory),
        Err(ReadError::ModeConflict(prompt.labels[1].address))
    );
}

#[test]
fn reparented_or_unreadable_visibility_has_an_attributable_field() {
    let mut memory = Memory::default();
    let prompt = prompt(&mut memory, &[("Space", true)]);
    let address = prompt.labels[0].address + offsets::instance::__parent;
    memory.set(address, 0_usize);
    assert_eq!(prompt.read(&memory), Err(ReadError::Parent(address)));
    memory.set(address, prompt.address);
    let address = prompt.labels[0].address + offsets::gui_object::__visible;
    memory.set(address, 2_u8);
    assert_eq!(prompt.read(&memory), Err(ReadError::Visibility(address)));
    memory.0.remove(&address);
    assert_eq!(prompt.read(&memory), Err(ReadError::Visibility(address)));
}

struct ChangedLabel {
    memory: Memory,
    label: usize,
    text_read: AtomicBool,
}

impl ProcessIo for ChangedLabel {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        if address == self.label + offsets::gui_object::__text + offsets::misc::__string_length {
            self.text_read.store(true, Ordering::Relaxed);
        }
        if address == self.label + offsets::gui_object::__visible
            && self.text_read.load(Ordering::Relaxed)
        {
            assert_eq!(buffer.len(), 1);
            buffer[0] = 0;
            return Ok(());
        }
        self.memory.read_bytes(address, buffer)
    }
}

#[test]
fn a_label_hidden_during_its_read_cannot_supply_a_binding() {
    let mut memory = Memory::default();
    let prompt = prompt(&mut memory, &[("Space", true)]);
    let process = ChangedLabel {
        memory,
        label: prompt.labels[0].address,
        text_read: AtomicBool::new(false),
    };
    assert_eq!(
        prompt.read(&process),
        Err(ReadError::Changed(process.label))
    );
}

#[test]
fn unreadable_label_children_are_not_mistaken_for_image_only_input() {
    let mut memory = Memory::default();
    let root = 0x10000;
    memory.class(root, "ImageLabel");
    assert!(
        matches!(find_labels(&memory, root, &[]), Err(ReadError::Discovery(address)) if address == root)
    );
    memory.set(root + offsets::instance::__children_start, 0_usize);
    assert_eq!(find_labels(&memory, root, &[]).unwrap().len(), 1);
}

#[test]
fn discovery_limits_report_incomplete_data_instead_of_guessing_a_key() {
    let mut memory = Memory::default();
    let root = 0x10000;
    memory.class(root, "Frame");
    memory.children(
        root,
        &(1..=25)
            .map(|index| root + index * 0x10000)
            .collect::<Vec<_>>(),
    );
    assert!(
        matches!(find_labels(&memory, root, &[]), Err(ReadError::Discovery(address)) if address == root)
    );
    for depth in 0..=5 {
        let address = root + depth * 0x10000;
        memory.class(address, "Frame");
        if depth == 5 {
            memory.children(address, &[]);
        } else {
            memory.children(address, &[address + 0x10000]);
        }
    }
    assert!(
        matches!(find_labels(&memory, root, &[]), Err(ReadError::Discovery(address)) if address == root + 5 * 0x10000)
    );
}

fn mapping_memory() -> Memory {
    let mut memory = Memory::default();
    for (address, parent, name, class) in [
        (0x10000, 0x8000, "Local", "Player"),
        (0x20000, 0x10000, "PlayerGui", "PlayerGui"),
        (0x30000, 0x20000, "pcprompts", "ScreenGui"),
        (0x40000, 0x30000, "Frame", "Frame"),
        (0x50000, 0x40000, "PalletDropPromptGui", "Frame"),
        (0x60000, 0x50000, "Key", "TextLabel"),
        (0x70000, 0x20000, "ProgressPromptGui", "ScreenGui"),
        (0x80000, 0x70000, "Frame", "Frame"),
        (0x90000, 0x80000, "TextLabel", "TextLabel"),
        (0xa0000, 0x20000, "SkillCheckPromptGui", "ScreenGui"),
        (0xb0000, 0xa0000, "Check", "Frame"),
    ] {
        memory.node(address, parent, name, class);
    }
    for (parent, children) in [
        (0x10000, vec![0x20000]),
        (0x20000, vec![0x30000, 0x70000, 0xa0000]),
        (0x30000, vec![0x40000]),
        (0x40000, vec![0x50000]),
        (0x50000, vec![0x60000]),
        (0x70000, vec![0x80000]),
        (0x80000, vec![0x90000]),
        (0xa0000, vec![0xb0000]),
    ] {
        memory.children(parent, &children);
    }
    memory.text(0x60000 + offsets::gui_object::__text, "Space");
    memory.text(0x90000 + offsets::gui_object::__text, "REPAIRING");
    memory.set(0xb0000 + offsets::gui_object::__visible, 0_u8);
    memory
}

#[test]
fn the_idle_recover_card_does_not_own_action_input() {
    let mut memory = mapping_memory();
    memory.text(0x90000 + offsets::gui_object::__text, "RECOVER");
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(
        mapping.progress(&memory),
        Ok(Progress::RecoveryOffer(0x90000))
    );
    assert_eq!(
        mapping
            .progress(&memory)
            .unwrap()
            .offer_action(Action::Heal),
        Action::SelfHeal
    );
    assert_eq!(
        mapping
            .progress(&memory)
            .unwrap()
            .offer_action(Action::Repair),
        Action::Repair
    );
    memory.set(0x80000 + offsets::gui_object::__visible, 0_u8);
    assert_eq!(mapping.progress(&memory), Ok(Progress::Hidden));
    assert_eq!(
        mapping
            .progress(&memory)
            .unwrap()
            .offer_action(Action::Heal),
        Action::Heal
    );
}

#[test]
fn recovery_help_supplies_the_visible_input_instead_of_the_fallback_key() {
    let mut memory = mapping_memory();
    let help = 0xc0000;
    memory.node(help, 0x70000, "Help", "ImageLabel");
    memory.text(
        help + offsets::gui_object::__image,
        "rbxassetid://123571635310131",
    );
    memory.children(0x70000, &[0x80000, help]);
    memory.text(0x90000 + offsets::gui_object::__text, "RECOVER");
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(
        mapping.progress(&memory),
        Ok(Progress::RecoveryOffer(0x90000))
    );
    assert_eq!(
        mapping.progress_binding(&memory),
        Ok(Binding {
            key: Some(0x01),
            mode: None,
            action: Some(Action::SelfHeal),
        })
    );
}

#[test]
fn passive_status_bars_do_not_hide_real_action_prompts() {
    for text in ["ANTI CAMP", "ANTI-CAMP", "FIND HELP..."] {
        let mut memory = mapping_memory();
        memory.text(0x90000 + offsets::gui_object::__text, text);
        let mapping = Mapping::find(&memory, 0x10000).unwrap();
        assert_eq!(mapping.progress(&memory), Ok(Progress::Passive));
        assert!(mapping.prompts[0].read(&memory).unwrap().is_some());
    }
}

#[test]
fn the_visible_recovery_mouse_icon_supplies_its_actual_key() {
    let mut memory = mapping_memory();
    memory.node(0x60000, 0x50000, "ImageLabel", "ImageLabel");
    memory.text(
        0x60000 + offsets::gui_object::__image,
        "rbxassetid://123571635310131",
    );
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(
        mapping.prompts[0].read(&memory),
        Ok(Some(Binding {
            key: Some(0x01),
            mode: None,
            action: None
        }))
    );
}

#[test]
fn mapping_reads_the_existing_custom_ui_and_positive_absence_separately() {
    let mut memory = mapping_memory();
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert!(mapping.prompt_error.is_none());
    assert_eq!(mapping.prompts.len(), 1);
    assert_eq!(mapping.prompts[0].action, Action::Pallet);
    assert_eq!(
        mapping.prompts[0].read(&memory).unwrap().unwrap().key,
        Some(0x20)
    );
    assert_eq!(
        mapping.progress(&memory),
        Ok(Progress::Active(Some(Action::Repair)))
    );
    assert_eq!(mapping.skill_check_visible(&memory), Ok(false));
    memory.children(0x20000, &[0x30000]);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(mapping.progress(&memory), Ok(Progress::Hidden));
    assert_eq!(mapping.skill_check_visible(&memory), Ok(false));
    assert_eq!(mapping.prompts.len(), 1);
}

#[test]
fn a_failed_progress_root_read_cannot_mean_that_no_action_is_in_progress() {
    let mut memory = mapping_memory();
    let field = 0x70000 + offsets::instance::__class_descriptor;
    memory.0.remove(&field);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(mapping.progress(&memory), Err(ReadError::Class(field)));
    assert_eq!(mapping.skill_check_visible(&memory), Ok(false));
    assert!(mapping.prompts[0].read(&memory).unwrap().is_some());
}

#[test]
fn a_failed_check_root_read_cannot_release_the_skill_check_input_owner() {
    let mut memory = mapping_memory();
    let field = 0xa0000 + offsets::instance::__class_descriptor;
    memory.0.remove(&field);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(
        mapping.skill_check_visible(&memory),
        Err(ReadError::Class(field))
    );
    assert_eq!(
        mapping.progress(&memory),
        Ok(Progress::Active(Some(Action::Repair)))
    );
    assert!(mapping.prompts[0].read(&memory).unwrap().is_some());
}

#[test]
fn unreadable_names_and_incomplete_child_ranges_are_not_successful_empty_mappings() {
    let mut memory = mapping_memory();
    let field = 0x70000 + offsets::instance::__name_container;
    memory.0.remove(&field);
    assert!(
        matches!(Mapping::find(&memory, 0x10000), Err(ReadError::Name(address)) if address == field)
    );
    let mut memory = mapping_memory();
    memory.set(
        0x20000 + 0x2000 + offsets::instance::__children_end,
        0x20000 + 0x8000 - 0x10_usize,
    );
    assert!(matches!(
        Mapping::find(&memory, 0x10000),
        Err(ReadError::Discovery(0x20000))
    ));
    let mut memory = mapping_memory();
    memory.children(0x10000, &[]);
    assert!(matches!(
        Mapping::find(&memory, 0x10000),
        Err(ReadError::Missing {
            parent: 0x10000,
            name: "PlayerGui"
        })
    ));
}

#[test]
fn known_ui_roots_require_their_real_class_and_required_children() {
    let mut memory = mapping_memory();
    memory.class(0x70000, "Frame");
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(
        mapping.progress(&memory),
        Err(ReadError::Class(
            0x70000 + offsets::instance::__class_descriptor
        ))
    );
    memory.class(0x70000, "ScreenGui");
    memory.children(0x70000, &[]);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(
        mapping.progress(&memory),
        Err(ReadError::Missing {
            parent: 0x70000,
            name: "Frame"
        })
    );
    let mut memory = mapping_memory();
    memory.node(0xc0000, 0x20000, "ProgressPromptGui", "ScreenGui");
    memory.children(0x20000, &[0x30000, 0x70000, 0xa0000, 0xc0000]);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(
        mapping.progress(&memory),
        Err(ReadError::Duplicate {
            parent: 0x20000,
            name: "ProgressPromptGui"
        })
    );
}

#[test]
fn one_prompt_class_failure_keeps_its_identity_and_other_readable_actions() {
    let mut memory = mapping_memory();
    memory.node(0xc0000, 0x40000, "SelfHeal", "Frame");
    memory.node(0xd0000, 0xc0000, "Key", "TextLabel");
    memory.text(0xd0000 + offsets::gui_object::__text, "Hold E");
    memory.children(0xc0000, &[0xd0000]);
    memory.children(0x40000, &[0x50000, 0xc0000]);
    let field = 0x50000 + offsets::instance::__class_descriptor;
    memory.0.remove(&field);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert!(mapping.prompt_error.is_none());
    assert_eq!(mapping.prompts.len(), 2);
    assert_eq!(
        mapping.prompts[0].read(&memory),
        Err(ReadError::Class(field))
    );
    assert_eq!(mapping.prompts[1].action, Action::SelfHeal);
    assert_eq!(
        mapping.prompts[1].read(&memory),
        Ok(Some(Binding {
            key: Some(0x45),
            mode: Some(ViolenceDistrictInputMode::Hold),
            action: None
        }))
    );
}

#[test]
fn action_discovery_does_not_silently_drop_the_thirty_third_child() {
    let mut memory = mapping_memory();
    let mut children = Vec::new();
    for index in 0..32 {
        let address = 0x100000 + index * 0x10000;
        memory.node(address, 0x40000, "Other", "Frame");
        children.push(address);
    }
    children.push(0x50000);
    memory.children(0x40000, &children);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert!(mapping.prompt_error.is_none());
    assert_eq!(mapping.prompts.len(), 1);
    assert_eq!(mapping.prompts[0].action, Action::Pallet);
    let children = (0..257)
        .map(|index| 0x100000 + index * 0x10000)
        .collect::<Vec<_>>();
    memory.children(0x40000, &children);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(mapping.prompt_error, Some(ReadError::Discovery(0x40000)));
    assert!(mapping.prompts.is_empty());
}

#[test]
fn unreadable_action_names_keep_valid_sibling_offers_but_not_discovery_completeness() {
    let mut memory = mapping_memory();
    memory.node(0xc0000, 0x40000, "SelfHeal", "Frame");
    let field = 0xc0000 + offsets::instance::__name_container;
    memory.0.remove(&field);
    memory.children(0x40000, &[0xc0000, 0x50000]);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(mapping.prompt_error, Some(ReadError::Name(field)));
    assert_eq!(mapping.prompts.len(), 1);
    assert_eq!(mapping.prompts[0].action, Action::Pallet);
}

#[test]
fn decorative_non_gui_children_do_not_invalidate_a_readable_binding() {
    let mut memory = mapping_memory();
    memory.node(0xc0000, 0x50000, "UIStroke", "UIStroke");
    memory.children(0x50000, &[0xc0000, 0x60000]);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert!(mapping.prompt_error.is_none());
    assert_eq!(
        mapping.prompts[0].read(&memory).unwrap().unwrap().key,
        Some(0x20)
    );
}

}

}

mod __action_status {
const __actions: [&str; 5] = ["Parry", "Auto Crouch", "Attack", "Skill check", "Actions"];
const __issues: [&str; 7] = [
    "Input recovery",
    "Avatar",
    "Camera",
    "World depth",
    "Visuals",
    "World",
    "Auto Sprint",
];

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Failure {
    Observation(std::sync::Arc<str>),
    Input(String),
}

impl Failure {
    pub(super) fn input_failed(&self) -> bool {
        matches!(self, Self::Input(_))
    }
}

impl From<String> for Failure {
    fn from(error: String) -> Self {
        // only explicitly read-only failures may leave other input enabled.
        Self::Input(error)
    }
}

#[derive(Default)]
pub(super) struct Notes {
    values: [Option<String>; 5],
    failures: [Option<Failure>; 5],
    issues: [Option<String>; 7],
    text: String,
}

impl Notes {
    pub(super) fn update(
        &mut self,
        values: [Option<&str>; 5],
        results: [Result<(), Failure>; 5],
        issues: [Option<&str>; 7],
    ) {
        let failures = results.map(Result::err);
        if self
            .values
            .iter()
            .zip(values)
            .all(|(old, next)| old.as_deref() == next)
            && self.failures == failures
            && self
                .issues
                .iter()
                .zip(issues)
                .all(|(old, next)| old.as_deref() == next)
        {
            return;
        }
        for (old, next) in self.values.iter_mut().zip(values) {
            if old.as_deref() != next {
                *old = next.map(str::to_owned);
            }
        }
        self.failures = failures;
        for (old, next) in self.issues.iter_mut().zip(issues) {
            if old.as_deref() != next {
                *old = next.map(str::to_owned);
            }
        }
        self.text.clear();
        for (index, label) in __actions.into_iter().enumerate() {
            match &self.failures[index] {
                Some(Failure::Observation(error)) => {
                    append(&mut self.text, label, "Observer unavailable: ", error);
                    if let Some(value) = self.values[index].as_deref() {
                        append(&mut self.text, label, "", value);
                    }
                }
                Some(Failure::Input(error)) => {
                    append(&mut self.text, label, "Input failed: ", error)
                }
                None => {
                    if let Some(value) = self.values[index].as_deref() {
                        append(&mut self.text, label, "", value);
                    }
                }
            }
        }
        for (label, issue) in __issues.into_iter().zip(&self.issues) {
            if let Some(issue) = issue {
                append(&mut self.text, label, "", issue);
            }
        }
    }

    pub(super) fn result(&self) -> Result<(), String> {
        for (label, failure) in __actions.into_iter().zip(&self.failures) {
            if let Some(Failure::Input(error)) = failure {
                return Err(format!("{label} input failed: {error}"));
            }
        }
        Ok(())
    }

    pub(super) fn text(&self) -> &str {
        if self.text.is_empty() {
            "Gameplay automation disabled"
        } else {
            &self.text
        }
    }
}

fn append(text: &mut String, label: &str, prefix: &str, value: &str) {
    if !text.is_empty() {
        text.push_str(" | ");
    }
    text.push_str(label);
    text.push_str(": ");
    text.push_str(prefix);
    text.push_str(value);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_errors_block_input_but_observation_errors_do_not() {
        assert!(Failure::from("dispatch failed".to_owned()).input_failed());
        assert!(!Failure::Observation("reader failed".into()).input_failed());
    }

    #[test]
    fn each_failure_stays_with_its_feature_without_hiding_other_notes() {
        let mut notes = Notes::default();
        notes.update(
            [
                Some("Waiting"),
                Some("Crouching"),
                Some("Submitted"),
                Some("Tracking"),
                Some("Repairing"),
            ],
            [
                Err(Failure::Observation("reader failed".into())),
                Ok(()),
                Ok(()),
                Ok(()),
                Err("release failed".to_owned().into()),
            ],
            [
                None,
                Some("avatar failed"),
                Some("camera failed"),
                Some("depth failed"),
                Some("visuals failed"),
                Some("geometry failed"),
                None,
            ],
        );
        assert_eq!(
            notes.text(),
            "Parry: Observer unavailable: reader failed | Parry: Waiting | Auto Crouch: Crouching | Attack: Submitted | Skill check: Tracking | Actions: Input failed: release failed | Avatar: avatar failed | Camera: camera failed | World depth: depth failed | Visuals: visuals failed | World: geometry failed"
        );
        assert_eq!(
            notes.result(),
            Err("Actions input failed: release failed".into())
        );
    }

    #[test]
    fn observation_only_failure_does_not_abort_the_outer_world_update() {
        let mut notes = Notes::default();
        notes.update(
            [None; 5],
            [
                Err(Failure::Observation("reader failed".into())),
                Ok(()),
                Ok(()),
                Ok(()),
                Ok(()),
            ],
            [None; 7],
        );
        assert!(notes.result().is_ok());
        assert_eq!(notes.text(), "Parry: Observer unavailable: reader failed");
    }

    #[test]
    fn world_geometry_issues_do_not_block_other_input_and_clear_after_recovery() {
        let mut notes = Notes::default();
        let values = [None, None, None, None, Some("Waiting for interaction")];
        notes.update(
            values,
            std::array::from_fn(|_| Ok(())),
            [
                None,
                None,
                None,
                None,
                None,
                Some("geometry at 0x70000: unreadable part"),
                None,
            ],
        );
        assert!(notes.result().is_ok());
        assert_eq!(
            notes.text(),
            "Actions: Waiting for interaction | World: geometry at 0x70000: unreadable part"
        );
        notes.update(values, std::array::from_fn(|_| Ok(())), [None; 7]);
        assert!(notes.result().is_ok());
        assert_eq!(notes.text(), "Actions: Waiting for interaction");
    }

    #[test]
    fn changed_issues_refresh_the_cache_and_removed_failures_do_not_linger() {
        let mut notes = Notes::default();
        let values = [None, None, Some("Waiting"), None, None];
        notes.update(
            values,
            std::array::from_fn(|_| Ok(())),
            [None, None, Some("camera failed"), None, None, None, None],
        );
        let pointer = notes.text.as_ptr();
        let capacity = notes.text.capacity();
        notes.update(
            values,
            std::array::from_fn(|_| Ok(())),
            [None, None, Some("camera failed"), None, None, None, None],
        );
        assert_eq!(notes.text.as_ptr(), pointer);
        assert_eq!(notes.text.capacity(), capacity);
        notes.update(values, std::array::from_fn(|_| Ok(())), [None; 7]);
        assert_eq!(notes.text(), "Attack: Waiting");
        notes.update([None; 5], std::array::from_fn(|_| Ok(())), [None; 7]);
        assert_eq!(notes.text(), "Gameplay automation disabled");
        assert!(notes.result().is_ok());
    }

    #[test]
    fn dynamic_action_notes_survive_the_source_string_and_update_without_reallocating_when_unchanged()
     {
        let mut notes = Notes::default();
        {
            let value = String::from(
                "Pallet: No current Killer observation | Self Heal: No visible self-heal or recovery prompt",
            );
            notes.update(
                [None, None, None, None, Some(value.as_str())],
                std::array::from_fn(|_| Ok(())),
                [None; 7],
            );
        }
        assert!(notes.text().contains("Self Heal:"));
        let pointer = notes.text.as_ptr();
        let value = String::from(
            "Pallet: No current Killer observation | Self Heal: No visible self-heal or recovery prompt",
        );
        notes.update(
            [None, None, None, None, Some(value.as_str())],
            std::array::from_fn(|_| Ok(())),
            [None; 7],
        );
        assert_eq!(notes.text.as_ptr(), pointer);
        notes.update(
            [
                None,
                None,
                None,
                None,
                Some("Self Heal: Current life state does not allow self healing"),
            ],
            std::array::from_fn(|_| Ok(())),
            [None; 7],
        );
        assert!(!notes.text().contains("Pallet:"));
        assert!(notes.text().contains("Current life state"));
    }

    #[test]
    fn an_observation_failure_preserves_other_action_reasons_without_becoming_an_input_failure() {
        let mut notes = Notes::default();
        notes.update(
            [
                None,
                None,
                None,
                None,
                Some("Self Heal: No visible self-heal or recovery prompt"),
            ],
            [
                Ok(()),
                Ok(()),
                Ok(()),
                Ok(()),
                Err(Failure::Observation("Pallet prompt is unreadable".into())),
            ],
            [None; 7],
        );
        assert!(
            notes
                .text()
                .contains("Observer unavailable: Pallet prompt is unreadable")
        );
        assert!(
            notes
                .text()
                .contains("Self Heal: No visible self-heal or recovery prompt")
        );
        assert!(notes.result().is_ok());
    }
}

}

mod __action_target {
use crate::services::players::{PlayerLifeState, PlayerRosterSnapshot, PlayerSnapshot};
use crate::services::world::{PalletState, WorldEntityKind, WorldSnapshot};
use crate::settings::ViolenceDistrictSettings;

use super::__action_types::{Action, Offer, Target, current_player, fresh, fresh_state};
use super::player_role::{ViolenceDistrictRole, detect_player_role};

const __pallet_input_range_max: f32 = 20.0;

mod __pallet_target {
use super::*;

use crate::services::world::{WorldEntitySnapshot, WorldPartGeometry};
use crate::shared::shared_math::Vec3;

const __pallet_threat_range: f32 = 16.0;

pub(super) fn check_threat(
    local: &PlayerSnapshot,
    roster: &PlayerRosterSnapshot,
    pallet: &WorldEntitySnapshot,
    now_ms: u64,
) -> Result<(), &'static str> {

    let mut current = false;
    let mut located = false;
    let nearby = roster.players.iter().any(|player| {
        if !current_player(roster, player, now_ms)
            || !fresh_state(player.state_updated_at_ms, now_ms)
            || !super::super::player_role::can_act(player)
            || detect_player_role(player) != ViolenceDistrictRole::Killer
            || player.key == local.key
            || player.character_address == local.character_address
        {
            return false;
        }
        current = true;
        let Some(distance) = player
            .position
            .and_then(|point| pallet_distance(point, pallet))
            .filter(|distance| distance.is_finite())
        else {
            return false;
        };
        located = true;
        distance <= __pallet_threat_range
    });
    if nearby {
        Ok(())
    } else if !current {
        Err("No current Killer observation")
    } else if !located {
        Err("Current Killer position is unavailable")
    } else {
        Err("Killer is outside the automatic pallet threat range")
    }

}

fn pallet_distance(point: Vec3, pallet: &WorldEntitySnapshot) -> Option<f32> {

    if !valid_point(point) {
        return None;
    }
    pallet
        .geometry
        .iter()
        .filter_map(|part| part_distance(point, part))
        .min_by(f32::total_cmp)
        .or_else(|| valid_point(pallet.position).then(|| point.distance(pallet.position)))

}

fn part_distance(point: Vec3, part: &WorldPartGeometry) -> Option<f32> {

    if !valid_point(part.position)
        || !part.rotation.data.into_iter().all(f32::is_finite)
        || ![part.size.x, part.size.y, part.size.z]
            .into_iter()
            .all(|value| value.is_finite() && value > 0.0)
    {
        return None;
    }
    let offset = Vec3 {
        x: point.x - part.position.x,
        y: point.y - part.position.y,
        z: point.z - part.position.z,
    };
    let local = Vec3 {
        x: offset.x * part.rotation.data[0]
            + offset.y * part.rotation.data[3]
            + offset.z * part.rotation.data[6],
        y: offset.x * part.rotation.data[1]
            + offset.y * part.rotation.data[4]
            + offset.z * part.rotation.data[7],
        z: offset.x * part.rotation.data[2]
            + offset.y * part.rotation.data[5]
            + offset.z * part.rotation.data[8],
    };
    let delta = Vec3 {
        x: (local.x.abs() - part.size.x * 0.5).max(0.0),
        y: (local.y.abs() - part.size.y * 0.5).max(0.0),
        z: (local.z.abs() - part.size.z * 0.5).max(0.0),
    };
    Some(delta.distance(Vec3::default()))

}

fn valid_point(point: Vec3) -> bool {

    [point.x, point.y, point.z].into_iter().all(f32::is_finite)

}
}

impl Action {
    pub(super) fn check_local(
        self,
        local: &PlayerSnapshot,
        now_ms: u64,
    ) -> Result<(), &'static str> {
        self.check_state(local, now_ms, false)
    }

    pub(super) fn check_outcome(
        self,
        local: &PlayerSnapshot,
        now_ms: u64,
    ) -> Result<(), &'static str> {
        self.check_state(local, now_ms, true)
    }

    pub(super) fn check_offer_local(
        self,
        offer: Offer,
        local: &PlayerSnapshot,
        now_ms: u64,
    ) -> Result<(), &'static str> {
        if offer.source {
            self.check_local(local, now_ms)
        } else {
            self.check_prompt(local, now_ms)
        }
    }

    pub(super) fn check_offer_outcome(
        self,
        offer: Offer,
        local: &PlayerSnapshot,
        now_ms: u64,
    ) -> Result<(), &'static str> {
        if offer.source {
            self.check_outcome(local, now_ms)
        } else {
            self.check_prompt(local, now_ms)
        }
    }

    fn check_state(
        self,
        local: &PlayerSnapshot,
        now_ms: u64,
        outcome: bool,
    ) -> Result<(), &'static str> {
        if !fresh(local.updated_at_ms, now_ms) {
            return Err("Local motion snapshot is unavailable or stale");
        }
        if !fresh_state(local.state_updated_at_ms, now_ms) {
            return Err("Local state snapshot is unavailable or stale");
        }
        if local.key.player_address == 0
            || local.key.generation == 0
            || local.character_address == 0
        {
            return Err("Current character is unavailable");
        }
        let recovering = matches!(
            (self, local.life_state),
            (Self::SelfHeal, PlayerLifeState::Downed)
                | (Self::SelfRescue, PlayerLifeState::Hooked)
                | (Self::Wiggle, PlayerLifeState::Carried)
        );
        if !local.health.is_finite() || (local.health <= 0.0 && !recovering) {
            return Err("Current health is unavailable or depleted");
        }
        let role = detect_player_role(local);
        let killer_action = matches!(self, Self::Carry | Self::Hook | Self::Lunge | Self::Kick | Self::Break | Self::Destroy)
            || (self == Self::Vault && role == ViolenceDistrictRole::Killer);
        if killer_action && role != ViolenceDistrictRole::Killer {
            return Err("Requires the Killer role");
        }
        if !killer_action && role != ViolenceDistrictRole::Survivor {
            return Err("Requires the Survivor role");
        }
        let ordinary = super::player_role::can_act(local);
        let recovered = matches!(
            local.life_state,
            PlayerLifeState::Alive | PlayerLifeState::Injured | PlayerLifeState::Downed
        );
        let eligible = match self {
            Self::SelfRescue => {
                local.life_state == PlayerLifeState::Hooked || (outcome && recovered)
            }
            Self::Wiggle => local.life_state == PlayerLifeState::Carried || (outcome && recovered),
            Self::SelfHeal => {
                matches!(
                    local.life_state,
                    PlayerLifeState::Injured | PlayerLifeState::Downed
                ) || (outcome && local.life_state == PlayerLifeState::Alive)
            }
            _ => ordinary,
        };
        if eligible {
            Ok(())
        } else {
            Err(match self {
                Self::SelfHeal => "Current life state does not allow self healing",
                Self::SelfRescue => "Current life state does not allow self unhooking",
                Self::Wiggle => "Current life state does not allow wiggling",
                _ => "Current life state does not allow this action",
            })
        }
    }

    pub(super) fn candidate(
        self,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        settings: &ViolenceDistrictSettings,
        now_ms: u64,
        current: Option<Target>,
    ) -> Result<Target, &'static str> {
        self.candidate_with_fallback(local, roster, world, settings, now_ms, current, None)
    }

    pub(super) fn check_prompt(
        self,
        local: &PlayerSnapshot,
        now_ms: u64,
    ) -> Result<(), &'static str> {
        if matches!(self, Self::Kick | Self::Break | Self::Destroy) {
            self.check_local(local, now_ms)?;
            if local.control.carrying != Some(false)
                || local.control.stunned == Some(true)
                || local.control.immobile == Some(true)
            {
                return Err("Requires a free, active Killer without a carried survivor");
            }
        }
        if !fresh(local.updated_at_ms, now_ms) {
            return Err("Local motion snapshot is unavailable or stale");
        }
        if local.state_updated_at_ms > now_ms {
            return Err("Local state snapshot is unavailable or stale");
        }
        if local.key.player_address == 0
            || local.key.generation == 0
            || local.character_address == 0
        {
            return Err("Current character is unavailable");
        }
        let recovering = matches!(self, Self::SelfHeal | Self::SelfRescue | Self::Wiggle);
        if !local.health.is_finite() || (local.health <= 0.0 && !recovering) {
            return Err("Current health is unavailable or depleted");
        }
        let role = detect_player_role(local);
        if role != ViolenceDistrictRole::Unknown
            || local
                .team_name
                .as_deref()
                .is_some_and(|name| !name.trim().is_empty())
        {
            let killer_action = matches!(self, Self::Carry | Self::Hook | Self::Lunge | Self::Kick | Self::Break | Self::Destroy)
                || (self == Self::Vault && role == ViolenceDistrictRole::Killer);
            if killer_action && role != ViolenceDistrictRole::Killer {
                return Err("Requires the Killer role");
            }
            if !killer_action && role != ViolenceDistrictRole::Survivor {
                return Err("Requires the Survivor role");
            }
        }
        if fresh_state(local.state_updated_at_ms, now_ms)
            && matches!(
                local.life_state,
                PlayerLifeState::Downed | PlayerLifeState::Carried | PlayerLifeState::Hooked
            )
        {
            return self.check_state(local, now_ms, false);
        }
        Ok(())
    }

    pub(super) fn offered_candidate(
        self,
        offer: Offer,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        settings: &ViolenceDistrictSettings,
        now_ms: u64,
    ) -> Result<Target, &'static str> {
        let fallback = (!offer.source
            && !matches!(self, Self::Pallet | Self::Kick | Self::Break | Self::Destroy))
        .then_some(Target::Prompt(offer.prompt, offer.generation));
        self.candidate_with_fallback(local, roster, world, settings, now_ms, None, fallback)
    }

    fn candidate_with_fallback(
        self,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        settings: &ViolenceDistrictSettings,
        now_ms: u64,
        current: Option<Target>,
        fallback: Option<Target>,
    ) -> Result<Target, &'static str> {
        if matches!(self, Self::SelfHeal | Self::SelfRescue | Self::Wiggle) {
            return Ok(Target::Player(local.key, local.character_address));
        }
        if let Some(Target::Prompt(_, _)) = current
            && !matches!(self, Self::Pallet | Self::Kick | Self::Break | Self::Destroy)
        {
            return Ok(current.unwrap());
        }
        let Some(position) = local.position else {
            return fallback.ok_or("Current player position is unavailable");
        };
        if ![position.x, position.y, position.z]
            .into_iter()
            .all(f32::is_finite)
        {
            return fallback.ok_or("Current player position is invalid");
        }
        let configured_range = self.range(settings);
        let range = if self == Self::Pallet && fallback.is_none() {
            configured_range.min(__pallet_input_range_max)
        } else {
            configured_range
        };
        if !range.is_finite() || !(1.0..=50.0).contains(&range) {
            return Err("Configured action range is invalid");
        }
        if matches!(self, Self::Heal | Self::Rescue | Self::Carry) {
            let player = roster
                .players
                .iter()
                .filter(|player| {
                    current_player(roster, player, now_ms)
                        && player.key != local.key
                        && player.character_address != local.character_address
                        && detect_player_role(player) == ViolenceDistrictRole::Survivor
                        && player.health.is_finite()
                        && (player.health > 0.0
                            || matches!(
                                (self, player.life_state),
                                (Self::Heal | Self::Carry, PlayerLifeState::Downed)
                            ))
                        && fresh_state(player.state_updated_at_ms, now_ms)
                        && player
                            .position
                            .is_some_and(|point| position.distance(point) <= range)
                        && match self {
                            Self::Heal => matches!(
                                player.life_state,
                                PlayerLifeState::Injured | PlayerLifeState::Downed
                            ),
                            Self::Rescue => player.life_state == PlayerLifeState::Hooked,
                            Self::Carry => player.life_state == PlayerLifeState::Downed,
                            _ => false,
                        }
                })
                .min_by(|left, right| {
                    let left_current =
                        current == Some(Target::Player(left.key, left.character_address));
                    let right_current =
                        current == Some(Target::Player(right.key, right.character_address));
                    right_current
                        .cmp(&left_current)
                        .then_with(|| {
                            position
                                .distance(left.position.unwrap())
                                .total_cmp(&position.distance(right.position.unwrap()))
                        })
                        .then_with(|| left.character_address.cmp(&right.character_address))
                });
            let Some(player) = player else {
                return fallback.ok_or("No eligible player target within the configured range");
            };
            return Ok(Target::Player(player.key, player.character_address));
        }
        let Some(world) = world.filter(|snapshot| snapshot.fresh(now_ms)) else {
            return fallback.ok_or("World snapshot is unavailable or stale");
        };
        let kind = match self {
            Self::Repair | Self::Kick => WorldEntityKind::Generator,
            Self::Pallet | Self::Slide | Self::Break => WorldEntityKind::Pallet,
            Self::Vault => WorldEntityKind::Window,
            Self::Gate => WorldEntityKind::ExitGate,
            Self::Hook => WorldEntityKind::Hook,
            _ => return Err("This action does not use a world target"),
        };
        let mut matching = false;
        let mut nearby = false;
        let entity = world
            .entities
            .iter()
            .filter(|entity| {
                if entity.kind != kind {
                    return false;
                }
                matching = true;
                if !(position.distance(entity.position) <= range) {
                    return false;
                }
                nearby = true;
                match self {
                    Self::Repair => entity
                        .generator_progress
                        .is_none_or(|progress| progress < 1.0),
                    Self::Pallet => entity.pallet_state == Some(PalletState::Available),
                    Self::Slide => entity.pallet_state == Some(PalletState::Dropped),
                    Self::Break => entity.pallet_state == Some(PalletState::Dropped),
                    Self::Kick => entity.generator_progress.is_some_and(|progress| {
                        progress.is_finite() && progress > 0.0 && progress < 1.0
                    }),
                    _ => true,
                }
            })
            .min_by(|left, right| {
                let left_current = current == Some(Target::World(left.key));
                let right_current = current == Some(Target::World(right.key));
                right_current
                    .cmp(&left_current)
                    .then_with(|| {
                        position
                            .distance(left.position)
                            .total_cmp(&position.distance(right.position))
                    })
                    .then_with(|| left.key.address.cmp(&right.key.address))
            });
        let Some(entity) = entity else {
            let reason = if !matching {
                "No matching entity in the current world"
            } else if !nearby {
                "No matching world target within the configured range"
            } else {
                match self {
                    Self::Repair => "No unfinished generator within Generator Range",
                    Self::Pallet => "No available pallet within Pallet Range",
                    Self::Slide => "No dropped pallet within Vault Range",
                    _ => "No eligible world target within the configured range",
                }
            };
            return fallback.ok_or(reason);
        };
        if self == Self::Pallet {
            __pallet_target::check_threat(local, roster, entity, now_ms)?;
        }
        // this is an attempt candidate; the custom prompt does not prove which target the game chose.
        Ok(Target::World(entity.key))
    }
}

}

mod __action_types {
use crate::services::players::{
    PlayerKey, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
};
use crate::services::world::{WorldEntityKey, WorldSnapshot};
use crate::settings::{
    ViolenceDistrictBinding, ViolenceDistrictInputMode, ViolenceDistrictSettings,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) enum Action {
    Repair,
    Heal,
    SelfHeal,
    Rescue,
    SelfRescue,
    Pallet,
    Slide,
    Vault,
    Gate,
    Carry,
    Hook,
    Kick,
    Break,
    Destroy,
    Wiggle,
    Lunge,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) enum Target {
    Player(PlayerKey, usize),
    World(WorldEntityKey),
    Prompt(usize, u64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Offer {
    pub action: Action,
    pub prompt: usize,
    pub generation: u64,
    pub key: Option<u16>,
    pub mode: Option<ViolenceDistrictInputMode>,
    pub source: bool,
}

impl Action {
    pub(super) fn prompt(name: &str) -> Option<Self> {
        Some(match name {
            "GeneratorRepair" => Self::Repair,
            "PlayerHeal" => Self::Heal,
            "SelfHeal" | "Recover" => Self::SelfHeal,
            "FreePlayer" => Self::Rescue,
            "FreeYourself" => Self::SelfRescue,
            "PalletDropPromptGui" => Self::Pallet,
            "PalletSlidePromptGui" => Self::Slide,
            "VaultPromptGui" => Self::Vault,
            "Exit" => Self::Gate,
            "Carry" => Self::Carry,
            "Hook" => Self::Hook,
            "Destroy" | "Destroy2" => Self::Destroy,
            "Wiggle" | "WigglePromptGui" => Self::Wiggle,
            _ => return None,
        })
    }

    pub(super) fn progress(text: &str) -> Option<Self> {
        Some(
            match text
                .trim()
                .trim_end_matches('.')
                .trim()
                .to_ascii_uppercase()
                .as_str()
            {
                "REPAIR" | "REPAIRING" | "REPAIRING GENERATOR" => Self::Repair,
                "HEALING" | "HEALING PLAYER" => Self::Heal,
                "SELF HEALING" | "RECOVERING" => Self::SelfHeal,
                "UNHOOKING" | "RESCUING" => Self::Rescue,
                "FREEING YOURSELF" | "SELF RESCUE" => Self::SelfRescue,
                "OPENING EXIT" | "OPENING EXIT GATE" | "OPENING GATE" => Self::Gate,
                "PICKING UP" | "CARRYING" => Self::Carry,
                "HOOKING" => Self::Hook,
                "DESTROYING" => Self::Destroy,
                "WIGGLE" | "WIGGLING" => Self::Wiggle,
                _ => return None,
            },
        )
    }

    pub(super) fn enabled(self, settings: &ViolenceDistrictSettings) -> bool {
        match self {
            Self::Repair => settings.world.auto_generator,
            Self::Heal => settings.world.auto_heal_teammates,
            Self::SelfHeal => settings.world.auto_self_heal,
            Self::Rescue => settings.world.auto_unhook,
            Self::SelfRescue => settings.world.auto_self_unhook,
            Self::Pallet => settings.world.auto_pallet,
            Self::Slide | Self::Vault => settings.world.auto_vault,
            Self::Gate => settings.world.auto_open_exit_gate,
            Self::Carry => settings.combat.auto_carry,
            Self::Hook => settings.combat.auto_hook,
            Self::Kick => settings.combat.auto_kick,
            Self::Break => settings.combat.auto_break,
            Self::Destroy => false,
            Self::Wiggle => settings.player.auto_wiggle,
            Self::Lunge => settings.combat.lunge_assist,
        }
    }

    pub(super) fn binding(self, settings: &ViolenceDistrictSettings) -> ViolenceDistrictBinding {
        match self {
            Self::Repair => settings.bindings.repair,
            Self::Heal => settings.bindings.heal,
            Self::SelfHeal => settings.bindings.self_heal,
            Self::Rescue => settings.bindings.rescue,
            Self::SelfRescue => settings.bindings.self_rescue,
            Self::Pallet => settings.bindings.pallet,
            Self::Slide | Self::Vault => settings.bindings.vault,
            Self::Gate => settings.bindings.gate,
            Self::Carry => settings.bindings.carry,
            Self::Hook => settings.bindings.hook,
            Self::Kick => settings.bindings.kick,
            Self::Break => settings.bindings.break_pallet,
            Self::Destroy => ViolenceDistrictBinding::default(),
            Self::Wiggle => settings.bindings.wiggle,
            Self::Lunge => settings.bindings.lunge,
        }
    }

    pub(super) fn range(self, settings: &ViolenceDistrictSettings) -> f32 {
        match self {
            Self::Repair | Self::Kick => settings.world.generator_range,
            Self::Heal | Self::SelfHeal => settings.world.heal_range,
            Self::Rescue | Self::SelfRescue | Self::Carry | Self::Hook => {
                settings.world.unhook_range
            }
            Self::Pallet | Self::Break => settings.world.pallet_range,
            Self::Destroy => 0.0,
            Self::Slide | Self::Vault => settings.world.vault_range,
            Self::Gate => settings.world.exit_gate_range,
            Self::Lunge => settings.combat.lunge_distance,
            Self::Wiggle => 0.0,
        }
    }

    pub(super) fn resolve_binding(
        self,
        settings: &ViolenceDistrictSettings,
        offer: Offer,
    ) -> ViolenceDistrictBinding {
        let configured = self.binding(settings);
        let mut binding = match (offer.key, offer.mode) {
            (Some(key), Some(mode))
                if (1..=254).contains(&key) && mode != ViolenceDistrictInputMode::Prompt =>
            {
                ViolenceDistrictBinding {
                    key,
                    mode,
                    hold_ms: configured.hold_ms,
                }
            }
            _ => configured,
        };
        if !offer.source
            && (matches!(self, Self::Heal | Self::SelfHeal)
                || (self == Self::Repair && offer.key == Some(0x01)))
            && configured.key == 0
            && binding.key == 0
            && (offer.key.is_none() || offer.key == Some(0x01))
        {
            let mode = offer.mode.unwrap_or(ViolenceDistrictInputMode::Hold);
            if mode != ViolenceDistrictInputMode::Prompt {
                binding = ViolenceDistrictBinding {
                    key: offer.key.unwrap_or(0x01),
                    mode,
                    hold_ms: configured.hold_ms,
                };
            }
        }
        if offer.source && matches!(self, Self::Pallet | Self::Carry | Self::Hook) {
            if binding.key == 0 {
                binding.key = 0x20;
            }
            if binding.mode == ViolenceDistrictInputMode::Prompt {
                binding.mode = ViolenceDistrictInputMode::Press;
            }
        }
        if offer.source && self == Self::SelfRescue {
            if binding.key == 0 {
                binding.key = 0x01;
            }
            if binding.mode == ViolenceDistrictInputMode::Prompt {
                binding.mode = ViolenceDistrictInputMode::Press;
            }
        }
        if self == Self::Lunge && binding.mode == ViolenceDistrictInputMode::Hold {
            binding.mode = ViolenceDistrictInputMode::Timed;
        }
        binding
    }

    pub(super) fn check_binding(
        self,
        settings: &ViolenceDistrictSettings,
        offer: Offer,
    ) -> Result<ViolenceDistrictBinding, &'static str> {
        let binding = self.resolve_binding(settings, offer);
        if !(1..=254).contains(&binding.key) {
            return Err("Action key is invalid; set its binding to match the game");
        }
        if binding.mode == ViolenceDistrictInputMode::Prompt {
            return Err("Action input mode is unreadable; select Press, Hold, or Timed Hold");
        }
        if !(15..=10_000).contains(&binding.hold_ms) {
            return Err("Configured action hold duration is invalid");
        }
        Ok(binding)
    }

    pub(super) fn priority(self) -> u8 {
        match self {
            Self::SelfRescue => 0,
            Self::Wiggle => 1,
            Self::Pallet => 2,
            Self::Slide | Self::Vault => 3,
            Self::Rescue => 4,
            Self::Hook => 5,
            Self::Carry => 6,
            Self::SelfHeal => 7,
            Self::Heal => 8,
            Self::Gate => 9,
            Self::Repair => 10,
            Self::Lunge => 11,
            Self::Break => 9,
            Self::Kick => 10,
            Self::Destroy => u8::MAX,
        }
    }

    pub(super) fn press_ms(self) -> u16 {
        match self {
            Self::Pallet => 50,
            Self::Hook => 40,
            Self::Carry => 30,
            _ => 30,
        }
    }

    pub(super) fn repeat_press(self) -> Option<(u64, u64)> {
        match self {
            Self::Pallet => Some((1_500, 1_700)),
            Self::Carry => Some((60, 1_200)),
            Self::Hook => Some((80, 800)),
            Self::Wiggle => Some((100, u64::MAX)),
            _ => None,
        }
    }

    pub(super) fn eligible(self, local: &PlayerSnapshot, now_ms: u64) -> bool {
        self.check_local(local, now_ms).is_ok()
    }

    pub(super) fn target(
        self,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        settings: &ViolenceDistrictSettings,
        now_ms: u64,
        current: Option<Target>,
    ) -> Option<Target> {
        self.candidate(local, roster, world, settings, now_ms, current)
            .ok()
    }

    pub(super) fn continues(self, progress: Option<Self>) -> bool {
        progress == Some(self)
            || (self == Self::SelfHeal && progress == Some(Self::Heal))
            || (matches!(self, Self::Kick | Self::Break) && progress == Some(Self::Destroy))
    }
}

pub(super) fn current_player(
    roster: &PlayerRosterSnapshot,
    player: &PlayerSnapshot,
    now_ms: u64,
) -> bool {
    roster.status == PlayerRosterStatus::Ready
        && roster.sequence != 0
        && fresh(roster.updated_at_ms, now_ms)
        && player.sequence == roster.sequence
        && player.updated_at_ms == roster.updated_at_ms
        && player.key.player_address != 0
        && player.key.generation != 0
        && player.character_address != 0
}

pub(super) fn fresh(timestamp: u64, now_ms: u64) -> bool {
    timestamp != 0 && timestamp <= now_ms && now_ms - timestamp <= 100
}

pub(super) fn fresh_state(timestamp: u64, now_ms: u64) -> bool {
    timestamp != 0 && timestamp <= now_ms && now_ms - timestamp <= 500
}

pub(super) fn any_action(settings: &ViolenceDistrictSettings) -> bool {
    settings.combat.lunge_assist || prompt_actions(settings)
}

pub(super) fn prompt_actions(settings: &ViolenceDistrictSettings) -> bool {
    [
        Action::Repair,
        Action::Heal,
        Action::SelfHeal,
        Action::Rescue,
        Action::SelfRescue,
        Action::Pallet,
        Action::Vault,
        Action::Gate,
        Action::Carry,
        Action::Hook,
        Action::Kick,
        Action::Break,
        Action::Wiggle,
    ]
    .into_iter()
    .any(|action| action.enabled(settings))
}

pub(super) fn check_action(action: Action) -> bool {
    matches!(
        action,
        Action::Repair | Action::Heal | Action::SelfHeal | Action::Wiggle
    )
}

#[cfg(test)]
mod tests {
use std::sync::Arc;

use crate::services::players::PlayerLifeState;
use crate::services::world::{PalletState, WorldEntityKind};
use crate::settings::ViolenceDistrictInputMode as Mode;
use crate::shared::shared_math::Vec3;

use super::*;

const __actions: [Action; 13] = [
    Action::Repair,
    Action::Heal,
    Action::SelfHeal,
    Action::Rescue,
    Action::SelfRescue,
    Action::Pallet,
    Action::Slide,
    Action::Vault,
    Action::Gate,
    Action::Carry,
    Action::Hook,
    Action::Wiggle,
    Action::Lunge,
];

#[test]
fn item_pickup_and_putdown_prompts_do_not_trigger_survivor_carry() {
    assert_eq!(Action::prompt("Carry"), Some(Action::Carry));
    assert_eq!(Action::prompt("pickup"), None);
    assert_eq!(Action::prompt("putdown"), None);
}

#[test]
fn live_progress_labels_map_to_their_action() {
    assert_eq!(Action::progress("REPAIR"), Some(Action::Repair));
    assert_eq!(Action::progress("WIGGLE"), Some(Action::Wiggle));
    assert_eq!(Action::progress("WIGGLING"), Some(Action::Wiggle));
    assert_eq!(Action::progress("RECOVERING..."), Some(Action::SelfHeal));
}

#[test]
fn repeated_actions_keep_their_own_submit_cadence() {
    assert_eq!(Action::Carry.repeat_press(), Some((60, 1_200)));
    assert_eq!(Action::Hook.repeat_press(), Some((80, 800)));
    assert_eq!(Action::Wiggle.repeat_press(), Some((100, u64::MAX)));
    assert_eq!(Action::Pallet.repeat_press(), Some((1_500, 1_700)));
}

fn offer(action: Action) -> Offer {
    Offer {
        action,
        prompt: 0x1000,
        generation: 1,
        key: None,
        mode: None,
        source: false,
    }
}

fn player(id: usize, x: f32) -> PlayerSnapshot {
    PlayerSnapshot {
        key: PlayerKey {
            player_address: id,
            generation: 1,
        },
        character_address: id + 0x1000,
        team_name: Some("Survivors".into()),
        life_state: PlayerLifeState::Alive,
        health: 100.0,
        max_health: 100.0,
        sequence: 1,
        updated_at_ms: 1_000,
        state_updated_at_ms: 1_000,
        position: Some(Vec3 { x, y: 0.0, z: 0.0 }),
        ..Default::default()
    }
}

#[test]
fn unreadable_prompts_do_not_invent_action_bindings() {
    let settings = ViolenceDistrictSettings::default();
    for action in __actions {
        if matches!(action, Action::Heal | Action::SelfHeal) {
            continue;
        }
        let binding = action.resolve_binding(&settings, offer(action));
        assert_eq!((binding.key, binding.mode), (0, Mode::Prompt), "{action:?}");
        assert!(action.check_binding(&settings, offer(action)).is_err());
    }
}

#[test]
fn healing_prompts_use_the_verified_left_mouse_hold_when_the_binding_is_missing() {
    let settings = ViolenceDistrictSettings::default();
    for action in [Action::Heal, Action::SelfHeal] {
        for (key, mode) in [(None, None), (Some(0x01), None), (None, Some(Mode::Hold))] {
            let offered = Offer {
                key,
                mode,
                ..offer(action)
            };
            let binding = action.resolve_binding(&settings, offered);
            assert_eq!((binding.key, binding.mode), (0x01, Mode::Hold));
            assert_eq!(action.check_binding(&settings, offered), Ok(binding));
        }
    }
}

#[test]
fn repair_uses_the_confirmed_mouse_hold_only_with_its_current_icon() {

    let mut settings = ViolenceDistrictSettings::default();
    let mut prompt = Offer {
        key: Some(0x01),
        ..offer(Action::Repair)
    };
    let binding = Action::Repair.check_binding(&settings, prompt).unwrap();
    assert_eq!((binding.key, binding.mode), (0x01, Mode::Hold));

    prompt.source = true;
    assert!(Action::Repair.check_binding(&settings, prompt).is_err());
    prompt.source = false;
    prompt.key = None;
    assert!(Action::Repair.check_binding(&settings, prompt).is_err());
    prompt.key = Some(0x45);
    assert!(Action::Repair.check_binding(&settings, prompt).is_err());

    prompt.key = Some(0x01);
    settings.bindings.repair = ViolenceDistrictBinding {
        key: 0x46,
        mode: Mode::Timed,
        hold_ms: 750,
    };
    assert_eq!(
        Action::Repair.check_binding(&settings, prompt),
        Ok(settings.bindings.repair)
    );

}

#[test]
fn source_space_actions_use_the_direct_external_fallback() {
    let settings = ViolenceDistrictSettings::default();
    for action in [Action::Pallet, Action::Carry, Action::Hook] {
        let mut offered = offer(action);
        offered.source = true;

        let binding = action.resolve_binding(&settings, offered);

        assert_eq!((binding.key, binding.mode), (0x20, Mode::Press));
        assert_eq!(action.check_binding(&settings, offered), Ok(binding));
    }
}

#[test]
fn source_self_rescue_uses_the_observed_left_mouse_press() {
    let settings = ViolenceDistrictSettings::default();
    let mut offered = offer(Action::SelfRescue);
    offered.source = true;

    let binding = Action::SelfRescue.resolve_binding(&settings, offered);

    assert_eq!((binding.key, binding.mode), (0x01, Mode::Press));
    assert_eq!(
        Action::SelfRescue.check_binding(&settings, offered),
        Ok(binding)
    );
}

#[test]
fn complete_current_prompt_wins_without_mixing_partial_binding_fields() {
    let mut settings = ViolenceDistrictSettings::default();
    let mut prompt = offer(Action::Repair);
    prompt.key = Some(0x45);
    assert!(Action::Repair.check_binding(&settings, prompt).is_err());
    prompt.mode = Some(Mode::Hold);
    let binding = Action::Repair.resolve_binding(&settings, prompt);
    assert_eq!((binding.key, binding.mode), (0x45, Mode::Hold));
    assert_eq!(Action::Repair.check_binding(&settings, prompt), Ok(binding));
    settings.bindings.repair = ViolenceDistrictBinding {
        key: 0x46,
        mode: Mode::Timed,
        hold_ms: 750,
    };
    assert_eq!(
        Action::Repair.resolve_binding(&settings, prompt),
        ViolenceDistrictBinding {
            key: 0x45,
            mode: Mode::Hold,
            hold_ms: 750,
        }
    );
    prompt.mode = None;
    assert_eq!(
        Action::Repair.resolve_binding(&settings, prompt),
        settings.bindings.repair
    );
    prompt.key = None;
    prompt.mode = Some(Mode::Hold);
    assert_eq!(
        Action::Repair.resolve_binding(&settings, prompt),
        settings.bindings.repair
    );
    settings.bindings.lunge.key = 0x01;
    settings.bindings.lunge.mode = Mode::Hold;
    assert_eq!(
        Action::Lunge
            .resolve_binding(&settings, offer(Action::Lunge))
            .mode,
        Mode::Timed
    );
}

#[test]
fn unknown_survivor_state_blocks_source_actions_but_killer_actions_stay_usable() {
    let mut local = player(1, 0.0);
    local.life_state = PlayerLifeState::Unknown;
    assert!(
        __actions
            .into_iter()
            .all(|action| !action.eligible(&local, 1_000))
    );
    assert_eq!(local.life_state, PlayerLifeState::Unknown);
    assert!(
        Action::Heal
            .check_offer_local(offer(Action::Heal), &local, 1_000)
            .is_ok()
    );
    local.team_name = Some("Killer".into());
    for action in [Action::Carry, Action::Hook, Action::Lunge, Action::Vault] {
        assert!(action.eligible(&local, 1_000), "{action:?}");
    }
    assert!(
        Action::Carry
            .check_offer_local(offer(Action::Carry), &local, 1_000)
            .is_ok()
    );
    local.team_name = Some("Survivors".into());
    local.life_state = PlayerLifeState::Alive;
    local.state_updated_at_ms = 501;
    assert!(Action::Repair.eligible(&local, 1_000));
    local.state_updated_at_ms = 499;
    assert!(!Action::Repair.eligible(&local, 1_000));
    local.state_updated_at_ms = 1_000;
    local.health = 0.0;
    assert!(!Action::Repair.eligible(&local, 1_000));
}

#[test]
fn an_unknown_role_does_not_block_an_exact_current_prompt() {
    let mut local = player(1, 0.0);
    local.team_name = None;
    local.life_state = PlayerLifeState::Unknown;
    for action in [
        Action::Repair,
        Action::Heal,
        Action::SelfHeal,
        Action::Pallet,
        Action::Wiggle,
    ] {
        assert!(
            action
                .check_offer_local(offer(action), &local, 1_000)
                .is_ok(),
            "{action:?}"
        );
    }
    assert!(Action::Repair.check_local(&local, 1_000).is_err());
    local.team_name = Some("Killer".into());
    assert!(
        Action::Repair
            .check_offer_local(offer(Action::Repair), &local, 1_000)
            .is_err()
    );
    local.team_name = Some("Survivors".into());
    assert!(
        Action::Carry
            .check_offer_local(offer(Action::Carry), &local, 1_000)
            .is_err()
    );
}

#[test]
fn observed_prompt_outcomes_keep_unknown_state_usable_but_source_outcomes_stay_strict() {
    let mut local = player(1, 0.0);
    local.team_name = None;
    local.life_state = PlayerLifeState::Unknown;
    local.health = 0.0;
    for action in [Action::SelfHeal, Action::Wiggle] {
        let observed = offer(action);
        assert!(action.check_offer_outcome(observed, &local, 1_000).is_ok());

        let mut source = observed;
        source.source = true;
        assert!(action.check_offer_outcome(source, &local, 1_000).is_err());
    }

    local.health = 100.0;
    let observed = offer(Action::Repair);
    assert!(
        Action::Repair
            .check_offer_outcome(observed, &local, 1_000)
            .is_ok()
    );
    let mut source = observed;
    source.source = true;
    assert!(
        Action::Repair
            .check_offer_outcome(source, &local, 1_000)
            .is_err()
    );
}

#[test]
fn known_incapacity_only_allows_its_matching_escape_or_recovery_action() {
    let mut local = player(1, 0.0);
    for state in [
        PlayerLifeState::Downed,
        PlayerLifeState::Carried,
        PlayerLifeState::Hooked,
    ] {
        local.life_state = state;
        local.health = 0.0;
        for action in [
            Action::Repair,
            Action::Heal,
            Action::Pallet,
            Action::Slide,
            Action::Vault,
            Action::Gate,
        ] {
            assert!(
                !action.eligible(&local, 1_000),
                "{action:?} during {state:?}"
            );
        }
        assert_eq!(
            Action::SelfHeal.eligible(&local, 1_000),
            state == PlayerLifeState::Downed
        );
        assert_eq!(
            Action::SelfRescue.eligible(&local, 1_000),
            state == PlayerLifeState::Hooked
        );
        assert_eq!(
            Action::Wiggle.eligible(&local, 1_000),
            state == PlayerLifeState::Carried
        );
    }
}

#[test]
fn nearby_candidates_are_deterministic_and_an_active_candidate_does_not_switch() {
    let local = player(1, 0.0);
    let mut near = player(2, 2.0);
    let mut far = player(3, 4.0);
    near.life_state = PlayerLifeState::Injured;
    far.life_state = PlayerLifeState::Injured;
    let settings = ViolenceDistrictSettings::default();
    let mut roster = roster(vec![far.clone(), near.clone()]);
    let near_key = Target::Player(near.key, near.character_address);
    let far_key = Target::Player(far.key, far.character_address);
    assert_eq!(
        Action::Heal.target(&local, &roster, None, &settings, 1_000, None),
        Some(near_key)
    );
    assert_eq!(
        Action::Heal.target(&local, &roster, None, &settings, 1_000, Some(far_key)),
        Some(far_key)
    );
    Arc::make_mut(&mut roster.players).reverse();
    assert_eq!(
        Action::Heal.target(&local, &roster, None, &settings, 1_000, None),
        Some(near_key)
    );
    assert!(
        roster
            .players
            .iter()
            .all(|player| player.life_state == PlayerLifeState::Injured)
    );
}

fn roster(players: Vec<PlayerSnapshot>) -> PlayerRosterSnapshot {
    PlayerRosterSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        status: PlayerRosterStatus::Ready,
        players: Arc::from(players),
        error: None,
    }
}

#[test]
fn remote_actions_reject_retained_players_from_an_unready_or_mixed_roster() {
    let local = player(1, 0.0);
    let settings = ViolenceDistrictSettings::default();
    for action in [Action::Heal, Action::Rescue, Action::Carry] {
        let mut target = player(2, 2.0);
        target.life_state = match action {
            Action::Heal => PlayerLifeState::Injured,
            Action::Rescue => PlayerLifeState::Hooked,
            _ => PlayerLifeState::Downed,
        };
        let ready = roster(vec![target.clone()]);
        assert!(
            action
                .target(&local, &ready, None, &settings, 1_000, None)
                .is_some()
        );
        for status in [
            PlayerRosterStatus::Stale,
            PlayerRosterStatus::Error,
            PlayerRosterStatus::Loading,
            PlayerRosterStatus::Empty,
        ] {
            let mut invalid = ready.clone();
            invalid.status = status;
            assert!(
                action
                    .target(&local, &invalid, None, &settings, 1_000, None)
                    .is_none()
            );
        }
        for change in 0..5 {
            let mut invalid = ready.clone();
            match change {
                0 => invalid.sequence = 0,
                1 => Arc::make_mut(&mut invalid.players)[0].sequence += 1,
                2 => invalid.updated_at_ms = 899,
                3 => invalid.updated_at_ms = 1_001,
                _ => Arc::make_mut(&mut invalid.players)[0].updated_at_ms = 999,
            }
            assert!(
                action
                    .target(&local, &invalid, None, &settings, 1_000, None)
                    .is_none()
            );
        }
    }
}

#[test]
fn unknown_remote_state_never_becomes_a_source_target_but_prompt_fallback_survives() {
    let survivor = player(1, 0.0);
    let mut killer = survivor.clone();
    killer.team_name = Some("Killer".into());
    let mut unknown = player(2, 2.0);
    unknown.life_state = PlayerLifeState::Unknown;
    unknown.health = 50.0;
    let ready = roster(vec![unknown]);
    let settings = ViolenceDistrictSettings::default();
    for (action, local) in [
        (Action::Heal, &survivor),
        (Action::Rescue, &survivor),
        (Action::Carry, &killer),
    ] {
        assert!(
            action
                .target(local, &ready, None, &settings, 1_000, None)
                .is_none()
        );
        assert_eq!(
            action.offered_candidate(offer(action), local, &ready, None, &settings, 1_000),
            Ok(Target::Prompt(0x1000, 1)),
        );
    }
}

#[test]
fn explicit_downed_targets_remain_eligible_at_zero_health() {
    let survivor = player(1, 0.0);
    let mut killer = survivor.clone();
    killer.team_name = Some("Killer".into());
    let mut downed = player(2, 2.0);
    downed.life_state = PlayerLifeState::Downed;
    downed.health = 0.0;
    let ready_roster = roster(vec![downed.clone()]);
    let settings = ViolenceDistrictSettings::default();
    assert_eq!(
        Action::Heal.target(&survivor, &ready_roster, None, &settings, 1_000, None),
        Some(Target::Player(downed.key, downed.character_address))
    );
    assert_eq!(
        Action::Carry.target(&killer, &ready_roster, None, &settings, 1_000, None),
        Some(Target::Player(downed.key, downed.character_address))
    );
    downed.life_state = PlayerLifeState::Hooked;
    let hooked = roster(vec![downed]);
    assert!(
        Action::Heal
            .target(&survivor, &hooked, None, &settings, 1_000, None)
            .is_none()
    );
    assert!(
        Action::Carry
            .target(&killer, &hooked, None, &settings, 1_000, None)
            .is_none()
    );
}

#[test]
fn pallet_threat_range_is_independent_and_requires_the_current_roster_generation() {
    let local = player(1, 0.0);
    let mut killer = player(2, 0.0);
    killer.team_name = Some("Killer".into());
    killer.position = Some(Vec3 {
        x: 0.0,
        y: 0.0,
        z: 12.0,
    });
    killer.part_rotations.insert(
        "HumanoidRootPart".into(),
        crate::shared::shared_math::Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        },
    );
    let settings = ViolenceDistrictSettings::default();
    let mut roster = roster(vec![killer]);
    let key = WorldEntityKey {
        address: 42,
        generation: 1,
    };
    let mut world = WorldSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        entities: Arc::from([crate::services::world::WorldEntitySnapshot {
            key,
            kind: WorldEntityKind::Pallet,
            name: "Pallet".into(),
            position: Vec3 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            },
            distance: 1.0,
            geometry: Arc::from([]),
            occlusion_parts: Arc::from([]),
            generator_activity: Default::default(),
            generator_progress: None,
            pallet_state: Some(PalletState::Available),
        }]),
    };
    assert_eq!(
        Action::Pallet.target(&local, &roster, Some(&world), &settings, 1_000, None),
        Some(Target::World(key))
    );
    Arc::make_mut(&mut world.entities)[0].position = Vec3 {
        x: 8.0,
        y: 0.0,
        z: 0.0,
    };
    assert_eq!(
        Action::Pallet.target(&local, &roster, Some(&world), &settings, 1_000, None),
        Some(Target::World(key))
    );
    let prompt = Offer {
        action: Action::Pallet,
        prompt: 0x5000,
        generation: 1,
        key: Some(0x20),
        mode: Some(Mode::Press),
        source: false,
    };
    assert_eq!(
        Action::Pallet.offered_candidate(prompt, &local, &roster, Some(&world), &settings, 1_000,),
        Ok(Target::World(key))
    );
    Arc::make_mut(&mut world.entities)[0].position = Vec3 {
        x: 10.0,
        y: 0.0,
        z: 0.0,
    };
    assert_eq!(
        Action::Pallet.target(&local, &roster, Some(&world), &settings, 1_000, None),
        Some(Target::World(key))
    );
    Arc::make_mut(&mut world.entities)[0].position = Vec3 {
        x: 10.1,
        y: 0.0,
        z: 0.0,
    };
    assert!(
        Action::Pallet
            .target(&local, &roster, Some(&world), &settings, 1_000, None)
            .is_none()
    );
    Arc::make_mut(&mut roster.players)[0].position = Some(Vec3 {
        x: 20.0,
        y: 0.0,
        z: 12.0,
    });
    let mut wide = settings.clone();
    wide.world.pallet_range = 50.0;
    Arc::make_mut(&mut world.entities)[0].position = Vec3 {
        x: 20.0,
        y: 0.0,
        z: 0.0,
    };
    assert_eq!(
        Action::Pallet.target(&local, &roster, Some(&world), &wide, 1_000, None),
        Some(Target::World(key))
    );
    Arc::make_mut(&mut world.entities)[0].position = Vec3 {
        x: 20.1,
        y: 0.0,
        z: 0.0,
    };
    assert!(
        Action::Pallet
            .target(&local, &roster, Some(&world), &wide, 1_000, None)
            .is_none()
    );
    roster.status = PlayerRosterStatus::Stale;
    assert!(
        Action::Pallet
            .target(&local, &roster, Some(&world), &settings, 1_000, None)
            .is_none()
    );
    roster.status = PlayerRosterStatus::Ready;
    Arc::make_mut(&mut roster.players)[0].sequence += 1;
    assert!(
        Action::Pallet
            .target(&local, &roster, Some(&world), &settings, 1_000, None)
            .is_none()
    );
}

#[test]
fn local_escape_actions_do_not_depend_on_remote_roster_health() {
    let local = player(1, 0.0);
    let settings = ViolenceDistrictSettings::default();
    for action in [Action::SelfHeal, Action::SelfRescue, Action::Wiggle] {
        assert_eq!(
            action.target(
                &local,
                &PlayerRosterSnapshot::default(),
                None,
                &settings,
                1_000,
                None
            ),
            Some(Target::Player(local.key, local.character_address))
        );
    }
}

#[test]
fn dropped_pallet_slide_uses_the_vault_control_range() {
    let local = player(1, 0.0);
    let roster = roster(Vec::new());
    let key = WorldEntityKey {
        address: 42,
        generation: 1,
    };
    let world = WorldSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        entities: Arc::from([crate::services::world::WorldEntitySnapshot {
            key,
            kind: WorldEntityKind::Pallet,
            name: "Palletwrong".into(),
            position: Vec3 {
                x: 9.0,
                y: 0.0,
                z: 0.0,
            },
            distance: 9.0,
            geometry: Arc::from([]),
            occlusion_parts: Arc::from([]),
            generator_activity: Default::default(),
            generator_progress: None,
            pallet_state: Some(PalletState::Dropped),
        }]),
    };
    let mut settings = ViolenceDistrictSettings::default();
    settings.world.vault_range = 8.0;
    settings.world.pallet_range = 50.0;
    assert!(
        Action::Slide
            .target(&local, &roster, Some(&world), &settings, 1_000, None)
            .is_none()
    );
    settings.world.vault_range = 10.0;
    assert_eq!(
        Action::Slide.target(&local, &roster, Some(&world), &settings, 1_000, None),
        Some(Target::World(key))
    );
    settings.world.pallet_range = 1.0;
    assert_eq!(
        Action::Slide.target(&local, &roster, Some(&world), &settings, 1_000, None),
        Some(Target::World(key))
    );
    assert_eq!(Action::Pallet.range(&settings), 1.0);
}

}

}

mod __actions {
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::games::game_runtime::{GameFrameSource, GameModifierHost, GameNotificationRequest};
use crate::services::players::{PlayerKey, PlayerRosterSnapshot, PlayerSnapshot};
use crate::services::world::{WorldEntityKey, WorldEntityKind, WorldSnapshot};
use crate::settings::{
    ViolenceDistrictBinding, ViolenceDistrictInputMode as Mode, ViolenceDistrictSettings,
};
use crate::shared::shared_math::Vec3;

use super::__action_feedback::Feedback;
use super::__action_observer::{__max_age, ActionObserver, Issue, Observation};
use super::__action_status::Failure;
pub(super) use super::__action_types::any_action;
use super::__action_types::{Action, Offer, Target, check_action, fresh, prompt_actions};
use super::__gate_power::Power;

const __ack_timeout: Duration = Duration::from_secs(2);

mod __action_maintain {
use super::*;

impl Active {
    pub(super) fn expires_at(&self) -> Instant {
        self.started
            + __ack_timeout
            + if self.binding.mode == Mode::Timed {
                Duration::from_millis(u64::from(self.binding.hold_ms))
            } else {
                Duration::ZERO
            }
    }
}

impl ActionRuntime {
    pub(super) fn ready(&self, offer: Offer, now: Instant) -> bool {
        if self.uncertain.get(&offer.action).is_some_and(|attempt| {
            attempt.offer.prompt == offer.prompt && attempt.offer.generation == offer.generation
        }) {
            return false;
        }
        if offer.action == Action::SelfRescue
            && self.consumed.get(&offer.action).is_some_and(|(previous, _)| {
                previous.prompt == offer.prompt && previous.generation == offer.generation
            })
        {
            return false;
        }
        self.consumed
            .get(&offer.action)
            .is_none_or(|(previous, started)| {
                previous.prompt != offer.prompt
                    || previous.generation != offer.generation
                    || now.saturating_duration_since(*started) >= __ack_timeout
            })
    }

    pub(super) fn maintain(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &ViolenceDistrictSettings,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        view: Option<&(GameFrameSource, Instant)>,
        sample: Option<&Observation>,
        now: Instant,
        now_ms: u64,
    ) -> Result<(), String> {
        if self.outcome_until.is_some() {
            return self.poll_outcome(host, settings, local, roster, world, sample, now, now_ms);
        }
        let active = self.active.as_mut().unwrap();
        if sample.is_none()
            || (active.offer.action == Action::Lunge
                && sample.is_some_and(|sample| !sample.ui_readable))
        {
            self.note = "Cancelled: current action prompt data became unreadable or stale";
            return self.cancel(host);
        }
        let action = active.offer.action;
        let feedback_verified = active.offer.source
            || (matches!(action, Action::SelfHeal | Action::SelfRescue | Action::Wiggle)
                && active.token.target
                    == Target::Player(local.key, local.character_address));
        let progressing = action.continues(sample.and_then(|sample| sample.progress));
        let exact_offer = sample.is_some_and(|sample| {
            sample.offers.iter().any(|offer| {
                offer.action == action
                    && offer.prompt == active.offer.prompt
                    && offer.generation == active.offer.generation
            })
        });
        let replaced = sample.is_some_and(|sample| {
            sample.offers.iter().any(|offer| offer.action == action) && !exact_offer && !progressing
        });
        let binding_matches = action.binding(settings) == active.configured
            && action.check_binding(settings, active.offer) == Ok(active.binding)
            && sample.is_none_or(|sample| {
                sample
                    .offers
                    .iter()
                    .filter(|offer| {
                        offer.action == action
                            && offer.prompt == active.offer.prompt
                            && offer.generation == active.offer.generation
                    })
                    .all(|offer| action.check_binding(settings, *offer) == Ok(active.binding))
            });
        if !action.enabled(settings)
            || action
                .check_offer_outcome(active.offer, local, now_ms)
                .is_err()
            || !binding_matches
            || replaced
        {
            self.note = "Cancelled: the action, prompt generation, binding, or current player state changed";
            return self.cancel(host);
        }
        let check_visible = sample.is_some_and(|sample| sample.skill_check_visible);
        if sample.is_some_and(|sample| sample.progress_visible && !progressing)
            || (check_visible && !check_action(active.offer.action))
        {
            self.note = "Action released: another game action or skill check owns the input";
            return self.cancel(host);
        }
        let checking = check_visible
            && check_action(active.offer.action)
            && sample.is_some_and(|sample| sample.progress.is_none() || progressing);
        if checking {
            active.check_released = true;
        }
        let resume_gap = active.check_released
            && !check_visible
            && sample.is_some_and(|sample| sample.progress.is_none() && !sample.progress_visible);
        let ended = active.acknowledged && !progressing && !checking && !resume_gap;
        active.acknowledged |= progressing || checking;
        if progressing
            && let Target::World(key) = active.token.target
            && let Some(traversal) = self.traversals.get_mut(&key)
        {
            traversal.retry_at = None;
        }
        self.note = if progressing {
            "The game reports the current action in progress"
        } else if active.hold.is_some() {
            "Holding the current action input; waiting for game acknowledgment"
        } else {
            "Input submitted; waiting for the game transition"
        };
        if feedback_verified
            && let Some(result) =
            active
                .feedback
                .observe(action, active.token.target, local, roster, world, now_ms)
        {
            self.cancel(host)?;
            self.note = result;
            self.last_result = Some(result);
            return Ok(());
        }
        if ended {
            if feedback_verified
                && active.feedback.can_observe(action)
                && action.enabled(settings)
                && action
                    .check_offer_local(active.offer, local, now_ms)
                    .is_ok()
                && action.resolve_binding(settings, active.offer) == active.binding
            {
                return self.wait_outcome(host, now);
            }
            self.cancel(host)?;
            self.note = "The game action ended; completion was not confirmed";
            self.last_result = Some(self.note);
            return Ok(());
        }
        if !active.acknowledged && now >= active.expires_at() {
            let offer = active.offer;
            let target = active.token.target;
            self.cancel(host)?;
            if matches!(action, Action::Slide | Action::Vault)
                && let Target::World(key) = target
            {
                self.traversals.remove(&key);
            }
            self.record_unknown(settings, offer, now);
            return Ok(());
        }
        let target = if progressing && !feedback_verified {
            Some(active.token.target)
        } else if action == Action::Lunge {
            lunge_target(local, roster, view, settings, now, now_ms)
        } else {
            action.target(
                local,
                roster,
                world,
                settings,
                now_ms,
                Some(active.token.target),
            )
        };
        let offer_gone = action != Action::Lunge && !exact_offer && !progressing && !checking;
        if feedback_verified
            && active.feedback.can_observe(action)
            && offer_gone
            && action.enabled(settings)
            && action
                .check_offer_local(active.offer, local, now_ms)
                .is_ok()
            && binding_matches
        {
            return self.wait_outcome(host, now);
        }
        if !action.enabled(settings)
            || action
                .check_offer_local(active.offer, local, now_ms)
                .is_err()
            || !binding_matches
            || target != Some(active.token.target)
            || offer_gone
        {
            self.note = "Cancelled: the offered action, target, binding, or player state changed";
            return self.cancel(host);
        }
        let preempting = if !check_visible {
            sample
                .and_then(|sample| {
                    self.offered(settings, local, roster, world, sample, now, now_ms)
                })
                .filter(|(offer, target)| {
                    offer.action.priority() < action.priority()
                        && !matches!(target, Target::Prompt(_, _))
                })
        } else {
            None
        };
        if preempting.is_some() {
            let active = self.active.as_mut().unwrap();
            if let Some(hold) = active.hold {
                host.end_hold(hold)?;
                active.hold = None;
            }
            active.check_released = false;
            let previous = self.active.take();
            self.note = "Current action released; waiting for the higher-priority action input";
            let now = Instant::now().max(now);
            let now_ms = crate::shared::time::unix_ms();
            let result = if let Some((offer, target)) = sample
                .and_then(|sample| {
                    self.offered(settings, local, roster, world, sample, now, now_ms)
                })
                .filter(|(offer, target)| {
                    offer.action.priority() < action.priority()
                        && !matches!(target, Target::Prompt(_, _))
                }) {
                let feedback = Feedback::capture(target, local, roster, world, now_ms);
                self.start_offered(host, settings, offer, target, feedback, world, now)
            } else {
                Ok(())
            };
            // retain the observed action, not its released hold, until replacement is accepted.
            if self.active.is_none() {
                self.active = previous;
            }
            return result;
        }
        let active = self.active.as_mut().unwrap();
        if check_visible && active.binding.key == 0x20 {
            if let Some(hold) = active.hold {
                host.end_hold(hold)?;
                active.hold = None;
                active.check_released = true;
            }
            self.note = "Space released for the current skill check";
            return Ok(());
        }
        if active.check_released && !check_visible {
            active.check_released = false;
            if !progressing {
                active.acknowledged = false;
                if active.binding.mode != Mode::Timed {
                    active.started = now;
                }
            }
            if active.hold.is_none()
                && (active.binding.mode == Mode::Hold
                    || (active.binding.mode == Mode::Timed
                        && now.saturating_duration_since(active.started)
                            < Duration::from_millis(u64::from(active.binding.hold_ms))))
            {
                match host.begin_hold(active.binding.key) {
                    Ok(Some(hold)) => {
                        let submitted_at = Instant::now().max(now);
                        active.hold = Some(hold);
                        active.acknowledged = progressing;
                        // a timed hold keeps its original deadline across the skill check.
                        if active.binding.mode == Mode::Hold {
                            active.started = submitted_at;
                        }
                        self.consumed.insert(action, (active.token, submitted_at));
                    }
                    Ok(None) => return self.cancel(host),
                    Err(error) => {
                        let offer = active.offer;
                        self.record_unknown(settings, offer, now);
                        return Err(error);
                    }
                }
            }
        }
        let active = self.active.as_mut().unwrap();
        if active.binding.mode == Mode::Press
            && let Some((interval_ms, window_ms)) = action.repeat_press()
            && now.saturating_duration_since(active.started) < Duration::from_millis(window_ms)
            && now.saturating_duration_since(active.last_press)
                >= Duration::from_millis(interval_ms)
        {
            match host.press_key(active.binding.key, action.press_ms()) {
                Ok(true) => {
                    active.last_press = Instant::now().max(now);
                    self.note = "Repeating the current action input while the offer remains valid";
                }
                Ok(false) => {}
                Err(error) => {
                    let offer = active.offer;
                    self.record_unknown(settings, offer, now);
                    return Err(error);
                }
            }
        }
        if let Some(hold) = active.hold {
            if active.binding.mode == Mode::Timed
                && now.saturating_duration_since(active.started)
                    >= Duration::from_millis(u64::from(active.binding.hold_ms))
            {
                host.end_hold(hold)?;
                self.active.as_mut().unwrap().hold = None;
                if action == Action::Lunge {
                    self.active = None;
                }
            } else if !host.renew_hold(hold)? {
                self.cancel(host)?;
            }
        } else if action == Action::Lunge {
            self.active = None;
        }
        Ok(())
    }

    fn wait_outcome(
        &mut self,
        host: &mut dyn GameModifierHost,
        now: Instant,
    ) -> Result<(), String> {
        let active = self.active.as_mut().unwrap();
        if let Some(hold) = active.hold {
            host.end_hold(hold)?;
        }
        active.hold = None;
        active.check_released = false;
        self.outcome_until = Some(if active.acknowledged {
            now + __ack_timeout
        } else {
            active.expires_at()
        });
        self.note = "Action input released; waiting for a delayed game state update";
        Ok(())
    }

    fn poll_outcome(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &ViolenceDistrictSettings,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        sample: Option<&Observation>,
        now: Instant,
        now_ms: u64,
    ) -> Result<(), String> {
        let active = self.active.as_ref().unwrap();
        let offer = active.offer;
        let target = active.token.target;
        // input is released; delayed feedback depends on target state, not unrelated UI reads.
        let Some(sample) = sample.filter(|sample| {
            sample.fresh(now)
                && sample.player == local.key
                && sample.character == local.character_address
        }) else {
            self.note =
                "Cancelled: delayed outcome data became unreadable, stale, or changed identity";
            return self.cancel(host);
        };
        if !offer.action.enabled(settings)
            || offer
                .action
                .check_offer_outcome(offer, local, now_ms)
                .is_err()
            || offer.action.binding(settings) != active.configured
            || offer.action.check_binding(settings, offer) != Ok(active.binding)
            || sample.offers.iter().any(|next| {
                next.action == offer.action
                    && (next.prompt != offer.prompt
                        || next.generation != offer.generation
                        || offer.action.check_binding(settings, *next) != Ok(active.binding))
            })
        {
            self.note =
                "Cancelled: the action, binding, player snapshot, or prompt generation changed";
            return self.cancel(host);
        }
        if now >= self.outcome_until.unwrap() {
            self.cancel(host)?;
            self.note = "Unknown outcome: no delayed game state update before the action timeout";
            self.last_result = Some(self.note);
            return Ok(());
        }
        if let Some(result) = self.active.as_mut().unwrap().feedback.observe(
            offer.action,
            target,
            local,
            roster,
            world,
            now_ms,
        ) {
            self.cancel(host)?;
            self.note = result;
            self.last_result = Some(result);
            return Ok(());
        }
        if offer
            .action
            .check_offer_local(offer, local, now_ms)
            .is_err()
            || (sample.reliable
                && sample.offers.iter().any(|next| {
                    next.action.priority() < offer.action.priority()
                        && self
                            .offer_target(*next, settings, local, roster, world, now, now_ms)
                            .is_ok()
                }))
        {
            self.note = "Outcome wait ended: player state changed or another action is available";
            return self.cancel(host);
        }
        self.note = "Action input released; waiting for a delayed game state update";
        Ok(())
    }
}

pub(super) fn lunge_target(
    local: &PlayerSnapshot,
    roster: &PlayerRosterSnapshot,
    view: Option<&(GameFrameSource, Instant)>,
    settings: &ViolenceDistrictSettings,
    now: Instant,
    now_ms: u64,
) -> Option<Target> {
    Action::Lunge.check_local(local, now_ms).ok()?;
    let (view, observed_at) = view?;
    if Instant::now()
        .max(now)
        .checked_duration_since(*observed_at)
        .is_none_or(|age| age > __max_age)
        || view.local_player.as_deref().is_none_or(|player| {
            player.key != local.key || player.character_address != local.character_address
        })
    {
        return None;
    }
    let mut combat = settings.combat;
    combat.attack_range = combat.lunge_distance;
    let target = super::super::__attack::select_range(
        local,
        roster,
        view,
        combat,
        settings.combat.attack_range,
        now_ms,
    )?;
    Some(Target::Player(
        target.player.key,
        target.player.character_address,
    ))
}

}
mod __action_reasons {
use super::*;

impl ActionRuntime {
    pub(super) fn offered(
        &self,
        settings: &ViolenceDistrictSettings,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        sample: &Observation,
        now: Instant,
        now_ms: u64,
    ) -> Option<(Offer, Target)> {
        self.offered_for(settings, local, roster, world, sample, now, now_ms, None)
    }

    pub(super) fn offered_for(
        &self,
        settings: &ViolenceDistrictSettings,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        sample: &Observation,
        now: Instant,
        now_ms: u64,
        progress: Option<Action>,
    ) -> Option<(Offer, Target)> {
        if !sample.reliable
            || !sample.fresh(now)
            || sample.player != local.key
            || sample.character != local.character_address
            || (sample.progress_visible && sample.progress.is_none())
        {
            return None;
        }
        sample
            .offers
            .iter()
            .filter(|offer| progress.is_none_or(|progress| offer.action.continues(Some(progress))))
            .filter_map(|offer| {
                let target = self
                    .offer_target(*offer, settings, local, roster, world, now, now_ms)
                    .ok()?;
                Some((*offer, target))
            })
            .min_by_key(|(offer, _)| (offer.action.priority(), offer.prompt))
    }

    pub(super) fn offer_target(
        &self,
        offer: Offer,
        settings: &ViolenceDistrictSettings,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        now: Instant,
        now_ms: u64,
    ) -> Result<Target, &'static str> {
        if !offer.action.enabled(settings) {
            return Err("Action is disabled");
        }
        if offer.action == Action::Repair && self.repair_moving {
            return Err("Manual movement has priority; release WASD to repair");
        }
        if offer.source
            && !matches!(
                offer.action,
                Action::SelfHeal | Action::SelfRescue | Action::Wiggle
            )
            && (local.control.stunned == Some(true) || local.control.immobile == Some(true))
        {
            return Err("VD reports that the current character is stunned or immobile");
        }
        if (offer.action == Action::Carry && local.control.carrying == Some(true))
            || (offer.action == Action::Hook && local.control.carrying == Some(false))
        {
            return Err("VD carry state does not allow this action");
        }
        offer.action.check_offer_local(offer, local, now_ms)?;
        offer.action.check_binding(settings, offer)?;
        if !self.ready(offer, now) {
            return Err(
                if self.uncertain.get(&offer.action).is_some_and(|attempt| {
                    attempt.offer.prompt == offer.prompt
                        && attempt.offer.generation == offer.generation
                }) {
                    "Input outcome unknown; waiting for a new prompt or binding"
                } else {
                    "Input already submitted; waiting for the retry interval"
                },
            );
        }
        let target = offer
            .action
            .offered_candidate(offer, local, roster, world, settings, now_ms)?;
        if let Target::World(key) = target
            && self.traversals.contains_key(&key)
        {
            return Err("Traversal is already latched; waiting for exit or retry");
        }
        Ok(target)
    }

    pub(super) fn report_idle(
        &mut self,
        settings: &ViolenceDistrictSettings,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        view: Option<&(GameFrameSource, Instant)>,
        now: Instant,
        now_ms: u64,
    ) {
        let reasons = collect(
            self,
            settings,
            local,
            roster,
            world,
            view,
            self.observed.as_ref(),
            now,
            now_ms,
        );
        self.reasons.update(self.note, reasons);
        self.show_reasons = true;
    }

    pub(super) fn lunge_ready(&self, settings: &ViolenceDistrictSettings, now: Instant) -> bool {
        self.last_lunge
            .max(self.uncertain.get(&Action::Lunge).map(|attempt| attempt.at))
            .is_none_or(|last| {
                now.saturating_duration_since(last)
                    >= Duration::from_millis(u64::from(settings.combat.attack_interval_ms))
            })
    }
}

const __rows: [(Action, &str); 15] = [
    (Action::SelfRescue, "Self Unhook"),
    (Action::Wiggle, "Wiggle"),
    (Action::Pallet, "Pallet"),
    (Action::Slide, "Pallet Slide"),
    (Action::Vault, "Vault"),
    (Action::Rescue, "Unhook"),
    (Action::Hook, "Hook"),
    (Action::Kick, "Generator Kick"),
    (Action::Break, "Pallet Break"),
    (Action::Carry, "Carry"),
    (Action::SelfHeal, "Self Heal"),
    (Action::Heal, "Teammate Heal"),
    (Action::Gate, "Exit Gate"),
    (Action::Repair, "Generator"),
    (Action::Lunge, "Lunge"),
];

#[derive(Default)]
pub(super) struct Reasons {
    phase: &'static str,
    values: [Option<&'static str>; __rows.len()],
    text: String,
}

impl Reasons {
    pub(super) fn update(&mut self, phase: &'static str, values: [Option<&'static str>; __rows.len()]) {
        if self.phase == phase && self.values == values {
            return;
        }
        self.phase = phase;
        self.values = values;
        self.text.clear();
        if !phase.is_empty() {
            self.text.push_str(phase);
        }
        for ((_, name), reason) in __rows.iter().zip(values) {
            let Some(reason) = reason else {
                continue;
            };
            if !self.text.is_empty() {
                self.text.push_str(" | ");
            }
            self.text.push_str(name);
            self.text.push_str(": ");
            self.text.push_str(reason);
        }
    }

    pub(super) fn text(&self) -> &str {
        &self.text
    }
}

pub(super) fn collect(
    runtime: &ActionRuntime,
    settings: &ViolenceDistrictSettings,
    local: &PlayerSnapshot,
    roster: &PlayerRosterSnapshot,
    world: Option<&WorldSnapshot>,
    view: Option<&(GameFrameSource, Instant)>,
    sample: Option<&Observation>,
    now: Instant,
    now_ms: u64,
) -> [Option<&'static str>; __rows.len()] {
    std::array::from_fn(|index| {
        let action = __rows[index].0;
        if !action.enabled(settings) {
            return None;
        }
        if action == Action::Repair && runtime.repair_moving {
            return Some("Manual movement has priority; release WASD to repair");
        }
        if action == Action::Lunge {
            if let Err(reason) = action.check_local(local, now_ms) {
                return Some(reason);
            }
            let offer = Offer {
                action,
                prompt: local.character_address,
                generation: now_ms,
                key: None,
                mode: None,
                source: true,
            };
            if let Err(reason) = action.check_binding(settings, offer) {
                return Some(reason);
            }
            return Some(if !runtime.lunge_ready(settings, now) {
                "Waiting for the configured attack interval"
            } else if lunge_target(local, roster, view, settings, now, now_ms).is_none() {
                "Current lunge target is unavailable or ineligible"
            } else {
                "Candidate ready; no input has been submitted"
            });
        }
        let Some(sample) = sample else {
            return Some("Current action prompts are unavailable or stale");
        };
        if sample.player != local.key || sample.character != local.character_address {
            return Some("Action prompts belong to another player or character");
        }
        if !sample.fresh(now) {
            return Some("Current action prompts are unavailable or stale");
        }
        if !sample.reliable {
            return Some("Action UI snapshot is unreliable");
        }
        if sample.skill_check_visible {
            return Some("Skill check owns the current input");
        }
        if sample.progress_visible {
            return Some("A game action already owns the current input");
        }
        let mut rejected = None;
        for offer in sample.offers.iter().filter(|offer| offer.action == action) {
            match runtime.offer_target(*offer, settings, local, roster, world, now, now_ms) {
                Ok(_) => return Some("Candidate ready; no input has been submitted"),
                Err(reason) => {
                    rejected.get_or_insert(reason);
                }
            }
        }
        if rejected.is_some() {
            return rejected;
        }
        if matches!(action, Action::Kick | Action::Break)
            && let Some(reason) = sample.issues.iter().find_map(|issue| {
                if let Issue::Destroy(reason) = issue { Some(*reason) } else { None }
            })
        {
            return Some(reason);
        }
        if let Err(reason) = action.check_local(local, now_ms) {
            return Some(reason);
        }
        if sample
            .issues
            .iter()
            .any(|issue| matches!(issue, Issue::Prompt { action: failed, .. } if *failed == action))
        {
            return Some("Action prompt could not be read");
        }
        if sample
            .issues
            .iter()
            .any(|issue| matches!(issue, Issue::Mapping(_) | Issue::PromptRoot(_)))
        {
            return Some("Action prompt discovery is incomplete");
        }
        Some(if action == Action::SelfHeal {
            "No visible self-heal or recovery prompt"
        } else {
            "No visible action prompt"
        })
    })
}

}
mod __action_source {
use crate::services::players::{PlayerLifeState, PlayerRosterSnapshot, PlayerSnapshot};
use crate::services::world::WorldSnapshot;
use crate::settings::ViolenceDistrictSettings;

use super::super::__action_observer::Observation;
use super::super::__action_types::{Action, Offer, Target, current_player};
use super::super::__gate_power::Gate;
use super::super::player_role::{ViolenceDistrictRole, detect_player_role};

const __source_actions: [Action; 11] = [
    Action::Repair,
    Action::Heal,
    Action::SelfHeal,
    Action::Rescue,
    Action::SelfRescue,
    Action::Pallet,
    Action::Slide,
    Action::Vault,
    Action::Gate,
    Action::Carry,
    Action::Hook,
];

mod destroy {
use crate::services::players::PlayerSnapshot;
use crate::services::world::{WorldEntityKind, WorldSnapshot};
use crate::settings::ViolenceDistrictSettings;

use super::{Action, Observation};

pub(super) fn resolve(
    sample: &mut Observation,
    settings: &ViolenceDistrictSettings,
    local: &PlayerSnapshot,
    world: Option<&WorldSnapshot>,
    now_ms: u64,
) {

    if !sample.offers.iter().any(|offer| matches!(offer.action, Action::Destroy | Action::Kick | Action::Break)) {
        return;
    }
    let action = if sample.reliable && sample.ui_readable {
        match classify(settings, local, world, now_ms) {
            Ok(action) => Some(action),
            Err(reason) => {
                let mut issues = sample.issues.to_vec();
                issues.push(super::super::super::__action_observer::Issue::Destroy(reason));
                sample.issues = issues.into();
                None
            }
        }
    } else {
        None
    };
    sample.offers = sample.offers.iter().filter_map(|offer| {
        if !matches!(offer.action, Action::Destroy | Action::Kick | Action::Break) {
            return Some(*offer);
        }
        let mut offer = *offer;
        offer.action = action?;
        Some(offer)
    }).collect();

}

fn classify(
    settings: &ViolenceDistrictSettings,
    local: &PlayerSnapshot,
    world: Option<&WorldSnapshot>,
    now_ms: u64,
) -> Result<Action, &'static str> {

    Action::Destroy.check_prompt(local, now_ms)?;
    let world = world.filter(|world| world.fresh(now_ms) && world.sequence != 0)
        .ok_or("Destroy prompt needs current world objects")?;
    let position = local.position.ok_or("Destroy prompt needs a current local position")?;
    if ![position.x, position.y, position.z].into_iter().all(f32::is_finite) {
        return Err("Destroy prompt needs a finite local position");
    }
    let mut selected = None;
    for entity in world.entities.iter() {
        if entity.pallet_state == Some(crate::services::world::PalletState::Destroyed) {
            continue;
        }
        let action = match entity.kind {
            WorldEntityKind::Generator => Action::Kick,
            WorldEntityKind::Pallet => Action::Break,
            _ => continue,
        };
        let range = action.range(settings);
        if !range.is_finite() || !(1.0..=50.0).contains(&range) {
            return Err("Destroy action range is invalid");
        }
        if position.distance(entity.position) > range {
            continue;
        }
        // destroy and destroy2 do not identify the object type by themselves.
        if entity.key.address == 0 || entity.key.generation == 0
            || ![entity.position.x, entity.position.y, entity.position.z].into_iter().all(f32::is_finite)
            || selected.is_some_and(|previous| previous != action)
        {
            return Err("Destroy target is invalid or both generator and pallet are nearby");
        }
        selected = Some(action);
    }
    let action = selected.ok_or("No generator or pallet identifies this destroy prompt")?;
    if !action.enabled(settings) {
        return Err("The action matching this destroy target is disabled");
    }
    Ok(action)

}
}

pub(super) fn add_source_offers(
    sample: &mut Observation,
    settings: &ViolenceDistrictSettings,
    local: &PlayerSnapshot,
    roster: &PlayerRosterSnapshot,
    world: Option<&WorldSnapshot>,
    now_ms: u64,
) {
    destroy::resolve(sample, settings, local, world, now_ms);
    let was_reliable = sample.reliable && sample.ui_readable;
    let mut offers = if was_reliable {
        sample
            .offers
            .iter()
            .copied()
            .filter(|offer| !offer.source)
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    if sample.skill_check_visible || sample.progress_visible {
        sample.offers = offers.into();
        sample.reliable = was_reliable;
        return;
    }
    let original_len = offers.len();
    for action in __source_actions {
        if !action.enabled(settings)
            || action.check_local(local, now_ms).is_err()
            || offers.iter().any(|offer| {
                offer.action == action && action.check_binding(settings, *offer).is_ok()
            })
        {
            continue;
        }
        let Some(target) = action.target(local, roster, world, settings, now_ms, None) else {
            continue;
        };
        if !source_target_confirmed(
            action,
            target,
            local,
            roster,
            settings,
            sample.gates.as_ref(),
            now_ms,
        ) {
            continue;
        }
        let Some((prompt, generation)) = source_identity(target) else {
            continue;
        };
        let source = Offer {
            action,
            prompt,
            generation,
            key: None,
            mode: None,
            source: true,
        };
        if offers.iter().any(|offer| offer.action == action) {
            let Ok(binding) = action.check_binding(settings, source) else {
                continue;
            };
            if offers.iter().any(|offer| {
                offer.action == action
                    && (offer.key.is_some_and(|key| key != binding.key)
                        || offer.mode.is_some_and(|mode| mode != binding.mode))
            }) {
                continue;
            }
            // an empty icon must not suppress independently confirmed state.
            offers.retain(|offer| offer.action != action);
        }
        offers.push(source);
    }
    offers.sort_by_key(|offer| (offer.action.priority(), offer.prompt, offer.generation));
    sample.offers = offers.into();
    sample.reliable = was_reliable || sample.offers.len() > original_len;
}

fn source_target_confirmed(
    action: Action,
    target: Target,
    local: &PlayerSnapshot,
    roster: &PlayerRosterSnapshot,
    settings: &ViolenceDistrictSettings,
    gates: &[Gate],
    now_ms: u64,
) -> bool {
    match action {
        Action::SelfHeal => {
            target == Target::Player(local.key, local.character_address)
                && matches!(
                    local.life_state,
                    PlayerLifeState::Injured | PlayerLifeState::Downed
                )
        }
        Action::SelfRescue => {
            target == Target::Player(local.key, local.character_address)
                && local.life_state == PlayerLifeState::Hooked
        }
        Action::Heal | Action::Rescue | Action::Carry => {
            let Target::Player(key, character) = target else {
                return false;
            };
            roster
                .players
                .iter()
                .find(|player| {
                    current_player(roster, player, now_ms)
                        && player.key == key
                        && player.character_address == character
                })
                .is_some_and(|player| match action {
                    Action::Heal => matches!(
                        player.life_state,
                        PlayerLifeState::Injured | PlayerLifeState::Downed
                    ),
                    Action::Rescue => player.life_state == PlayerLifeState::Hooked,
                    Action::Carry => player.life_state == PlayerLifeState::Downed,
                    _ => false,
                })
        }
        Action::Hook => {
            if !matches!(target, Target::World(_)) || local.control.carrying != Some(true) {
                return false;
            }
            let Some(carried_user_id) = local.control.carried_user_id else {
                return false;
            };
            let Some(position) = local.position else {
                return false;
            };
            roster.players.iter().any(|player| {
                current_player(roster, player, now_ms)
                    && player.key != local.key
                    && detect_player_role(player) == ViolenceDistrictRole::Survivor
                    && player.life_state == PlayerLifeState::Carried
                    && player.user_id == Some(carried_user_id)
                    && super::super::__action_types::fresh_state(player.state_updated_at_ms, now_ms)
                    && player
                        .position
                        .is_some_and(|point| position.distance(point) <= action.range(settings))
            })
        }
        Action::Gate => {
            let Target::World(key) = target else {
                return false;
            };
            gates
                .iter()
                .any(|gate| gate.key == key && gate.powered == Some(true))
        }
        Action::Repair | Action::Pallet | Action::Slide | Action::Vault => true,
        Action::Wiggle | Action::Lunge | Action::Kick | Action::Break | Action::Destroy => false,
    }
}

fn source_identity(target: Target) -> Option<(usize, u64)> {
    match target {
        Target::Player(key, character) => Some((character, key.generation)),
        Target::World(key) => Some((key.address, key.generation)),
        Target::Prompt(_, _) => None,
    }
}

}
mod __action_update {
use super::*;

use crate::services::players::PlayerLifeState;
use super::super::__action_types::fresh_state;

impl ActionRuntime {
    pub(super) fn update_actions(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &ViolenceDistrictSettings,
        world: Option<&WorldSnapshot>,
        view: Option<&(GameFrameSource, Instant)>,
        input_allowed: bool,
        now: Instant,
        observation_error: &mut Option<Arc<str>>,
    ) -> Result<(), String> {
        self.show_reasons = false;
        let read_prompts = prompt_actions(settings)
            || settings.world.auto_heal_skill_check
            || settings.world.auto_skill_check
            || settings.player.auto_sprint
            || settings.combat.auto_attack
            || settings.combat.auto_parry
            || settings.combat.lunge_assist
            || settings.alerts.exit_gates_powered
            || (settings.visuals.fade_during_interactions
                && (settings.visuals.esp
                    || settings.visuals.generators
                    || settings.visuals.pallets
                    || settings.visuals.windows
                    || settings.visuals.exit_gates
                    || settings.visuals.hooks
                    || settings.visuals.hatch));
        if !read_prompts && !settings.combat.lunge_assist {
            return self.reset(host);
        }
        self.consumed.retain(|action, _| action.enabled(settings));
        self.uncertain.retain(|action, attempt| {
            action.enabled(settings) && action.binding(settings) == attempt.binding
        });
        self.note = "Waiting for the current player";
        let Some(local) = host.local_snapshot() else {
            self.power.clear();
            return self.cancel(host);
        };
        let identity = (local.key, local.character_address);
        if self.identity != Some(identity) {
            self.reset(host)?;
            self.identity = Some(identity);
        }
        let now_ms = crate::shared::time::unix_ms();
        self.refresh_self_rescue_latch(&local, now_ms);
        if fresh(local.updated_at_ms, now_ms)
            && let Some(position) = local.position
        {
            self.traversals.retain(|key, traversal| {
                traversal.offer.action.enabled(settings)
                    && position.distance(traversal.point)
                        <= traversal.offer.action.range(settings) + 1.0
                    && world
                        .filter(|world| world.fresh(now_ms))
                        .is_none_or(|world| world.entities.iter().any(|entity| entity.key == *key))
            });
        }
        self.note = self
            .last_result
            .unwrap_or("Waiting for an enabled action prompt");
        if self.observer.as_ref().is_some_and(ActionObserver::stopped) {
            self.observer = None;
            self.observed = None;
            self.power.clear();
        }
        if read_prompts && self.observer.is_none() {
            match host.clone_reader().and_then(ActionObserver::spawn) {
                Ok(observer) => self.observer = Some(observer),
                Err(error) => {
                    self.observed = None;
                    self.power.clear();
                    *observation_error = Some(error.into());
                }
            }
        }
        if !read_prompts {
            self.observer = None;
            self.observed = None;
        }
        if world.map_or(0, |world| world.sequence) != self.world_sequence {
            self.world_sequence = world.map_or(0, |world| world.sequence);
            self.gate_keys = world
                .map(|world| {
                    world
                        .entities
                        .iter()
                        .filter(|entity| entity.kind == WorldEntityKind::ExitGate)
                        .take(32)
                        .map(|entity| entity.key)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
                .into();
        }
        if let Some(sample) = self.observer.as_ref().and_then(|observer| {
            observer.refresh(
                local.key,
                local.character_address,
                Arc::clone(&self.gate_keys),
                settings.player.auto_sprint,
            )
        }) {
            self.observed = Some(sample);
        }
        let sampled_at = Instant::now();
        let sample = self.observed.clone().filter(|sample| {
            sample.player == local.key
                && sample.character == local.character_address
                && sample.fresh(sampled_at)
        });
        let power_sample = sample.as_ref().filter(|_| {
            settings.alerts.exit_gates_powered && world.is_some_and(|world| world.fresh(now_ms))
        });
        self.power.update(
            power_sample.map(|sample| sample.gates.as_ref()),
            &self.gate_keys,
            self.world_sequence,
            power_sample.map_or(0, |sample| sample.observed_at_ms),
        );
        let roster = host.player_roster();
        let now = Instant::now().max(now);
        let now_ms = crate::shared::time::unix_ms();
        let sample = sample
            .or_else(|| {
                prompt_actions(settings).then(|| Observation {
                    player: local.key,
                    character: local.character_address,
                    offers: Arc::from([]),
                    issues: Arc::from([]),
                    progress: None,
                    progress_visible: false,
                    skill_check_visible: false,
                    reliable: false,
                    ui_readable: false,
                    sprint: Default::default(),
                    observed_at: now,
                    observed_at_ms: now_ms,
                    read_span: Duration::ZERO,
                    gates: Arc::from([]),
                })
            })
            .map(|mut sample| {
                add_source_offers(&mut sample, settings, &local, &roster, world, now_ms);
                sample
            });
        if let Some(sample) = sample.as_ref() {
            self.observed = Some(sample.clone());
            self.uncertain.retain(|_, attempt| {
                attempt.offer.action == Action::Lunge
                    || attempt.offer.action == Action::SelfRescue
                    || !attempt.offer.source
                    || sample.offers.iter().any(|offer| {
                        offer.action == attempt.offer.action
                            && offer.prompt == attempt.offer.prompt
                            && offer.generation == attempt.offer.generation
                    })
            });
        }
        if let Some(error) = self.update_issues(
            sample.as_ref().filter(|sample| sample.fresh(now)),
            settings,
            read_prompts,
        ) {
            *observation_error = Some(error);
        }
        if !input_allowed {
            return self.pause(host);
        }
        self.repair_moving = host.movement_pressed();
        if self.repair_moving
            && self.active.as_ref().is_some_and(|active| active.offer.action == Action::Repair)
        {
            self.cancel(host)?;
            self.consumed.remove(&Action::Repair);
            self.uncertain.remove(&Action::Repair);
            self.last_result = None;
            self.note = "Repair paused for manual movement";
        }
        let sample = sample.filter(|sample| {
            (sample.reliable || self.outcome_until.is_some()) && sample.fresh(now)
        });
        if let Some(sample) = sample.as_ref().filter(|sample| sample.reliable) {
            self.retry_traversals(sample, now);
        }
        if self.active.is_some() {
            let was_waiting = self.outcome_until.is_some();
            self.maintain(
                host,
                settings,
                &local,
                &roster,
                world,
                view,
                sample.as_ref(),
                now,
                now_ms,
            )?;
            if self.active.is_some() || !was_waiting {
                return Ok(());
            }
        }
        if sample
            .as_ref()
            .is_some_and(|sample| sample.skill_check_visible)
        {
            self.note =
                "Skill check owns the current input; interaction attempts wait for it to finish";
            return Ok(());
        }
        let progress = sample
            .as_ref()
            .filter(|sample| sample.progress_visible)
            .and_then(|sample| sample.progress);
        let offered = sample.as_ref().and_then(|sample| match progress {
            Some(progress) => self.offered_for(
                settings,
                &local,
                &roster,
                world,
                sample,
                now,
                now_ms,
                Some(progress),
            ),
            None => self.offered(settings, &local, &roster, world, sample, now, now_ms),
        });
        if sample
            .as_ref()
            .is_some_and(|sample| sample.progress_visible)
            && offered.is_none()
        {
            self.note =
                "A game action is already in progress; no matching enabled automation can own it";
            return Ok(());
        }
        if let Some((offer, target)) = offered {
            let feedback = Feedback::capture(target, &local, &roster, world, now_ms);
            self.start_offered(host, settings, offer, target, feedback, world, now)?;
        } else if settings.combat.lunge_assist
            && self.idle_input(now)
            && self.lunge_ready(settings, now)
            && let Some(target) = lunge_target(&local, &roster, view, settings, now, now_ms)
        {
            let offer = Offer {
                action: Action::Lunge,
                prompt: local.character_address,
                generation: now_ms,
                key: None,
                mode: None,
                source: true,
            };
            let feedback = Feedback::capture(target, &local, &roster, world, now_ms);
            self.start(host, settings, offer, target, feedback, now)?;
        } else {
            if sample.is_none() && read_prompts {
                self.note =
                    "Waiting for readable current action prompts; lunge uses its own target data";
            }
            self.report_idle(settings, &local, &roster, world, view, now, now_ms);
        }
        Ok(())
    }

    pub(super) fn refresh_self_rescue_latch(&mut self, local: &PlayerSnapshot, now_ms: u64) {
        if fresh(local.updated_at_ms, now_ms)
            && fresh_state(local.state_updated_at_ms, now_ms)
            && local.life_state != PlayerLifeState::Hooked
            && local.life_state != PlayerLifeState::Unknown
        {
            self.consumed.remove(&Action::SelfRescue);
            self.uncertain.remove(&Action::SelfRescue);
        }
    }
}

}
use __action_maintain::lunge_target;
use __action_source::add_source_offers;

#[derive(Clone, Copy, Eq, PartialEq)]
struct Token {
    prompt: usize,
    generation: u64,
    target: Target,
}

struct Active {
    offer: Offer,
    token: Token,
    binding: ViolenceDistrictBinding,
    configured: ViolenceDistrictBinding,
    hold: Option<u64>,
    started: Instant,
    last_press: Instant,
    acknowledged: bool,
    check_released: bool,
    feedback: Feedback,
}

struct Traversal {
    offer: Offer,
    point: Vec3,
    retry_at: Option<Instant>,
}

struct Uncertain {
    offer: Offer,
    binding: ViolenceDistrictBinding,
    at: Instant,
}

#[derive(Default)]
pub(super) struct ActionRuntime {
    note: &'static str,
    reasons: __action_reasons::Reasons,
    show_reasons: bool,
    last_result: Option<&'static str>,
    observer: Option<ActionObserver>,
    observed: Option<Observation>,
    read_issues: Arc<[Issue]>,
    read_error: Option<Arc<str>>,
    identity: Option<(PlayerKey, usize)>,
    active: Option<Active>,
    outcome_until: Option<Instant>,
    consumed: HashMap<Action, (Token, Instant)>,
    uncertain: HashMap<Action, Uncertain>,
    traversals: HashMap<WorldEntityKey, Traversal>,
    gate_keys: Arc<[WorldEntityKey]>,
    world_sequence: u64,
    power: Power,
    last_lunge: Option<Instant>,
    repair_moving: bool,
}

impl ActionRuntime {
    #[cfg(test)]
    pub(super) fn observe_for_test(&mut self, sample: Option<Observation>) {

        if let Some(sample) = sample {
            self.identity
                .get_or_insert((sample.player, sample.character));
            self.observer = Some(ActionObserver::sample_for_test(sample.clone()));
            self.observed = Some(sample);
        } else {
            self.observer = None;
            self.observed = None;
        }

    }

    pub(super) fn update(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &ViolenceDistrictSettings,
        world: Option<&WorldSnapshot>,
        view: Option<&(GameFrameSource, Instant)>,
        input_allowed: bool,
        now: Instant,
    ) -> Result<(), Failure> {
        let mut observation_error = None;
        let result = self.update_actions(
            host,
            settings,
            world,
            view,
            input_allowed,
            now,
            &mut observation_error,
        );
        match (result, observation_error) {
            (Err(error), Some(observation)) => Err(Failure::Input(format!(
                "Observer unavailable: {observation}; input failed: {error}"
            ))),
            (Err(error), None) => Err(Failure::Input(error)),
            (Ok(()), Some(error)) => Err(Failure::Observation(error)),
            (Ok(()), None) => Ok(()),
        }
    }

    fn update_issues(
        &mut self,
        sample: Option<&Observation>,
        settings: &ViolenceDistrictSettings,
        read_prompts: bool,
    ) -> Option<Arc<str>> {
        use std::fmt::Write;

        let issues = sample.map_or(&[][..], |sample| sample.issues.as_ref());
        let relevant = issues.iter().filter(|issue| match issue {
            Issue::Prompt { action, .. } => action.enabled(settings),
            Issue::GatePower(_) => {
                settings.alerts.exit_gates_powered || Action::Gate.enabled(settings)
            }
            _ => read_prompts,
        });
        if !self.read_issues.iter().eq(relevant.clone()) {
            self.read_issues = relevant.copied().collect::<Vec<_>>().into();
            self.read_error = if self.read_issues.is_empty() {
                None
            } else {
                let mut note = String::new();
                for issue in self.read_issues.iter() {
                    if !note.is_empty() {
                        note.push_str("; ");
                    }
                    let _ = write!(note, "{issue}");
                }
                Some(note.into())
            };
        }
        self.read_error.clone()
    }

    fn start_offered(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &ViolenceDistrictSettings,
        offer: Offer,
        target: Target,
        feedback: Feedback,
        world: Option<&WorldSnapshot>,
        now: Instant,
    ) -> Result<(), String> {
        if self.start(host, settings, offer, target, feedback, now)?
            && matches!(offer.action, Action::Slide | Action::Vault)
            && let Target::World(key) = target
            && let Some(entity) =
                world.and_then(|world| world.entities.iter().find(|entity| entity.key == key))
        {
            self.traversals.insert(
                key,
                Traversal {
                    offer,
                    point: entity.position,
                    retry_at: self.active.as_ref().map(Active::expires_at),
                },
            );
        }
        Ok(())
    }

    fn start(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &ViolenceDistrictSettings,
        offer: Offer,
        target: Target,
        mut feedback: Feedback,
        now: Instant,
    ) -> Result<bool, String> {
        self.show_reasons = false;
        let token = Token {
            prompt: offer.prompt,
            generation: offer.generation,
            target,
        };
        if !self.ready(offer, now) {
            self.note = if self.uncertain.get(&offer.action).is_some_and(|attempt| {
                attempt.offer.prompt == offer.prompt && attempt.offer.generation == offer.generation
            }) {
                "Input outcome is unknown; waiting for a new prompt or binding"
            } else {
                "Input was submitted; waiting before another offered attempt"
            };
            return Ok(false);
        }
        let binding = match offer.action.check_binding(settings, offer) {
            Ok(binding) => binding,
            Err(reason) => {
                self.note = reason;
                return Ok(false);
            }
        };
        let input = match binding.mode {
            Mode::Press => host
                .press_key(binding.key, offer.action.press_ms())
                .map(|sent| (sent, None)),
            Mode::Hold | Mode::Timed => host
                .begin_hold(binding.key)
                .map(|hold| (hold.is_some(), hold)),
            Mode::Prompt => return Ok(false),
        };
        let (sent, hold) = match input {
            Ok(input) => input,
            Err(error) => {
                self.record_unknown(settings, offer, now);
                return Err(error);
            }
        };
        if !sent {
            self.note = "Input was not submitted; waiting for the key or input channel";
            return Ok(false);
        }
        let submitted_at = Instant::now().max(now);
        self.uncertain.remove(&offer.action);
        self.consumed.insert(offer.action, (token, submitted_at));
        if offer.action == Action::Lunge {
            self.last_lunge = Some(submitted_at);
        }
        feedback.submitted(crate::shared::time::unix_ms());
        self.outcome_until = None;
        self.active = Some(Active {
            offer,
            token,
            binding,
            configured: offer.action.binding(settings),
            hold,
            started: submitted_at,
            last_press: submitted_at,
            acknowledged: false,
            check_released: false,
            feedback,
        });
        self.last_result = None;
        self.note = "Input submitted; game outcome is not confirmed";
        Ok(true)
    }

    fn record_unknown(&mut self, settings: &ViolenceDistrictSettings, offer: Offer, now: Instant) {
        self.uncertain.insert(
            offer.action,
            Uncertain {
                offer,
                binding: offer.action.binding(settings),
                at: Instant::now().max(now),
            },
        );
        self.note = if offer.action == Action::Lunge {
            "Input outcome is unknown; waiting for recovery and the next attack interval"
        } else {
            "Input outcome is unknown; waiting for a new prompt or binding"
        };
        self.last_result = Some(self.note);
    }

    fn retry_traversals(&mut self, sample: &Observation, now: Instant) {
        self.traversals.retain(|_, traversal| {
            traversal.retry_at.is_none_or(|at| now < at)
                || !sample.offers.contains(&traversal.offer)
        });
    }

    pub(super) fn pause(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {
        self.show_reasons = false;
        self.repair_moving = false;
        self.note = "Paused: game input is not focused or is disabled";
        self.cancel(host)
    }

    pub(super) fn cancel(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {
        if let Some(hold) = self.active.as_ref().and_then(|active| active.hold) {
            host.end_hold(hold)?;
        }
        self.active = None;
        self.outcome_until = None;
        Ok(())
    }

    pub(super) fn reset(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {
        self.cancel(host)?;
        *self = Self::default();
        Ok(())
    }

    pub(super) fn busy(&self) -> bool {
        self.active.is_some() && self.outcome_until.is_none()
    }

    pub(super) fn hud_busy(&self, local: &PlayerSnapshot, now: Instant) -> bool {
        self.identity == Some((local.key, local.character_address))
            && self.observed.as_ref().is_some_and(|sample| {
                self.identity == Some((sample.player, sample.character))
                    && sample.ui_readable
                    && sample.fresh(now)
                    && (sample.progress_visible || sample.skill_check_visible)
            })
    }

    pub(super) fn idle_input(&self, now: Instant) -> bool {
        !self.busy()
            && self.observed.as_ref().is_some_and(|sample| {
                self.identity == Some((sample.player, sample.character))
                    && sample.ui_readable
                    && sample.fresh(now)
                    && !sample.progress_visible
                    && !sample.skill_check_visible
            })
    }

    pub(super) fn parry_input(&self, local: &PlayerSnapshot, now: Instant) -> bool {
        self.identity == Some((local.key, local.character_address)) && self.idle_input(now)
    }

    pub(super) fn sprint_state(&self, now: Instant) -> super::__sprint::State {
        self.observed
            .as_ref()
            .filter(|sample| {
                self.identity == Some((sample.player, sample.character)) && sample.fresh(now)
            })
            .map(|sample| sample.sprint)
            .unwrap_or_default()
    }

    pub(super) fn note(&self) -> &str {
        if self.show_reasons && !self.reasons.text().is_empty() {
            return self.reasons.text();
        }
        if self.note.is_empty() {
            "World actions disabled"
        } else {
            self.note
        }
    }

    pub(super) fn context(&self, now: Instant) -> Option<Action> {
        let sample = self
            .observed
            .as_ref()
            .filter(|sample| sample.reliable && sample.fresh(now))?;
        let active = self
            .active
            .as_ref()
            .filter(|_| self.outcome_until.is_none())
            .map(|active| active.offer.action);
        if active.is_some_and(|action| action.continues(sample.progress)) {
            return active;
        }
        sample.progress.or(active)
    }

    pub(super) fn qte_allowed(&self) -> bool {
        self.outcome_until.is_some()
            || self.active.as_ref().is_none_or(|active| {
                (active.hold.is_none() || active.binding.key != 0x20)
                    && check_action(active.offer.action)
            })
    }

    pub(super) fn take_notice(&mut self) -> Option<GameNotificationRequest> {
        self.power.take_notice()
    }

    pub(super) fn has_notice(&self) -> bool {

        self.power.has_notice()

    }
}

#[cfg(test)]
mod tests {
use super::super::__gate_power::Gate;
use super::*;
use crate::process::{ProcessError, ProcessIo, ProcessMemory, ProcessWrite, TargetProcess};
use crate::services::players::{PlayerLifeState, PlayerRosterStatus};
use crate::services::world::{PalletState, WorldEntitySnapshot};
use crate::shared::frame::DepthMesh;
use crate::shared::shared_math::Mat3;

mod outcomes {
use super::*;

fn advance(
    local: &mut PlayerSnapshot,
    roster: &mut PlayerRosterSnapshot,
    world: &mut WorldSnapshot,
    ms: u64,
) {
    local.updated_at_ms = ms;
    local.state_updated_at_ms = ms;
    roster.updated_at_ms = ms;
    for player in Arc::make_mut(&mut roster.players) {
        player.updated_at_ms = ms;
        player.state_updated_at_ms = ms;
    }
    world.updated_at_ms = ms;
    world.sequence += 1;
}

fn started(
    action: Action,
    mode: Mode,
    now: Instant,
) -> (
    ActionRuntime,
    Host,
    ViolenceDistrictSettings,
    PlayerSnapshot,
    PlayerRosterSnapshot,
    WorldSnapshot,
    Offer,
) {
    let (mut runtime, settings, mut local, mut roster, mut world, offers) =
        priority_fixture(Action::SelfHeal, mode, now);
    runtime.active = None;
    runtime.consumed.clear();
    let offer = if action == Action::Pallet {
        Offer {
            prompt: world.entities[1].key.address,
            generation: world.entities[1].key.generation,
            source: true,
            ..offers[1]
        }
    } else {
        Offer {
            key: Some(0x01),
            ..offers[0]
        }
    };
    let target = if action == Action::Pallet {
        Target::World(world.entities[1].key)
    } else {
        Target::Player(local.key, local.character_address)
    };
    let feedback = Feedback::capture(target, &local, &roster, Some(&world), local.updated_at_ms);
    let mut host = Host::default();
    assert!(
        runtime
            .start(&mut host, &settings, offer, target, feedback, now)
            .unwrap()
    );
    let submitted_ms = crate::shared::time::unix_ms();
    runtime
        .active
        .as_mut()
        .unwrap()
        .feedback
        .submitted(submitted_ms);
    advance(&mut local, &mut roster, &mut world, submitted_ms);
    (runtime, host, settings, local, roster, world, offer)
}

#[test]
fn pallet_prompt_disappearance_keeps_the_delayed_drop_feedback_window() {
    let now = Instant::now();
    let (mut runtime, mut host, settings, mut local, mut roster, mut world, _) =
        started(Action::Pallet, Mode::Press, now);
    let at_ms = local.updated_at_ms;
    advance(&mut local, &mut roster, &mut world, at_ms + 20);
    let hidden = sample(&local, &[], now + Duration::from_millis(20));
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&hidden),
            hidden.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(
        runtime.active.is_some(),
        "prompt disappearance must not discard submitted feedback"
    );
    assert!(
        !runtime.busy(),
        "waiting for feedback must not own gameplay input"
    );
    assert!(runtime.qte_allowed());
    runtime.observed = Some(hidden.clone());
    assert_eq!(runtime.context(hidden.observed_at), None);
    assert!(runtime.last_result.is_none());
    advance(&mut local, &mut roster, &mut world, at_ms + 60);
    Arc::make_mut(&mut world.entities)[1].pallet_state = Some(PalletState::Dropped);
    let dropped = sample(&local, &[], now + Duration::from_millis(60));
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&dropped),
            dropped.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.is_none());
    assert_eq!(
        runtime.last_result,
        Some("Selected pallet became dropped; input attribution is unconfirmed")
    );
    assert_eq!(host.inputs, [Input::Press(0x20)]);
}

#[test]
fn self_heal_releases_input_but_keeps_the_delayed_health_feedback_window() {
    let now = Instant::now();
    let (mut runtime, mut host, settings, mut local, mut roster, mut world, offer) =
        started(Action::SelfHeal, Mode::Hold, now);
    let at_ms = local.updated_at_ms;
    advance(&mut local, &mut roster, &mut world, at_ms + 20);
    let mut healing = sample(&local, &[offer], now + Duration::from_millis(20));
    healing.progress = Some(Action::SelfHeal);
    healing.progress_visible = true;
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&healing),
            healing.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.as_ref().unwrap().acknowledged);
    advance(&mut local, &mut roster, &mut world, at_ms + 40);
    let hidden = sample(&local, &[], now + Duration::from_millis(40));
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&hidden),
            hidden.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(
        runtime.active.is_some(),
        "progress disappearance must not discard submitted feedback"
    );
    assert!(runtime.active.as_ref().unwrap().hold.is_none());
    assert!(!runtime.busy());
    assert!(runtime.qte_allowed());
    runtime.observed = Some(hidden.clone());
    assert_eq!(runtime.context(hidden.observed_at), None);
    assert!(runtime.last_result.is_none());
    advance(&mut local, &mut roster, &mut world, at_ms + 80);
    local.life_state = PlayerLifeState::Alive;
    local.health = 100.0;
    let healthy = sample(&local, &[], now + Duration::from_millis(80));
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&healthy),
            healthy.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.is_none());
    assert_eq!(
        runtime.last_result,
        Some("Selected player became healthy; healing attribution is unconfirmed")
    );
    assert_eq!(
        host.inputs,
        [Input::Hold(0x01), Input::Renew(42), Input::Release(42)]
    );
}

#[test]
fn a_heuristic_player_transition_cannot_end_its_own_visible_action() {
    for action in [Action::Heal, Action::Rescue] {
        let now = Instant::now();
        let (mut runtime, mut settings, local, mut roster, world, _) =
            priority_fixture(Action::Heal, Mode::Hold, now);
        runtime.active = None;
        runtime.consumed.clear();
        settings.world.auto_heal_teammates = action == Action::Heal;
        settings.world.auto_unhook = action == Action::Rescue;
        let target_player = &mut Arc::make_mut(&mut roster.players)[0];
        target_player.life_state = if action == Action::Heal {
            PlayerLifeState::Injured
        } else {
            PlayerLifeState::Hooked
        };
        target_player.health = 50.0;
        let target = Target::Player(target_player.key, target_player.character_address);
        let offer = Offer {
            action,
            prompt: 0xd000,
            generation: 1,
            key: Some(0x01),
            mode: Some(Mode::Hold),
            source: false,
        };
        let feedback = Feedback::capture(
            target,
            &local,
            &roster,
            Some(&world),
            local.updated_at_ms,
        );
        let mut host = Host::default();
        assert!(
            runtime
                .start(&mut host, &settings, offer, target, feedback, now)
                .unwrap()
        );
        let submitted_ms = crate::shared::time::unix_ms();
        let mut local = local;
        let mut world = world;
        advance(
            &mut local,
            &mut roster,
            &mut world,
            submitted_ms + 20,
        );
        let target_player = &mut Arc::make_mut(&mut roster.players)[0];
        target_player.life_state = PlayerLifeState::Alive;
        target_player.health = 100.0;
        let mut visible = sample(
            &local,
            &[offer],
            now + Duration::from_millis(20),
        );
        visible.progress = Some(action);
        visible.progress_visible = true;

        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&visible),
                visible.observed_at,
                local.updated_at_ms,
            )
            .unwrap();

        assert!(runtime.active.is_some(), "{action:?}");
        assert!(runtime.last_result.is_none(), "{action:?}");
        assert_eq!(host.inputs, [Input::Hold(0x01), Input::Renew(42)]);
    }
}

#[test]
fn recovery_to_injured_releases_the_hold_with_or_without_the_prompt() {
    for prompt_visible in [true, false] {
        let now = Instant::now();
        let (mut runtime, mut host, settings, mut local, mut roster, mut world, offer) =
            started(Action::SelfHeal, Mode::Hold, now);
        let at_ms = local.updated_at_ms;
        local.life_state = PlayerLifeState::Downed;
        let target = Target::Player(local.key, local.character_address);
        let mut feedback = Feedback::capture(target, &local, &roster, Some(&world), at_ms);
        feedback.submitted(at_ms);
        runtime.active.as_mut().unwrap().feedback = feedback;

        if !prompt_visible {
            advance(&mut local, &mut roster, &mut world, at_ms + 20);
            let hidden = sample(&local, &[], now + Duration::from_millis(20));
            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&hidden),
                    hidden.observed_at,
                    local.updated_at_ms,
                )
                .unwrap();
            assert!(runtime.outcome_until.is_some());
            assert!(runtime.active.as_ref().unwrap().hold.is_none());
            assert!(runtime.last_result.is_none());
        }

        advance(&mut local, &mut roster, &mut world, at_ms + 40);
        local.life_state = PlayerLifeState::Injured;
        local.health = 50.0;
        let offers = if prompt_visible {
            vec![offer]
        } else {
            Vec::new()
        };
        let recovered = sample(&local, &offers, now + Duration::from_millis(40));
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&recovered),
                recovered.observed_at,
                local.updated_at_ms,
            )
            .unwrap();
        assert!(runtime.active.is_none());
        assert!(runtime.outcome_until.is_none());
        assert!(!runtime.busy());
        assert!(runtime.qte_allowed());
        assert!(!runtime.ready(offer, recovered.observed_at));
        assert_eq!(
            runtime.last_result,
            Some("Selected player recovered from downed; healing attribution is unconfirmed")
        );
        assert_eq!(host.inputs, [Input::Hold(0x01), Input::Release(42)]);
    }
}

#[test]
fn missing_pallet_outcome_expires_without_an_input_replay_or_success() {
    let now = Instant::now();
    let (mut runtime, mut host, settings, mut local, mut roster, mut world, _) =
        started(Action::Pallet, Mode::Press, now);
    let expires = runtime.active.as_ref().unwrap().expires_at();
    let at_ms = local.updated_at_ms;
    advance(&mut local, &mut roster, &mut world, at_ms + 20);
    let hidden = sample(&local, &[], now + Duration::from_millis(20));
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&hidden),
            hidden.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.is_some());
    advance(&mut local, &mut roster, &mut world, at_ms + 2_000);
    let expired = sample(&local, &[], expires);
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&expired),
            expires,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.is_none());
    assert!(runtime.last_result.unwrap().starts_with("Unknown outcome:"));
    assert_eq!(host.inputs, [Input::Press(0x20)]);
}

#[test]
fn outcome_wait_rejects_replaced_disabled_stale_or_unreadable_evidence() {
    for blocked in 0..8 {
        let now = Instant::now();
        let (mut runtime, mut host, mut settings, mut local, mut roster, mut world, offer) =
            started(Action::Pallet, Mode::Press, now);
        let at_ms = local.updated_at_ms;
        advance(&mut local, &mut roster, &mut world, at_ms + 20);
        let hidden = sample(&local, &[], now + Duration::from_millis(20));
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&hidden),
                hidden.observed_at,
                local.updated_at_ms,
            )
            .unwrap();
        assert!(runtime.active.is_some());
        advance(&mut local, &mut roster, &mut world, at_ms + 40);
        Arc::make_mut(&mut world.entities)[1].pallet_state = Some(PalletState::Dropped);
        let mut next = sample(&local, &[], now + Duration::from_millis(40));
        match blocked {
            0 => settings.world.auto_pallet = false,
            1 => settings.bindings.pallet.key = 0x45,
            2 => {
                next.offers = Arc::from([Offer {
                    generation: offer.generation + 1,
                    ..offer
                }])
            }
            3 => local.key.generation += 1,
            4 => next.read_span = __max_age + Duration::from_micros(1),
            5 => local.health = f32::NAN,
            6 => local.state_updated_at_ms = local.updated_at_ms + 1,
            _ => local.team_name = Some("Killer".into()),
        }
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&next),
                next.observed_at,
                local.updated_at_ms,
            )
            .unwrap();
        assert!(
            runtime.active.is_none(),
            "case {blocked} must retire the old attempt"
        );
        assert!(runtime.outcome_until.is_none());
        assert!(
            runtime.last_result.is_none(),
            "case {blocked} must not report a result from invalid evidence"
        );
        assert_eq!(host.inputs, [Input::Press(0x20)]);
    }
}

#[test]
fn a_higher_priority_action_can_take_over_an_outcome_wait() {
    let now = Instant::now();
    let (mut runtime, mut host, settings, mut local, mut roster, mut world, _) =
        started(Action::SelfHeal, Mode::Hold, now);
    let at_ms = local.updated_at_ms;
    advance(&mut local, &mut roster, &mut world, at_ms + 20);
    let hidden = sample(&local, &[], now + Duration::from_millis(20));
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&hidden),
            hidden.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    advance(&mut local, &mut roster, &mut world, at_ms + 40);
    let offer = Offer {
        action: Action::Pallet,
        prompt: 0xb000,
        generation: 1,
        key: Some(0x20),
        mode: Some(Mode::Press),
        source: false,
    };
    let healing = sample(&local, &[offer], now + Duration::from_millis(40));
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&healing),
            healing.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.is_none());
    assert!(!runtime.busy());
    let (next, target) = runtime
        .offered(
            &settings,
            &local,
            &roster,
            Some(&world),
            &healing,
            healing.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    assert_eq!(next, offer);
    let feedback = Feedback::capture(target, &local, &roster, Some(&world), local.updated_at_ms);
    runtime
        .start_offered(
            &mut host,
            &settings,
            next,
            target,
            feedback,
            Some(&world),
            healing.observed_at,
        )
        .unwrap();
    assert!(runtime.outcome_until.is_none());
    assert_eq!(
        host.inputs,
        [Input::Hold(0x01), Input::Release(42), Input::Press(0x20)]
    );
}

#[test]
fn repeated_empty_samples_do_not_extend_an_acknowledged_outcome_wait() {
    let now = Instant::now();
    let (mut runtime, mut host, settings, mut local, mut roster, mut world, _) =
        started(Action::SelfHeal, Mode::Hold, now);
    let at_ms = local.updated_at_ms;
    runtime.active.as_mut().unwrap().acknowledged = true;
    runtime.active.as_mut().unwrap().started = now - Duration::from_secs(20);
    let hidden = sample(&local, &[], now);
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&hidden),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    let expires = runtime.outcome_until.unwrap();
    assert_eq!(expires, now + __ack_timeout);
    for elapsed in [40, 80, 1_000, 1_999] {
        advance(&mut local, &mut roster, &mut world, at_ms + elapsed);
        let waiting = sample(&local, &[], now + Duration::from_millis(elapsed));
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&waiting),
                waiting.observed_at,
                local.updated_at_ms,
            )
            .unwrap();
        assert_eq!(runtime.outcome_until, Some(expires));
        assert!(!runtime.busy());
    }
    advance(&mut local, &mut roster, &mut world, at_ms + 2_000);
    let expired = sample(&local, &[], expires);
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&expired),
            expires,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.is_none());
    assert!(runtime.last_result.unwrap().starts_with("Unknown outcome:"));
    assert_eq!(host.inputs, [Input::Hold(0x01), Input::Release(42)]);
}

#[test]
fn a_failed_release_does_not_claim_that_input_is_free_for_outcome_waiting() {
    let now = Instant::now();
    let (mut runtime, mut host, settings, local, roster, world, _) =
        started(Action::SelfHeal, Mode::Hold, now);
    host.fail_release = true;
    let hidden = sample(&local, &[], now);
    assert_eq!(
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&hidden),
                now,
                local.updated_at_ms
            )
            .unwrap_err(),
        "release failed"
    );
    assert!(runtime.busy());
    assert!(runtime.outcome_until.is_none());
    assert_eq!(runtime.active.as_ref().unwrap().hold, Some(42));
    host.fail_release = false;
    runtime.pause(&mut host).unwrap();
    assert!(runtime.active.is_none());
    assert!(runtime.outcome_until.is_none());
}

#[test]
fn a_lower_priority_repair_offer_does_not_discard_pending_health_or_drop_feedback() {
    for action in [Action::Pallet, Action::SelfHeal] {
        let now = Instant::now();
        let (mut runtime, mut host, settings, mut local, mut roster, mut world, _) =
            started(action, Mode::Hold, now);
        let at_ms = local.updated_at_ms;
        advance(&mut local, &mut roster, &mut world, at_ms + 20);
        let hidden = sample(&local, &[], now + Duration::from_millis(20));
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&hidden),
                hidden.observed_at,
                local.updated_at_ms,
            )
            .unwrap();
        let sent = host.inputs.len();
        let offer = Offer {
            action: Action::Repair,
            prompt: 0xc000,
            generation: 1,
            key: Some(0x01),
            mode: Some(Mode::Hold),
            source: false,
        };
        advance(&mut local, &mut roster, &mut world, at_ms + 40);
        let repair = sample(&local, &[offer], now + Duration::from_millis(40));
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&repair),
                repair.observed_at,
                local.updated_at_ms,
            )
            .unwrap();
        assert!(runtime.active.is_some());
        assert!(runtime.outcome_until.is_some());
        assert!(!runtime.busy());
        assert_eq!(host.inputs.len(), sent);
        assert!(runtime.last_result.is_none());
    }
}

#[test]
fn independent_ui_errors_do_not_hide_fresh_target_outcomes_after_input_is_released() {
    use super::super::super::__action_prompt::ReadError;

    for action in [Action::Pallet, Action::SelfHeal] {
        for issue in [
            Issue::PromptRoot(ReadError::Discovery(0xd000)),
            Issue::Prompt {
                address: 0xd000,
                action: Action::Repair,
                error: ReadError::Text(0xd010),
            },
            Issue::Progress(ReadError::Text(0xd020)),
            Issue::SkillCheck(ReadError::Visibility(0xd030)),
        ] {
            let now = Instant::now();
            let (mut runtime, mut host, settings, mut local, mut roster, mut world, _) =
                started(action, Mode::Hold, now);
            let at_ms = local.updated_at_ms;
            advance(&mut local, &mut roster, &mut world, at_ms + 20);
            let hidden = sample(&local, &[], now + Duration::from_millis(20));
            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&hidden),
                    hidden.observed_at,
                    local.updated_at_ms,
                )
                .unwrap();
            let sent = host.inputs.len();
            advance(&mut local, &mut roster, &mut world, at_ms + 40);
            let mut damaged_ui = sample(&local, &[], now + Duration::from_millis(40));
            damaged_ui.issues = Arc::from([issue]);
            damaged_ui.reliable = false;
            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&damaged_ui),
                    damaged_ui.observed_at,
                    local.updated_at_ms,
                )
                .unwrap();
            assert!(runtime.active.is_some());
            advance(&mut local, &mut roster, &mut world, at_ms + 80);
            if action == Action::Pallet {
                Arc::make_mut(&mut world.entities)[1].pallet_state = Some(PalletState::Dropped);
            } else {
                local.life_state = PlayerLifeState::Alive;
                local.health = 100.0;
            }
            damaged_ui.observed_at = now + Duration::from_millis(80);
            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&damaged_ui),
                    damaged_ui.observed_at,
                    local.updated_at_ms,
                )
                .unwrap();
            assert!(runtime.active.is_none());
            assert!(
                runtime
                    .last_result
                    .unwrap()
                    .contains("attribution is unconfirmed")
            );
            assert_eq!(host.inputs.len(), sent);
        }
    }
}

#[test]
fn cancellation_wins_over_a_simultaneous_health_transition() {
    for change in 0..5 {
        let now = Instant::now();
        let (mut runtime, mut host, mut settings, mut local, mut roster, mut world, offer) =
            started(Action::SelfHeal, Mode::Hold, now);
        let at_ms = local.updated_at_ms;
        advance(&mut local, &mut roster, &mut world, at_ms + 20);
        local.life_state = PlayerLifeState::Alive;
        local.health = 100.0;
        let mut next = offer;
        match change {
            0 => settings.world.auto_self_heal = false,
            1 => settings.bindings.self_heal.key = 0x45,
            2 => next.generation += 1,
            3 => next.key = Some(0x45),
            _ => local.life_state = PlayerLifeState::Carried,
        }
        let observation = sample(&local, &[next], now + Duration::from_millis(20));
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&observation),
                observation.observed_at,
                local.updated_at_ms,
            )
            .unwrap();
        assert!(runtime.active.is_none(), "change {change}");
        assert!(
            runtime.last_result.is_none(),
            "a cancelled action must not report completion"
        );
        assert_eq!(host.inputs, [Input::Hold(0x01), Input::Release(42)]);
    }
}

}

mod repair {
use super::*;

fn update(
    runtime: &mut ActionRuntime,
    host: &mut Host,
    settings: &ViolenceDistrictSettings,
    world: &WorldSnapshot,
    offers: &[Offer],
) -> Result<(), String> {
    let now = Instant::now();
    let local = host.local.as_ref().unwrap();
    runtime.observe_for_test(Some(sample(local, offers, now)));
    runtime.update_actions(host, settings, Some(world), None, true, now, &mut None)
}

#[test]
fn movement_releases_repair_and_rearms_the_same_prompt_without_a_delay() {
    let (mut runtime, _, local, roster, world, offers) =
        priority_fixture(Action::Repair, Mode::Hold, Instant::now());
    let mut settings = ViolenceDistrictSettings::default();
    settings.world.auto_generator = true;
    let mut host = Host {
        moving: true,
        local: Some(local),
        roster,
        ..Default::default()
    };

    update(&mut runtime, &mut host, &settings, &world, &offers[..1]).unwrap();
    assert_eq!(host.inputs, vec![Input::Release(42)]);
    assert!(runtime.active.is_none());
    assert!(!runtime.consumed.contains_key(&Action::Repair));

    host.moving = false;
    update(&mut runtime, &mut host, &settings, &world, &offers[..1]).unwrap();
    assert_eq!(host.inputs, vec![Input::Release(42), Input::Hold(0x20)]);
    assert_eq!(runtime.active.as_ref().unwrap().offer, offers[0]);
}

#[test]
fn movement_blocks_repair_start_without_blocking_pallet_defense() {
    let (mut runtime, mut settings, local, roster, world, offers) =
        priority_fixture(Action::Repair, Mode::Hold, Instant::now());
    runtime.active = None;
    runtime.consumed.clear();
    settings.world.auto_heal_teammates = false;
    settings.world.auto_self_heal = false;
    let mut host = Host {
        moving: true,
        local: Some(local),
        roster,
        ..Default::default()
    };

    update(&mut runtime, &mut host, &settings, &world, &offers).unwrap();
    assert_eq!(
        runtime.active.as_ref().unwrap().offer.action,
        Action::Pallet
    );
    assert_eq!(host.inputs, vec![Input::Press(0x20)]);
}

#[test]
fn a_failed_movement_release_retains_the_hold_and_retry_receipt() {
    let (mut runtime, _, local, roster, world, offers) =
        priority_fixture(Action::Repair, Mode::Hold, Instant::now());
    let mut settings = ViolenceDistrictSettings::default();
    settings.world.auto_generator = true;
    let mut host = Host {
        moving: true,
        fail_release: true,
        local: Some(local),
        roster,
        ..Default::default()
    };

    assert_eq!(
        update(&mut runtime, &mut host, &settings, &world, &offers[..1]),
        Err("release failed".into())
    );
    assert_eq!(runtime.active.as_ref().unwrap().hold, Some(42));
    assert!(runtime.consumed.contains_key(&Action::Repair));
    assert_eq!(host.inputs, vec![Input::Release(42)]);
}

#[test]
fn movement_alone_does_not_erase_an_unknown_dispatch() {
    let (mut runtime, _, local, roster, world, offers) =
        priority_fixture(Action::Repair, Mode::Hold, Instant::now());
    let mut settings = ViolenceDistrictSettings::default();
    settings.world.auto_generator = true;
    runtime.active = None;
    runtime.consumed.clear();
    runtime.record_unknown(&settings, offers[0], Instant::now());
    let mut host = Host {
        moving: true,
        local: Some(local),
        roster,
        ..Default::default()
    };

    update(&mut runtime, &mut host, &settings, &world, &offers[..1]).unwrap();
    host.moving = false;
    update(&mut runtime, &mut host, &settings, &world, &offers[..1]).unwrap();
    assert!(runtime.uncertain.contains_key(&Action::Repair));
    assert!(host.inputs.is_empty());
}

}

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
    moving: bool,
    local: Option<PlayerSnapshot>,
    roster: PlayerRosterSnapshot,
    fail_release: bool,
    fail_input: bool,
    released: Vec<u64>,
    reject_input: bool,
    submitted_at: Option<Instant>,
    inputs: Vec<Input>,
}

impl GameModifierHost for Host {
    fn movement_pressed(&self) -> bool {

        self.moving

    }

    fn local_player(&self) -> Option<PlayerSnapshot> {

        self.local.clone()

    }

    fn player_roster(&self) -> PlayerRosterSnapshot {

        self.roster.clone()

    }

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
            generator_activity: Default::default(),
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
        configured: offer.action.binding(&settings),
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
            retry_at: Some(now + __ack_timeout),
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
        ui_readable: true,
        sprint: Default::default(),
        observed_at: now,
        observed_at_ms: local.updated_at_ms,
        read_span: Duration::ZERO,
        gates: Arc::from([]),
    }
}

#[test]
fn carried_state_does_not_invent_a_wiggle_offer() {

    let now = Instant::now();
    let (runtime, mut settings, mut local, world, _) = fixture(now);
    let roster = PlayerRosterSnapshot::default();
    settings.player.auto_wiggle = true;
    settings.bindings.wiggle = ViolenceDistrictBinding {
        key: 0x41,
        mode: Mode::Press,
        hold_ms: 500,
    };
    local.life_state = PlayerLifeState::Carried;
    let mut carried = sample(&local, &[], now);

    add_source_offers(
        &mut carried,
        &settings,
        &local,
        &roster,
        Some(&world),
        local.updated_at_ms,
    );

    assert!(carried.offers.iter().all(|offer| offer.action != Action::Wiggle));

    let offered = Offer {
        action: Action::Wiggle,
        prompt: 0x5000,
        generation: 1,
        key: Some(0x41),
        mode: Some(Mode::Press),
        source: false,
    };
    let mut visible = sample(&local, &[offered], now);
    add_source_offers(
        &mut visible,
        &settings,
        &local,
        &roster,
        Some(&world),
        local.updated_at_ms,
    );

    assert_eq!(
        runtime.offered(
            &settings,
            &local,
            &roster,
            Some(&world),
            &visible,
            now,
            local.updated_at_ms,
        ),
        Some((
            offered,
            Target::Player(local.key, local.character_address),
        ))
    );

}

#[test]
fn manual_progress_and_unreadable_ui_do_not_grant_idle_input() {
    let now = Instant::now();
    let (mut runtime, _, local, _, _) = fixture(now);
    runtime.active = None;
    runtime.identity = Some((local.key, local.character_address));
    assert!(!runtime.idle_input(now));
    let observation = sample(&local, &[], now);
    runtime.observed = Some(observation.clone());
    assert!(runtime.idle_input(now));
    for change in 0..6 {
        let mut observation = observation.clone();
        match change {
            0 => observation.progress_visible = true,
            1 => observation.skill_check_visible = true,
            2 => observation.ui_readable = false,
            3 => observation.observed_at = now - Duration::from_millis(51),
            4 => observation.character += 1,
            _ => observation.read_span = Duration::from_millis(51),
        }
        runtime.observed = Some(observation);
        assert!(!runtime.idle_input(now), "case {change}");
    }
    runtime.observed = Some(observation);
    assert!(runtime.idle_input(now));
    assert!(runtime.parry_input(&local, now));
    let mut respawned = local.clone();
    respawned.character_address += 1;
    assert!(!runtime.parry_input(&respawned, now));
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
        configured: action.binding(&settings),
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
fn owned_interaction_flags_keep_the_matching_hold_when_ui_disappears() {
    use super::super::__action_prompt::Progress;
    for action in [Action::Repair, Action::Heal, Action::SelfHeal] {
        let now = Instant::now();
        let (mut runtime, settings, local, roster, world, _) =
            priority_fixture(action, Mode::Hold, now);
        let reported = if action == Action::SelfHeal {
            Action::Heal
        } else {
            action
        };
        let progress = super::super::__interaction_state::merge(
            Progress::Hidden,
            Some(Progress::Active(Some(reported))),
        );
        let mut observation = sample(&local, &[], now);
        let Progress::Active(progress) = progress else {
            panic!("expected active interaction");
        };
        observation.progress = progress;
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
        assert!(runtime.active.as_ref().unwrap().acknowledged);
        assert_eq!(host.inputs, [Input::Renew(42)]);
    }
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
        now + __ack_timeout,
    );
    runtime.retry_traversals(&new_prompt, now + __ack_timeout);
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
    runtime.retry_traversals(&visible, now + __ack_timeout - Duration::from_micros(1));
    assert_eq!(runtime.traversals.len(), 1);
    runtime.retry_traversals(&visible, now + __ack_timeout);
    assert!(runtime.traversals.is_empty());
    assert_eq!(host.released, [42]);
}

#[test]
fn an_unacknowledged_visible_attempt_releases_and_waits_for_a_new_generation() {
    let now = Instant::now();
    let (mut runtime, settings, local, world, offer) = fixture(now);
    let mut host = Host::default();
    let visible = sample(&local, &[offer], now + __ack_timeout);
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &PlayerRosterSnapshot::default(),
            Some(&world),
            None,
            Some(&visible),
            now + __ack_timeout,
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
    assert!(!runtime.ready(offer, now + __ack_timeout * 2));
    assert!(runtime.ready(
        Offer {
            generation: offer.generation + 1,
            ..offer
        },
        now + __ack_timeout * 2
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
    let visible = sample(&local, &[offer], now + __ack_timeout);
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
            now + __ack_timeout,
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
    runtime.retry_traversals(&ended, now + __ack_timeout);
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
        now + __ack_timeout + Duration::from_millis(3_000)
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
        assert!(active.expires_at() >= submitted_at + __ack_timeout + hold);
        assert!(!runtime.ready(offer, control_tick + __ack_timeout));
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
    runtime.outcome_until = Some(now + __ack_timeout);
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
fn self_rescue_attempt_stays_latched_until_a_verified_hook_episode_ends() {
    let now = Instant::now();
    let (_, mut settings, mut local, roster, world, _) =
        priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_self_unhook = true;
    local.life_state = PlayerLifeState::Hooked;
    let offer = Offer {
        action: Action::SelfRescue,
        prompt: local.character_address,
        generation: local.key.generation,
        key: None,
        mode: None,
        source: true,
    };
    let target = Target::Player(local.key, local.character_address);
    let capture = || {
        Feedback::capture(
            target,
            &local,
            &roster,
            Some(&world),
            local.updated_at_ms,
        )
    };
    let mut runtime = ActionRuntime::default();
    let mut host = Host::default();
    assert!(
        runtime
            .start(&mut host, &settings, offer, target, capture(), now)
            .unwrap()
    );
    assert!(!runtime.ready(offer, now + Duration::from_secs(30)));
    runtime.record_unknown(&settings, offer, now + __ack_timeout);
    runtime.pause(&mut host).unwrap();
    assert!(runtime.uncertain.contains_key(&Action::SelfRescue));
    assert!(!runtime.ready(offer, now + Duration::from_secs(60)));

    runtime.refresh_self_rescue_latch(&local, local.updated_at_ms);
    assert!(!runtime.ready(offer, now + Duration::from_secs(60)));
    local.life_state = PlayerLifeState::Unknown;
    runtime.refresh_self_rescue_latch(&local, local.updated_at_ms);
    assert!(!runtime.ready(offer, now + Duration::from_secs(60)));
    local.life_state = PlayerLifeState::Alive;
    runtime.refresh_self_rescue_latch(&local, local.updated_at_ms);
    assert!(runtime.ready(offer, now + Duration::from_secs(60)));
}

#[test]
fn rejected_self_rescue_dispatch_remains_retryable() {
    let now = Instant::now();
    let (_, mut settings, mut local, roster, world, _) =
        priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_self_unhook = true;
    local.life_state = PlayerLifeState::Hooked;
    let offer = Offer {
        action: Action::SelfRescue,
        prompt: local.character_address,
        generation: local.key.generation,
        key: None,
        mode: None,
        source: true,
    };
    let target = Target::Player(local.key, local.character_address);
    let feedback = Feedback::capture(
        target,
        &local,
        &roster,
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
    assert!(runtime.consumed.is_empty());
    assert!(runtime.uncertain.is_empty());
    assert!(runtime.ready(offer, now));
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
fn source_offers_are_rebuilt_when_the_current_target_disappears() {
    let now = Instant::now();
    let (_, mut settings, local, roster, mut world, _) =
        priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_self_heal = false;
    let mut observation = sample(&local, &[], now);
    observation.reliable = false;
    observation.ui_readable = false;
    add_source_offers(
        &mut observation,
        &settings,
        &local,
        &roster,
        Some(&world),
        local.updated_at_ms,
    );
    assert!(observation.reliable);
    assert!(
        observation
            .offers
            .iter()
            .any(|offer| offer.action == Action::Pallet)
    );

    world.entities = Arc::from([]);
    add_source_offers(
        &mut observation,
        &settings,
        &local,
        &roster,
        Some(&world),
        local.updated_at_ms,
    );
    assert!(observation.offers.is_empty());
    assert!(!observation.reliable);
}

#[test]
fn unknown_busy_progress_blocks_new_prompt_actions() {
    let now = Instant::now();
    let (_, settings, local, world, offer) = fixture(now);
    let runtime = ActionRuntime::default();
    let roster = PlayerRosterSnapshot::default();
    let mut observation = sample(&local, &[offer], now);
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
            .is_some()
    );
    observation.progress_visible = true;
    observation.progress = None;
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

    observation.progress = Some(Action::Vault);
    assert!(
        runtime
            .offered_for(
                &settings,
                &local,
                &roster,
                Some(&world),
                &observation,
                now,
                local.updated_at_ms,
                Some(Action::Vault)
            )
            .is_some()
    );
}

#[test]
fn unknown_busy_progress_releases_an_unacknowledged_hold() {
    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) =
        priority_fixture(Action::Repair, Mode::Hold, now);
    runtime.active.as_mut().unwrap().acknowledged = false;
    let mut observation = sample(&local, &offers, now);
    observation.progress_visible = true;
    observation.progress = None;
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
    assert!(runtime.active.is_none());
    assert_eq!(host.inputs, vec![Input::Release(42)]);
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
fn empty_pallet_binding_uses_current_state_without_overriding_conflicting_input() {

    let now = Instant::now();
    let (_, mut settings, local, roster, mut world, _) =
        priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_self_heal = false;
    settings.bindings.pallet = Default::default();
    let prompt = Offer {
        action: Action::Pallet,
        prompt: 0xdead,
        generation: 99,
        key: None,
        mode: None,
        source: false,
    };
    for (key, mode, source) in [
        (None, None, true),
        (Some(0x20), None, true),
        (None, Some(Mode::Press), true),
        (Some(0x45), None, false),
        (None, Some(Mode::Hold), false),
        (Some(0x45), Some(Mode::Hold), false),
    ] {
        let current = Offer { key, mode, ..prompt };
        let mut observation = sample(&local, &[current], now);
        add_source_offers(
            &mut observation, &settings, &local, &roster, Some(&world),
            local.updated_at_ms,
        );
        assert_eq!(observation.offers.len(), 1);
        assert_eq!(observation.offers[0].source, source, "{key:?} {mode:?}");
        if source {
            assert_eq!(observation.offers[0].prompt, 0x9000);
            assert_eq!(observation.offers[0].generation, 1);
            let binding = Action::Pallet.check_binding(&settings, observation.offers[0]).unwrap();
            assert_eq!((binding.key, binding.mode), (0x20, Mode::Press));
        } else {
            assert_eq!(observation.offers[0], current);
        }
    }
    world.entities = Arc::from([]);
    let mut observation = sample(&local, &[prompt], now);
    add_source_offers(
        &mut observation, &settings, &local, &roster, Some(&world),
        local.updated_at_ms,
    );
    assert_eq!(observation.offers.as_ref(), &[prompt]);
    assert!(Action::Pallet.check_binding(&settings, observation.offers[0]).is_err());

}

#[test]
fn empty_self_unhook_binding_requires_current_hooked_state() {

    let now = Instant::now();
    let (_, mut settings, mut local, roster, world, _) =
        priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_self_heal = false;
    settings.world.auto_pallet = false;
    settings.world.auto_self_unhook = true;
    settings.bindings.self_rescue = Default::default();
    let prompt = Offer {
        action: Action::SelfRescue,
        prompt: 0xdead,
        generation: 99,
        key: None,
        mode: None,
        source: false,
    };
    for life in [PlayerLifeState::Hooked, PlayerLifeState::Alive, PlayerLifeState::Unknown] {
        local.life_state = life;
        let mut observation = sample(&local, &[prompt], now);
        add_source_offers(
            &mut observation, &settings, &local, &roster, Some(&world),
            local.updated_at_ms,
        );
        assert_eq!(observation.offers.len(), 1);
        if life == PlayerLifeState::Hooked {
            assert!(observation.offers[0].source);
            assert_eq!(observation.offers[0].prompt, local.character_address);
            let binding = Action::SelfRescue.check_binding(&settings, observation.offers[0]).unwrap();
            assert_eq!((binding.key, binding.mode), (0x01, Mode::Press));
        } else {
            assert_eq!(observation.offers.as_ref(), &[prompt]);
        }
    }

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
    assert!(observation.offers.is_empty());
    Arc::make_mut(&mut roster.players)[0].user_id = Some(123);
    local.control.carrying = Some(true);
    local.control.carried_user_id = Some(123);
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
        source: 4,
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

    Arc::make_mut(&mut observation.gates)[0].powered = None;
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

mod __action_reason_tests {
use super::*;

fn idle_fixture(
    now: Instant,
) -> (
    ActionRuntime,
    ViolenceDistrictSettings,
    PlayerSnapshot,
    PlayerRosterSnapshot,
    WorldSnapshot,
    [Offer; 2],
) {
    let (_, mut settings, local, roster, world, offers) =
        priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_vault = false;
    (
        ActionRuntime::default(),
        settings,
        local,
        roster,
        world,
        offers,
    )
}

#[test]
fn a_visible_pallet_prompt_does_not_bypass_an_exact_current_target() {
    let now = Instant::now();
    let (mut runtime, settings, local, roster, mut world, offers) = idle_fixture(now);
    world.updated_at_ms = local.updated_at_ms - 1_001;
    let observation = sample(&local, &offers[1..], now);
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
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    assert!(
        runtime
            .note()
            .contains("Pallet: World snapshot is unavailable or stale")
    );
    assert!(
        runtime
            .note()
            .contains("Self Heal: No visible self-heal or recovery prompt")
    );
    assert!(!runtime.note().contains("Generator:"));
    assert!(!runtime.note().contains("game outcome is not confirmed"));
    assert!(!runtime.busy());
}

#[test]
fn action_reasons_use_the_same_role_state_and_target_checks_as_selection() {
    let now = Instant::now();
    let (runtime, settings, local, roster, world, offers) = idle_fixture(now);
    for (change, reason) in [
        (0, "Local motion snapshot is unavailable or stale"),
        (2, "Requires the Survivor role"),
    ] {
        let mut changed = local.clone();
        match change {
            0 => changed.updated_at_ms = local.updated_at_ms - 101,
            1 => changed.state_updated_at_ms = local.updated_at_ms - 501,
            2 => changed.team_name = Some("Spectator".into()),
            _ => changed.life_state = PlayerLifeState::Alive,
        }
        let observation = sample(&changed, &offers[..1], now);
        assert_eq!(
            runtime.offer_target(
                offers[0],
                &settings,
                &changed,
                &roster,
                Some(&world),
                now,
                local.updated_at_ms
            ),
            Err(reason)
        );
        assert!(!Action::SelfHeal.eligible(&changed, local.updated_at_ms));
        assert!(
            runtime
                .offered(
                    &settings,
                    &changed,
                    &roster,
                    Some(&world),
                    &observation,
                    now,
                    local.updated_at_ms
                )
                .is_none()
        );
    }
    for change in [1, 3] {
        let mut changed = local.clone();
        if change == 1 {
            changed.state_updated_at_ms = local.updated_at_ms - 501;
        } else {
            changed.life_state = PlayerLifeState::Alive;
        }
        let observation = sample(&changed, &offers[..1], now);
        assert_eq!(
            runtime.offer_target(
                offers[0],
                &settings,
                &changed,
                &roster,
                Some(&world),
                now,
                local.updated_at_ms,
            ),
            Ok(Target::Player(changed.key, changed.character_address))
        );
        assert!(!Action::SelfHeal.eligible(&changed, local.updated_at_ms));
        assert!(
            runtime
                .offered(
                    &settings,
                    &changed,
                    &roster,
                    Some(&world),
                    &observation,
                    now,
                    local.updated_at_ms,
                )
                .is_some()
        );
    }
    assert_eq!(
        runtime.offer_target(
            offers[0],
            &settings,
            &local,
            &roster,
            Some(&world),
            now,
            local.updated_at_ms
        ),
        Ok(Target::Player(local.key, local.character_address))
    );

    let mut downed = local.clone();
    downed.life_state = PlayerLifeState::Downed;
    downed.health = 0.0;
    assert_eq!(
        runtime.offer_target(
            offers[0],
            &settings,
            &downed,
            &roster,
            Some(&world),
            now,
            local.updated_at_ms,
        ),
        Ok(Target::Player(downed.key, downed.character_address))
    );
}

#[test]
fn pallet_prompt_requires_a_current_threat_before_selection_and_continuation() {

    let now = Instant::now();
    let (runtime, settings, local, roster, world, offers) = idle_fixture(now);
    let prompt = Target::Prompt(offers[1].prompt, offers[1].generation);
    for change in 0..7 {
        let mut players = roster.clone();
        match change {
            0 => players.players = Arc::from([]),
            1 => players.status = PlayerRosterStatus::Stale,
            2 => Arc::make_mut(&mut players.players)[1].sequence += 1,
            3 => Arc::make_mut(&mut players.players)[1].position = None,
            4 => {
                Arc::make_mut(&mut players.players)[1].state_updated_at_ms =
                    local.updated_at_ms - 501;
            }
            5 => Arc::make_mut(&mut players.players)[1].health = 0.0,
            _ => {
                Arc::make_mut(&mut players.players)[1].position = Some(Vec3 {
                    z: 50.0,
                    ..Default::default()
                });
            }
        }
        assert!(
            runtime.offered(
                &settings, &local, &players, Some(&world),
                &sample(&local, &offers[1..], now), now, local.updated_at_ms,
            ).is_none(),
            "case {change}"
        );
        assert!(
            Action::Pallet.target(
                &local, &players, Some(&world), &settings, local.updated_at_ms, Some(prompt),
            ).is_none(),
            "retained case {change}"
        );
    }
    assert!(
        Action::Pallet
            .target(
                &local,
                &roster,
                None,
                &settings,
                local.updated_at_ms,
                Some(prompt)
            )
            .is_none()
    );

}

#[test]
fn pallet_prompt_does_not_replace_the_local_position_needed_for_threat_range() {

    let now = Instant::now();
    let (runtime, settings, local, roster, world, offers) = idle_fixture(now);
    for position in [None, Some(Vec3 { x: f32::NAN, ..Default::default() })] {
        let mut changed = local.clone();
        changed.position = position;
        assert!(
            runtime.offered(
                &settings, &changed, &roster, Some(&world),
                &sample(&changed, &offers[1..], now), now, local.updated_at_ms,
            ).is_none()
        );
    }

}

#[test]
fn pallet_reasons_distinguish_missing_threat_range_and_used_state() {
    let now = Instant::now();
    let (runtime, settings, local, roster, world, offers) = idle_fixture(now);
    let source = Offer {
        prompt: world.entities[1].key.address,
        generation: world.entities[1].key.generation,
        source: true,
        ..offers[1]
    };
    for (change, reason) in [
        (0, "No current Killer observation"),
        (1, "Killer is outside the automatic pallet threat range"),
        (4, "Current Killer position is unavailable"),
    ] {
        let mut players = roster.clone();
        let mut objects = world.clone();
        match change {
            0 => players.players = Arc::from([]),
            1 => {
                Arc::make_mut(&mut players.players)[1].position = Some(Vec3 {
                    z: 50.0,
                    ..Default::default()
                })
            }
            2 => Arc::make_mut(&mut objects.entities)[1].pallet_state = Some(PalletState::Dropped),
            3 => {
                Arc::make_mut(&mut objects.entities)[1].position = Vec3 {
                    z: 50.0,
                    ..Default::default()
                }
            }
            _ => Arc::make_mut(&mut players.players)[1].position = None,
        }
        assert_eq!(
            runtime.offer_target(
                source,
                &settings,
                &local,
                &players,
                Some(&objects),
                now,
                local.updated_at_ms
            ),
            Err(reason)
        );
        let prompt_result = runtime.offer_target(
            offers[1],
            &settings,
            &local,
            &players,
            Some(&objects),
            now,
            local.updated_at_ms,
        );
        assert_eq!(prompt_result, Err(reason));
        assert!(
            Action::Pallet
                .target(
                    &local,
                    &players,
                    Some(&objects),
                    &settings,
                    local.updated_at_ms,
                    None
                )
                .is_none()
        );
    }
    for change in 2..=3 {
        let mut objects = world.clone();
        if change == 2 {
            Arc::make_mut(&mut objects.entities)[1].pallet_state = Some(PalletState::Dropped);
        } else {
            Arc::make_mut(&mut objects.entities)[1].position = Vec3 {
                z: 50.0,
                ..Default::default()
            };
        }
        assert!(
            runtime
                .offer_target(
                    offers[1],
                    &settings,
                    &local,
                    &roster,
                    Some(&objects),
                    now,
                    local.updated_at_ms,
                )
                .is_err()
        );
        assert!(
            Action::Pallet
                .target(
                    &local,
                    &roster,
                    Some(&objects),
                    &settings,
                    local.updated_at_ms,
                    None,
                )
                .is_none()
        );
    }
    assert_eq!(
        runtime.offer_target(
            offers[1],
            &settings,
            &local,
            &roster,
            Some(&world),
            now,
            local.updated_at_ms
        ),
        Ok(Target::World(world.entities[1].key))
    );

    let mut edge = roster.clone();
    Arc::make_mut(&mut edge.players)[1].position = Some(Vec3 {
        z: 16.0,
        ..Default::default()
    });
    assert_eq!(
        runtime.offer_target(
            offers[1],
            &settings,
            &local,
            &edge,
            Some(&world),
            now,
            local.updated_at_ms,
        ),
        Ok(Target::World(world.entities[1].key))
    );
}

#[test]
fn pallet_threat_is_measured_from_the_selected_pallet_geometry() {
    use crate::services::world::WorldPartGeometry;

    let now = Instant::now();
    let (runtime, settings, local, mut roster, mut world, offers) = idle_fixture(now);
    let pallet_position = world.entities[1].position;
    let pallet_key = world.entities[1].key;
    Arc::make_mut(&mut world.entities)[1].geometry = Arc::from([WorldPartGeometry {
        address: 0xb000,
        position: pallet_position,
        rotation: Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        },
        size: Vec3 {
            x: 40.0,
            y: 2.0,
            z: 2.0,
        },
        authored_scale: None,
        mesh_id: None,
        mesh: None,
    }]);
    Arc::make_mut(&mut roster.players)[1].position = Some(Vec3 {
        x: 18.0,
        ..pallet_position
    });
    assert_eq!(
        runtime.offer_target(
            offers[1],
            &settings,
            &local,
            &roster,
            Some(&world),
            now,
            local.updated_at_ms,
        ),
        Ok(Target::World(pallet_key))
    );
}

#[test]
fn one_pallet_cannot_borrow_a_killer_threat_from_another_pallet() {
    let now = Instant::now();
    let (runtime, mut settings, local, mut roster, mut world, offers) = idle_fixture(now);
    settings.world.pallet_range = 20.0;
    let mut entities = world.entities.to_vec();
    let first = &mut entities[1];
    first.position = Vec3 {
        x: -2.0,
        ..Default::default()
    };
    first.geometry = Arc::from([]);
    let mut second = first.clone();
    second.key.address = 0xb000;
    second.position.x = 18.0;
    let second_key = second.key;
    world.entities = Arc::from([entities[0].clone(), entities[1].clone(), second]);
    Arc::make_mut(&mut roster.players)[1].position = Some(Vec3 {
        x: 18.0,
        ..Default::default()
    });
    assert!(
        runtime
            .offer_target(
                offers[1],
                &settings,
                &local,
                &roster,
                Some(&world),
                now,
                local.updated_at_ms,
            )
            .is_err()
    );
    assert_eq!(
        Action::Pallet.target(
            &local,
            &roster,
            Some(&world),
            &settings,
            local.updated_at_ms,
            Some(Target::World(second_key)),
        ),
        Some(Target::World(second_key))
    );
}

#[test]
fn idle_reasons_preserve_unknown_outcome_retry_and_traversal_guards() {
    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) = idle_fixture(now);
    let offer = offers[1];
    runtime.record_unknown(&settings, offer, now);
    assert_eq!(
        runtime.offer_target(
            offer,
            &settings,
            &local,
            &roster,
            Some(&world),
            now,
            local.updated_at_ms
        ),
        Err("Input outcome unknown; waiting for a new prompt or binding")
    );
    runtime.uncertain.clear();
    let token = Token {
        prompt: offer.prompt,
        generation: offer.generation,
        target: Target::World(world.entities[1].key),
    };
    runtime.consumed.insert(Action::Pallet, (token, now));
    assert_eq!(
        runtime.offer_target(
            offer,
            &settings,
            &local,
            &roster,
            Some(&world),
            now,
            local.updated_at_ms
        ),
        Err("Input already submitted; waiting for the retry interval")
    );
    assert!(
        runtime
            .offer_target(
                Offer {
                    generation: 2,
                    ..offer
                },
                &settings,
                &local,
                &roster,
                Some(&world),
                now,
                local.updated_at_ms
            )
            .is_ok()
    );

    let (mut traversal, settings, local, world, offer) = fixture(now);
    traversal.active = None;
    traversal.consumed.clear();
    assert_eq!(
        traversal.offer_target(
            offer,
            &settings,
            &local,
            &roster,
            Some(&world),
            now,
            local.updated_at_ms
        ),
        Err("Traversal is already latched; waiting for exit or retry")
    );
    assert_eq!(traversal.traversals.len(), 1);
}

#[test]
fn unreadable_prompts_are_not_reported_as_absent_or_allowed_to_block_other_offers() {
    use crate::games::violence_district::__action_prompt::ReadError;

    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) = idle_fixture(now);
    let mut observation = sample(&local, &offers[..1], now);
    observation.issues = Arc::from([Issue::Prompt {
        address: offers[1].prompt,
        action: Action::Pallet,
        error: ReadError::Text(0xa010),
    }]);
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
    observation.offers = Arc::from([]);
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    assert!(
        runtime
            .note()
            .contains("Pallet: Action prompt could not be read")
    );
    assert!(
        runtime
            .note()
            .contains("Self Heal: No visible self-heal or recovery prompt")
    );
    observation.reliable = false;
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    assert!(runtime.note().contains("Action UI snapshot is unreliable"));
    assert!(!runtime.note().contains("No visible"));
}

#[test]
fn idle_note_cache_reuses_unchanged_text_and_drops_disabled_or_paused_reasons() {
    let now = Instant::now();
    let (mut runtime, mut settings, local, roster, world, _) = idle_fixture(now);
    let observation = sample(&local, &[], now);
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    let pointer = runtime.note().as_ptr();
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    assert_eq!(runtime.note().as_ptr(), pointer);
    settings.world.auto_pallet = false;
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    assert!(!runtime.note().contains("Pallet:"));
    assert!(runtime.note().contains("Self Heal:"));
    let mut host = Host::default();
    runtime.pause(&mut host).unwrap();
    assert_eq!(
        runtime.note(),
        "Paused: game input is not focused or is disabled"
    );
    assert!(host.inputs.is_empty());
    runtime.reset(&mut host).unwrap();
    assert_eq!(runtime.note(), "World actions disabled");
}

#[test]
fn every_enabled_interaction_has_its_own_idle_reason_without_claiming_submission() {
    let now = Instant::now();
    let (mut runtime, mut settings, local, roster, world, _) = idle_fixture(now);
    settings.world.auto_generator = true;
    settings.world.auto_heal_teammates = true;
    settings.world.auto_unhook = true;
    settings.world.auto_self_unhook = true;
    settings.world.auto_vault = true;
    settings.world.auto_open_exit_gate = true;
    settings.combat.auto_carry = true;
    settings.combat.auto_hook = true;
    settings.combat.lunge_assist = true;
    settings.player.auto_wiggle = true;
    let observation = sample(&local, &[], now);
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    for name in [
        "Generator",
        "Teammate Heal",
        "Self Heal",
        "Unhook",
        "Self Unhook",
        "Pallet",
        "Pallet Slide",
        "Vault",
        "Exit Gate",
        "Carry",
        "Hook",
        "Wiggle",
        "Lunge",
    ] {
        assert!(
            runtime.note().contains(format!("{name}: ").as_str()),
            "missing {name}: {}",
            runtime.note()
        );
    }
    assert!(!runtime.note().contains("submitted"));
    assert!(!runtime.busy());
}

#[test]
fn stale_and_replaced_prompt_snapshots_never_become_current_idle_evidence() {
    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) = idle_fixture(now);
    let mut observation = sample(&local, &offers, now - __max_age - Duration::from_millis(1));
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
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    assert!(
        runtime
            .note()
            .contains("Current action prompts are unavailable or stale")
    );
    observation.observed_at = now;
    observation.character += 1;
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    assert!(
        runtime
            .note()
            .contains("Action prompts belong to another player or character")
    );
    assert!(!runtime.note().contains("Ready"));
}

#[test]
fn a_recovered_self_heal_offer_still_submits_input_and_replaces_the_old_idle_note() {
    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) = idle_fixture(now);
    runtime.observed = Some(sample(&local, &[], now));
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    let mut notes = crate::games::violence_district::__action_status::Notes::default();
    notes.update(
        [None, None, None, None, Some(runtime.note())],
        std::array::from_fn(|_| Ok(())),
        [None; 7],
    );
    assert!(
        notes
            .text()
            .contains("Self Heal: No visible self-heal or recovery prompt")
    );
    let observation = sample(&local, &offers[..1], now);
    let (offer, target) = runtime
        .offered(
            &settings,
            &local,
            &roster,
            Some(&world),
            &observation,
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert_eq!(target, Target::Player(local.key, local.character_address));
    let feedback = Feedback::capture(target, &local, &roster, Some(&world), local.updated_at_ms);
    let mut host = Host::default();
    assert!(
        runtime
            .start(&mut host, &settings, offer, target, feedback, now)
            .unwrap()
    );
    assert_eq!(host.inputs, vec![Input::Hold(0x20)]);
    notes.update(
        [None, None, None, None, Some(runtime.note())],
        std::array::from_fn(|_| Ok(())),
        [None; 7],
    );
    assert!(!notes.text().contains("No visible"));
    assert!(
        notes
            .text()
            .contains("Input submitted; game outcome is not confirmed")
    );
}

}

#[test]
fn interaction_fade_requires_fresh_readable_ui_for_the_current_character() {
    let now = Instant::now();
    let (mut runtime, _, local, _, _) = fixture(now);
    runtime.identity = Some((local.key, local.character_address));
    assert!(!runtime.hud_busy(&local, now));
    for change in 0..7 {
        let mut observation = sample(&local, &[], now);
        observation.progress_visible = true;
        match change {
            0 => {}
            1 => {
                observation.progress_visible = false;
                observation.skill_check_visible = true;
            }
            2 => observation.ui_readable = false,
            3 => observation.observed_at = now - Duration::from_secs(1),
            4 => observation.character += 1,
            5 => observation.read_span = Duration::from_secs(1),
            _ => observation.progress_visible = false,
        }
        runtime.observed = Some(observation);
        assert_eq!(runtime.hud_busy(&local, now), change < 2, "case {change}");
    }
}

}

}

mod __interaction_state {
use crate::process::ProcessIo;
use crate::sdk::Instance;

use super::__action_prompt::Progress;
use super::__action_types::Action;

const __flags: [(&str, Action); 7] = [
    ("isRepairing", Action::Repair),
    ("isHealing", Action::Heal),
    ("isUnhooking", Action::Rescue),
    ("isExiting", Action::Gate),
    ("isDroppingPallet", Action::Pallet),
    ("isSliding", Action::Slide),
    ("isVaulting", Action::Vault),
];

pub(super) fn find(process: &dyn ProcessIo, character: usize) -> Option<usize> {
    let children = Instance::new(process, character).children().ok()?;
    if children.len() > 256 {
        return None;
    }
    let mut candidates = children.iter().filter(|child| {
        child.name().ok().as_deref() == Some("CheckInterractable")
            && child.class().ok().as_deref() == Some("LocalScript")
    });
    let candidate = candidates.next()?;
    candidates.next().is_none().then_some(candidate.address)
}

pub(super) fn read(process: &dyn ProcessIo, character: usize, address: usize) -> Option<Progress> {
    let instance = Instance::new(process, address);
    if instance.parent().ok()??.address != character
        || instance.name().ok().as_deref() != Some("CheckInterractable")
        || instance.class().ok().as_deref() != Some("LocalScript")
    {
        return None;
    }
    let attributes = instance.typed_attributes().ok()??;
    let progress = classify(|name| {
        if attributes.get(name).is_none() {
            Ok(None)
        } else {
            attributes.boolean(name).map(Some).ok_or(())
        }
    })?;
    (instance.parent().ok()??.address == character).then_some(progress)
}

fn classify(mut read: impl FnMut(&str) -> Result<Option<bool>, ()>) -> Option<Progress> {
    let action = read("action").ok()?;
    let mut active = None;
    for (name, action) in __flags {
        if read(name).ok()? != Some(true) {
            continue;
        }
        if active.is_some() {
            return Some(Progress::Active(None));
        }
        active = Some(action);
    }
    if action == Some(true) {
        Some(Progress::Active(None))
    } else {
        Some(active.map_or(Progress::Hidden, |action| Progress::Active(Some(action))))
    }
}

pub(super) fn merge(ui: Progress, activity: Option<Progress>) -> Progress {
    let Some(Progress::Active(action)) = activity else {
        return ui;
    };
    match ui {
        Progress::Active(Some(current))
            if action.is_some_and(|action| current.continues(Some(action))) =>
        {
            ui
        }
        Progress::Active(_) => Progress::Active(None),
        _ => Progress::Active(action),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_flags_survive_hidden_ui_without_inventing_completion() {
        for (name, action) in __flags {
            let active = classify(|key| Ok(Some(key == name))).unwrap();
            assert_eq!(
                merge(Progress::Hidden, Some(active)),
                Progress::Active(Some(action))
            );
            assert_eq!(
                merge(Progress::Active(Some(action)), Some(Progress::Hidden)),
                Progress::Active(Some(action))
            );
        }
        assert_eq!(classify(|_| Ok(None)), Some(Progress::Hidden));
        assert_eq!(
            classify(|name| Ok(Some(name == "action"))),
            Some(Progress::Active(None))
        );
        assert_eq!(
            classify(|name| Ok(Some(matches!(name, "isHealing" | "isRepairing")))),
            Some(Progress::Active(None))
        );
        assert_eq!(
            merge(
                Progress::Active(Some(Action::Repair)),
                Some(Progress::Active(Some(Action::Heal)))
            ),
            Progress::Active(None)
        );
        assert_eq!(
            merge(
                Progress::Active(Some(Action::SelfHeal)),
                Some(Progress::Active(Some(Action::Heal)))
            ),
            Progress::Active(Some(Action::SelfHeal))
        );
    }

    #[test]
    fn malformed_relevant_fields_are_unknown_but_absent_optional_fields_are_valid() {
        assert_eq!(classify(|_| Ok(None)), Some(Progress::Hidden));
        for malformed in std::iter::once("action").chain(__flags.map(|(name, _)| name)) {
            assert_eq!(
                classify(|name| if name == malformed { Err(()) } else { Ok(None) }),
                None,
                "{malformed}"
            );
        }
    }
}

}
