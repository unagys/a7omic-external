use super::*;

#[test]
fn oversized_arrow_distance_stays_inside_a_small_viewport() {

    let mut commands = Vec::new();
    let bounds = WindowBounds { width: 50, height: 50, ..Default::default() };

    draw_offscreen_indicator(
        &mut commands,
        &PlayerData::default(),
        Vec2 { x: 500.0, y: 25.0 },
        bounds,
        [255; 4],
        &UniversalEspSettings {
            arrow_size: 32.0,
            arrow_distance: 120.0,
            distance: false,
            ..Default::default()
        },
    );

    assert!(commands.iter().all(|command| match command {
        DrawCommand::Line { start, end, .. } => [start, end].iter().all(|point| {
            point.x >= 0.0
                && point.x <= bounds.width as f32
                && point.y >= 0.0
                && point.y <= bounds.height as f32
        }),
        _ => true,
    }));

}
