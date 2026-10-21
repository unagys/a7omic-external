#![allow(non_upper_case_globals)]

use std::f32::consts::TAU;

use windows::Win32::UI::Input::KeyboardAndMouse::{KEYEVENTF_KEYUP, MOUSEEVENTF_LEFTDOWN};

use crate::services::input::{InputDiagnostics};
use crate::games::bladeball::auto_parry::{BallTelemetryDto};
use crate::process::WindowBounds;
use crate::shared::frame::DrawCommand;
use crate::shared::math::{Mat4, Vec3, world_to_screen};

const pulse_lifetime_ms: u64 = 260;
const countdown_window_ms: f32 = 900.0;
const fallback_radius: f32 = 5.0;
const distance_scale: f32 = 0.8;
const max_countdown_radius: f32 = 65.0;
const ball_center_clearance: f32 = 2.0;
const ring_segments: usize = 24;

#[derive(Clone, Copy)]
enum RingPlane {
    Xy,
    Xz,
    Yz,
}

const ring_planes: [RingPlane; 3] = [RingPlane::Xy, RingPlane::Xz, RingPlane::Yz];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InputDevice {
    Keyboard,
    Mouse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CountdownState {
    Waiting,
    Ready,
    Held,
}

#[derive(Clone, Copy, Debug)]
struct Pulse {
    device: InputDevice,
    submitted_at_ms: u64,
}

#[derive(Default)]
pub(crate) struct ParryVisualizer {
    last_sequence: u64,
    pulse: Option<Pulse>,
}

impl ParryVisualizer {
    pub(crate) fn observe(&mut self, diagnostics: &InputDiagnostics) {

        for event in &diagnostics.events {

            if event.sequence <= self.last_sequence {
                continue;
            }
            self.last_sequence = event.sequence;
            for action in event.actions.iter().take(event.sent as usize) {

                let device = if action.scan.is_some() {
                    (action.flags & KEYEVENTF_KEYUP.0 == 0).then_some(InputDevice::Keyboard)
                } else {
                    (action.flags & MOUSEEVENTF_LEFTDOWN.0 != 0).then_some(InputDevice::Mouse)
                };
                if let Some(device) = device {
                    self.pulse = Some(Pulse { device, submitted_at_ms: event.started_at_ms });
                }

            }

        }

    }

    pub(crate) fn draw(
        &mut self,
        commands: &mut Vec<DrawCommand>,
        local_position: Vec3,
        matrix: Mat4,
        bounds: WindowBounds,
        telemetry: &BallTelemetryDto,
        now_ms: u64,
    ) {

        let pulse = self.pulse.filter(|pulse| now_ms.saturating_sub(pulse.submitted_at_ms) <= pulse_lifetime_ms);
        self.pulse = pulse;
        let countdown = countdown_state(telemetry);
        if pulse.is_none() && countdown.is_none() {
            return;
        }
        let center = local_position;
        let Some(screen_center) = world_to_screen(center, matrix, bounds.width as f32, bounds.height as f32) else {
            return;
        };
        if screen_center.x < 0.0
            || screen_center.y < 0.0
            || screen_center.x > bounds.width as f32
            || screen_center.y > bounds.height as f32
        {
            return;
        }
        if let Some(countdown) = countdown
            && let Some(radius) = countdown_radius(telemetry, countdown)
        {

            let (color, glow_color) = countdown_colors(countdown);
            push_sphere(commands, center, radius, matrix, bounds, color, glow_color, 2.5, 6.0);

        }
        if let Some(pulse) = pulse {

            let age_ms = now_ms.saturating_sub(pulse.submitted_at_ms);
            let progress = age_ms as f32 / pulse_lifetime_ms as f32;
            let alpha = ((1.0 - progress) * 255.0).round().clamp(0.0, 255.0) as u8;
            let rgb = match pulse.device {

                InputDevice::Keyboard => [207, 248, 255],
                InputDevice::Mouse => [255, 210, 137],

            };
            push_sphere(
                commands,
                center,
                deadline_radius(telemetry).unwrap_or(fallback_radius),
                matrix,
                bounds,
                [rgb[0], rgb[1], rgb[2], alpha],
                [rgb[0], rgb[1], rgb[2], alpha / 5],
                4.0,
                8.0,
            );

        }

    }

    pub(crate) fn hide(&mut self) {

        self.pulse = None;

    }

    pub(crate) fn clear(&mut self) {

        self.last_sequence = 0;
        self.pulse = None;

    }
}

fn countdown_progress(telemetry: &BallTelemetryDto) -> Option<f32> {

    if !telemetry.real_ball
        || !telemetry.local_alive
        || !telemetry.snapshot_consistent
        || !(telemetry.local_target || telemetry.predictive_return)
        || !matches!(telemetry.pass_phase.as_str(), "tracking" | "armed")
        || telemetry.ability_takeover_active
        || telemetry.slashes_fury_active
        || matches!(
            telemetry.decision.as_str(),
            "disabled" | "input_blocked" | "focus_changed" | "read_or_input_error"
        )
    {
        return None;
    }
    let tti = telemetry.conservative_tti_ms?;
    let deadline = telemetry.send_deadline_ms?;
    if !tti.is_finite() || !deadline.is_finite() || tti < 0.0 || deadline < 0.0 {
        return None;
    }
    let remaining = (tti - deadline).max(0.0);
    if remaining > countdown_window_ms {
        return None;
    }
    Some(1.0 - remaining / countdown_window_ms)

}

fn countdown_state(telemetry: &BallTelemetryDto) -> Option<CountdownState> {

    countdown_progress(telemetry)?;
    let tti = telemetry.conservative_tti_ms?;
    let deadline = telemetry.send_deadline_ms?;
    if tti > deadline {
        return Some(CountdownState::Waiting);
    }
    if telemetry.would_fire
        && matches!(
            telemetry.decision.as_str(),
            "ready"
                | "retry_ready"
                | "pending_primary"
                | "pending_retry"
                | "fired"
                | "input_unconfirmed"
                | "input_retry_fired"
        )
    {
        return Some(CountdownState::Ready);
    }
    Some(CountdownState::Held)

}

fn countdown_colors(state: CountdownState) -> ([u8; 4], [u8; 4]) {

    match state {

        CountdownState::Waiting => ([83, 218, 255, 235], [41, 197, 255, 42]),
        CountdownState::Ready => ([198, 255, 226, 245], [86, 255, 164, 58]),
        CountdownState::Held => ([178, 42, 57, 235], [139, 30, 45, 50]),

    }

}

fn deadline_radius(telemetry: &BallTelemetryDto) -> Option<f32> {

    let closing = telemetry.closing_speed.filter(|value| value.is_finite())?.max(0.0);
    let deadline = telemetry.send_deadline_ms.filter(|value| value.is_finite() && *value >= 0.0)? / 1_000.0;
    let geometry = match (telemetry.hard_trigger_distance, telemetry.required_lead_ms) {

        (Some(hard_distance), Some(hard_lead_ms))
            if hard_distance.is_finite() && hard_distance >= 0.0 && hard_lead_ms.is_finite() && hard_lead_ms >= 0.0 =>
        {
            (hard_distance - closing * hard_lead_ms / 1_000.0).max(0.0)
        }
        _ => telemetry
            .hard_trigger_distance
            .or(telemetry.trigger_distance)
            .filter(|value| value.is_finite() && *value >= 0.0)
            .unwrap_or(fallback_radius),

    };
    let radius = geometry + closing * deadline;
    (radius.is_finite() && radius > 0.0).then_some(radius)

}

fn countdown_radius(telemetry: &BallTelemetryDto, state: CountdownState) -> Option<f32> {

    let deadline = deadline_radius(telemetry)?;
    let distance = telemetry.distance.filter(|value| value.is_finite() && *value >= 0.0)?;
    let ceiling = max_countdown_radius.max(deadline);
    let radius = (distance * distance_scale).clamp(deadline, ceiling);
    if state == CountdownState::Ready {
        return Some(radius.max(distance));
    }
    if distance <= 0.0 {
        return None;
    }
    let clearance = ball_center_clearance.min(distance * 0.5);
    Some(radius.min(distance - clearance))

}

fn ring_point(center: Vec3, radius: f32, plane: RingPlane, angle: f32) -> Vec3 {

    let first = angle.cos() * radius;
    let second = angle.sin() * radius;
    match plane {

        RingPlane::Xy => Vec3 { x: center.x + first, y: center.y + second, z: center.z },
        RingPlane::Xz => Vec3 { x: center.x + first, y: center.y, z: center.z + second },
        RingPlane::Yz => Vec3 { x: center.x, y: center.y + first, z: center.z + second },

    }

}

#[allow(clippy::too_many_arguments)]
fn push_sphere(
    commands: &mut Vec<DrawCommand>,
    center: Vec3,
    radius: f32,
    matrix: Mat4,
    bounds: WindowBounds,
    color: [u8; 4],
    glow_color: [u8; 4],
    thickness: f32,
    glow_thickness: f32,
) {

    for (layer_color, layer_thickness) in [(glow_color, glow_thickness), (color, thickness)] {
        for plane in ring_planes {

            let mut previous = world_to_screen(
                ring_point(center, radius, plane, 0.0),
                matrix,
                bounds.width as f32,
                bounds.height as f32,
            );
            for index in 1..=ring_segments {

                let angle = TAU * index as f32 / ring_segments as f32;
                let current = world_to_screen(
                    ring_point(center, radius, plane, angle),
                    matrix,
                    bounds.width as f32,
                    bounds.height as f32,
                );
                if let (Some(start), Some(end)) = (previous, current) {
                    commands.push(DrawCommand::Line { start, end, color: layer_color, thickness: layer_thickness });
                }
                previous = current;

            }

        }
    }

}

#[cfg(test)]
#[path = "../../../tests/unit/games/bladeball/parry_visualizer/inline_tests.rs"]
mod tests;
