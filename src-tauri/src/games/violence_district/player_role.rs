use serde::Serialize;

use crate::services::players::{PlayerLifeState, PlayerSnapshot};

use super::player_state::ViolenceDistrictPlayerState;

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

pub(crate) fn apply_survivor_evidence(
    player: &mut PlayerSnapshot,
    state: ViolenceDistrictPlayerState,
) {
    if player
        .team_name
        .as_deref()
        .is_none_or(|team_name| team_name.trim().is_empty())
        && state != ViolenceDistrictPlayerState::Unknown
    {
        player.team_name = Some("Survivors".to_string());
    }
    player.life_state = if detect_player_role(player) == ViolenceDistrictRole::Survivor {
        match state {
            ViolenceDistrictPlayerState::Alive => PlayerLifeState::Alive,
            ViolenceDistrictPlayerState::Injured => PlayerLifeState::Injured,
            ViolenceDistrictPlayerState::Downed => PlayerLifeState::Downed,
            ViolenceDistrictPlayerState::Carried => PlayerLifeState::Carried,
            ViolenceDistrictPlayerState::Hooked => PlayerLifeState::Hooked,
            ViolenceDistrictPlayerState::Unknown => PlayerLifeState::Unknown,
        }
    } else {
        PlayerLifeState::Unknown
    };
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::violence_district::player_state::{
        ViolenceDistrictStateEvidence, detect_state,
    };

    fn complete_survivor() -> ViolenceDistrictStateEvidence {
        ViolenceDistrictStateEvidence {
            health: Some(100.0),
            max_health: Some(100.0),
            knocked: Some(false),
            is_carried: Some(false),
            is_hooked: Some(false),
            hook_progress_depleting: Some(false),
        }
    }

    #[test]
    fn complete_survivor_evidence_recovers_a_missing_team() {
        let mut player = PlayerSnapshot::default();

        apply_survivor_evidence(&mut player, detect_state(complete_survivor()));

        assert_eq!(player.team_name.as_deref(), Some("Survivors"));
        assert_eq!(player.life_state, PlayerLifeState::Alive);
    }

    #[test]
    fn incomplete_survivor_evidence_keeps_role_unknown() {
        let mut player = PlayerSnapshot::default();
        let mut evidence = complete_survivor();
        evidence.knocked = None;
        evidence.is_carried = None;
        evidence.is_hooked = None;
        evidence.hook_progress_depleting = None;

        apply_survivor_evidence(&mut player, detect_state(evidence));

        assert_eq!(player.team_name, None);
        assert_eq!(player.life_state, PlayerLifeState::Unknown);
    }

    #[test]
    fn survivor_evidence_never_overwrites_a_known_other_team() {
        for team_name in ["Killer", "Spectator"] {
            let mut player = PlayerSnapshot {
                team_name: Some(team_name.to_string()),
                ..Default::default()
            };

            apply_survivor_evidence(&mut player, detect_state(complete_survivor()));

            assert_eq!(player.team_name.as_deref(), Some(team_name));
            assert_eq!(player.life_state, PlayerLifeState::Unknown);
        }
    }
}
