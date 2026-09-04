use crate::shared::shared_math::Vec3;

use super::super::reader::BallSnapshot;
use super::*;

const __REQUEST: ReaderRequest = ReaderRequest {
    data_model: 1,
    workspace: 2,
};

fn enabled_settings() -> BladeBallBallStatsSettings {

    let mut settings = BladeBallBallStatsSettings::default();
    settings.targeting.enabled = true;
    settings.speed.enabled = true;
    settings.peak_speed.enabled = true;
    settings.distance.enabled = true;
    settings.dot.enabled = true;
    settings.curve_check.enabled = true;
    settings

}

fn generation(ball: usize) -> BallGeneration {

    BallGeneration {
        balls: vec![BallSnapshot {
            ball,
            real_ball: true,
            target: "local".to_string(),
            ball_position: Vec3::default(),
            ball_velocity: Vec3::default(),
            ..Default::default()
        }],
        local_player: "local".to_string(),
        ..Default::default()
    }

}

fn decision(sequence: u64, ball: usize, speed: f32) -> AutoParryDecisionReceipt {

    AutoParryDecisionReceipt {
        sequence,
        ball: Some(ball),
        real_ball: Some(true),
        local_player: Some("local".to_string()),
        local_target: true,
        speed: Some(speed),
        distance: Some(47.9),
        approach_dot: Some(-0.12345),
        curve_rejected: true,
        ..Default::default()
    }

}

fn observe(
    tracker: &mut BallStatsTracker,
    generation: Option<&BallGeneration>,
    sequence: u64,
    speed: f32,
    settings: &BladeBallBallStatsSettings,
) -> BallStatsReceipt {

    tracker.observe(
        __REQUEST,
        generation,
        &decision(sequence, 3, speed),
        settings,
    )

}

#[test]
fn publishes_strict_values_and_tracks_peak_for_one_identity() {

    let generation = generation(3);
    let settings = enabled_settings();
    let mut tracker = BallStatsTracker::default();

    let _ = observe(&mut tracker, Some(&generation), 1, 30.9, &settings);
    let second = observe(&mut tracker, Some(&generation), 2, 20.8, &settings);
    let mut frame = RenderFrame::default();
    draw_frame(&mut frame, &second, &settings);

    assert_eq!((second.speed, second.peak_speed), (Some(20), Some(30)));
    assert_eq!(
        (second.distance, second.targeting, second.curved),
        (Some(47), Some(true), Some(true))
    );
    let DrawCommand::TextLine { segments, .. } = &frame.commands[4] else {
        panic!("Ball Dot did not render as text");
    };
    assert_eq!(segments[0].text, "Ball Dot: -0.1235");

}

#[test]
fn unavailable_identity_and_disabled_settings_clear_peak() {

    let generation = generation(3);
    let settings = enabled_settings();
    let mut tracker = BallStatsTracker::default();
    let _ = observe(&mut tracker, Some(&generation), 1, 30.0, &settings);

    let unavailable = observe(&mut tracker, None, 2, 40.0, &settings);
    let off = BladeBallBallStatsSettings::default();
    let disabled = observe(&mut tracker, Some(&generation), 3, 40.0, &off);
    let restarted = observe(&mut tracker, Some(&generation), 4, 10.0, &settings);

    assert_eq!(unavailable.status, BallStatsStatus::Unavailable);
    assert_eq!(disabled.status, BallStatsStatus::Disabled);
    assert_eq!(restarted.peak_speed, Some(10));

}
