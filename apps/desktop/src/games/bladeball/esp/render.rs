#![allow(non_upper_case_globals)]

use crate::process::WindowBounds;
use crate::services::players::PlayerSnapshot as PlayerData;
use crate::settings::{AppSettings, CombatLogicMode, EspSettings};
/**
  __ RENDERED IN GPU __
  -- STREAMPROOF
*/
use crate::shared::frame::{DrawCommand, RenderFrame, TextFont, TextSegment};
use crate::shared::math::{Mat4, Vec2};

use crate::games::bladeball::ability_esp::draw_labels;
use crate::shared::color::parse_color;
use crate::games::bladeball::auto_parry::BallTelemetryDto;
use crate::games::esp_geometry::{point_on_screen, project_player_core};

#[allow(clippy::too_many_arguments)]
pub fn build_frame(
    players: &[PlayerData],
    game_fps: Option<f32>,
    ping_ms: Option<f32>,
    ball_telemetry: &BallTelemetryDto,
    ball_peak_speed: Option<f32>,
    matrix: Mat4,
    settings: &AppSettings,
    bounds: WindowBounds,
) -> RenderFrame {

    let mut frame = RenderFrame {
        width: bounds.width,
        height: bounds.height,
        commands: Vec::new(),
        exact_scene: None,
    };

    draw_metrics(&mut frame, game_fps, ping_ms, ball_telemetry, ball_peak_speed, settings);
    if !settings.esp.enabled {
        return frame;
    }

    let private_esp;
    let esp = if settings.application.security.streamer_mode || settings.application.security.hide_player_identity {

        private_esp = EspSettings { names: false, ..settings.esp.clone() };
        &private_esp

    } else {
        &settings.esp
    };

    for player in players {
        draw_player(&mut frame, player, matrix, bounds, settings.team_check, esp);
    }

    frame

}

fn draw_metrics(
    frame: &mut RenderFrame,
    game_fps: Option<f32>,
    ping_ms: Option<f32>,
    ball_telemetry: &BallTelemetryDto,
    ball_peak_speed: Option<f32>,
    settings: &AppSettings,
) {

    let mut y = 28.0;
    if settings.application.preferences.behavior.display_fps {

        push_metric(&mut frame.commands, Vec2 { x: 16.0, y }, format_fps(game_fps), [242, 242, 243, 255]);
        y += 21.0;

    }
    if settings.application.preferences.behavior.display_ping || ball_telemetry.ping_jumping {

        push_metric(
            &mut frame.commands,
            Vec2 { x: 16.0, y },
            if ball_telemetry.ping_jumping {
                format!(
                    "{} | PING JUMP (+{:.0} ms)",
                    format_ping(ping_ms),
                    ball_telemetry.ping_jump_delta_ms.unwrap_or_default()
                )
            } else {
                format_ping(ping_ms)
            },
            if ball_telemetry.ping_jumping {
                [255, 177, 74, 255]
            } else {
                [242, 242, 243, 255]
            },
        );
        y += 21.0;

    }
    if settings.ball_stats.targeting {

        let text = if settings.combat_logic_mode == CombatLogicMode::External2 {
            format_targeting(ball_telemetry)
        } else {

            let target = if ball_telemetry.target_state == "outbound" {
                "Outbound"
            } else if settings.application.security.streamer_mode || settings.application.security.hide_player_identity
            {
                "Hidden"
            } else {
                ball_telemetry.target.as_deref().unwrap_or("--")
            };
            format!("Ball target: {target}")

        };
        push_metric(&mut frame.commands, Vec2 { x: 16.0, y }, text, parse_color(&settings.ball_stats.targeting_color));
        y += 21.0;

    }
    if settings.ball_stats.speed {

        let value = ball_telemetry.stable_speed.or(ball_telemetry.speed);
        push_metric(
            &mut frame.commands,
            Vec2 { x: 16.0, y },
            if settings.combat_logic_mode == CombatLogicMode::External2 {
                format_source_number("Ball Speed", value, "N/A")
            } else {
                format_ball_number("Ball speed", value, " studs/s", 1)
            },
            parse_color(&settings.ball_stats.speed_color),
        );
        y += 21.0;

    }
    if settings.ball_stats.peak_speed {

        push_metric(
            &mut frame.commands,
            Vec2 { x: 16.0, y },
            if settings.combat_logic_mode == CombatLogicMode::External2 {
                format_source_number("Peak Speed", ball_peak_speed, "0")
            } else {
                format_ball_number("Ball peak", ball_peak_speed, " studs/s", 1)
            },
            parse_color(&settings.ball_stats.peak_speed_color),
        );
        y += 21.0;

    }
    if settings.ball_stats.distance {

        push_metric(
            &mut frame.commands,
            Vec2 { x: 16.0, y },
            if settings.combat_logic_mode == CombatLogicMode::External2 {
                format_source_number("Ball Distance", ball_telemetry.distance, "N/A")
            } else {
                format_ball_number("Ball distance", ball_telemetry.distance, " studs", 1)
            },
            parse_color(&settings.ball_stats.distance_color),
        );
        y += 21.0;

    }
    if settings.ball_stats.dot {

        push_metric(
            &mut frame.commands,
            Vec2 { x: 16.0, y },
            if settings.combat_logic_mode == CombatLogicMode::External2 {
                ball_telemetry
                    .approach_dot
                    .filter(|value| value.is_finite())
                    .map(|value| format!("Ball Dot: {value:.4}"))
                    .unwrap_or_else(|| "Ball Dot: N/A".to_string())
            } else {
                format_ball_number("Ball dot", ball_telemetry.approach_dot, "", 3)
            },
            parse_color(&settings.ball_stats.dot_color),
        );
        y += 21.0;

    }
    if settings.ball_stats.curve_check {
        push_metric(
            &mut frame.commands,
            Vec2 { x: 16.0, y },
            if settings.combat_logic_mode == CombatLogicMode::External2 {
                format_source_curve(ball_telemetry)
            } else {
                format_curve(ball_telemetry)
            },
            parse_color(&settings.ball_stats.curve_check_color),
        );
    }

}

