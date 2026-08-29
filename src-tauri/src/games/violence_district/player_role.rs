use serde::Serialize;

use crate::services::players::PlayerSnapshot;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ViolenceDistrictRole {
    Survivor,
    Killer,
    #[default]
    Unknown,
}

pub(crate) fn detect_player_role(player: &PlayerSnapshot) -> ViolenceDistrictRole {
    detect_role(player.team_name.as_deref())
}

fn detect_role(team_name: Option<&str>) -> ViolenceDistrictRole {
    let Some(team_name) = team_name.map(str::trim) else {
        return ViolenceDistrictRole::Unknown;
    };

    if team_name.eq_ignore_ascii_case("Survivors") {
        ViolenceDistrictRole::Survivor
    } else if team_name.eq_ignore_ascii_case("Killer") {
        ViolenceDistrictRole::Killer
    } else {
        ViolenceDistrictRole::Unknown
    }
}
