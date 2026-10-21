use super::*;
use crate::games::violence_district::player_state::{ViolenceDistrictStateEvidence, detect_state};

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
fn inactive_flags_do_not_identify_a_missing_team() {

    let mut player = PlayerSnapshot::default();

    apply_survivor_evidence(&mut player, detect_state(complete_survivor()));

    assert_eq!(player.team_name, None);
    assert_eq!(player.life_state, PlayerLifeState::Unknown);
    apply_survivor_evidence(&mut player, ViolenceDistrictPlayerState::Hooked);
    assert_eq!(player.team_name.as_deref(), Some("Survivors"));
    assert_eq!(player.life_state, PlayerLifeState::Hooked);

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

        let mut player = PlayerSnapshot { team_name: Some(team_name.to_string()), ..Default::default() };

        apply_survivor_evidence(&mut player, detect_state(complete_survivor()));

        assert_eq!(player.team_name.as_deref(), Some(team_name));
        assert_eq!(player.life_state, PlayerLifeState::Unknown);

    }

}

#[test]
fn action_eligibility_respects_the_role_specific_reader() {

    let mut player = PlayerSnapshot {
        key: crate::services::players::PlayerKey { player_address: 1, generation: 1 },
        character_address: 2,
        team_name: Some("Killer".into()),
        health: 100.0,
        max_health: 100.0,
        ..Default::default()
    };
    apply_survivor_evidence(&mut player, ViolenceDistrictPlayerState::Unknown);
    assert_eq!(player.life_state, PlayerLifeState::Unknown);
    assert!(can_act(&player));
    player.team_name = Some("Survivors".into());
    assert!(!can_act(&player));
    player.life_state = PlayerLifeState::Alive;
    assert!(can_act(&player));
    for role in ["Survivors", "Killer"] {

        player.team_name = Some(role.into());
        for state in [PlayerLifeState::Downed, PlayerLifeState::Carried, PlayerLifeState::Hooked] {

            player.life_state = state;
            assert!(!can_act(&player));

        }

    }
    player.life_state = PlayerLifeState::Alive;
    player.health = f32::NAN;
    assert!(!can_act(&player));
    player.health = 100.0;
    player.max_health = 50.0;
    assert!(!can_act(&player));
    player.max_health = 100.0;
    player.key.generation = 0;
    assert!(!can_act(&player));

}
