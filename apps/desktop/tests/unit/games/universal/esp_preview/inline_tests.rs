use super::*;

fn request() -> EspPreviewFrameRequest {

    EspPreviewFrameRequest {
        width: 400,
        height: 300,
        min: Vec2 { x: 140.0, y: 60.0 },
        max: Vec2 { x: 260.0, y: 250.0 },
        state: EspPreviewState::Enemy,
        parts: vec![
            EspPreviewPartRequest {
                name: "Head".to_string(),
                position: Vec2 { x: 200.0, y: 80.0 },
                size: Vec2 { x: 30.0, y: 30.0 },
                forward: Some(Vec2 { x: 1.0, y: 0.0 }),
                up: Some(Vec2 { x: 0.0, y: -1.0 }),
            },
            EspPreviewPartRequest {
                name: "Torso".to_string(),
                position: Vec2 { x: 200.0, y: 145.0 },
                size: Vec2 { x: 70.0, y: 85.0 },
                forward: None,
                up: None,
            },
            EspPreviewPartRequest {
                name: "Left Arm".to_string(),
                position: Vec2 { x: 155.0, y: 150.0 },
                size: Vec2 { x: 20.0, y: 90.0 },
                forward: None,
                up: None,
            },
            EspPreviewPartRequest {
                name: "Right Arm".to_string(),
                position: Vec2 { x: 245.0, y: 150.0 },
                size: Vec2 { x: 20.0, y: 90.0 },
                forward: None,
                up: None,
            },
            EspPreviewPartRequest {
                name: "Left Leg".to_string(),
                position: Vec2 { x: 180.0, y: 215.0 },
                size: Vec2 { x: 28.0, y: 80.0 },
                forward: None,
                up: None,
            },
            EspPreviewPartRequest {
                name: "Right Leg".to_string(),
                position: Vec2 { x: 220.0, y: 215.0 },
                size: Vec2 { x: 28.0, y: 80.0 },
                forward: None,
                up: None,
            },
        ],
        settings: UniversalEspSettings {
            enabled: true,
            skeleton: true,
            look_direction: true,
            ..Default::default()
        },
    }

}

#[test]
fn preview_frame_comes_from_the_runtime_player_renderer() {

    let frame = build(request()).unwrap();

    assert!(
        frame
            .commands
            .iter()
            .any(|command| matches!(command, EspPreviewDrawCommandDto::Rect { .. }))
    );
    assert!(
        frame
            .commands
            .iter()
            .any(|command| matches!(command, EspPreviewDrawCommandDto::TextLine { .. }))
    );
    assert!(
        frame
            .commands
            .iter()
            .any(|command| matches!(command, EspPreviewDrawCommandDto::Line { .. }))
    );

}

#[test]
fn r6_skeleton_uses_part_ends_instead_of_the_torso_star() {

    let request = request();
    let bounds = WindowBounds {
        width: request.width,
        height: request.height,
        ..Default::default()
    };
    let player = player(&request, bounds);
    let bones = crate::shared::render::skeleton_bones(&player);

    assert_eq!(bones.len(), 15);
    assert!(!bones.iter().any(|bone| {
        bone.from_name == "Torso"
            && matches!(
                bone.to_name,
                "Left Arm" | "Right Arm" | "Left Leg" | "Right Leg"
            )
    }));
    assert!(
        bones
            .iter()
            .any(|bone| bone.from_name == "Torso Top" && bone.to_name == "Left Arm Top")
    );
    assert!(
        bones
            .iter()
            .any(|bone| bone.from_name == "Torso Bottom" && bone.to_name == "Left Leg Top")
    );

}

#[test]
fn r6_preview_skeleton_keeps_the_baked_elbow() {

    let mut request = request();

    request.parts.extend([
        EspPreviewPartRequest {
            name: "Left Arm Top".to_string(),
            position: Vec2 { x: 160.0, y: 115.0 },
            size: Vec2::default(),
            forward: None,
            up: None,
        },
        EspPreviewPartRequest {
            name: "Left Arm Elbow".to_string(),
            position: Vec2 { x: 150.0, y: 155.0 },
            size: Vec2::default(),
            forward: None,
            up: None,
        },
        EspPreviewPartRequest {
            name: "Left Arm Bottom".to_string(),
            position: Vec2 { x: 175.0, y: 205.0 },
            size: Vec2::default(),
            forward: None,
            up: None,
        },
    ]);
    let bounds = WindowBounds {
        width: request.width,
        height: request.height,
        ..Default::default()
    };
    let player = player(&request, bounds);
    let bones = crate::shared::render::skeleton_bones(&player);
    let upper = bones.iter().find(|bone| bone.from_name == "Left Arm Top").unwrap();
    let lower = bones.iter().find(|bone| bone.from_name == "Left Arm Elbow").unwrap();

    assert_eq!(upper.to_name, "Left Arm Elbow");
    assert_eq!(upper.to, player.parts["Left Arm Elbow"]);
    assert_eq!(lower.to_name, "Left Arm Bottom");
    assert_eq!(lower.to, player.parts["Left Arm Bottom"]);

}

#[test]
fn preview_look_direction_starts_at_the_front_of_the_head() {

    let mut request = request();

    request.settings.skeleton = false;
    request.settings.direction_length = 24.0;
    request.parts.push(EspPreviewPartRequest {
        name: "__PreviewLookOrigin".to_string(),
        position: Vec2 { x: 210.0, y: 80.0 },
        size: Vec2::default(),
        forward: Some(Vec2 { x: 10.0, y: 0.0 }),
        up: Some(Vec2 { x: 0.0, y: -10.0 }),
    });
    let frame = build(request).unwrap();

    assert!(frame.commands.iter().any(|command| matches!(
        command,
        EspPreviewDrawCommandDto::Line { start, end, .. }
            if (start.x - 210.0).abs() < 0.01
                && (start.y - 80.0).abs() < 0.01
                && (end.x - 234.0).abs() < 0.01
                && (end.y - 80.0).abs() < 0.01
    )));

}
