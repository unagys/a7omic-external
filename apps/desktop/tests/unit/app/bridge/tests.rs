use super::*;
use serde_json::json;

#[test]
fn web_bridge_ports_do_not_collide_with_vite_in_debug() {

    assert_ne!(super::super::web_bridge_port, 1111);

}

#[test]
fn command_arguments_reject_wrong_shapes() {

    assert!(parse::<LoginArgs>(json!({ "license": 7 })).is_err());
    assert!(parse::<LoginArgs>(json!({ "license": "abc" })).is_ok());
    assert!(
        parse::<PlayerActionArgs>(json!({
            "action": "spectate",
            "enabled": true,
            "player": { "name": "nova", "user_id": 245, "player_generation": "1", "target_generation": "2" }
        }))
        .is_ok()
    );
    assert!(
        parse::<PlayerActionArgs>(json!({
            "action": "spectate",
            "enabled": "yes",
            "player": { "name": "nova", "user_id": 245, "player_generation": "1", "target_generation": "2" }
        }))
        .is_err()
    );
    assert!(
        parse::<PlayerModsArgs>(json!({
            "patch": { "fly_enabled": true, "fly_speed": 80.0 }
        }))
        .is_ok()
    );
    assert!(
        parse::<PlayerModsArgs>(json!({
            "patch": { "fly_enabled": "yes" }
        }))
        .is_err()
    );

}

#[test]
fn player_actions_require_both_identity_generations() {

    for player in [
        json!({ "name": "nova", "user_id": 245 }),
        json!({ "name": "nova", "user_id": 245, "player_generation": "1" }),
        json!({ "name": "nova", "user_id": 245, "target_generation": "2" }),
    ] {
        assert!(parse::<PlayerActionArgs>(json!({ "action": "spectate", "enabled": true, "player": player })).is_err());
    }

}