fn draw_player(
    frame: &mut RenderFrame,
    player: &PlayerData,
    matrix: Mat4,
    bounds: WindowBounds,
    team_check: bool,
    settings: &EspSettings,
) {

    if team_check && player.teammate {
        return;
    }
    let Some(projection) = project_player_core(player, matrix, bounds) else {
        return;
    };
    if !point_on_screen(projection.center, bounds) {
        return;
    }

    if settings.names || settings.ability_esp {
        draw_labels(frame, player, projection.min, projection.max, settings);
    }

}

fn push_metric(commands: &mut Vec<DrawCommand>, position: Vec2, text: String, color: [u8; 4]) {

    commands.push(DrawCommand::TextLine {
        position,
        segments: vec![TextSegment { text, color }],
        size: 15.0,
        font: TextFont::Inter,
        centered: false,
    });

}

fn format_fps(value: Option<f32>) -> String {

    value
        .filter(|value| value.is_finite() && *value >= 0.0)
        .map(|value| format!("Game FPS: {:.0}", value))
        .unwrap_or_else(|| "Game FPS: --".to_string())

}

fn format_ping(value: Option<f32>) -> String {

    value
        .filter(|value| value.is_finite() && *value >= 0.0)
        .map(|value| format!("Ping: {:.0} ms", value))
        .unwrap_or_else(|| "Ping: -- ms".to_string())

}

fn format_ball_number(label: &str, value: Option<f32>, suffix: &str, digits: usize) -> String {

    value
        .filter(|value| value.is_finite())
        .map(|value| format!("{label}: {value:.digits$}{suffix}"))
        .unwrap_or_else(|| format!("{label}: --{suffix}"))

}

fn format_source_number(label: &str, value: Option<f32>, missing: &str) -> String {

    value
        .filter(|value| value.is_finite())
        .map(|value| format!("{label}: {}", value as i32))
        .unwrap_or_else(|| format!("{label}: {missing}"))

}

fn format_targeting(telemetry: &BallTelemetryDto) -> String {

    let value = if !telemetry.real_ball {
        "N/A"
    } else if telemetry.local_target {
        "Yes"
    } else if telemetry.target.as_ref().is_some_and(|name| !name.is_empty()) {
        "No"
    } else {
        "N/A"
    };
    format!("Targeting: {value}")

}

fn format_source_curve(telemetry: &BallTelemetryDto) -> String {

    let value = if telemetry.decision == "curve_hold"
        || telemetry.curve_score.is_some_and(|score| score.is_finite() && score >= 0.35)
    {
        "Yes"
    } else if telemetry.curve_score.is_some_and(f32::is_finite) {
        "No"
    } else {
        "N/A"
    };
    format!("Ball Curved: {value}")

}

fn format_curve(telemetry: &BallTelemetryDto) -> String {

    let value = if telemetry.decision == "curve_hold" {
        "away"
    } else if telemetry.curve_score.is_some_and(|score| score.is_finite() && score >= 0.35) {
        "curved"
    } else if telemetry.curve_score.is_some_and(f32::is_finite) {
        "straight"
    } else {
        "--"
    };
    format!("Ball curve: {value}")

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/esp/render_tests.rs"]
mod render_tests;
