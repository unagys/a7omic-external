use super::*;

#[test]
fn ability_esp_draws_only_the_ability_pill() {
    let player = PlayerData {
        equipped_ability: Some("Rapture".to_string()),
        ..Default::default()
    };
    let settings = BladeBallEspSettings {
        enabled: true,
        ability_esp: true,
        ability_esp_color: "#FF6B6B".to_string(),
    };
    let mut frame = RenderFrame {
        width: 800,
        height: 600,
        ..Default::default()
    };

    draw_label(
        &mut frame,
        &player,
        Vec2 { x: 300.0, y: 200.0 },
        Vec2 { x: 400.0, y: 500.0 },
        &settings,
    );

    assert!(
        frame
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::FilledRoundedRect { .. }))
    );
    assert!(frame.commands.iter().any(|command| {
        matches!(
            command,
            DrawCommand::TextLine { segments, .. }
                if segments.iter().any(|segment| segment.text == "Rapture"
                    && segment.color == [255, 107, 107, 255])
        )
    }));
    assert!(
        !frame
            .commands
            .iter()
            .any(|command| { matches!(command, DrawCommand::AvatarCircle { .. }) })
    );
}

#[test]
fn disabled_ability_esp_does_not_draw() {
    let player = PlayerData {
        equipped_ability: Some("Rapture".to_string()),
        ..Default::default()
    };
    let mut frame = RenderFrame {
        width: 800,
        height: 600,
        ..Default::default()
    };

    draw_frame(
        &mut frame,
        &[player],
        PlayerRosterStatus::Ready,
        Mat4::default(),
        WindowBounds {
            width: 800,
            height: 600,
            ..Default::default()
        },
        &BladeBallEspSettings::default(),
    );

    assert!(frame.commands.is_empty());
}
