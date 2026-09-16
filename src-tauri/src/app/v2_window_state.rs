use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::MONITORINFO;

const __V2_HIT_REGION_LIMIT: usize = 64;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub(crate) struct V2HitRegion {
    height: f64,
    width: f64,
    x: f64,
    y: f64,
}

impl V2HitRegion {
    fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }

    fn contains(self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum V2WindowMode {
    #[default]
    AuthChecking,
    Bootstrap,
    Docked,
    Login,
    Waiting,
}

impl V2WindowMode {
    pub(super) fn parse(value: &str) -> Result<Self, String> {
        match value {
            "auth_checking" => Ok(Self::AuthChecking),
            "bootstrap" => Ok(Self::Bootstrap),
            "login" => Ok(Self::Login),
            "waiting" => Ok(Self::Waiting),
            _ => Err(format!("unsupported v2 window mode: {value}")),
        }
    }

    pub(super) fn is_compact(self) -> bool {
        self != Self::Docked
    }

    fn locks_login_window(self) -> bool {
        self.is_compact()
    }
}

#[derive(Default)]
struct V2WindowLayout {
    initialized: bool,
    mode: V2WindowMode,
}

#[derive(Clone, Default)]
pub(crate) struct V2DockState {
    pub(super) boot_complete: Arc<AtomicBool>,
    pub(super) drop_started: Arc<AtomicBool>,
    hit_regions: Arc<Mutex<Vec<V2HitRegion>>>,
    layout: Arc<Mutex<V2WindowLayout>>,
}

impl V2DockState {
    pub(super) fn is_compact(&self) -> bool {
        self.layout
            .lock()
            .map(|layout| layout.mode.is_compact())
            .unwrap_or(true)
    }

    pub(super) fn locks_login_window(&self) -> bool {
        self.layout
            .lock()
            .map(|layout| layout.mode.locks_login_window())
            .unwrap_or(true)
    }

    pub(super) fn set_compact(&self, mode: V2WindowMode) -> bool {
        let mut layout = self
            .layout
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let should_center = !layout.initialized || layout.mode == V2WindowMode::Docked;

        layout.initialized = true;
        layout.mode = mode;
        self.boot_complete.store(false, Ordering::Release);
        self.drop_started.store(false, Ordering::Release);
        should_center
    }

    pub(super) fn set_docked(&self) {
        let mut layout = self
            .layout
            .lock()
            .unwrap_or_else(|error| error.into_inner());

        layout.initialized = true;
        layout.mode = V2WindowMode::Docked;
        self.boot_complete.store(true, Ordering::Release);
    }

    pub(super) fn set_hit_regions(&self, regions: Vec<V2HitRegion>) -> Result<(), String> {
        if regions.len() > __V2_HIT_REGION_LIMIT {
            return Err(format!(
                "v2 hit region count exceeds {__V2_HIT_REGION_LIMIT}"
            ));
        }
        if regions.iter().any(|region| !region.is_valid()) {
            return Err("v2 hit regions must be finite and positive".to_string());
        }

        *self
            .hit_regions
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = regions;
        Ok(())
    }

    pub(super) fn hits_frame(&self, x: f64, y: f64) -> bool {
        if !x.is_finite() || !y.is_finite() {
            return false;
        }

        self.hit_regions
            .lock()
            .map(|regions| regions.iter().any(|region| region.contains(x, y)))
            .unwrap_or(false)
    }
}

pub(super) fn work_area_bounds(info: &MONITORINFO) -> (i32, i32, i32, i32) {
    (
        info.rcWork.left,
        info.rcWork.top,
        (info.rcWork.right - info.rcWork.left).max(1),
        (info.rcWork.bottom - info.rcWork.top).max(1),
    )
}

pub(super) fn compact_bounds(
    info: &MONITORINFO,
    requested_width: i32,
    requested_height: i32,
) -> (i32, i32, i32, i32) {
    let (work_x, work_y, work_width, work_height) = work_area_bounds(info);
    let width = requested_width.clamp(1, work_width);
    let height = requested_height.clamp(1, work_height);
    let x = work_x + (work_width - width) / 2;
    let y = work_y + (work_height - height) / 2;

    (x, y, width, height)
}

fn monitor_bounds(info: &MONITORINFO) -> (i32, i32, i32, i32) {
    (
        info.rcMonitor.left,
        info.rcMonitor.top,
        (info.rcMonitor.right - info.rcMonitor.left).max(1),
        (info.rcMonitor.bottom - info.rcMonitor.top).max(1),
    )
}

pub(super) fn target_surface_bounds(info: &MONITORINFO, target: &RECT) -> (i32, i32, i32, i32) {
    let fullscreen = target.left <= info.rcMonitor.left
        && target.top <= info.rcMonitor.top
        && target.right >= info.rcMonitor.right
        && target.bottom >= info.rcMonitor.bottom;

    if fullscreen {
        monitor_bounds(info)
    } else {
        work_area_bounds(info)
    }
}

pub(super) fn should_sync_bounds(
    visible: Option<bool>,
    should_show: bool,
    placed: Option<(i32, i32, i32, i32)>,
    next: Option<(i32, i32, i32, i32)>,
) -> bool {
    should_sync_visibility(visible, should_show)
        || (should_show && next.is_some() && placed != next)
}

pub(super) fn should_sync_visibility(visible: Option<bool>, should_show: bool) -> bool {
    visible != Some(should_show)
}

pub(super) fn can_toggle_v2_shell(compact: bool, focus_allowed: bool, capture_ready: bool) -> bool {
    capture_ready && (compact || focus_allowed)
}

pub(super) fn requested_v2_shell_state(
    open: bool,
    requested: bool,
    compact: bool,
    focus_allowed: bool,
    capture_ready: bool,
) -> Option<bool> {
    (open != requested
        && (!requested || can_toggle_v2_shell(compact, focus_allowed, capture_ready)))
    .then_some(requested)
}

pub(super) fn should_show_v2_window(
    compact: bool,
    _shell_open: bool,
    focus_allowed: bool,
    capture_ready: bool,
) -> bool {
    compact || (capture_ready && focus_allowed)
}

pub(super) fn should_close_v2_shell(compact: bool, shell_open: bool, focus_allowed: bool) -> bool {
    !compact && shell_open && !focus_allowed
}

pub(super) fn current_visibility(cached: Option<bool>, observed: Option<bool>) -> Option<bool> {
    observed.or(cached)
}

pub(super) fn should_topmost_v2_window(login_locked: bool, boot_complete: bool) -> bool {
    login_locked || boot_complete
}

pub(super) fn next_cursor_ignore(
    current: Option<bool>,
    button_down: bool,
    hits_frame: bool,
) -> bool {
    if button_down {
        return current.unwrap_or(true);
    }

    !hits_frame
}

pub(super) fn update_v2_focus_gate(
    target_focused: bool,
    app_focused: bool,
    now: Instant,
    grace: Duration,
    armed: &mut bool,
    focus_lost_at: &mut Option<Instant>,
) -> bool {
    let focused = target_focused || app_focused;

    if focused {
        *armed = true;
        *focus_lost_at = None;
    } else if *armed {
        let lost_at = focus_lost_at.get_or_insert(now);
        if now.duration_since(*lost_at) >= grace {
            *armed = false;
            *focus_lost_at = None;
        }
    }

    *armed
}

pub(super) fn next_v2_shell_state(
    open: bool,
    key_down: bool,
    key_pressed: bool,
    allowed: bool,
    key_was_down: &mut bool,
) -> Option<bool> {
    let pressed = key_pressed || (key_down && !*key_was_down);

    *key_was_down = key_down;
    (allowed && pressed).then_some(!open)
}

#[cfg(test)]
#[path = "v2_window_state_behavior_tests.rs"]
mod behavior_tests;

#[cfg(test)]
#[path = "v2_window_state_geometry_tests.rs"]
mod geometry_tests;
