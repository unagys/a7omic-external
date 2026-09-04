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
                "REPAIRING" | "REPAIRING GENERATOR" => Self::Repair,
                "HEALING" | "HEALING PLAYER" => Self::Heal,
                "SELF HEALING" | "RECOVERING" => Self::SelfHeal,
                "UNHOOKING" | "RESCUING" => Self::Rescue,
                "FREEING YOURSELF" | "SELF RESCUE" => Self::SelfRescue,
                "OPENING EXIT" | "OPENING EXIT GATE" | "OPENING GATE" => Self::Gate,
                "PICKING UP" | "CARRYING" => Self::Carry,
                "HOOKING" => Self::Hook,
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
            Self::Wiggle => settings.bindings.wiggle,
            Self::Lunge => settings.bindings.lunge,
        }
    }

    pub(super) fn range(self, settings: &ViolenceDistrictSettings) -> f32 {
        match self {
            Self::Repair => settings.world.generator_range,
            Self::Heal | Self::SelfHeal => settings.world.heal_range,
            Self::Rescue | Self::SelfRescue | Self::Carry | Self::Hook => {
                settings.world.unhook_range
            }
            Self::Pallet => settings.world.pallet_range,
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
            && matches!(self, Self::Heal | Self::SelfHeal)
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
        progress == Some(self) || (self == Self::SelfHeal && progress == Some(Self::Heal))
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
#[path = "__action_types_tests.rs"]
mod tests;
