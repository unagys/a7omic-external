#![allow(non_upper_case_globals)]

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
    pub proximity_lead: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct TimingEnvelope {
    pub hard_lead: f32,
    pub fast_safety_lead: f32,
    pub preferred_lead: f32,
    pub acceptance_lead: f32,
    pub context_cushion: f32,
    pub humanizer_cushion: f32,
    pub humanizer_requested: f32,
    pub humanizer_clamp_reason: &'static str,
    pub pressure: f32,
    pub preferred_extra_distance: f32,
    pub stationary_contact_radius: f32,
    pub reason: TimingReason,
}

const max_acceptance_lead: f32 = 0.280;
const max_pressure_cushion: f32 = 0.030;
const humanizer_anticipation: f32 = 0.120;
const min_humanizer_anticipation: f32 = 0.040;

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
    let replication_pressure =
        smoothstep(8.0, 80.0, observation_age_ms).max(smoothstep(16.0, 100.0, replication_interval_ms));
    let mismatch_pressure = speed_mismatch(context.derived_speed, context.command_speed);
    let uncertainty_pressure = (mismatch_pressure * 0.6 + (1.0 - confidence) * 0.4).clamp(0.0, 1.0);

    let mut pressure = 0.0;
    let mut reason = TimingReason::Stable;
    select(&mut pressure, &mut reason, speed_pressure, TimingReason::Fast);
    select(&mut pressure, &mut reason, acceleration_pressure, TimingReason::Acceleration);
    select(&mut pressure, &mut reason, replication_pressure, TimingReason::Replication);
    select(&mut pressure, &mut reason, uncertainty_pressure, TimingReason::Uncertain);
    if context.clash {

        pressure = 1.0;
        reason = TimingReason::Clash;

    }
    if context.lag_ball {

        pressure = 1.0;
        reason = TimingReason::LagBall;

    }

    let requested_extra_distance = if context.humanizer_active {
        (closing_speed * humanizer_anticipation + finite(context.humanizer_offset_studs))
            .max(closing_speed * min_humanizer_anticipation)
    } else {
        0.0
    };
    let hard_lead = finite(context.hard_lead).clamp(0.0, max_acceptance_lead);
    let acceptance_lead = (max_acceptance_lead - 0.075 * smoothstep(260.0, 420.0, physical_speed)
        + 0.025 * smoothstep(500.0, 850.0, physical_speed))
    .max(hard_lead);
    let raw_cushion = requested_extra_distance / closing_speed.max(1.0);
    let fast_anticipation = if context.humanizer_active {
        speed_pressure * 0.030
    } else {
        0.0
    };
    let requested_cushion = (raw_cushion + fast_anticipation).min((acceptance_lead - hard_lead).max(0.0));
    let pressure_cushion = pressure * max_pressure_cushion;
    // pressure narrows the variation without erasing every small offset.
    let retained_cushion = raw_cushion * (1.0 - pressure * 0.5);
    let humanizer_cushion = (raw_cushion - pressure_cushion).max(retained_cushion).max(0.0) + fast_anticipation;
    let mut humanizer_cushion = humanizer_cushion
        .min(requested_cushion)
        .min((acceptance_lead - hard_lead - pressure_cushion).max(0.0));
    let humanizer_clamp_reason = if !context.humanizer_active {
        "inactive"
    } else if raw_cushion + fast_anticipation > requested_cushion + 0.000_001 {
        "acceptance_cap"
    } else if humanizer_cushion + 0.000_001 < requested_cushion {
        "pressure"
    } else {
        "none"
    };
    let fast_safety_lead = fast_safety_lead(hard_lead, physical_speed);
    let mut preferred_lead = (hard_lead + humanizer_cushion + pressure_cushion).min(acceptance_lead);
    if context.humanizer_active && physical_speed >= 300.0 && preferred_lead >= acceptance_lead - 0.000_001 {

        let offset_spread = (finite(context.humanizer_offset_studs) / physical_speed * 0.32).clamp(-0.015, 0.015);
        let proximity_spread = finite(context.proximity_lead).clamp(0.0, 0.015);
        let floor = (hard_lead + pressure_cushion).min(acceptance_lead);
        preferred_lead = (acceptance_lead - 0.015 + offset_spread + proximity_spread).clamp(floor, acceptance_lead);
        humanizer_cushion = (preferred_lead - hard_lead - pressure_cushion).max(0.0);

    }
    let context_cushion = (preferred_lead - hard_lead).max(0.0);
    let preferred_extra_distance = context_cushion * closing_speed;

    TimingEnvelope {
        hard_lead,
        fast_safety_lead,
        preferred_lead,
        acceptance_lead,
        context_cushion,
        humanizer_cushion,
        humanizer_requested: raw_cushion + fast_anticipation,
        humanizer_clamp_reason,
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeInterval {
    pub low_ms: f32,
    pub high_ms: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendWindowState {
    BeforeOpen,
    Open,
    WindowEmpty,
    DeadlineMissed,
    Invalid,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SendWindow {
    pub earliest_ms: Option<f32>,
    pub latest_ms: Option<f32>,
    pub state: SendWindowState,
}

pub fn solve_send_window(
    impact: TimeInterval,
    input_delay: TimeInterval,
    minimum_acceptance_ms: f32,
    now_ms: f32,
) -> SendWindow {

    if !interval_valid(impact)
        || !interval_valid(input_delay)
        || !minimum_acceptance_ms.is_finite()
        || minimum_acceptance_ms < 0.0
        || !now_ms.is_finite()
        || now_ms < 0.0
    {
        return SendWindow {
            earliest_ms: None,
            latest_ms: None,
            state: SendWindowState::Invalid,
        };
    }
    let earliest = (impact.high_ms - input_delay.low_ms - minimum_acceptance_ms).max(0.0);
    let latest = impact.low_ms - input_delay.high_ms;
    let state = if latest < 0.0 || now_ms > latest {
        SendWindowState::DeadlineMissed
    } else if earliest > latest {
        SendWindowState::WindowEmpty
    } else if now_ms < earliest {
        SendWindowState::BeforeOpen
    } else {
        SendWindowState::Open
    };
    SendWindow { earliest_ms: Some(earliest), latest_ms: Some(latest), state }

}

fn interval_valid(interval: TimeInterval) -> bool {

    interval.low_ms.is_finite()
        && interval.high_ms.is_finite()
        && interval.low_ms >= 0.0
        && interval.high_ms >= interval.low_ms

}

pub fn fast_safety_lead(hard_lead: f32, physical_speed: f32) -> f32 {

    let hard_lead = finite(hard_lead).clamp(0.0, max_acceptance_lead);
    let speed_pressure = smoothstep(250.0, 550.0, finite(physical_speed).max(0.0));
    if speed_pressure <= f32::EPSILON {
        return 0.0;
    }
    (hard_lead + speed_pressure * max_pressure_cushion).min(max_acceptance_lead)

}

pub fn stationary_contact_radius(geometry_radius: f32, ping_ms: Option<f32>, observation_age_ms: f32) -> f32 {

    let geometry_radius = finite(geometry_radius).max(0.0);
    let ping_ms = ping_ms.filter(|value| value.is_finite()).unwrap_or(50.0).clamp(0.0, 1_000.0);
    let observation_age_ms = finite(observation_age_ms).clamp(0.0, 260.0);
    let margin = (4.0 + ping_ms / 25.0 + observation_age_ms / 20.0).clamp(4.0, 10.0);
    geometry_radius + margin

}

fn select(pressure: &mut f32, reason: &mut TimingReason, candidate: f32, candidate_reason: TimingReason) {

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
#[path = "../../../../tests/unit/games/bladeball/auto_parry/timing/inline_tests.rs"]
mod tests;
