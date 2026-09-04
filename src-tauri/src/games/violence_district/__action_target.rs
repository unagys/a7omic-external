use crate::services::players::{PlayerLifeState, PlayerRosterSnapshot, PlayerSnapshot};
use crate::services::world::{PalletState, WorldEntityKind, WorldSnapshot};
use crate::settings::ViolenceDistrictSettings;

use super::__action_types::{current_player, fresh, fresh_state, Action, Offer, Target};
use super::player_role::{detect_player_role, ViolenceDistrictRole};

const __PALLET_THREAT_RANGE: f32 = 16.0;
const __PALLET_INPUT_RANGE_MAX: f32 = 20.0;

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
        let killer_action = matches!(self, Self::Carry | Self::Hook | Self::Lunge)
            || (self == Self::Vault && role == ViolenceDistrictRole::Killer);
        if killer_action && role != ViolenceDistrictRole::Killer {
            return Err("Requires the Killer role");
        }
        if !killer_action && role != ViolenceDistrictRole::Survivor {
            return Err("Requires the Survivor role");
        }
        let ordinary = matches!(
            local.life_state,
            PlayerLifeState::Alive | PlayerLifeState::Injured
        ) || (killer_action && local.life_state == PlayerLifeState::Unknown);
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
        if !fresh(local.updated_at_ms, now_ms) {
            return Err("Local motion snapshot is unavailable or stale");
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
        if role != ViolenceDistrictRole::Unknown {
            let killer_action = matches!(self, Self::Carry | Self::Hook | Self::Lunge)
                || (self == Self::Vault && role == ViolenceDistrictRole::Killer);
            if killer_action && role != ViolenceDistrictRole::Killer {
                return Err("Requires the Killer role");
            }
            if !killer_action && role != ViolenceDistrictRole::Survivor {
                return Err("Requires the Survivor role");
            }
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
        let fallback = (!offer.source).then_some(Target::Prompt(offer.prompt, offer.generation));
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
        if let Some(Target::Prompt(_, _)) = current {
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
            configured_range.min(__PALLET_INPUT_RANGE_MAX)
        } else {
            configured_range
        };
        if !range.is_finite() || !(1.0..=50.0).contains(&range) {
            return Err("Configured action range is invalid");
        }
        if self == Self::Pallet {
            let mut current = false;
            let mut located = false;
            let nearby = roster.players.iter().any(|player| {
                if !current_player(roster, player, now_ms)
                    || detect_player_role(player) != ViolenceDistrictRole::Killer
                {
                    return false;
                }
                current = true;
                let Some(distance) = player
                    .position
                    .map(|point| position.distance(point))
                    .filter(|distance| distance.is_finite())
                else {
                    return false;
                };
                located = true;
                distance <= __PALLET_THREAT_RANGE
            });
            if !nearby {
                let reason = if !current {
                    "No current Killer observation"
                } else if !located {
                    "Current Killer position is unavailable"
                } else {
                    "Killer is outside the automatic pallet threat range"
                };
                if current && located {
                    return Err(reason);
                }
                return fallback.ok_or(reason);
            }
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
            Self::Repair => WorldEntityKind::Generator,
            Self::Pallet | Self::Slide => WorldEntityKind::Pallet,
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
        // this is an attempt candidate; the custom prompt does not prove which target the game chose.
        Ok(Target::World(entity.key))
    }
}
