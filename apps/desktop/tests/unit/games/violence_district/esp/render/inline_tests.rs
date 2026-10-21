use super::*;

fn matrix() -> Mat4 {

    let mut matrix = Mat4::default();
    matrix.data[0] = 0.1;
    matrix.data[5] = 0.1;
    matrix.data[10] = 1.0;
    matrix.data[15] = 1.0;
    matrix

}

fn object(position: Vec3, velocity: Vec3) -> ObjectSnapshot {

    ObjectSnapshot {
        address: 1,
        motion_address: 2,
        name: "Generator".to_string(),
        kind: ObjectKind::Generator,
        position,
        velocity,
        motion_generation: 1,
        updated_at_ms: 1,
    }

}

#[test]
fn offscreen_objects_get_an_edge_arrow() {

    let bounds = WindowBounds { width: 800, height: 600, ..Default::default() };
    let (tip, direction) = offscreen_point(Vec3 { x: 20.0, ..Default::default() }, matrix(), bounds).unwrap();
    let mut frame = RenderFrame::default();
    draw_arrow(&mut frame, tip, direction, [255; 4], true);

    assert!(tip.x > 700.0);
    assert!(matches!(
        frame.commands[0],
        DrawCommand::Polygon { filled: true, .. }
    ));

}

#[test]
fn stamped_object_velocity_draws_a_direction_arrow() {

    let bounds = WindowBounds { width: 800, height: 600, ..Default::default() };
    let settings = ViolenceDistrictObjectEspSettings { velocity_arrows: true, ..Default::default() };
    let mut frame = RenderFrame::default();
    draw_velocity_arrow(
        &mut frame,
        &object(Vec3::default(), Vec3 { x: 10.0, ..Default::default() }),
        matrix(),
        bounds,
        &settings,
    );

    assert!(matches!(frame.commands[0], DrawCommand::Line { .. }));
    assert!(matches!(
        frame.commands[1],
        DrawCommand::Polygon { filled: false, .. }
    ));

}
