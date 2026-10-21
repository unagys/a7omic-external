impl TriggerLatch {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn observe(
        &mut self,
        active: bool,
        gate_open: bool,
        ball_id: Option<&str>,
        local_target: bool,
        consistent: bool,
        eligible: bool,
        _no_click_on_spawn: bool,
        reaction_delay: Duration,
        now: Instant,
    ) -> TriggerResult {

        if !active {

            *self = Self::default();
            return TriggerResult::default();

        }

        let activated = !self.active;
        let focus_returned = gate_open && !self.gate_open && !activated;
        self.active = true;
        self.gate_open = gate_open;

        let next_ball = ball_id.map(str::to_string);
        if next_ball.is_none() {

            self.ball_id = None;
            self.fired = false;
            self.armed = false;
            self.pending_at = None;
            return TriggerResult::default();

        }

        let ball_changed = self.ball_id != next_ball;
        if ball_changed {

            self.ball_id = next_ball;
            self.fired = false;
            self.pending_at = None;

        }

        if !gate_open {

            self.fired = local_target;
            self.armed = false;
            self.pending_at = None;
            return TriggerResult::default();

        }

        if focus_returned {

            self.fired = local_target;
            self.armed = !local_target;
            self.pending_at = None;
            return TriggerResult { fire: false, armed: self.armed, pending_ms: None };

        }

        if !local_target {

            self.fired = false;
            self.armed = true;
            self.pending_at = None;
            return TriggerResult { fire: false, armed: true, pending_ms: None };

        }

        self.armed = !self.fired;
        if self.fired {

            self.pending_at = None;
            return TriggerResult::default();

        }
        if !consistent || !eligible {

            self.pending_at = None;
            return TriggerResult { fire: false, armed: true, pending_ms: None };

        }
        let pending_at = *self.pending_at.get_or_insert(now + reaction_delay);
        let fire = now >= pending_at;
        if fire {

            self.fired = true;
            self.armed = false;
            self.pending_at = None;

        }
        TriggerResult {
            fire,
            armed: self.armed,
            pending_ms: (!fire).then(|| {
                pending_at
                    .checked_duration_since(now)
                    .unwrap_or_default()
                    .as_millis() as u64
            }),
        }

    }

    pub(super) fn prime(&mut self, ball_id: Option<&str>, local_target: bool) {

        self.ball_id = ball_id.map(str::to_string);
        self.fired = local_target;
        self.armed = self.ball_id.is_some() && !local_target;
        self.pending_at = None;

    }

    pub(super) fn retry_unsent(&mut self, now: Instant) {

        if self.ball_id.is_none() {
            return;
        }
        self.fired = false;
        self.armed = true;
        self.pending_at = Some(now);

    }

    pub(super) fn interrupt(&mut self, active: bool, gate_open: bool) {

        *self = Self { active, gate_open, ..Default::default() };

    }
}

#[derive(Default)]
pub(super) struct PulseAccumulator {
    pub(super) rate: u16,
    pub(super) last_tick: Option<Instant>,
    pub(super) debt_nanos: u128,
    pub(super) dropped: u64,
}

impl PulseAccumulator {
    pub(super) fn next_input(&self, rate: u16, now: Instant) -> Option<Instant> {

        if rate == 0 {
            return None;
        }
        let last_tick = self.last_tick?;
        if self.rate != rate {
            return Some(now + Duration::from_nanos(1_000_000_000u64.div_ceil(u64::from(rate))));
        }

        let remaining = 1_000_000_000u128.saturating_sub(self.debt_nanos).div_ceil(u128::from(rate));
        Some(last_tick + Duration::from_nanos(remaining as u64))

    }

    pub(super) fn tick(&mut self, active: bool, rate: u16, now: Instant) -> u32 {

        if !active {

            self.pause();
            return 0;

        }
        if self.rate != rate {

            self.rate = rate;
            self.last_tick = Some(now);
            self.debt_nanos = 0;
            return 0;

        }
        let Some(last_tick) = self.last_tick.replace(now) else {
            return 0;
        };
        let elapsed_nanos = now.checked_duration_since(last_tick).unwrap_or_default().as_nanos();
        self.debt_nanos = self.debt_nanos.saturating_add(elapsed_nanos.saturating_mul(u128::from(rate)));
        let due = self.debt_nanos / 1_000_000_000;
        self.debt_nanos %= 1_000_000_000;
        let pulse = u32::from(due > 0);
        let dropped = due.saturating_sub(u128::from(pulse)).min(u128::from(u64::MAX)) as u64;
        self.dropped = self.dropped.saturating_add(dropped);
        pulse

    }

