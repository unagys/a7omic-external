use super::*;

pub(super) fn paint(painter: &egui::Painter, command: &DrawCommand, avatars: &Images) {
    match command {
        DrawCommand::TextLine {
            position,
            segments,
            size,
            font,
            centered,
            outline,
        } => {
            let family = match font {
                TextFont::Inter => FontFamily::Name(__inter.into()),
                TextFont::InterMedium => FontFamily::Name(__inter_medium.into()),
                TextFont::Monospace => FontFamily::Monospace,
            };
            let font_id = FontId::new(*size, family);
            let galleys = segments
                .iter()
                .map(|segment| {
                    painter.layout_no_wrap(
                        segment.text.clone(),
                        font_id.clone(),
                        color32(segment.color),
                    )
                })
                .collect::<Vec<_>>();
            let width = galleys.iter().map(|galley| galley.size().x).sum::<f32>();
            let height = galleys
                .iter()
                .map(|galley| galley.size().y)
                .fold(0.0_f32, f32::max);
            let start = Pos2::new(
                (position.x - if *centered { width * 0.5 } else { 0.0 }).round(),
                (position.y - height).round(),
            );

            if *outline {
                let stroke_offsets = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];
                for &(offset_x, offset_y) in &stroke_offsets {
                    let mut x = start.x;
                    for (segment, galley) in segments.iter().zip(&galleys) {
                        painter.galley_with_override_text_color(
                            Pos2::new(x + offset_x, start.y + offset_y),
                            galley.clone(),
                            color32([0, 0, 0, segment.color[3]]),
                        );
                        x += galley.size().x;
                    }
                }
            }

            let mut x = start.x;
            for (segment, galley) in segments.iter().zip(galleys) {
                painter.galley(
                    Pos2::new(x, start.y),
                    galley.clone(),
                    color32(segment.color),
                );
                x += galley.size().x;
            }
        }
        DrawCommand::Line {
            start,
            end,
            color,
            thickness,
        } => {
            painter.line_segment(
                [pos(*start), pos(*end)],
                Stroke::new(*thickness, color32(*color)),
            );
        }
        DrawCommand::Rect {
            min,
            max,
            color,
            thickness,
        } => {
            painter.rect_stroke(
                Rect::from_two_pos(pos(*min), pos(*max)),
                0.0,
                Stroke::new(*thickness, color32(*color)),
                StrokeKind::Inside,
            );
        }
        DrawCommand::FilledRoundedRect {
            min,
            max,
            radius,
            color,
        } => {
            painter.rect_filled(
                Rect::from_two_pos(pos(*min), pos(*max)),
                *radius,
                color32(*color),
            );
        }
        DrawCommand::FilledMesh {
            points,
            indices,
            color,
        } => {
            let mut mesh = egui::Mesh::default();
            mesh.vertices
                .extend(points.iter().map(|point| egui::epaint::Vertex {
                    pos: pos(*point),
                    uv: egui::epaint::WHITE_UV,
                    color: color32(*color),
                }));
            mesh.indices.extend(indices.iter().copied());
            painter.add(egui::Shape::mesh(mesh));
        }
        DrawCommand::AvatarCircle {
            center,
            radius,
            alpha,
            image,
            fallback_color,
        } => {
            let texture = image
                .as_ref()
                .and_then(|image| avatars.get(&image.key))
                .map(TextureHandle::id);
            if let Some(texture) = texture {
                paint_avatar(painter, *center, *radius, texture, *alpha);
            } else {
                painter.circle_filled(pos(*center), *radius, color32(*fallback_color));
            }
        }
        DrawCommand::TextureRect {
            min,
            max,
            image,
            alpha,
            radius,
        } => {
            if let Some(texture) = avatars.get(&image.key).map(TextureHandle::id) {
                if *radius > 0.0 {
                    paint_rounded_image(painter, *min, *max, *radius, texture, *alpha);
                } else {
                    painter.image(
                        texture,
                        Rect::from_two_pos(pos(*min), pos(*max)),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        color32([255, 255, 255, *alpha]),
                    );
                }
            }
        }
        DrawCommand::Circle {
            center,
            radius,
            color,
            thickness,
        } => {
            painter.circle_stroke(
                pos(*center),
                *radius,
                Stroke::new(*thickness, color32(*color)),
            );
        }
        DrawCommand::FilledCircle {
            center,
            radius,
            color,
        } => {
            painter.circle_filled(pos(*center), *radius, color32(*color));
        }
        DrawCommand::Polygon {
            points,
            color,
            filled,
            thickness,
        } => {
            let points = points.iter().copied().map(pos).collect::<Vec<_>>();
            let stroke = Stroke::new(*thickness, color32(*color));
            if *filled {
                painter.add(egui::Shape::convex_polygon(points, color32(*color), stroke));
            } else {
                painter.add(egui::Shape::closed_line(points, stroke));
            }
        }
    }
}

