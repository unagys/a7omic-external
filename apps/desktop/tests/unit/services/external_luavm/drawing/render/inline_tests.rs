use super::*;

#[test]
fn visible_square_maps_to_the_native_overlay_command() {

    let object = DrawingObjectState {
        id: 1,
        kind: DrawingKind::Square {
            size: LuaVector2 { x: 20.0, y: 30.0 },
            filled: false,
            thickness: 2.0,
            rounding: 0.0,
        },
        color: LuaColor3 { r: 1.0, g: 0.0, b: 0.0 },
        transparency: 0.5,
        visible: true,
        position: LuaVector2 { x: 4.0, y: 8.0 },
        z_index: 0,
    };
    let mut commands = Vec::new();
    push_object(&mut commands, &object);

    assert!(matches!(
        commands.as_slice(),
        [DrawCommand::Rect {
            min: Vec2 { x: 4.0, y: 8.0 },
            max: Vec2 { x: 24.0, y: 38.0 },
            color: [255, 0, 0, 128],
            thickness: 2.0,
        }]
    ));

}

#[test]
fn circle_num_sides_controls_native_polygon_tessellation() {

    let object = DrawingObjectState {
        id: 2,
        kind: DrawingKind::Circle { radius: 10.0, sides: 7, filled: true, thickness: 1.0 },
        color: LuaColor3 { r: 0.0, g: 1.0, b: 0.0 },
        transparency: 1.0,
        visible: true,
        position: LuaVector2 { x: 20.0, y: 30.0 },
        z_index: 0,
    };
    let mut commands = Vec::new();
    push_object(&mut commands, &object);

    let [DrawCommand::Polygon { points, filled: true, .. }] = commands.as_slice() else {
        panic!("circle did not map to a filled native polygon");
    };
    assert_eq!(points.len(), 7);
    assert!((points[0].x - 20.0).abs() < 0.001);
    assert!((points[0].y - 20.0).abs() < 0.001);

}

#[test]
fn completed_frames_do_not_wait_for_vm_locks_or_cross_target_generations() {

    let generation = uuid::Uuid::new_v4().to_string();
    let state = begin_drawing_state(generation.clone());
    let bounds = WindowBounds { x: 0, y: 0, width: 800, height: 600 };
    let command = DrawCommand::Line {
        start: Vec2::default(),
        end: Vec2 { x: 20.0, y: 20.0 },
        color: [255; 4],
        thickness: 1.0,
    };
    completed_frames
        .get_or_init(|| Mutex::new(std::collections::HashMap::new()))
        .lock()
        .insert(generation.clone(), Arc::from([command.clone()]));
    let (send, receive) = std::sync::mpsc::channel();
    let result = thread::scope(|scope| {

        let locked = state.lock();
        let generation = generation.clone();
        let worker = scope.spawn(move || {

            let mut frame = RenderFrame::default();
            append_external_drawings(&mut frame, &generation, bounds);
            send.send(frame).unwrap();

        });
        let result = receive.recv_timeout(Duration::from_secs(1));
        drop(locked);
        worker.join().unwrap();
        result

    });
    let mut unrelated = RenderFrame::default();
    append_external_drawings(&mut unrelated, "another target generation", bounds);
    completed_frames.get().unwrap().lock().remove(&generation);
    let frame = result.expect("presentation must not wait for a drawing-state lock");
    assert_eq!(frame.commands, vec![command]);
    assert_eq!((frame.width, frame.height), (800, 600));
    assert!(unrelated.commands.is_empty());
    assert_eq!((unrelated.width, unrelated.height), (0, 0));

}
