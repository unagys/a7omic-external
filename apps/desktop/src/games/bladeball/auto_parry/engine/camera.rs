#![allow(non_upper_case_globals)]

use super::*;

mod dispatch;
pub(crate) use dispatch::CameraStep;

pub(super) const curve_max_pixels_per_second: f32 = 700.0;

pub(super) fn bounded_camera_step(x: i32, y: i32, limit: f32) -> (i32, i32) {

    let distance = (x as f32).hypot(y as f32);
    if distance > limit {
        ((x as f32 * limit / distance).trunc() as i32, (y as f32 * limit / distance).trunc() as i32)
    } else {
        (x, y)
    }

}

impl AutoParryEngine {
    pub(crate) fn prepare_curve(
        &mut self,
        telemetry: &mut BallTelemetryDto,
        settings: &AutoParrySettings,
        input: &mut dyn InputSink,
        target: Option<(usize, u64, i32)>,
        eligible: bool,
        now: Instant,
    ) {

        let Some(step) = self.prepare_curve_step(telemetry, settings, target, eligible, now) else {
            return;
        };
        let (x, y) = step.movement();
        let sent = matches!(input.send_input(InputRequest::MoveMouse { x, y }), Ok(InputDispatchReceipt::MouseMoved));
        self.complete_curve_step(telemetry, step, sent, now);

    }

    pub(crate) fn prepare_curve_step(
        &mut self,
        telemetry: &BallTelemetryDto,
        settings: &AutoParrySettings,
        target: Option<(usize, u64, i32)>,
        eligible: bool,
        now: Instant,
    ) -> Option<CameraStep> {

        if !eligible || self.fired_generation == Some(self.pass_generation) {

            self.cancel_curve(now);
            return None;

        }
        if self.pending_curve.is_some_and(|curve| {
            curve.generation != self.pass_generation
                || target.is_none_or(|(player, generation, _)| {
                    curve.target_player != player || curve.target_generation != generation
                })
        }) {
            self.cancel_curve(now);
        }
        if self.pending_curve.is_none() {

            let Some((tti, lead)) = telemetry.conservative_tti_ms.zip(telemetry.preferred_lead_ms) else {
                return None;
            };
            if !tti.is_finite()
                || !lead.is_finite()
                || tti > 430.0
                || tti < lead + 110.0
                || self.pending_restore.is_some()
                || self.fired_generation == Some(self.pass_generation)
            {
                return None;
            }
            let Some((target_player, target_generation, target_side)) = target else {
                return None;
            };
            let (target_x, target_y) = self.curve_delta(settings, Some(target_side));
            if (target_x, target_y) == (0, 0) {
                return None;
            }
            self.pending_curve = Some(PendingCurve {
                generation: self.pass_generation,
                target_player,
                target_generation,
                started_at: now,
                last_step_at: now,
                start_tti_ms: tti,
                lead_ms: lead,
                progress: 0.0,
                target_x,
                target_y,
                sent_x: 0,
                sent_y: 0,
            });

        }
        let Some(mut curve) = self.pending_curve else {
            return None;
        };
        let before = curve;
        let Some(tti) = telemetry.conservative_tti_ms.filter(|tti| tti.is_finite() && *tti >= 0.0) else {

            self.cancel_curve(now);
            return None;

        };
        if now.saturating_duration_since(curve.started_at) > Duration::from_millis(500) {

            self.cancel_curve(now);
            return None;

        }
        let progress =
            ((curve.start_tti_ms - tti) / (curve.start_tti_ms - curve.lead_ms).max(1.0)).clamp(curve.progress, 1.0);
        curve.progress = progress;
        let eased = progress * progress * (3.0 - 2.0 * progress);
        let x = (curve.target_x as f32 * eased).round() as i32 - curve.sent_x;
        let y = (curve.target_y as f32 * eased).round() as i32 - curve.sent_y;
        let limit =
            (curve_max_pixels_per_second * now.saturating_duration_since(curve.last_step_at).as_secs_f32()).min(16.0);
        let step = bounded_camera_step(x, y, limit);
        if step == (0, 0) {
            return None;
        }
        curve.sent_x += step.0;
        curve.sent_y += step.1;
        curve.last_step_at = now;
        Some(CameraStep::Curve { before, after: curve, movement: step })

    }

    pub(crate) fn cancel_curve(&mut self, now: Instant) {

        let Some(curve) = self.pending_curve.take() else {
            return;
        };
        self.queue_curve_restore(curve.sent_x, curve.sent_y, false, now);

    }

    pub(crate) fn finish_curve(&mut self, sent: bool, now: Instant) -> Option<(i32, i32)> {

        let curve = self.pending_curve.take()?;
        self.queue_curve_restore(curve.sent_x, curve.sent_y, sent, now);
        ((curve.sent_x, curve.sent_y) != (0, 0)).then_some((curve.sent_x, curve.sent_y))

    }

    fn queue_curve_restore(&mut self, x: i32, y: i32, await_outbound: bool, now: Instant) {

        if (x, y) == (0, 0) {
            return;
        }
        let (restore_x, restore_y) = self
            .pending_restore
            .map_or((-x, -y), |restore| {
            (
                restore.x - restore.restored_x - x,
                restore.y - restore.restored_y - y,
            )
        });
        self.pending_restore = Some(PendingRestore {
            at: now + if await_outbound { restore_delay } else { Duration::ZERO },
            generation: self.pass_generation,
            await_outbound,
            started_at: None,
            last_step_at: None,
            x: restore_x,
            y: restore_y,
            restored_x: 0,
            restored_y: 0,
        });

    }
}
