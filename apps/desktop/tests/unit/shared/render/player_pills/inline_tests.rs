use super::*;

fn frame() -> RenderFrame {

    RenderFrame {
        width: 800,
        height: 600,
        commands: Vec::new(),
        exact_scene: None,
        world_scene: None,
    }

}

fn labels(text_size: Option<f32>) -> PlayerPillLabels {

    PlayerPillLabels {
        health: None,
        health_color: [255; 4],
        identity: Some("Target".to_string()),
        user_id: None,
        distance_studs: None,
        detail: None,
        text_color: [255; 4],
        text_size,
        text_outline: false,
    }

}

#[test]
fn explicit_eight_and_nine_pixel_sizes_reach_the_pill_text() {

    for expected in [8.0, 9.0] {

        let mut frame = frame();
        draw_player_pills(&mut frame, Vec2 { x: 300.0, y: 200.0 }, Vec2 { x: 360.0, y: 320.0 }, labels(Some(expected)));
        let sizes = frame.commands.iter().filter_map(|command| match command {

            DrawCommand::TextLine { size, .. } => Some(*size),
            _ => None,

        });

        assert_eq!(sizes.collect::<Vec<_>>(), vec![expected]);

    }

}

#[test]
fn adaptive_text_size_keeps_its_existing_ten_to_twelve_pixel_range() {

    assert_eq!(pill_style(100.0, None, false).font_size, 10.0);
    assert_eq!(pill_style(200.0, None, false).font_size, 12.0);

}
