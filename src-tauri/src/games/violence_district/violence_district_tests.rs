use crate::services::players::PlayerSnapshot;

use super::player_role::{ViolenceDistrictRole, detect_player_role};

fn player(team_name: Option<&str>) -> PlayerSnapshot {
    PlayerSnapshot {
        team_name: team_name.map(str::to_string),
        ..Default::default()
    }
}

#[test]
fn detects_only_known_violence_district_teams() {
    assert_eq!(
        detect_player_role(&player(Some("Survivors"))),
        ViolenceDistrictRole::Survivor
    );
    assert_eq!(
        detect_player_role(&player(Some("Killer"))),
        ViolenceDistrictRole::Killer
    );
    assert_eq!(
        detect_player_role(&player(Some(" survivors "))),
        ViolenceDistrictRole::Survivor
    );
    assert_eq!(
        detect_player_role(&player(Some("KILLER"))),
        ViolenceDistrictRole::Killer
    );
    assert_eq!(
        detect_player_role(&player(Some("Lobby"))),
        ViolenceDistrictRole::Unknown
    );
    assert_eq!(
        detect_player_role(&player(Some("Survivor"))),
        ViolenceDistrictRole::Unknown
    );
    assert_eq!(
        detect_player_role(&player(None)),
        ViolenceDistrictRole::Unknown
    );
}
