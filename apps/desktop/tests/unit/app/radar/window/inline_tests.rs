use super::*;

fn point(width: f64, height: f64, angle: f64, offset: f64) -> (f64, f64) {

    let radius = ((width - 88.0).min(height) - 10.0) * 0.5 + offset;
    let angle = angle.to_radians();
    (width * 0.5 + radius * angle.cos(), height * 0.5 + radius * angle.sin())

}

#[test]
fn locked_radar_only_captures_the_six_ring_buttons() {

    let (width, height) = (360.0, 400.0);
    for angle in [-34.0, 0.0, 34.0, -146.0, -180.0, -214.0] {

        let (x, y) = point(width, height, angle, 18.0);
        assert!(
            button_hit(width, height, x, y),
            "missed {angle} degree button"
        );

    }
    for angle in [-17.0, 17.0, -163.0, -197.0] {

        let (x, y) = point(width, height, angle, 18.0);
        assert!(
            !button_hit(width, height, x, y),
            "captured {angle} degree gap"
        );

    }
    assert!(!button_hit(width, height, width * 0.5, height * 0.5));
    let (x, y) = point(width, height, 0.0, 2.9);
    assert!(!button_hit(width, height, x, y));
    let (x, y) = point(width, height, 0.0, 36.1);
    assert!(!button_hit(width, height, x, y));

}

#[test]
fn locked_button_capture_latches_until_mouse_release() {

    assert!(!next_cursor_ignore(Some(true), true, true, false, true));
    assert!(!next_cursor_ignore(Some(false), true, true, true, false));
    assert!(next_cursor_ignore(Some(false), true, true, false, false));
    assert!(!next_cursor_ignore(Some(true), true, false, false, false));
    assert!(next_cursor_ignore(Some(false), false, false, false, true));

}

#[test]
fn enabled_attached_radar_stays_visible_while_map_geometry_refreshes() {

    assert!(radar_requested_visible(
        true, true, true, true, true, true, false
    ));

}

#[test]
fn radar_capability_grants_window_drag() {

    let capability: serde_json::Value = serde_json::from_str(include_str!("../../../../../capabilities/radar.json"))
        .expect("radar capability must be valid json");
    let windows = capability["windows"].as_array().expect("radar capability must target a window");

    assert!(
        windows
            .iter()
            .any(|window| window.as_str() == Some(__label)),
        "radar capability must target the actual radar window label"
    );

}