fn paint_avatar(
    painter: &egui::Painter,
    center: crate::shared::shared_math::Vec2,
    radius: f32,
    texture: egui::TextureId,
    alpha: u8,
) {
    const __segments: u32 = 24;
    let mut mesh = egui::Mesh::with_texture(texture);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: pos(center),
        uv: Pos2::new(0.5, 0.5),
        color: color32([255, 255, 255, alpha]),
    });
    for index in 0..=__segments {
        let angle = index as f32 / __segments as f32 * std::f32::consts::TAU;
        let x = angle.cos();
        let y = angle.sin();
        mesh.vertices.push(egui::epaint::Vertex {
            pos: Pos2::new(center.x + x * radius, center.y + y * radius),
            uv: Pos2::new((x + 1.0) * 0.5, (y + 1.0) * 0.5),
            color: color32([255, 255, 255, alpha]),
        });
    }
    for index in 0..__segments {
        mesh.indices.extend([0, index + 1, index + 2]);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn paint_rounded_image(
    painter: &egui::Painter,
    minimum: crate::shared::shared_math::Vec2,
    maximum: crate::shared::shared_math::Vec2,
    radius: f32,
    texture: egui::TextureId,
    alpha: u8,
) {
    const __corner_segments: usize = 8;
    let width = maximum.x - minimum.x;
    let height = maximum.y - minimum.y;
    if width.abs() <= f32::EPSILON || height.abs() <= f32::EPSILON {
        return;
    }
    let radius = radius.clamp(0.0, width.abs().min(height.abs()) * 0.5);
    let center = crate::shared::shared_math::Vec2 {
        x: (minimum.x + maximum.x) * 0.5,
        y: (minimum.y + maximum.y) * 0.5,
    };
    let corners = [
        (maximum.x - radius, minimum.y + radius, -90.0_f32),
        (maximum.x - radius, maximum.y - radius, 0.0),
        (minimum.x + radius, maximum.y - radius, 90.0),
        (minimum.x + radius, minimum.y + radius, 180.0),
    ];
    let tint = color32([255, 255, 255, alpha]);
    let mut mesh = egui::Mesh::with_texture(texture);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: pos(center),
        uv: Pos2::new(0.5, 0.5),
        color: tint,
    });
    for (center_x, center_y, start_degrees) in corners {
        for step in 0..=__corner_segments {
            let angle =
                (start_degrees + 90.0 * step as f32 / __corner_segments as f32).to_radians();
            let point = Pos2::new(
                center_x + angle.cos() * radius,
                center_y + angle.sin() * radius,
            );
            mesh.vertices.push(egui::epaint::Vertex {
                pos: point,
                uv: Pos2::new(
                    (point.x - minimum.x) / width,
                    (point.y - minimum.y) / height,
                ),
                color: tint,
            });
        }
    }
    let perimeter = mesh.vertices.len() as u32 - 1;
    for index in 0..perimeter {
        mesh.indices
            .extend([0, index + 1, (index + 1) % perimeter + 1]);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn pos(value: crate::shared::shared_math::Vec2) -> Pos2 {
    Pos2::new(value.x, value.y)
}

fn color32(color: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3])
}

#[cfg(test)]
mod tests {
    use super::{paint_signature, preferred_present_mode};

    #[test]
    fn identical_draw_commands_reuse_the_prepared_frame() {
        let mut frame = crate::shared::frame::RenderFrame {
            width: 1920,
            height: 1080,
            commands: vec![crate::shared::frame::DrawCommand::Line {
                start: crate::shared::shared_math::Vec2 { x: 10.0, y: 20.0 },
                end: crate::shared::shared_math::Vec2 { x: 30.0, y: 40.0 },
                color: [255, 255, 255, 255],
                thickness: 1.0,
            }],
            exact_scene: None,
            world_scene: None,
        };
        let original = paint_signature(&frame);

        assert_eq!(paint_signature(&frame), original);

        let crate::shared::frame::DrawCommand::Line { end, .. } = &mut frame.commands[0] else {
            unreachable!();
        };
        end.x = 31.0;

        assert_ne!(paint_signature(&frame), original);
    }

    #[test]
    fn shared_straight_alpha_colors_are_premultiplied_before_painting() {
        assert_eq!(
            super::color32([255, 255, 255, 0]),
            egui::Color32::TRANSPARENT
        );
        assert_eq!(
            super::color32([47, 212, 177, 255]),
            egui::Color32::from_rgb(47, 212, 177)
        );
        let faded = super::color32([255, 255, 255, 128]);
        assert_eq!(faded.a(), 128);
        assert!(faded.r() < 255 && faded.g() < 255 && faded.b() < 255);
    }

    #[test]
    fn overlay_prefers_immediate_present_without_swapchain_backpressure() {
        let available = [
            wgpu::PresentMode::Fifo,
            wgpu::PresentMode::Immediate,
            wgpu::PresentMode::Mailbox,
        ];

        assert_eq!(
            preferred_present_mode(&available),
            wgpu::PresentMode::Immediate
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
}
