use super::*;

#[test]
fn privacy_removes_identity_and_avatar_but_keeps_health() {

    let player = PlayerData {
        name: "PrivateUser".to_string(),
        display_name: "Private Display".to_string(),
        health: 80.0,
        ..Default::default()
    };
    let settings = UniversalEspSettings {
        name: true,
        display_name: true,
        health_text: true,
        ..Default::default()
    };
    for hidden in [false, true] {

        let mut frame = RenderFrame { width: 800, height: 600, ..Default::default() };
        draw_labels(&mut frame, &player, Vec2 { x: 350.0, y: 250.0 }, Vec2 { x: 450.0, y: 450.0 }, &settings, hidden);
        let texts = frame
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
            .collect::<Vec<_>>();
        assert_eq!(texts.iter().any(|text| text.contains("Private")), !hidden);
        assert!(texts.iter().any(|text| text == "80"));
        assert_eq!(
            frame
                .commands
                .iter()
                .any(|command| matches!(command, DrawCommand::AvatarCircle { .. })),
            !hidden
        );

    }

}
