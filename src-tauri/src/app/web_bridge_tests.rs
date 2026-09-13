use super::*;
use serde_json::json;

#[test]
fn web_bridge_ports_do_not_collide_with_vite_in_debug() {
    assert_ne!(__web_bridge_port, 1111);
}

#[test]
fn secondary_vite_origin_is_limited_to_the_esp_preview_renderer() {
    assert!(web_bridge_http::origin_allowed(
        "http://localhost:1120",
        "get_esp_preview_frame"
    ));
    assert!(web_bridge_http::origin_allowed(
        "http://127.0.0.1:1120",
        "get_esp_preview_frame"
    ));
    assert!(!web_bridge_http::origin_allowed(
        "http://localhost:1120",
        "get_app_state"
    ));
    assert!(!web_bridge_http::origin_allowed(
        "https://example.com",
        "get_esp_preview_frame"
    ));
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
    assert!(
        parse::<ServerListArgs>(json!({
            "targetGeneration": "test-session",
            "cursor": null,
            "sortOrder": "asc",
            "excludeFullGames": true
        }))
        .is_ok()
    );
    assert!(
        parse::<ServerLaunchArgs>(json!({
            "targetGeneration": "test-session",
            "serverId": "abcdef12-3456-4789-abcd-ef1234567890"
        }))
        .is_ok()
    );
    assert!(
        parse::<WaypointSaveArgs>(json!({
            "targetGeneration": "test-session",
            "name": "spawn"
        }))
        .is_ok()
    );
    assert!(
        parse::<WaypointDeleteArgs>(json!({
            "waypointId": "abcdef12-3456-4789-abcd-ef1234567890"
        }))
        .is_ok()
    );
    assert!(
        parse::<WaypointTeleportArgs>(json!({
            "targetGeneration": "test-session",
            "waypointId": "abcdef12-3456-4789-abcd-ef1234567890",
            "ticket": null
        }))
        .is_ok()
    );
    assert!(
        parse::<WaypointTeleportArgs>(json!({
            "targetGeneration": "test-session",
            "waypointId": 7
        }))
        .is_err()
    );
    assert!(
        parse::<CustomTeamSaveArgs>(json!({
            "teamId": null,
            "name": "allies",
            "allied": true
        }))
        .is_ok()
    );
    assert!(
        parse::<CustomTeamDeleteArgs>(json!({
            "teamId": "abcdef12-3456-4789-abcd-ef1234567890"
        }))
        .is_ok()
    );
    assert!(
        parse::<CustomTeamMemberArgs>(json!({
            "teamId": "abcdef12-3456-4789-abcd-ef1234567890",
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
        parse::<ExternalLuaVmRunRequestDto>(json!({
            "name": "target probe",
            "source": "print(game.Name)",
            "targetGeneration": "test-session",
            "timeoutMs": 500
        }))
        .is_ok()
    );
    assert!(
        parse::<ExternalLuaVmRunRequestDto>(json!({
            "name": "target probe",
            "source": 7,
            "targetGeneration": "test-session"
        }))
        .is_err()
    );
    assert!(
        parse::<LuaVmRunArgs>(json!({ "runId": "abcdef12-3456-4789-abcd-ef1234567890" })).is_ok()
    );
    assert!(parse::<LuaVmRunArgs>(json!({ "runId": 7 })).is_err());
}
