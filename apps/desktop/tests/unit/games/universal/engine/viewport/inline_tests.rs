use std::time::{Duration, Instant};

use super::*;

fn bounds() -> WindowBounds {

    WindowBounds { x: 100, y: 200, width: 800, height: 600 }

}

#[test]
fn captured_cursor_anchors_to_the_viewport_center_after_two_samples() {

    let mut tracker = ViewportTracker::default();
    let now = Instant::now();
    let observation = ViewportObservation {
        focused: true,
        cursor_visible: false,
        cursor_clipped: true,
        cursor: Some(Vec2 { x: 731.0, y: 418.0 }),
    };

    tracker.update(observation, Mat4::default(), bounds(), now);
    let sample = tracker.update(observation, Mat4::default(), bounds(), now + Duration::from_millis(2));

    assert_eq!(sample.anchor_mode, ViewportAnchorMode::Captured);
    assert_eq!(sample.anchor, Vec2 { x: 400.0, y: 300.0 });
    assert!(sample.mode_changed);

}

#[test]
fn free_cursor_follows_the_physical_client_position() {

    let mut tracker = ViewportTracker::default();
    let sample = tracker.update(
        ViewportObservation {
            focused: true,
            cursor_visible: true,
            cursor_clipped: false,
            cursor: Some(Vec2 { x: 123.0, y: 456.0 }),
        },
        Mat4::default(),
        bounds(),
        Instant::now(),
    );

    assert_eq!(sample.anchor_mode, ViewportAnchorMode::Free);
    assert_eq!(sample.anchor, Vec2 { x: 123.0, y: 456.0 });

}

#[test]
fn one_contradictory_sample_does_not_flip_the_anchor_mode() {

    let mut tracker = ViewportTracker::default();
    let now = Instant::now();
    let captured = ViewportObservation {
        focused: true,
        cursor_visible: false,
        cursor_clipped: true,
        cursor: None,
    };
    tracker.update(captured, Mat4::default(), bounds(), now);
    tracker.update(captured, Mat4::default(), bounds(), now + Duration::from_millis(2));

    let sample = tracker.update(
        ViewportObservation {
            focused: true,
            cursor_visible: true,
            cursor_clipped: false,
            cursor: Some(Vec2 { x: 10.0, y: 20.0 }),
        },
        Mat4::default(),
        bounds(),
        now + Duration::from_millis(4),
    );

    assert_eq!(sample.anchor_mode, ViewportAnchorMode::Captured);
    assert_eq!(sample.anchor, Vec2 { x: 400.0, y: 300.0 });
    assert!(!sample.mode_changed);

}
