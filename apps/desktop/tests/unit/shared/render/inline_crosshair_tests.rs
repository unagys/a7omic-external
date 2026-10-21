use super::*;

#[test]
fn center_dot_uses_its_own_color() {

    let mut frame = crate::shared::frame::RenderFrame::default();
    let settings = crate::settings::UniversalCrosshairSettings {
        enabled: true,
        dot: true,
        dot_color: "#12ABEF".to_string(),
        dot_color_enabled: true,
        lines: false,
        ..Default::default()
    };

    draw_crosshair(&mut frame, WindowBounds { width: 100, height: 100, ..Default::default() }, &settings);

    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::FilledCircle { color, .. } if *color == [0x12, 0xAB, 0xEF, 255]
    )));

}
