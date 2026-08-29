use std::mem::size_of;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::WindowsAndMessaging::{
    CURSOR_SHOWING, CURSORINFO, GetClipCursor, GetCursorInfo, GetForegroundWindow,
};

use crate::process::{TargetProcess, WindowBounds};
use crate::shared::shared_math::{Mat4, Vec2};

use super::{offsets, screen_center, string_error};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewportAnchorMode {
    Captured,
    #[default]
    Free,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::games::universal::engine) struct ViewportObservation {
    pub(in crate::games::universal::engine) focused: bool,
    pub(in crate::games::universal::engine) cursor_visible: bool,
    pub(in crate::games::universal::engine) cursor_clipped: bool,
    pub(in crate::games::universal::engine) cursor: Option<Vec2>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ViewportSample {
    pub(crate) generation: u64,
    pub(crate) captured_at: Instant,
    pub(crate) matrix: Mat4,
    pub(crate) bounds: WindowBounds,
    pub(crate) anchor: Vec2,
    pub(crate) cursor: Option<Vec2>,
    pub(crate) anchor_mode: ViewportAnchorMode,
    pub(crate) mode_changed: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ViewportTracker {
    generation: u64,
    anchor_mode: ViewportAnchorMode,
    pending_mode: Option<ViewportAnchorMode>,
    pending_samples: u8,
}

impl ViewportTracker {
    pub(in crate::games::universal::engine) fn sample(
        &mut self,
        process: &TargetProcess,
        render_engine: usize,
        bounds: WindowBounds,
        now: Instant,
    ) -> Result<ViewportSample, String> {
        let matrix: Mat4 = process
            .read(render_engine + offsets::visual_engine::VIEW_MATRIX)
            .map_err(string_error)?;
        Ok(self.update(observe(process.hwnd, bounds), matrix, bounds, now))
    }

    pub(in crate::games::universal::engine) fn update(
        &mut self,
        observation: ViewportObservation,
        matrix: Mat4,
        bounds: WindowBounds,
        now: Instant,
    ) -> ViewportSample {
        let cursor = observation.cursor;
        let requested_mode =
            if observation.focused && (!observation.cursor_visible || observation.cursor_clipped) {
                ViewportAnchorMode::Captured
            } else {
                ViewportAnchorMode::Free
            };
        let mut mode_changed = false;
        if requested_mode == self.anchor_mode {
            self.pending_mode = None;
            self.pending_samples = 0;
        } else if self.pending_mode == Some(requested_mode) {
            self.pending_samples = self.pending_samples.saturating_add(1);
            if self.pending_samples >= 2 {
                self.anchor_mode = requested_mode;
                self.pending_mode = None;
                self.pending_samples = 0;
                mode_changed = true;
            }
        } else {
            self.pending_mode = Some(requested_mode);
            self.pending_samples = 1;
        }
        self.generation = self.generation.wrapping_add(1).max(1);
        let anchor = if self.anchor_mode == ViewportAnchorMode::Captured {
            screen_center(bounds)
        } else {
            observation.cursor.unwrap_or_else(|| screen_center(bounds))
        };

        ViewportSample {
            generation: self.generation,
            captured_at: now,
            matrix,
            bounds,
            anchor,
            cursor,
            anchor_mode: self.anchor_mode,
            mode_changed,
        }
    }
}

fn observe(hwnd: HWND, bounds: WindowBounds) -> ViewportObservation {
    let mut info = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    let cursor_info = unsafe { GetCursorInfo(&mut info) }.is_ok();
    let cursor_visible = !cursor_info || info.flags == CURSOR_SHOWING;
    let mut point = info.ptScreenPos;
    let cursor = if cursor_info && unsafe { ScreenToClient(hwnd, &mut point) }.as_bool() {
        Some(Vec2 {
            x: point.x as f32,
            y: point.y as f32,
        })
    } else {
        None
    };
    let mut clip = RECT::default();
    let cursor_clipped =
        unsafe { GetClipCursor(&mut clip) }.is_ok() && clip_matches_window(clip, bounds);

    ViewportObservation {
        focused: unsafe { GetForegroundWindow() } == hwnd,
        cursor_visible,
        cursor_clipped,
        cursor,
    }
}

fn clip_matches_window(clip: RECT, bounds: WindowBounds) -> bool {
    let width = clip.right.saturating_sub(clip.left);
    let height = clip.bottom.saturating_sub(clip.top);
    let expected_right = bounds.x.saturating_add(bounds.width as i32);
    let expected_bottom = bounds.y.saturating_add(bounds.height as i32);
    let tolerance = 4;

    width > 0
        && height > 0
        && (clip.left - bounds.x).abs() <= tolerance
        && (clip.top - bounds.y).abs() <= tolerance
        && (clip.right - expected_right).abs() <= tolerance
        && (clip.bottom - expected_bottom).abs() <= tolerance
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn bounds() -> WindowBounds {
        WindowBounds {
            x: 100,
            y: 200,
            width: 800,
            height: 600,
        }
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
        let sample = tracker.update(
            observation,
            Mat4::default(),
            bounds(),
            now + Duration::from_millis(2),
        );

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
        tracker.update(
            captured,
            Mat4::default(),
            bounds(),
            now + Duration::from_millis(2),
        );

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
}
