#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimingReason {
    Stable,
    Fast,
    Acceleration,
    Replication,
    Uncertain,
    Clash,
    LagBall,
}

impl TimingReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Fast => "fast",
            Self::Acceleration => "acceleration",
            Self::Replication => "replication",
            Self::Uncertain => "uncertain",
            Self::Clash => "clash",
            Self::LagBall => "lag_ball",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TimingContext {
    pub hard_lead: f32,
    pub closing_speed: f32,
    pub physical_speed: f32,
    pub acceleration: f32,
    pub observation_age_ms: f32,
    pub replication_interval_ms: f32,
    pub confidence: f32,
    pub derived_speed: f32,
    pub command_speed: f32,
    pub lag_ball: bool,
    pub clash: bool,
    pub geometry_radius: f32,
    pub ping_ms: Option<f32>,
    pub humanizer_active: bool,
    pub humanizer_offset_studs: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct TimingEnvelope {
    pub hard_lead: f32,
    pub preferred_lead: f32,
    pub context_cushion: f32,
    pub pressure: f32,
    pub preferred_extra_distance: f32,
    pub stationary_contact_radius: f32,
    pub reason: TimingReason,
}

const __MAX_ACCEPTANCE_LEAD: f32 = 0.250;
const __MAX_PRESSURE_CUSHION: f32 = 0.030;

pub fn evaluate(context: TimingContext) -> TimingEnvelope {
    let closing_speed = finite(context.closing_speed).max(0.0);
    let physical_speed = finite(context.physical_speed).max(closing_speed).max(0.0);
    let acceleration = finite(context.acceleration).abs();
    let observation_age_ms = finite(context.observation_age_ms).clamp(0.0, 260.0);
    let replication_interval_ms = finite(context.replication_interval_ms).clamp(0.0, 260.0);
    let confidence = finite(context.confidence).clamp(0.0, 1.0);

    let speed_pressure = smoothstep(150.0, 650.0, physical_speed);
    let angular_rate = acceleration / physical_speed.max(1.0);
    let acceleration_pressure = smoothstep(2.0, 12.0, angular_rate);
    let replication_pressure = smoothstep(8.0, 80.0, observation_age_ms).max(smoothstep(
        16.0,
        100.0,
        replication_interval_ms,
    ));
    let mismatch_pressure = speed_mismatch(context.derived_speed, context.command_speed);
    let uncertainty_pressure = (mismatch_pressure * 0.6 + (1.0 - confidence) * 0.4).clamp(0.0, 1.0);

    let mut pressure = 0.0;
    let mut reason = TimingReason::Stable;
    select(
        &mut pressure,
        &mut reason,
        speed_pressure,
        TimingReason::Fast,
    );
    select(
        &mut pressure,
        &mut reason,
        acceleration_pressure,
        TimingReason::Acceleration,
    );
    select(
        &mut pressure,
        &mut reason,
        replication_pressure,
        TimingReason::Replication,
    );
    select(
        &mut pressure,
        &mut reason,
        uncertainty_pressure,
        TimingReason::Uncertain,
    );
    if context.clash {
        pressure = 1.0;
        reason = TimingReason::Clash;
    }
    if context.lag_ball {
        pressure = 1.0;
        reason = TimingReason::LagBall;
    }

    let requested_extra_distance = if context.humanizer_active {
        1.0 + finite(context.humanizer_offset_studs).max(0.0)
    } else {
        0.0
    };
    let hard_lead = finite(context.hard_lead).clamp(0.0, __MAX_ACCEPTANCE_LEAD);
    let requested_cushion = requested_extra_distance / closing_speed.max(1.0);
    let pressure_cushion = pressure * __MAX_PRESSURE_CUSHION;
    let preferred_lead =
        (hard_lead + requested_cushion + pressure_cushion).min(__MAX_ACCEPTANCE_LEAD);
    let context_cushion = (preferred_lead - hard_lead).max(0.0);
    let preferred_extra_distance = context_cushion * closing_speed;

    TimingEnvelope {
        hard_lead,
        preferred_lead,
        context_cushion,
        pressure,
        preferred_extra_distance,
        stationary_contact_radius: stationary_contact_radius(
            context.geometry_radius,
            context.ping_ms,
            observation_age_ms,
        ),
        reason,
    }
}

pub fn stationary_contact_radius(
    geometry_radius: f32,
    ping_ms: Option<f32>,
    observation_age_ms: f32,
) -> f32 {
    let geometry_radius = finite(geometry_radius).max(0.0);
    let ping_ms = ping_ms
        .filter(|value| value.is_finite())
        .unwrap_or(50.0)
        .clamp(0.0, 1_000.0);
    let observation_age_ms = finite(observation_age_ms).clamp(0.0, 260.0);
    let margin = (4.0 + ping_ms / 25.0 + observation_age_ms / 20.0).clamp(4.0, 10.0);
    geometry_radius + margin
}

fn select(
    pressure: &mut f32,
    reason: &mut TimingReason,
    candidate: f32,
    candidate_reason: TimingReason,
) {
    let candidate = finite(candidate).clamp(0.0, 1.0);
    if candidate > *pressure {
        *pressure = candidate;
        *reason = candidate_reason;
    }
}

fn speed_mismatch(derived_speed: f32, command_speed: f32) -> f32 {
    let derived_speed = finite(derived_speed).max(0.0);
    let command_speed = finite(command_speed).max(0.0);
    if derived_speed < 5.0 || command_speed < 5.0 {
        return 0.0;
    }
    let ratio = derived_speed.max(command_speed) / derived_speed.min(command_speed).max(1.0);
    smoothstep(1.25, 3.0, ratio)
}

fn smoothstep(start: f32, end: f32, value: f32) -> f32 {
    let t = ((finite(value) - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> TimingContext {
        TimingContext {
            hard_lead: 0.050,
            closing_speed: 150.0,
            physical_speed: 150.0,
            acceleration: 0.0,
            observation_age_ms: 0.0,
            replication_interval_ms: 16.0,
            confidence: 1.0,
            derived_speed: 150.0,
            command_speed: 150.0,
            lag_ball: false,
            clash: false,
            geometry_radius: 7.0,
            ping_ms: Some(15.0),
            humanizer_active: true,
            humanizer_offset_studs: 0.0,
        }
    }

    #[test]
    fn stable_motion_uses_balanced_minimum() {
        let envelope = evaluate(context());
        assert!((envelope.context_cushion - (1.0 / 150.0)).abs() < 0.000_1);
        assert!((envelope.preferred_lead - (0.050 + 1.0 / 150.0)).abs() < 0.000_1);
        assert!((envelope.preferred_extra_distance - 1.0).abs() < 0.000_1);
        assert_eq!(envelope.reason, TimingReason::Stable);
    }

    #[test]
    fn disabled_humanizer_adds_no_distance_cushion() {
        let envelope = evaluate(TimingContext {
            humanizer_active: false,
            humanizer_offset_studs: 20.0,
            ..context()
        });

        assert_eq!(envelope.context_cushion, 0.0);
        assert_eq!(envelope.preferred_extra_distance, 0.0);
        assert_eq!(envelope.preferred_lead, envelope.hard_lead);
    }

    #[test]
    fn extreme_motion_and_clash_move_the_preferred_window_earlier() {
        let fast = evaluate(TimingContext {
            closing_speed: 650.0,
            physical_speed: 650.0,
            ..context()
        });
        let clash = evaluate(TimingContext {
            clash: true,
            ..context()
        });
        assert_eq!(fast.pressure, 1.0);
        assert_eq!(clash.pressure, 1.0);
        assert!(fast.preferred_extra_distance > 15.0);
        assert!(clash.preferred_extra_distance > 5.0);
        assert!(fast.preferred_lead > fast.hard_lead);
        assert!(clash.preferred_lead > clash.hard_lead);
        assert_eq!(fast.reason, TimingReason::Fast);
        assert_eq!(clash.reason, TimingReason::Clash);
    }

    #[test]
    fn fast_motion_does_not_replace_the_measured_latency_deadline() {
        let stable = evaluate(context());
        let fast = evaluate(TimingContext {
            closing_speed: 323.0,
            physical_speed: 323.0,
            derived_speed: 323.0,
            command_speed: 323.0,
            ..context()
        });

        assert_eq!(stable.hard_lead, 0.050);
        assert_eq!(fast.hard_lead, stable.hard_lead);
        assert!(fast.preferred_lead > stable.preferred_lead);
        assert!(fast.preferred_extra_distance > stable.preferred_extra_distance);
    }

    #[test]
    fn negative_humanizer_is_neutral_and_positive_values_fire_earlier() {
        let neutral = evaluate(TimingContext {
            closing_speed: 100.0,
            physical_speed: 100.0,
            ..context()
        });
        let close = evaluate(TimingContext {
            closing_speed: 100.0,
            physical_speed: 100.0,
            humanizer_offset_studs: -2.0,
            ..context()
        });
        let early = evaluate(TimingContext {
            closing_speed: 100.0,
            physical_speed: 100.0,
            humanizer_offset_studs: 2.0,
            ..context()
        });
        assert_eq!(
            close.preferred_extra_distance,
            neutral.preferred_extra_distance
        );
        assert_eq!(close.preferred_lead, neutral.preferred_lead);
        assert!((early.preferred_extra_distance - 3.0).abs() < 0.000_1);
        assert!((early.preferred_lead - 0.080).abs() < 0.000_1);
    }

    #[test]
    fn stale_uncertain_motion_moves_the_preferred_window_earlier() {
        let stable = evaluate(context());
        let uncertain = evaluate(TimingContext {
            observation_age_ms: 70.0,
            replication_interval_ms: 90.0,
            confidence: 0.0,
            ..context()
        });
        assert!(uncertain.pressure > stable.pressure);
        assert!(uncertain.preferred_lead > stable.preferred_lead);
        assert!(uncertain.preferred_extra_distance > stable.preferred_extra_distance);
        assert_eq!(uncertain.reason, TimingReason::Replication);
    }

    #[test]
    fn confirmed_return_moves_candidate64_dispatch_earlier() {
        let envelope = evaluate(TimingContext {
            hard_lead: 0.191,
            closing_speed: 126.0,
            physical_speed: 126.0,
            acceleration: 0.0,
            observation_age_ms: 0.0,
            replication_interval_ms: 40.0,
            confidence: 0.4,
            derived_speed: 126.0,
            command_speed: 126.0,
            lag_ball: false,
            clash: false,
            geometry_radius: 7.0,
            ping_ms: Some(50.0),
            humanizer_active: true,
            humanizer_offset_studs: 1.34,
        });

        assert!((0.216..=0.218).contains(&envelope.preferred_lead));
    }

    #[test]
    fn stationary_radius_is_bounded_and_near_body() {
        assert!((stationary_contact_radius(7.0, Some(15.0), 0.0) - 11.6).abs() < 0.000_1);
        assert_eq!(stationary_contact_radius(7.0, Some(1_000.0), 260.0), 17.0);
    }

    #[test]
    fn non_finite_inputs_remain_finite() {
        let envelope = evaluate(TimingContext {
            hard_lead: f32::NAN,
            closing_speed: f32::INFINITY,
            acceleration: f32::NEG_INFINITY,
            confidence: f32::NAN,
            ping_ms: Some(f32::NAN),
            ..context()
        });
        assert!(envelope.hard_lead.is_finite());
        assert!(envelope.preferred_lead.is_finite());
        assert!(envelope.stationary_contact_radius.is_finite());
    }
}
