use crate::services::players::{PlayerLifeState, PlayerRosterSnapshot, PlayerSnapshot};
use crate::services::world::{PalletState, WorldEntityKind, WorldSnapshot};

use super::__action_types::{current_player, fresh_state, Action, Target};
use super::player_role::{detect_player_role, ViolenceDistrictRole};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Value {
    Player(PlayerLifeState),
    Generator(f32),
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
            (Action::Repair, Some(Value::Generator(_)))
            | (Action::Pallet, Some(Value::Pallet(_)))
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
    if detect_player_role(local) != ViolenceDistrictRole::Killer {
        return None;
    }

    let mut candidates = roster.players.iter().filter(|player| {
        player.key != local.key
            && player.character_address != local.character_address
            && current_player(roster, player, now_ms)
            && detect_player_role(player) == ViolenceDistrictRole::Survivor
            && player.life_state == PlayerLifeState::Carried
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
                        .filter(|value| value.is_finite() && (0.0..=1.0).contains(value))?;
                    Value::Generator(progress)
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
        (Action::Repair, Generator(before), Generator(after)) if before < 1.0 && after == 1.0 => {
            Some("Selected generator completed; local contribution is unconfirmed")
        }
        (Action::Pallet, Pallet(PalletState::Available), Pallet(PalletState::Dropped)) => {
            Some("Selected pallet became dropped; input attribution is unconfirmed")
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "__action_feedback_tests.rs"]
mod tests;
