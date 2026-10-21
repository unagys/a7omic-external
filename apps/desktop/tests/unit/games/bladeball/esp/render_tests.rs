use super::*;

#[test]
fn privacy_masks_the_legacy_ball_target() {

    let mut settings = AppSettings::default();
    settings.ball_stats.targeting = true;
    let ball = BallTelemetryDto {
        target: Some("PrivateTarget".to_string()),
        ..Default::default()
    };
    for hidden in [false, true] {

        settings.application.security.hide_player_identity = hidden;
        let mut frame = RenderFrame::default();
        draw_metrics(&mut frame, None, None, &ball, None, &settings);
        let text = frame
            .commands
            .iter()
            .filter_map(|command| match command {

                DrawCommand::TextLine { segments, .. } => Some(
                    segments
                        .iter()
                        .map(|segment| segment.text.as_str())
                        .collect::<String>(),
                ),
                _ => None,

            })
            .collect::<String>();
        if settings.combat_logic_mode != CombatLogicMode::External2 {
            assert_eq!(text.contains("PrivateTarget"), !hidden);
        }

    }

}

#[test]
fn missing_target_observations_are_not_negative_target_evidence() {

    assert_eq!(
        format_targeting(&BallTelemetryDto::default()),
        "Targeting: N/A"
    );
    let mut ball = BallTelemetryDto { real_ball: true, ..Default::default() };
    assert_eq!(format_targeting(&ball), "Targeting: N/A");
    ball.target = Some("fixture".to_string());
    assert_eq!(format_targeting(&ball), "Targeting: No");
    ball.local_target = true;
    assert_eq!(format_targeting(&ball), "Targeting: Yes");

}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{
        build_frame, format_ball_number, format_curve, format_fps, format_ping, format_source_curve,
        format_source_number,
    };
    use crate::games::bladeball::auto_parry::BallTelemetryDto;
    use crate::process::WindowBounds;
    use crate::services::players::PlayerSnapshot;
    use crate::settings::{AppSettings, EspLayout};
    use crate::shared::frame::DrawCommand;
    use crate::shared::math::{Mat4, Vec3};

    #[test]
    fn formats_runtime_metrics() {

        assert_eq!(format_fps(Some(59.6)), "Game FPS: 60");
        assert_eq!(format_ping(Some(42.4)), "Ping: 42 ms");
        assert_eq!(format_fps(None), "Game FPS: --");
        assert_eq!(format_fps(Some(0.2)), "Game FPS: 0");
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

        let source = include_str!("../../../../../src/games/bladeball/esp/render.rs");

        assert!(source.contains("project_player_core(player, matrix, bounds)"));

    }

    #[test]
    fn bladeball_labels_follow_the_live_head_instead_of_stale_avatar_parts() {

        let mut matrix = Mat4::default();
        matrix.data[0] = 0.1;
        matrix.data[5] = 0.1;
        matrix.data[15] = 1.0;
        let mut player = PlayerSnapshot {
            name: "Blue_Khezu".to_string(),
            equipped_ability: Some("Rapture".to_string()),
            parts: HashMap::from([
                ("Head".to_string(), Vec3 { x: 0.0, y: 2.0, z: 0.0 }),
                ("HumanoidRootPart".to_string(), Vec3 { x: 0.0, y: 0.0, z: 0.0 }),
                ("@mesh_stale".to_string(), Vec3 { x: 20.0, y: 100.0, z: 0.0 }),
            ]),
            ..Default::default()
        };
        let mut settings = AppSettings::default();
        settings.esp.enabled = true;
        settings.esp.names = true;
        settings.esp.ability_esp = true;
        settings.esp.layout = EspLayout::Combined;

        for (head_y, name_y) in [(2.0, 346.0), (3.0, 296.0)] {

            player.parts.insert("Head".to_string(), Vec3 { x: 0.0, y: head_y, z: 0.0 });
            let frame = build_frame(
                std::slice::from_ref(&player),
                None,
                None,
                &BallTelemetryDto::default(),
                None,
                matrix,
                &settings,
                WindowBounds { x: 0, y: 0, width: 1_000, height: 1_000 },
            );
            let labels = frame
                .commands
                .iter()
                .filter_map(|command| match command {

                    DrawCommand::TextLine { position, segments, size, centered, .. }
                        if segments.len() == 1 && matches!(segments[0].text.as_str(), "Blue_Khezu" | "Rapture") =>
                    {

                        assert_eq!(*size, 13.0);
                        assert!(*centered);
                        Some((segments[0].text.as_str(), *position))

                    }
                    _ => None,

                })
                .collect::<Vec<_>>();
            assert_eq!(labels.len(), 2);
            for ((text, position), (expected, y)) in
                labels.iter().zip([("Blue_Khezu", name_y), ("Rapture", name_y + 16.0)])
            {

                assert_eq!(*text, expected);
                assert!((position.x - 500.0).abs() < 0.01, "{position:?}");
                assert!((position.y - y).abs() < 0.01, "{position:?}");

            }

        }

    }
}
