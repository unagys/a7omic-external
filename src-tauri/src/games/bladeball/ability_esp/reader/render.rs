use super::*;

pub(super) fn pill_style(avatar_height: f32) -> PillStyle {
    let height = (avatar_height * 0.13).clamp(24.0, 96.0);
    PillStyle {
        height,
        gap: height * 0.19,
        font_size: (height * 0.38).clamp(10.0, 36.0),
        padding: height * 0.22,
        avatar_size: height * 0.5,
        ability_size: height * 0.62,
        icon_gap: height * 0.13,
    }
}

pub(super) fn identity_text(player: &PlayerData, settings: &EspSettings) -> Option<String> {
    settings.names.then(|| player.name.clone())
}

pub(super) fn identity_width(text: &str, style: PillStyle) -> f32 {
    let content = style.avatar_size
        + style.icon_gap
        + estimated_text_width(text, style.font_size)
        + style.padding * 2.0;
    content.max(style.height * 4.0)
}

pub(super) fn ability_width(text: &str, style: PillStyle) -> f32 {
    let content = style.ability_size
        + style.icon_gap
        + estimated_text_width(text, style.font_size)
        + style.padding * 2.0;
    content.max(style.height * 2.63)
}

pub(super) fn draw_identity_pill(
    frame: &mut RenderFrame,
    player: &PlayerData,
    text: &str,
    settings: &EspSettings,
    style: PillStyle,
    left: f32,
    top: f32,
    width: f32,
) {
    draw_pill_background(&mut frame.commands, left, top, width, style.height);
    let text_width = estimated_text_width(text, style.font_size);
    let content_width = style.avatar_size + style.icon_gap + text_width;
    let content_left = left + (width - content_width) * 0.5;
    frame.commands.push(DrawCommand::AvatarCircle {
        center: Vec2 {
            x: content_left + style.avatar_size * 0.5,
            y: top + style.height * 0.5,
        },
        radius: style.avatar_size * 0.5,
        image: icon_cache::avatar_image(player.user_id),
        fallback_color: [232, 232, 234, 230],
    });
    push_pill_text(
        &mut frame.commands,
        Vec2 {
            x: content_left + style.avatar_size + style.icon_gap,
            y: top + (style.height + style.font_size) * 0.5,
        },
        text,
        parse_color(&settings.names_color),
        style.font_size,
    );
}

pub(super) fn draw_ability_pill(
    frame: &mut RenderFrame,
    ability: &str,
    settings: &EspSettings,
    style: PillStyle,
    left: f32,
    top: f32,
    width: f32,
) {
    draw_pill_background(&mut frame.commands, left, top, width, style.height);
    let text_width = estimated_text_width(ability, style.font_size);
    let content_width = style.ability_size + style.icon_gap + text_width;
    let content_left = left + (width - content_width) * 0.5;
    let icon_center = Vec2 {
        x: content_left + style.ability_size * 0.5,
        y: top + style.height * 0.5,
    };
    if let Some(image) = icon_cache::ability_image(ability) {
        frame.commands.push(DrawCommand::TextureRect {
            min: Vec2 {
                x: icon_center.x - style.ability_size * 0.5,
                y: icon_center.y - style.ability_size * 0.5,
            },
            max: Vec2 {
                x: icon_center.x + style.ability_size * 0.5,
                y: icon_center.y + style.ability_size * 0.5,
            },
            image,
        });
    } else {
        draw_sword_icon(
            &mut frame.commands,
            icon_center,
            style.ability_size,
            __PILL_WHITE,
        );
    }
    push_pill_text(
        &mut frame.commands,
        Vec2 {
            x: content_left + style.ability_size + style.icon_gap,
            y: top + (style.height + style.font_size) * 0.5,
        },
        ability,
        parse_color(&settings.ability_esp_color),
        style.font_size,
    );
}

pub(super) fn draw_pill_background(
    commands: &mut Vec<DrawCommand>,
    left: f32,
    top: f32,
    width: f32,
    height: f32,
) {
    commands.push(DrawCommand::FilledRoundedRect {
        min: Vec2 { x: left, y: top },
        max: Vec2 {
            x: left + width,
            y: top + height,
        },
        radius: height * 0.5,
        color: __PILL_BACKGROUND,
    });
}

