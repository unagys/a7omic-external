use super::*;
use crate::shared::color::parse_color;

pub(super) fn draw_text_labels(
    frame: &mut RenderFrame,
    player: &PlayerData,
    min: Vec2,
    max: Vec2,
    settings: &EspSettings,
) {

    const label_size: f32 = 13.0;
    const line_height: f32 = 16.0;
    const padding: f32 = 4.0;

    let ability = player.equipped_ability.as_deref().map(str::trim).filter(|text| !text.is_empty());
    let lines = [
        settings.names.then(|| (player.name.as_str(), parse_color(&settings.names_color))),
        ability
            .filter(|_| settings.ability_esp)
            .map(|text| (text, parse_color(&settings.ability_esp_color))),
    ];
    let line_count = lines.iter().flatten().count();
    if line_count == 0 {
        return;
    }

    let half_width = lines
        .iter()
        .flatten()
        .map(|(text, _)| estimated_text_width(text, label_size) * 0.5)
        .fold(0.0_f32, f32::max);
    let minimum_x = half_width + padding;
    let maximum_x = (frame.width as f32 - minimum_x).max(minimum_x);
    let x = ((min.x + max.x) * 0.5).clamp(minimum_x, maximum_x);
    let mut y = (min.y - 6.0 - line_height * line_count.saturating_sub(1) as f32).max(label_size + padding);
    for (text, color) in lines.into_iter().flatten() {

        frame.commands.push(DrawCommand::TextLine {
            position: Vec2 { x, y },
            segments: vec![TextSegment {
                text: text.to_string(),
                color,
            }],
            size: label_size,
            font: TextFont::Inter,
            centered: true,
        });
        y += line_height;

    }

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

    let lines = [
        settings.names.then(|| (player.name.as_str(), parse_color(&settings.names_color))),
        settings.ability_esp.then(|| {

            let ability = player.equipped_ability.as_deref().or(player.equipped_tool.as_deref()).unwrap_or("[DEAD]");
            (ability, parse_color(&settings.ability_esp_color))

        }),
    ];
    let mut y = position.y - lines.iter().flatten().count() as f32 * 15.0 - 5.0;
    for (text, color) in lines.into_iter().flatten() {

        push_outlined_line(commands, Vec2 { x: position.x, y }, text.to_string(), color);
        y += 15.0;

    }

}

pub(super) fn push_outlined_line(commands: &mut Vec<DrawCommand>, position: Vec2, text: String, color: [u8; 4]) {

    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        commands.push(DrawCommand::TextLine {
            position: Vec2 { x: position.x + x, y: position.y + y },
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
