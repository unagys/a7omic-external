use super::*;

fn identity() -> Mat3 {

    Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] }

}

fn bounds() -> WindowBounds {

    WindowBounds { width: 1_600, height: 900, ..Default::default() }

}

#[test]
fn center_cursor_uses_camera_forward() {

    let ray = screen_ray(Vec2 { x: 800.0, y: 450.0 }, bounds(), identity(), 70.0_f32.to_radians()).unwrap();
    assert!((ray.x).abs() < 1e-6);
    assert!((ray.y).abs() < 1e-6);
    assert!((ray.z + 1.0).abs() < 1e-6);

}

#[test]
fn free_cursor_ray_tracks_both_viewport_axes() {

    let ray = screen_ray(Vec2 { x: 1_600.0, y: 0.0 }, bounds(), identity(), 70.0_f32.to_radians()).unwrap();
    assert!(ray.x > 0.0);
    assert!(ray.y > 0.0);
    assert!(ray.z < 0.0);

}

#[test]
fn cursor_outside_the_client_is_rejected() {

    assert_eq!(
        screen_ray(
            Vec2 { x: -1.0, y: 450.0 },
            bounds(),
            identity(),
            70.0_f32.to_radians(),
        ),
        Err("Click TP camera ray is invalid".to_string())
    );

}
