use super::*;

pub(crate) fn append_external_drawings(
    frame: &mut RenderFrame,
    generation: &str,
    bounds: WindowBounds,
) {
    let mut hotkeys = Vec::new();
    let mut objects = active_drawing_states()
        .into_iter()
        .filter_map(|state| {
            let state = state.lock();
            (state.generation == generation).then(|| {
                hotkeys.extend(state.hotkeys.iter().cloned());
                state
                    .objects
                    .values()
                    .cloned()
                    .map(|object| (state.session_id, object))
                    .collect::<Vec<_>>()
            })
        })
        .flatten()
        .collect::<Vec<_>>();
    if objects.is_empty() && hotkeys.is_empty() {
        return;
    }
    if frame.width == 0 || frame.height == 0 {
        frame.width = bounds.width;
        frame.height = bounds.height;
    }
    objects.sort_by_key(|(session_id, object)| (object.z_index, *session_id, object.id));
    for (_, object) in &objects {
        push_object(&mut frame.commands, object);
    }
    let visible = (bounds.height.saturating_sub(120) / 20) as usize;
    for (index, (text, active)) in hotkeys.into_iter().take(visible).enumerate() {
        frame.commands.push(DrawCommand::TextLine {
            position: Vec2 {
                x: 24.0,
                y: 100.0 + index as f32 * 20.0,
            },
            segments: vec![TextSegment {
                text,
                color: if active {
                    [112, 216, 121, 255]
                } else {
                    [185, 185, 190, 230]
                },
            }],
            size: 13.0,
            font: TextFont::InterMedium,
            centered: false,
            outline: true,
        });
    }
}

fn push_object(commands: &mut Vec<DrawCommand>, object: &DrawingObjectState) {
    if !object.visible || object.transparency <= 0.0 {
        return;
    }
    let color = drawing_color(object.color, object.transparency);
    match &object.kind {
        DrawingKind::Square {
            size,
            filled,
            thickness,
            rounding,
        } => {
            let max = add(object.position, *size);
            if *filled {
                commands.push(DrawCommand::FilledRoundedRect {
                    min: vec2(object.position),
                    max: vec2(max),
                    radius: *rounding,
                    color,
                });
            } else if *rounding > 0.0 {
                commands.push(DrawCommand::Polygon {
                    points: rounded_rect_points(object.position, max, *rounding),
                    color,
                    filled: false,
                    thickness: *thickness,
                });
            } else {
                commands.push(DrawCommand::Rect {
                    min: vec2(object.position),
                    max: vec2(max),
                    color,
                    thickness: *thickness,
                });
            }
        }
        DrawingKind::Line {
            from,
            to,
            thickness,
        } => commands.push(DrawCommand::Line {
            start: vec2(*from),
            end: vec2(*to),
            color,
            thickness: *thickness,
        }),
        DrawingKind::Circle {
            radius,
            sides,
            filled,
            thickness,
        } => commands.push(DrawCommand::Polygon {
            points: circle_points(object.position, *radius, *sides),
            color,
            filled: *filled,
            thickness: *thickness,
        }),
        DrawingKind::Text {
            text,
            outline,
            center,
            font,
            size,
        } => commands.push(DrawCommand::TextLine {
            position: vec2(object.position),
            segments: vec![TextSegment {
                text: text.clone(),
                color,
            }],
            size: *size,
            font: match font {
                2 | 6 | 7 => TextFont::InterMedium,
                3..=5 => TextFont::Monospace,
                _ => TextFont::Inter,
            },
            centered: *center,
            outline: *outline,
        }),
        DrawingKind::Triangle {
            points,
            filled,
            thickness,
        } => commands.push(DrawCommand::Polygon {
            points: points.iter().copied().map(vec2).collect(),
            color,
            filled: *filled,
            thickness: *thickness,
        }),
        DrawingKind::Quad {
            points,
            filled,
            thickness,
        } => commands.push(DrawCommand::Polygon {
            points: points.iter().copied().map(vec2).collect(),
            color,
            filled: *filled,
            thickness: *thickness,
        }),
        DrawingKind::Image {
            size,
            rounding,
            image: Some(image),
            ..
        } => commands.push(DrawCommand::TextureRect {
            min: vec2(object.position),
            max: vec2(add(object.position, *size)),
            alpha: color[3],
            radius: *rounding,
            image: image.clone(),
        }),
        DrawingKind::Image { image: None, .. } => {}
    }
}

fn vec2(value: LuaVector2) -> Vec2 {
    Vec2 {
        x: value.x,
        y: value.y,
    }
}

fn add(left: LuaVector2, right: LuaVector2) -> LuaVector2 {
    LuaVector2 {
        x: left.x + right.x,
        y: left.y + right.y,
    }
}

fn circle_points(center: LuaVector2, radius: f32, sides: u16) -> Vec<Vec2> {
    let sides = usize::from(sides.max(3));
    let step = std::f32::consts::TAU / sides as f32;

    (0..sides)
        .map(|index| {
            let angle = -std::f32::consts::FRAC_PI_2 + index as f32 * step;

            Vec2 {
                x: center.x + angle.cos() * radius,
                y: center.y + angle.sin() * radius,
            }
        })
        .collect()
}

fn rounded_rect_points(minimum: LuaVector2, maximum: LuaVector2, radius: f32) -> Vec<Vec2> {
    const __corner_segments: usize = 8;
    let width = (maximum.x - minimum.x).abs();
    let height = (maximum.y - minimum.y).abs();
    let radius = radius.clamp(0.0, width.min(height) * 0.5);
    if radius <= f32::EPSILON {
        return vec![
            vec2(minimum),
            Vec2 {
                x: maximum.x,
                y: minimum.y,
            },
            vec2(maximum),
            Vec2 {
                x: minimum.x,
                y: maximum.y,
            },
        ];
    }
    let corners = [
        (maximum.x - radius, minimum.y + radius, -90.0_f32),
        (maximum.x - radius, maximum.y - radius, 0.0),
        (minimum.x + radius, maximum.y - radius, 90.0),
        (minimum.x + radius, minimum.y + radius, 180.0),
    ];
    let mut points = Vec::with_capacity(__corner_segments * 4 + 4);
    for (center_x, center_y, start_degrees) in corners {
        for step in 0..=__corner_segments {
            let angle =
                (start_degrees + 90.0 * step as f32 / __corner_segments as f32).to_radians();
            points.push(Vec2 {
                x: center_x + angle.cos() * radius,
                y: center_y + angle.sin() * radius,
            });
        }
    }

    points
}

fn drawing_color(color: LuaColor3, transparency: f32) -> [u8; 4] {
    [
        (color.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (transparency.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

#[cfg(test)]
mod tests {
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
            color: LuaColor3 {
                r: 1.0,
                g: 0.0,
                b: 0.0,
            },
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
            kind: DrawingKind::Circle {
                radius: 10.0,
                sides: 7,
                filled: true,
                thickness: 1.0,
            },
            color: LuaColor3 {
                r: 0.0,
                g: 1.0,
                b: 0.0,
            },
            transparency: 1.0,
            visible: true,
            position: LuaVector2 { x: 20.0, y: 30.0 },
            z_index: 0,
        };
        let mut commands = Vec::new();
        push_object(&mut commands, &object);

        let [
            DrawCommand::Polygon {
                points,
                filled: true,
                ..
            },
        ] = commands.as_slice()
        else {
            panic!("circle did not map to a filled native polygon");
        };
        assert_eq!(points.len(), 7);
        assert!((points[0].x - 20.0).abs() < 0.001);
        assert!((points[0].y - 20.0).abs() < 0.001);
    }
}
