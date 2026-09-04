use serde::Serialize;

use crate::settings::{BladeBallBallStatSettings, BladeBallBallStatsSettings};
use crate::shared::frame::{DrawCommand, RenderFrame, TextFont, TextSegment};
use crate::shared::render::parse_color;
use crate::shared::shared_math::Vec2;

use super::reader::{BallGeneration, ReaderRequest};
use super::{AutoParryDecisionReceipt, publish_ball_stats};

const __TEXT_SIZE: f32 = 14.0;
const __LINE_HEIGHT: f32 = 18.0;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum BallStatsStatus {
    #[default]
    Disabled,
    Ready,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum BallStatsUnavailableCode {
    GenerationUnavailable,
    IdentityMismatch,
    MetricsInvalid,
    ObserverActive,
    SequenceMismatch,
    Suspended,
    WorkerStopped,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct BallStatsReceipt {
    pub(crate) status: BallStatsStatus,
    pub(crate) source_sequence: u64,
    pub(crate) ball: Option<usize>,
    pub(crate) targeting: Option<bool>,
    pub(crate) speed: Option<i32>,
    pub(crate) peak_speed: Option<i32>,
    pub(crate) distance: Option<i32>,
    pub(crate) dot: Option<f32>,
    pub(crate) curved: Option<bool>,
    pub(crate) unavailable: Option<BallStatsUnavailableCode>,
}

impl BallStatsReceipt {
    fn unavailable(sequence: u64, code: BallStatsUnavailableCode) -> Self {
        Self {
            status: BallStatsStatus::Unavailable,
            source_sequence: sequence,
            unavailable: Some(code),
            ..Default::default()
        }
    }
}

type BallIdentity = (usize, usize, usize, String);

#[derive(Debug, Default)]
pub(super) struct BallStatsTracker {
    pub(super) owner: u64,
    identity: Option<BallIdentity>,
    peak_speed: Option<f32>,
    last_sequence: u64,
}

impl BallStatsTracker {
    pub(super) fn with_owner(owner: u64) -> Self {

        Self {
            owner,
            identity: None,
            peak_speed: None,
            last_sequence: 0,
        }

    }

    pub(super) fn observe(
        &mut self,
        request: ReaderRequest,
        generation: Option<&BallGeneration>,
        decision: &AutoParryDecisionReceipt,
        settings: &BladeBallBallStatsSettings,
    ) -> BallStatsReceipt {
        if !settings.any_enabled() {
            self.identity = None;
            self.peak_speed = None;
            self.last_sequence = 0;
            return BallStatsReceipt {
                source_sequence: decision.sequence,
                ..Default::default()
            };
        }
        if decision.sequence == 0
            || (self.last_sequence != 0 && decision.sequence <= self.last_sequence)
        {
            return self.fail(
                decision.sequence,
                BallStatsUnavailableCode::SequenceMismatch,
            );
        }
        self.last_sequence = decision.sequence;
        let Some(generation) = generation else {
            return self.fail(
                decision.sequence,
                BallStatsUnavailableCode::GenerationUnavailable,
            );
        };
        let strict_candidates = generation
            .balls
            .iter()
            .filter(|ball| ball.real_ball && ball.target == generation.local_player)
            .count();
        if strict_candidates == 0 {
            self.clear_peak();
            return BallStatsReceipt {
                status: BallStatsStatus::Ready,
                source_sequence: decision.sequence,
                targeting: Some(false),
                ..Default::default()
            };
        }
        let Some(ball) = decision.ball else {
            return self.fail(
                decision.sequence,
                BallStatsUnavailableCode::IdentityMismatch,
            );
        };
        let selected = generation.balls.iter().find(|candidate| {
            candidate.ball == ball
                && candidate.real_ball
                && candidate.target == generation.local_player
        });
        if selected.is_none()
            || decision.real_ball != Some(true)
            || !decision.local_target
            || decision.local_player.as_deref() != Some(generation.local_player.as_str())
        {
            return self.fail(
                decision.sequence,
                BallStatsUnavailableCode::IdentityMismatch,
            );
        }
        let identity = (
            request.data_model,
            request.workspace,
            ball,
            generation.local_player.clone(),
        );
        if self.identity.as_ref() != Some(&identity) {
            self.identity = Some(identity);
            self.peak_speed = None;
        }
        let mut receipt = BallStatsReceipt {
            status: BallStatsStatus::Ready,
            source_sequence: decision.sequence,
            ball: Some(ball),
            targeting: Some(true),
            ..Default::default()
        };
        match (decision.speed, decision.distance, decision.approach_dot) {
            (None, None, None) => {}
            (Some(speed), Some(distance), Some(dot)) => {
                let Some(speed_value) = checked_nonnegative(speed) else {
                    return self.fail(decision.sequence, BallStatsUnavailableCode::MetricsInvalid);
                };
                let Some(distance_value) = checked_nonnegative(distance) else {
                    return self.fail(decision.sequence, BallStatsUnavailableCode::MetricsInvalid);
                };
                if !dot.is_finite() {
                    return self.fail(decision.sequence, BallStatsUnavailableCode::MetricsInvalid);
                }
                self.peak_speed = Some(self.peak_speed.unwrap_or(speed).max(speed));
                receipt.speed = Some(speed_value);
                receipt.peak_speed = self.peak_speed.and_then(checked_nonnegative);
                receipt.distance = Some(distance_value);
                receipt.dot = Some(dot);
                receipt.curved = Some(decision.curve_rejected);
            }
            _ => {
                return self.fail(decision.sequence, BallStatsUnavailableCode::MetricsInvalid);
            }
        }
        if !settings.peak_speed.enabled {
            self.peak_speed = None;
            receipt.peak_speed = None;
        }
        receipt
    }

    pub(super) fn unavailable(
        &mut self,
        sequence: u64,
        code: BallStatsUnavailableCode,
    ) -> BallStatsReceipt {
        self.last_sequence = sequence;
        self.clear_peak();
        BallStatsReceipt::unavailable(sequence, code)
    }

    fn fail(&mut self, sequence: u64, code: BallStatsUnavailableCode) -> BallStatsReceipt {
        self.clear_peak();
        BallStatsReceipt::unavailable(sequence, code)
    }

    fn clear_peak(&mut self) {
        self.identity = None;
        self.peak_speed = None;
    }
}

impl Drop for BallStatsTracker {
    fn drop(&mut self) {
        let receipt = BallStatsReceipt::unavailable(
            self.last_sequence,
            BallStatsUnavailableCode::WorkerStopped,
        );
        publish_ball_stats(self.owner, receipt);
    }
}

pub(super) fn draw_frame(
    frame: &mut RenderFrame,
    receipt: &BallStatsReceipt,
    settings: &BladeBallBallStatsSettings,
) {
    if !settings.any_enabled() {
        return;
    }
    let mut line = 0_u32;
    let dot = receipt
        .dot
        .filter(|value| value.is_finite())
        .map(|value| format!("{value:.4}"))
        .unwrap_or_else(|| "N/A".to_string());
    let mut draw = |label, value, setting| {
        draw_value(frame, &mut line, label, value, setting);
    };
    draw("Targeting", yes_no(receipt.targeting), &settings.targeting);
    draw("Ball Speed", number(receipt.speed), &settings.speed);
    draw(
        "Peak Speed",
        number(receipt.peak_speed),
        &settings.peak_speed,
    );
    draw(
        "Ball Distance",
        number(receipt.distance),
        &settings.distance,
    );
    draw("Ball Dot", dot, &settings.dot);
    draw("Ball Curved", yes_no(receipt.curved), &settings.curve_check);
}

fn checked_nonnegative(value: f32) -> Option<i32> {
    let value = f64::from(value);
    (value.is_finite() && value >= 0.0 && value <= f64::from(i32::MAX))
        .then(|| value.trunc() as i32)
}

fn yes_no(value: Option<bool>) -> String {
    match value {
        Some(true) => "Yes".to_string(),
        Some(false) => "No".to_string(),
        None => "N/A".to_string(),
    }
}

fn number(value: Option<i32>) -> String {
    value.map_or_else(|| "N/A".to_string(), |value| value.to_string())
}

fn draw_value(
    frame: &mut RenderFrame,
    line: &mut u32,
    label: &str,
    value: String,
    settings: &BladeBallBallStatSettings,
) {
    if !settings.enabled {
        return;
    }
    frame.commands.push(DrawCommand::TextLine {
        position: Vec2 {
            x: 12.0,
            y: 12.0 + *line as f32 * __LINE_HEIGHT,
        },
        segments: vec![TextSegment {
            text: format!("{label}: {value}"),
            color: parse_color(&settings.color),
        }],
        size: __TEXT_SIZE,
        font: TextFont::InterMedium,
        centered: false,
        outline: true,
    });
    *line += 1;
}

#[cfg(test)]
#[path = "__ball_stats_tests.rs"]
mod tests;
