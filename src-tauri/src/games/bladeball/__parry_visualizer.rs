use std::f32::consts::TAU;

use windows::Win32::UI::Input::KeyboardAndMouse::{KEYEVENTF_KEYUP, MOUSEEVENTF_LEFTDOWN};

use crate::games::bladeball::auto_parry::{BallTelemetryDto, InputDiagnostics};
use crate::process::WindowBounds;
use crate::shared::frame::DrawCommand;
use crate::shared::math::{Mat4, Vec3, world_to_screen};

const __PULSE_LIFETIME_MS: u64 = 260;
const __COUNTDOWN_WINDOW_MS: f32 = 900.0;
const __FALLBACK_RADIUS: f32 = 5.0;
const __DISTANCE_SCALE: f32 = 0.8;
const __MAX_COUNTDOWN_RADIUS: f32 = 65.0;
const __BALL_CENTER_CLEARANCE: f32 = 2.0;
const __RING_SEGMENTS: usize = 24;

#[derive(Clone, Copy)]
enum RingPlane {
    Xy,
    Xz,
    Yz,
}

const __RING_PLANES: [RingPlane; 3] = [RingPlane::Xy, RingPlane::Xz, RingPlane::Yz];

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
                    self.pulse = Some(Pulse {
                        device,
                        submitted_at_ms: event.started_at_ms,
                    });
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
        let pulse = self
            .pulse
            .filter(|pulse| now_ms.saturating_sub(pulse.submitted_at_ms) <= __PULSE_LIFETIME_MS);
        self.pulse = pulse;
        let countdown = countdown_state(telemetry);
        if pulse.is_none() && countdown.is_none() {
            return;
        }
        let center = local_position;
        let Some(screen_center) =
            world_to_screen(center, matrix, bounds.width as f32, bounds.height as f32)
        else {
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
            push_sphere(
                commands, center, radius, matrix, bounds, color, glow_color, 2.5, 6.0,
            );
        }
        if let Some(pulse) = pulse {
            let age_ms = now_ms.saturating_sub(pulse.submitted_at_ms);
            let progress = age_ms as f32 / __PULSE_LIFETIME_MS as f32;
            let alpha = ((1.0 - progress) * 255.0).round().clamp(0.0, 255.0) as u8;
            let rgb = match pulse.device {
                InputDevice::Keyboard => [207, 248, 255],
                InputDevice::Mouse => [255, 210, 137],
            };
            push_sphere(
                commands,
                center,
                deadline_radius(telemetry).unwrap_or(__FALLBACK_RADIUS),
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
            "disabled" | "input_blocked" | "focus_changed"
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
    if remaining > __COUNTDOWN_WINDOW_MS {
        return None;
    }
    Some(1.0 - remaining / __COUNTDOWN_WINDOW_MS)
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
    let closing = telemetry
        .closing_speed
        .filter(|value| value.is_finite())?
        .max(0.0);
    let deadline = telemetry
        .send_deadline_ms
        .filter(|value| value.is_finite() && *value >= 0.0)?
        / 1_000.0;
    let geometry = match (telemetry.hard_trigger_distance, telemetry.required_lead_ms) {
        (Some(hard_distance), Some(hard_lead_ms))
            if hard_distance.is_finite()
                && hard_distance >= 0.0
                && hard_lead_ms.is_finite()
                && hard_lead_ms >= 0.0 =>
        {
            (hard_distance - closing * hard_lead_ms / 1_000.0).max(0.0)
        }
        _ => telemetry
            .hard_trigger_distance
            .or(telemetry.trigger_distance)
            .filter(|value| value.is_finite() && *value >= 0.0)
            .unwrap_or(__FALLBACK_RADIUS),
    };
    let radius = geometry + closing * deadline;
    (radius.is_finite() && radius > 0.0).then_some(radius)
}

fn countdown_radius(telemetry: &BallTelemetryDto, state: CountdownState) -> Option<f32> {
    let deadline = deadline_radius(telemetry)?;
    let distance = telemetry
        .distance
        .filter(|value| value.is_finite() && *value >= 0.0)?;
    let ceiling = __MAX_COUNTDOWN_RADIUS.max(deadline);
    let radius = (distance * __DISTANCE_SCALE).clamp(deadline, ceiling);
    if state == CountdownState::Ready {
        return Some(radius.max(distance));
    }
    if distance <= 0.0 {
        return None;
    }
    let clearance = __BALL_CENTER_CLEARANCE.min(distance * 0.5);
    Some(radius.min(distance - clearance))
}

fn ring_point(center: Vec3, radius: f32, plane: RingPlane, angle: f32) -> Vec3 {
    let first = angle.cos() * radius;
    let second = angle.sin() * radius;
    match plane {
        RingPlane::Xy => Vec3 {
            x: center.x + first,
            y: center.y + second,
            z: center.z,
        },
        RingPlane::Xz => Vec3 {
            x: center.x + first,
            y: center.y,
            z: center.z + second,
        },
        RingPlane::Yz => Vec3 {
            x: center.x,
            y: center.y + first,
            z: center.z + second,
        },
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
        for plane in __RING_PLANES {
            let mut previous = world_to_screen(
                ring_point(center, radius, plane, 0.0),
                matrix,
                bounds.width as f32,
                bounds.height as f32,
            );
            for index in 1..=__RING_SEGMENTS {
                let angle = TAU * index as f32 / __RING_SEGMENTS as f32;
                let current = world_to_screen(
                    ring_point(center, radius, plane, angle),
                    matrix,
                    bounds.width as f32,
                    bounds.height as f32,
                );
                if let (Some(start), Some(end)) = (previous, current) {
                    commands.push(DrawCommand::Line {
                        start,
                        end,
                        color: layer_color,
                        thickness: layer_thickness,
                    });
                }
                previous = current;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diagnostics(sequence: u64, sent: u32, scan: Option<u16>, flags: u32) -> InputDiagnostics {
        serde_json::from_value(serde_json::json!({
            "events": [{
                "sequence": sequence,
                "owner_sequence": sequence,
                "started_at_ms": 1_000,
                "completed_at_ms": 1_000,
                "elapsed_us": 0,
                "requested": 1,
                "sent": sent,
                "actions": [{ "scan": scan, "flags": flags }]
            }],
            "dropped": 0,
            "ownership_known": false,
            "keyboard_scan": null,
            "mouse_held": false
        }))
        .unwrap()
    }

    fn matrix() -> Mat4 {
        let mut matrix = Mat4::default();
        matrix.data[0] = 0.1;
        matrix.data[2] = 0.03;
        matrix.data[5] = 0.1;
        matrix.data[6] = 0.02;
        matrix.data[10] = 0.1;
        matrix.data[15] = 1.0;
        matrix
    }

    fn tracked_telemetry(distance: f32, tti_ms: f32) -> BallTelemetryDto {
        BallTelemetryDto {
            real_ball: true,
            local_alive: true,
            snapshot_consistent: true,
            local_target: true,
            pass_phase: "armed".to_string(),
            distance: Some(distance),
            closing_speed: Some(100.0),
            conservative_tti_ms: Some(tti_ms),
            required_lead_ms: Some(50.0),
            send_deadline_ms: Some(100.0),
            hard_trigger_distance: Some(11.0),
            ..Default::default()
        }
    }

    #[test]
    fn only_submitted_down_edges_create_a_pulse() {
        let mut visualizer = ParryVisualizer::default();
        let mut first = diagnostics(1, 0, Some(0x21), 0);
        first
            .events
            .extend(diagnostics(2, 1, Some(0x21), KEYEVENTF_KEYUP.0).events);
        visualizer.observe(&first);
        assert!(visualizer.pulse.is_none());
        visualizer.observe(&diagnostics(3, 1, Some(0x21), 0));
        assert_eq!(
            visualizer.pulse.map(|pulse| pulse.device),
            Some(InputDevice::Keyboard)
        );
    }

    #[test]
    fn pulse_draws_at_the_local_player_and_expires() {
        let mut visualizer = ParryVisualizer::default();
        visualizer.observe(&diagnostics(1, 1, None, MOUSEEVENTF_LEFTDOWN.0));
        let mut commands = Vec::new();
        let bounds = WindowBounds {
            x: 0,
            y: 0,
            width: 1_920,
            height: 1_080,
        };
        visualizer.draw(
            &mut commands,
            Vec3::default(),
            matrix(),
            bounds,
            &BallTelemetryDto::default(),
            1_050,
        );
        assert_eq!(commands.len(), __RING_SEGMENTS * __RING_PLANES.len() * 2);
        assert!(
            commands
                .iter()
                .all(|command| matches!(command, DrawCommand::Line { .. }))
        );
        commands.clear();
        visualizer.draw(
            &mut commands,
            Vec3::default(),
            matrix(),
            bounds,
            &BallTelemetryDto::default(),
            2_000,
        );
        assert!(commands.is_empty());
        assert!(visualizer.pulse.is_none());
    }

    #[test]
    fn countdown_sphere_contracts_toward_the_send_deadline() {
        let telemetry = tracked_telemetry(30.0, 500.0);
        let far = countdown_progress(&telemetry).unwrap();
        let near_telemetry = tracked_telemetry(18.0, 120.0);
        let near = countdown_progress(&near_telemetry).unwrap();
        assert!(far < near);
        assert!((near - (1.0 - 20.0 / 900.0)).abs() < 0.01);
        assert_eq!(deadline_radius(&telemetry), Some(16.0));
        assert_eq!(
            countdown_radius(&telemetry, CountdownState::Waiting),
            Some(24.0)
        );
        assert_eq!(
            countdown_radius(&near_telemetry, CountdownState::Waiting),
            Some(16.0)
        );
    }

    #[test]
    fn waiting_sphere_never_claims_the_ball_has_entered() {
        let telemetry = tracked_telemetry(12.0, 500.0);
        let radius = countdown_radius(&telemetry, CountdownState::Waiting).unwrap();
        assert!(radius < telemetry.distance.unwrap());
        assert_eq!(radius, 10.0);
    }

    #[test]
    fn reached_deadline_only_turns_ready_after_the_engine_accepts_it() {
        let mut telemetry = tracked_telemetry(12.0, 80.0);
        telemetry.decision = "curve_hold".to_string();
        assert_eq!(countdown_state(&telemetry), Some(CountdownState::Held));
        assert!(
            countdown_radius(&telemetry, CountdownState::Held).unwrap()
                < telemetry.distance.unwrap()
        );

        telemetry.would_fire = true;
        telemetry.decision = "ready".to_string();
        assert_eq!(countdown_state(&telemetry), Some(CountdownState::Ready));
        assert!(
            countdown_radius(&telemetry, CountdownState::Ready).unwrap()
                >= telemetry.distance.unwrap()
        );
    }

    #[test]
    fn inactive_or_ability_owned_parry_has_no_countdown() {
        let mut telemetry = tracked_telemetry(12.0, 80.0);
        telemetry.decision = "disabled".to_string();
        assert_eq!(countdown_state(&telemetry), None);

        telemetry.decision = "tracking".to_string();
        telemetry.ability_takeover_active = true;
        assert_eq!(countdown_state(&telemetry), None);
    }

    #[test]
    fn countdown_renders_three_world_space_rings() {
        let bounds = WindowBounds {
            x: 0,
            y: 0,
            width: 1_920,
            height: 1_080,
        };
        let telemetry = tracked_telemetry(30.0, 500.0);
        let mut visualizer = ParryVisualizer::default();
        let mut commands = Vec::new();
        visualizer.draw(
            &mut commands,
            Vec3::default(),
            matrix(),
            bounds,
            &telemetry,
            1_000,
        );

        assert_eq!(commands.len(), __RING_SEGMENTS * __RING_PLANES.len() * 2);
        assert!(
            commands
                .iter()
                .all(|command| matches!(command, DrawCommand::Line { .. }))
        );
    }
}
