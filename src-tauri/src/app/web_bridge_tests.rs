use super::*;
use serde_json::json;

#[test]
fn web_bridge_ports_do_not_collide_with_vite_in_debug() {
    assert_ne!(__WEB_BRIDGE_PORT, 1111);
}

#[test]
fn command_arguments_reject_wrong_shapes() {
    assert!(parse::<LoginArgs>(json!({ "license": 7 })).is_err());
    assert!(parse::<LoginArgs>(json!({ "license": "abc" })).is_ok());
    assert!(
        parse::<PlayerActionArgs>(json!({
            "action": "spectate",
            "enabled": true,
            "player": {
                "name": "nova",
                "player_generation": "1",
                "target_generation": "test-session",
                "user_id": 245
            }
        }))
        .is_ok()
    );
    assert!(
        parse::<PlayerActionArgs>(json!({
            "action": "spectate",
            "enabled": "yes",
            "player": {
                "name": "nova",
                "player_generation": "1",
                "target_generation": "test-session",
                "user_id": 245
            }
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