pub(super) fn push_pill_text(
    commands: &mut Vec<DrawCommand>,
    position: Vec2,
    text: &str,
    color: [u8; 4],
    size: f32,
) {
    commands.push(DrawCommand::TextLine {
        position,
        segments: vec![TextSegment {
            text: text.to_string(),
            color,
        }],
        size,
        font: TextFont::InterMedium,
        centered: false,
    });
}

pub(super) fn draw_sword_icon(
    commands: &mut Vec<DrawCommand>,
    center: Vec2,
    size: f32,
    color: [u8; 4],
) {
    let offset = size * 0.34;
    let thickness = (size * 0.1).max(1.5);
    commands.push(DrawCommand::Line {
        start: Vec2 {
            x: center.x - offset,
            y: center.y + offset,
        },
        end: Vec2 {
            x: center.x + offset,
            y: center.y - offset,
        },
        color,
        thickness,
    });
    commands.push(DrawCommand::Line {
        start: Vec2 {
            x: center.x - size * 0.2,
            y: center.y + size * 0.08,
        },
        end: Vec2 {
            x: center.x + size * 0.08,
            y: center.y + size * 0.36,
        },
        color,
        thickness,
    });
}

pub(super) fn estimated_text_width(text: &str, font_size: f32) -> f32 {
    text.chars()
        .map(|character| match character {
            'i' | 'j' | 'l' | 'I' | '.' | ',' | ':' | ';' | '!' | '|' => 0.28,
            'f' | 'r' | 't' => 0.4,
            'm' | 'w' | 'M' | 'W' | '@' => 0.86,
            ' ' => 0.32,
            character if character.is_ascii_uppercase() => 0.66,
            _ => 0.56,
        })
        .sum::<f32>()
        * font_size
}

pub(super) fn draw_external2_labels(
    commands: &mut Vec<DrawCommand>,
    player: &PlayerData,
    position: Vec2,
    settings: &EspSettings,
) {
    let mut lines = Vec::new();
    if settings.names {
        lines.push((player.name.clone(), parse_color(&settings.names_color)));
    }
    if settings.ability_esp {
        let ability = player
            .equipped_ability
            .as_deref()
            .or(player.equipped_tool.as_deref())
            .unwrap_or("[DEAD]");
        lines.push((
            ability.to_string(),
            parse_color(&settings.ability_esp_color),
        ));
    }
    let mut y = position.y - lines.len() as f32 * 15.0 - 5.0;
    for (text, color) in lines {
        push_outlined_line(commands, Vec2 { x: position.x, y }, text, color);
        y += 15.0;
    }
}

pub(super) fn push_outlined_line(
    commands: &mut Vec<DrawCommand>,
    position: Vec2,
    text: String,
    color: [u8; 4],
) {
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        commands.push(DrawCommand::TextLine {
            position: Vec2 {
                x: position.x + x,
                y: position.y + y,
            },
            segments: vec![TextSegment {
                text: text.clone(),
                color: [0, 0, 0, 255],
            }],
            size: 15.0,
            font: TextFont::InterMedium,
            centered: true,
        });
    }
    commands.push(DrawCommand::TextLine {
        position,
        segments: vec![TextSegment { text, color }],
        size: 15.0,
        font: TextFont::InterMedium,
        centered: true,
    });
}

pub(crate) fn parse_color(value: &str) -> [u8; 4] {
    if value.len() != 7 || !value.starts_with('#') {
        return [255, 255, 255, 255];
    }

    let red = u8::from_str_radix(&value[1..3], 16);
    let green = u8::from_str_radix(&value[3..5], 16);
    let blue = u8::from_str_radix(&value[5..7], 16);
    match (red, green, blue) {
        (Ok(red), Ok(green), Ok(blue)) => [red, green, blue, 255],
        _ => [255, 255, 255, 255],
    }
}
