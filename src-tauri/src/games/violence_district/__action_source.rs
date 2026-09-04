use crate::services::players::{PlayerLifeState, PlayerRosterSnapshot, PlayerSnapshot};
use crate::services::world::WorldSnapshot;
use crate::settings::ViolenceDistrictSettings;

use super::super::__action_observer::Observation;
use super::super::__action_types::{Action, Offer, Target, current_player};
use super::super::__gate_power::Gate;
use super::super::player_role::{ViolenceDistrictRole, detect_player_role};

const __SOURCE_ACTIONS: [Action; 12] = [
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
];

pub(super) fn add_source_offers(
    sample: &mut Observation,
    settings: &ViolenceDistrictSettings,
    local: &PlayerSnapshot,
    roster: &PlayerRosterSnapshot,
    world: Option<&WorldSnapshot>,
    now_ms: u64,
) {
    if sample.skill_check_visible || sample.progress_visible {
        return;
    }
    let was_reliable = sample.reliable;
    let mut offers = if was_reliable {
        sample.offers.to_vec()
    } else {
        Vec::new()
    };
    let original_len = offers.len();
    for action in __SOURCE_ACTIONS {
        if !action.enabled(settings)
            || action.check_local(local, now_ms).is_err()
            || offers.iter().any(|offer| offer.action == action)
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
        offers.push(Offer {
            action,
            prompt,
            generation,
            key: None,
            mode: None,
            source: true,
        });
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
        Action::Wiggle => {
            target == Target::Player(local.key, local.character_address)
                && local.life_state == PlayerLifeState::Carried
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
            if !matches!(target, Target::World(_)) {
                return false;
            }
            let Some(position) = local.position else {
                return false;
            };
            roster.players.iter().any(|player| {
                current_player(roster, player, now_ms)
                    && player.key != local.key
                    && detect_player_role(player) == ViolenceDistrictRole::Survivor
                    && player.life_state == PlayerLifeState::Carried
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
        Action::Lunge => false,
    }
}

fn source_identity(target: Target) -> Option<(usize, u64)> {
    match target {
        Target::Player(key, character) => Some((character, key.generation)),
        Target::World(key) => Some((key.address, key.generation)),
        Target::Prompt(_, _) => None,
    }
}
