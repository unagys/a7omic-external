#![allow(non_upper_case_globals)]

use crate::process::WindowBounds;
use crate::services::players::PlayerSnapshot as PlayerData;
use crate::settings::{AppSettings, CombatLogicMode};
/**
  __ RENDERED IN GPU __
  -- STREAMPROOF
*/
use crate::shared::frame::{DrawCommand, RenderFrame, TextFont, TextSegment};
use crate::shared::math::{Mat4, Vec2};

use crate::games::bladeball::ability_esp::{draw_labels, parse_color};
use crate::games::bladeball::auto_parry::BallTelemetryDto;
use crate::games::esp_geometry::{point_on_screen, project_player_core};

#[allow(clippy::too_many_arguments)]
pub fn build_frame(
    players: &[PlayerData],
    render_fps: Option<f32>,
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
    draw_metrics(
        &mut frame,
        render_fps,
        ping_ms,
        ball_telemetry,
        ball_peak_speed,
        settings,
    );
    if !settings.esp.enabled {
        return frame;
    }
    for player in players {
        draw_player(&mut frame, player, matrix, bounds, settings);
    }
    frame
}

fn draw_metrics(
    frame: &mut RenderFrame,
    render_fps: Option<f32>,
    ping_ms: Option<f32>,
    ball_telemetry: &BallTelemetryDto,
    ball_peak_speed: Option<f32>,
    settings: &AppSettings,
) {
    let mut y = 28.0;
    if settings.application.preferences.behavior.display_fps {
        push_metric(
            &mut frame.commands,
            Vec2 { x: 16.0, y },
            format_fps(render_fps),
            [242, 242, 243, 255],
        );
        y += 21.0;
    }
    if settings.application.preferences.behavior.display_ping {
        push_metric(
            &mut frame.commands,
            Vec2 { x: 16.0, y },
            format_ping(ping_ms),
            [242, 242, 243, 255],
        );
        y += 21.0;
    }
    if settings.ball_stats.targeting {
        let text = if settings.combat_logic_mode == CombatLogicMode::External2 {
            format!(
                "Targeting: {}",
                if ball_telemetry.local_target {
                    "Yes"
                } else {
                    "No"
                }
            )
        } else {
            let target = if ball_telemetry.target_state == "outbound" {
                "Outbound"
            } else {
                ball_telemetry.target.as_deref().unwrap_or("--")
            };
            format!("Ball target: {target}")
        };
        push_metric(
            &mut frame.commands,
            Vec2 { x: 16.0, y },
            text,
            parse_color(&settings.ball_stats.targeting_color),
        );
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
    settings: &AppSettings,
) {
    if settings.team_check && player.teammate {
        return;
    }
    let Some(projection) = project_player_core(player, matrix, bounds) else {
        return;
    };
    if !point_on_screen(projection.center, bounds) {
        return;
    }

    if settings.esp.names || settings.esp.ability_esp {
        draw_labels(frame, player, projection.min, projection.max, &settings.esp);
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
        .filter(|value| value.is_finite() && *value >= 1.0)
        .map(|value| format!("FPS: {:.0}", value))
        .unwrap_or_else(|| "FPS: --".to_string())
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

fn format_source_curve(telemetry: &BallTelemetryDto) -> String {
    let value = if telemetry.decision == "curve_hold"
        || telemetry
            .curve_score
            .is_some_and(|score| score.is_finite() && score >= 0.35)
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
    } else if telemetry
        .curve_score
        .is_some_and(|score| score.is_finite() && score >= 0.35)
    {
        "curved"
    } else if telemetry.curve_score.is_some_and(f32::is_finite) {
        "straight"
    } else {
        "--"
    };
    format!("Ball curve: {value}")
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{
        build_frame, format_ball_number, format_curve, format_fps, format_ping,
        format_source_curve, format_source_number,
    };
    use crate::games::bladeball::auto_parry::BallTelemetryDto;
    use crate::process::WindowBounds;
    use crate::services::players::PlayerSnapshot;
    use crate::settings::AppSettings;
    use crate::shared::frame::DrawCommand;
    use crate::shared::math::{Mat4, Vec3};

    #[test]
    fn formats_runtime_metrics() {
        assert_eq!(format_fps(Some(59.6)), "FPS: 60");
        assert_eq!(format_ping(Some(42.4)), "Ping: 42 ms");
        assert_eq!(format_fps(None), "FPS: --");
        assert_eq!(format_fps(Some(0.2)), "FPS: --");
        assert_eq!(format_ping(None), "Ping: -- ms");
        assert_eq!(
            format_ball_number("Ball speed", Some(124.25), " studs/s", 1),
            "Ball speed: 124.2 studs/s"
        );
        assert_eq!(format_ball_number("Ball dot", None, "", 3), "Ball dot: --");
        assert_eq!(format_curve(&BallTelemetryDto::default()), "Ball curve: --");
        assert_eq!(
            format_curve(&BallTelemetryDto {
                curve_score: Some(0.5),
                ..Default::default()
            }),
            "Ball curve: curved"
        );
    }

    #[test]
    fn formats_external2_ball_stats_exactly() {
        assert_eq!(
            format_source_number("Ball Speed", Some(124.9), "N/A"),
            "Ball Speed: 124"
        );
        assert_eq!(
            format_source_number("Ball Distance", None, "N/A"),
            "Ball Distance: N/A"
        );
        assert_eq!(
            format_source_curve(&BallTelemetryDto {
                decision: "curve_hold".to_string(),
                ..Default::default()
            }),
            "Ball Curved: Yes"
        );
        assert_eq!(
            format_source_curve(&BallTelemetryDto {
                curve_score: Some(0.2),
                ..Default::default()
            }),
            "Ball Curved: No"
        );
        assert_eq!(
            format_source_curve(&BallTelemetryDto::default()),
            "Ball Curved: N/A"
        );
    }

    #[test]
    fn bladeball_uses_the_shared_universal_projection_contract() {
        let source = include_str!("render.rs");

        assert!(source.contains("project_player_core(player, matrix, bounds)"));
    }

    #[test]
    fn bladeball_labels_follow_the_live_head_instead_of_stale_avatar_parts() {
        let mut matrix = Mat4::default();
        matrix.data[0] = 0.1;
        matrix.data[5] = 0.1;
        matrix.data[15] = 1.0;
        let player = PlayerSnapshot {
            name: "Blue_Khezu".to_string(),
            equipped_ability: Some("Rapture".to_string()),
            parts: HashMap::from([
                (
                    "Head".to_string(),
                    Vec3 {
                        x: 0.0,
                        y: 2.0,
                        z: 0.0,
                    },
                ),
                (
                    "HumanoidRootPart".to_string(),
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                    },
                ),
                (
                    "@mesh_stale".to_string(),
                    Vec3 {
                        x: 20.0,
                        y: 100.0,
                        z: 0.0,
                    },
                ),
            ]),
            ..Default::default()
        };
        let mut settings = AppSettings::default();
        settings.esp.enabled = true;
        settings.esp.names = true;
        settings.esp.ability_esp = true;

        let frame = build_frame(
            &[player],
            None,
            None,
            &BallTelemetryDto::default(),
            None,
            matrix,
            &settings,
            WindowBounds {
                x: 0,
                y: 0,
                width: 1_000,
                height: 1_000,
            },
        );
        let pill_top = frame.commands.iter().find_map(|command| match command {
            DrawCommand::FilledRoundedRect { min, color, .. } if *color == [17, 17, 17, 246] => {
                Some(min.y)
            }
            _ => None,
        });

        assert!(pill_top.is_some_and(|top| top > 200.0));
    }
}
