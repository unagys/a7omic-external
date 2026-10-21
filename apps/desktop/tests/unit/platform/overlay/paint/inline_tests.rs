use super::preferred_present_mode;

#[test]
fn overlay_prefers_mailbox_present_when_available() {

    let available = [
        wgpu::PresentMode::Fifo,
        wgpu::PresentMode::Immediate,
        wgpu::PresentMode::Mailbox,
    ];

    assert_eq!(
        preferred_present_mode(&available),
        wgpu::PresentMode::Mailbox
    );

}

#[test]
fn overlay_uses_immediate_when_mailbox_is_unavailable() {

    let available = [wgpu::PresentMode::Fifo, wgpu::PresentMode::Immediate];

    assert_eq!(
        preferred_present_mode(&available),
        wgpu::PresentMode::Immediate
    );

}

#[test]
fn styled_text_preserves_optional_outline_and_monospace() {

    use super::*;

    let context = Context::default();
    for (outline, expected_shapes) in [(None, 5), (Some(false), 1), (Some(true), 5)] {

        let segments = vec![crate::shared::frame::TextSegment { text: "executor".to_string(), color: [255; 4] }];
        let position = crate::shared::math::Vec2 { x: 20.0, y: 40.0 };
        let command = match outline {

            None => DrawCommand::TextLine {
                position,
                segments,
                size: 14.0,
                font: TextFont::Monospace,
                centered: false,
            },
            Some(outline) => DrawCommand::StyledTextLine {
                position,
                segments,
                size: 14.0,
                font: TextFont::Monospace,
                centered: false,
                outline,
            },

        };
        let output = context.run(RawInput::default(), |context| {
            paint(&context.layer_painter(egui::LayerId::background()), &command, &HashMap::new());
        });
        assert_eq!(output.shapes.len(), expected_shapes);
        assert!(output.shapes.iter().all(|shape| matches!(&shape.shape, egui::Shape::Text(text)
            if text.galley.job.sections[0].format.font_id.family == FontFamily::Monospace)));

    }

}

#[test]
fn styled_images_keep_alpha_and_rounding_without_changing_plain_images() {

    use super::*;

    let context = Context::default();
    let image = crate::shared::frame::AvatarImage { key: 1, width: 1, height: 1, pixels: Arc::from([255; 4]) };
    let texture = context.load_texture(
        "executor test",
        egui::ColorImage::from_rgba_unmultiplied([1, 1], &[255; 4]),
        TextureOptions::LINEAR,
    );
    let texture_id = texture.id();
    let avatars = HashMap::from([(image.key, texture)]);
    let min = crate::shared::math::Vec2::default();
    let max = crate::shared::math::Vec2 { x: 40.0, y: 40.0 };
    let styled = DrawCommand::StyledTextureRect { min, max, image: image.clone(), alpha: 128, radius: 8.0 };
    let plain = DrawCommand::TextureRect { min, max, image };
    let output = context.run(RawInput::default(), |context| {

        let painter = context.layer_painter(egui::LayerId::background());
        paint(&painter, &styled, &avatars);
        paint(&painter, &plain, &avatars);

    });
    let [styled, plain] = output.shapes.as_slice() else {
        panic!("both image variants must paint");
    };
    assert!(matches!(&styled.shape, egui::Shape::Rect(rect)
        if rect.fill.a() == 128 && rect.corner_radius == egui::CornerRadius::same(8) && rect.fill_texture_id() == texture_id));
    assert!(matches!(&plain.shape, egui::Shape::Mesh(mesh)
        if mesh.texture_id == texture_id && mesh.vertices.iter().all(|vertex| vertex.color == Color32::WHITE)));

}