    pub(super) fn tick_burst(&mut self, active: bool, rate: u16, now: Instant, max_burst: u32) -> u32 {

        if !active || max_burst == 0 {

            self.pause();
            return 0;

        }
        if self.rate != rate {

            self.rate = rate;
            self.last_tick = Some(now);
            self.debt_nanos = 0;
            return 0;

        }
        let Some(last_tick) = self.last_tick.replace(now) else {
            return 0;
        };
        let elapsed = now.checked_duration_since(last_tick).unwrap_or_default();
        let elapsed_nanos = elapsed.as_nanos();
        if elapsed > Duration::from_millis(25) {

            let due = elapsed_nanos.saturating_mul(u128::from(rate)) / 1_000_000_000;
            let pulse = u32::from(due > 0);
            let dropped = due.saturating_sub(u128::from(pulse)).min(u128::from(u64::MAX)) as u64;
            self.debt_nanos = 0;
            self.dropped = self.dropped.saturating_add(dropped);
            return pulse;

        }
        self.debt_nanos = self.debt_nanos.saturating_add(elapsed_nanos.saturating_mul(u128::from(rate)));
        let due = self.debt_nanos / 1_000_000_000;
        self.debt_nanos %= 1_000_000_000;
        let pulses = due.min(u128::from(max_burst)) as u32;
        let dropped = due.saturating_sub(u128::from(pulses)).min(u128::from(u64::MAX)) as u64;
        self.dropped = self.dropped.saturating_add(dropped);
        pulses

    }

    pub(super) fn pause(&mut self) {

        self.rate = 0;
        self.last_tick = None;
        self.debt_nanos = 0;

    }

    pub(super) fn drop_pulses(&mut self, count: u32) {

        self.dropped = self.dropped.saturating_add(u64::from(count));

    }
}

#[derive(Default)]
pub(super) struct ManualPulseAccumulator {
    pub(super) cached_cps: u16,
    pub(super) last_refresh: Option<Instant>,
    pub(super) next_input: Option<Instant>,
    pub(super) active: bool,
    pub(super) dropped: u64,
}

impl ManualPulseAccumulator {
    pub(super) fn tick(&mut self, active: bool, requested_cps: u16, now: Instant) -> u32 {

        if !active {

            self.pause();
            return 0;

        }
        if !self.active {

            self.active = true;
            self.cached_cps = requested_cps.max(1);
            self.last_refresh = Some(now);
            self.next_input = Some(now + manual_period(self.cached_cps));
            return 1;

        }
        if self.last_refresh.is_none_or(|last| now.saturating_duration_since(last) >= manual_cps_refresh) {

            self.cached_cps = requested_cps.max(1);
            self.last_refresh = Some(now);

        }
        let Some(next_input) = self.next_input else {

            self.next_input = Some(now + manual_period(self.cached_cps));
            return 1;

        };
        if now < next_input {
            return 0;
        }
        self.next_input = Some(now + manual_period(self.cached_cps));
        1

    }

    pub(super) fn pause(&mut self) {

        self.cached_cps = 0;
        self.last_refresh = None;
        self.next_input = None;
        self.active = false;

    }

    pub(super) fn drop_pulses(&mut self, count: u32) {

        self.dropped = self.dropped.saturating_add(u64::from(count));

    }

    pub(super) fn dropped(&self) -> u64 {

        self.dropped

    }
}

pub(super) fn manual_period(cps: u16) -> Duration {

    Duration::from_micros(1_000_000 / u64::from(cps.max(1)))

}

#[derive(Default)]
pub(super) struct RateMeter {
    pub(super) samples: VecDeque<(Instant, u32)>,
}

impl RateMeter {
    pub(super) fn record(&mut self, now: Instant, pulses: u32) {

        if pulses > 0 {
            self.samples.push_back((now, pulses));
        }
        self.prune(now);

    }

    pub(super) fn value(&mut self, now: Instant) -> f32 {

        self.prune(now);
        self.samples.iter().map(|(_, pulses)| *pulses).sum::<u32>() as f32

    }

    pub(super) fn clear(&mut self) {

        self.samples.clear();

    }

    pub(super) fn prune(&mut self, now: Instant) {

        while self
            .samples
            .front()
            .is_some_and(|(sample, _)| {
                now.checked_duration_since(*sample).is_some_and(|elapsed| elapsed > rate_window)
            })
        {
            self.samples.pop_front();
        }

    }
}
use super::*;
