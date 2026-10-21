use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::settings::{
    AbilityTriggerbotSettings, AppSettings, AssistSettings, AutoParrySettings, AutoSpamSettings, BallStatsSettings,
    CombatLogicMode, EspSettings, FastFlagSettings, ManualSpamSettings, PlayerBindingsSettings, PlayerModsSettings,
    RankedTrackerSettings, TriggerbotSettings, UniversalSettings, ViolenceDistrictSettings,
};
use crate::state::GameProfile;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "settings")]
pub(super) enum ConfigPayload {
    Universal(Box<UniversalSettings>),
    BladeBall(Box<BladeBallConfig>),
    ViolenceDistrict(Box<ViolenceDistrictSettings>),
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct BladeBallConfig {
    team_check: bool,
    combat_logic_mode: CombatLogicMode,

    assist: AssistSettings,
    auto_parry: AutoParrySettings,
    triggerbot: TriggerbotSettings,
    ability_triggerbot: AbilityTriggerbotSettings,
    auto_spam: AutoSpamSettings,
    manual_spam: ManualSpamSettings,

    ball_stats: BallStatsSettings,
    esp: EspSettings,

    player_mods: PlayerModsSettings,
    player_bindings: PlayerBindingsSettings,
    fastflags: FastFlagSettings,
    ranked_tracker: RankedTrackerSettings,
}

impl BladeBallConfig {
    pub(crate) fn from_settings(settings: &AppSettings) -> Self {

        Self {
            team_check: settings.team_check,
            combat_logic_mode: settings.combat_logic_mode,

            assist: settings.assist.clone(),
            auto_parry: settings.auto_parry.clone(),
            triggerbot: settings.triggerbot.clone(),
            ability_triggerbot: settings.ability_triggerbot.clone(),
            auto_spam: settings.auto_spam.clone(),
            manual_spam: settings.manual_spam.clone(),

            ball_stats: settings.ball_stats.clone(),
            esp: settings.esp.clone(),

            player_mods: settings.player_mods.clone(),
            player_bindings: settings.player_bindings.clone(),
            fastflags: settings.fastflags.clone(),
            ranked_tracker: settings.ranked_tracker.clone(),
        }

    }

    pub(crate) fn apply_to(self, settings: &mut AppSettings) {

        settings.team_check = self.team_check;
        settings.combat_logic_mode = self.combat_logic_mode;

        settings.assist = self.assist;
        settings.auto_parry = self.auto_parry;
        settings.triggerbot = self.triggerbot;
        settings.ability_triggerbot = self.ability_triggerbot;
        settings.auto_spam = self.auto_spam;
        settings.manual_spam = self.manual_spam;

        settings.ball_stats = self.ball_stats;
        settings.esp = self.esp;

        settings.player_mods = self.player_mods;
        settings.player_bindings = self.player_bindings;
        settings.fastflags = self.fastflags;
        settings.ranked_tracker = self.ranked_tracker;

        if settings.assist.binding.enabled {
            settings.disable_automatic_input();
        }

    }
}

pub struct LoadedConfig {
    pub profile: GameProfile,
    pub(super) payload: ConfigPayload,
}

impl LoadedConfig {
    #[cfg(test)]
    pub(super) fn migrate_universal(&mut self, aimbot: Option<&Value>) {

        if let ConfigPayload::Universal(universal) = &mut self.payload {
            universal.migrate_legacy_aimbot(aimbot);
        }

    }

    pub(super) fn migrate_runtime_v2(&mut self, universal_aimbot: Option<&Value>, violence_aim: Option<&Value>) {

        match &mut self.payload {

            ConfigPayload::Universal(universal) => {
                universal.migrate_legacy_aimbot(universal_aimbot)
            }
            ConfigPayload::ViolenceDistrict(violence) => violence.aim.migrate_legacy(violence_aim),
            ConfigPayload::BladeBall(_) => {}

        }

    }

    pub fn apply_to(self, settings: &mut AppSettings) {

        match self.payload {

            ConfigPayload::Universal(universal) => settings.universal = *universal,
            ConfigPayload::BladeBall(blade_ball) => blade_ball.apply_to(settings),
            ConfigPayload::ViolenceDistrict(violence_district) => {
                settings.violence_district = *violence_district
            }

        }

    }
}
