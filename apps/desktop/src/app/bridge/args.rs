use serde::Deserialize;

use crate::app::v2_home::V2PlayerSelectorDto;
use crate::configs::ConfigScope;
use crate::settings::{PlayerModsPatch, SettingsPatch};
use crate::state::GameProfile;

#[derive(Deserialize)]
pub(super) struct LoginArgs {
    pub(super) license: String,
}

#[derive(Deserialize)]
pub(super) struct OpenArgs {
    pub(super) open: bool,
}

#[derive(Deserialize)]
pub(super) struct ProfileArgs {
    pub(super) profile: Option<GameProfile>,
}

#[derive(Deserialize)]
pub(super) struct SettingsArgs {
    pub(super) patch: SettingsPatch,
}

#[derive(Deserialize)]
pub(super) struct PlayerActionArgs {
    pub(super) action: String,
    pub(super) player: V2PlayerSelectorDto,
    pub(super) enabled: bool,
}

#[derive(Deserialize)]
pub(super) struct PlayerModsArgs {
    pub(super) patch: PlayerModsPatch,
}

#[derive(Deserialize)]
pub(super) struct NameArgs {
    pub(super) name: String,
    #[serde(default)]
    pub(super) scope: Option<ConfigScope>,
}

#[derive(Deserialize)]
pub(super) struct AutoLoadArgs {
    pub(super) name: Option<String>,
    #[serde(default)]
    pub(super) scope: Option<ConfigScope>,
}

#[derive(Deserialize)]
pub(super) struct ImportConfigArgs {
    pub(super) content: String,
    #[serde(default)]
    pub(super) replace: bool,
}
