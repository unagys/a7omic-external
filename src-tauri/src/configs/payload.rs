use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::settings::{AppSettings, UniversalSettings};
use crate::state::GameProfile;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "settings")]
pub(super) enum ConfigPayload {
    Universal(Box<UniversalSettings>),
}

pub struct LoadedConfig {
    pub profile: GameProfile,
    pub(super) payload: ConfigPayload,
}

impl LoadedConfig {
    pub(super) fn migrate_universal(&mut self, aimbot: Option<&Value>) {
        let ConfigPayload::Universal(universal) = &mut self.payload;
        universal.migrate_legacy_aimbot(aimbot);
    }

    pub(super) fn migrate_runtime_v2(&mut self, universal_aimbot: Option<&Value>) {
        self.migrate_universal(universal_aimbot);
    }

    pub fn apply_to(self, settings: &mut AppSettings) {
        let ConfigPayload::Universal(universal) = self.payload;
        settings.universal = *universal;
    }
}
