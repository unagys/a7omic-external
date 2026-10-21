use super::*;

#[test]
fn current_input_failures_have_stable_codes() {

    for (error, code) in [
        ("input is paused while focus or text input is captured", "input_paused"),
        ("input release is still pending", "input_release_pending"),
        ("input release worker is unavailable", "input_release_worker_unavailable"),
        ("SendInput transferred 0/1 keyboard release events", "key_release_rejected"),
        ("keyboard release could not be scheduled", "key_release_schedule_failed"),
        ("mouse release could not be scheduled", "mouse_release_schedule_failed"),
        ("authentication is required", "input_auth_required"),
        ("authenticated core is unavailable", "input_core_unavailable"),
        ("authentication expired before core dispatch", "input_auth_expired_before_core"),
        ("decrypted A7MC core rejected the dispatch", "input_core_rejected"),
        ("decrypted A7MC core denied the dispatch", "input_core_denied"),
        ("authentication expired during core dispatch", "input_auth_expired_during_core"),
        (
            "SendInput transferred 1/2 key pulse events; emergency key-up failed; keyboard release could not be scheduled",
            "key_pulse_partial_held_unscheduled",
        ),
        ("mouse input target is not foreground or button is already pressed", "mouse_target_or_button_rejected"),
        ("mouse input target changed before dispatch", "mouse_target_changed"),
        ("SendInput transferred 0/1 mouse events", "mouse_move_rejected"),
    ] {
        assert_eq!(error_code(Some(error)), Some(code));
    }
    assert_eq!(
        error_code(Some("private dynamic failure")),
        Some("unclassified_error")
    );
    assert_eq!(error_code(None), None);

}

#[test]
fn anti_phantom_failures_have_stable_codes() {

    for (error, code) in [
        ("Blade Ball Anti Phantom scope is unavailable", "anti_phantom_scope_unavailable"),
        ("Blade Ball Anti Phantom Runtime is ambiguous", "anti_phantom_runtime_ambiguous"),
        ("Blade Ball Anti Phantom dispatch is no longer active", "anti_phantom_inactive"),
        ("Blade Ball Anti Phantom target identity changed", "anti_phantom_target_changed"),
        ("Blade Ball Anti Phantom marker cleared before dispatch", "anti_phantom_marker_cleared"),
        ("Blade Ball Anti Phantom current ball generation is unavailable", "anti_phantom_ball_generation_unavailable"),
        ("Blade Ball Anti Phantom found no real ball targeting the local player", "anti_phantom_no_local_ball"),
        ("Blade Ball Anti Phantom ball changed before dispatch", "anti_phantom_ball_changed"),
        ("Blade Ball Anti Phantom rejected a non-local ball target", "anti_phantom_non_local_target"),
        ("Blade Ball Anti Phantom teleport vector is invalid", "anti_phantom_teleport_invalid"),
        ("Blade Ball Anti Phantom key pulse was not completed", "anti_phantom_pulse_incomplete"),
        (
            "Blade Ball Anti Phantom teleport read-back did not preserve the requested transform",
            "anti_phantom_teleport_readback_mismatch",
        ),
        ("Blade Ball Players is unavailable", "anti_phantom_players_unavailable"),
        ("Blade Ball local player address overflow", "anti_phantom_local_player_address_overflow"),
        ("Blade Ball local player changed before Anti Phantom dispatch", "anti_phantom_local_player_changed"),
        ("Blade Ball local character is unavailable", "anti_phantom_local_character_unavailable"),
        ("Blade Ball local root is unavailable", "anti_phantom_local_root_unavailable"),
        ("Blade Ball local root primitive is unavailable", "anti_phantom_local_primitive_unavailable"),
        ("Blade Ball root position address overflow", "anti_phantom_root_position_address_overflow"),
        ("Blade Ball teleport position address overflow", "anti_phantom_teleport_position_address_overflow"),
        ("Blade Ball teleport rotation address overflow", "anti_phantom_teleport_rotation_address_overflow"),
        ("Blade Ball game identity address overflow", "blade_ball_identity_address_overflow"),
        ("direct child list address overflow", "direct_children_address_overflow"),
        ("direct child list end address overflow", "direct_children_end_address_overflow"),
        ("direct child list end precedes start", "direct_children_reversed"),
        ("direct child list is malformed", "direct_children_malformed"),
        ("direct child list exceeds 4096 entries", "direct_children_oversize"),
        ("direct child entry address overflow", "direct_child_address_overflow"),
        ("direct child list contains a null entry", "direct_child_null"),
    ] {
        assert_eq!(error_code(Some(error)), Some(code));
    }

}
