use crate::shared::avatar_cache;
use crate::shared::frame::{AvatarImage, DrawCommand, RenderFrame};
use crate::shared::shared_math::Vec2;

use super::{icons, push_text_with_outline, with_alpha};

const __pill_background: [u8; 4] = [8, 9, 10, 232];
const __stud_meters: f32 = 0.28;

#[derive(Clone, Copy)]
struct PillStyle {
    height: f32,
    gap: f32,
    font_size: f32,
    padding: f32,
    icon_size: f32,
    icon_gap: f32,
    text_outline: bool,
}

#[derive(Clone)]
enum PillIcon {
    Health,
    Player(Option<AvatarImage>),
    Distance,
    Detail,
}

struct Pill {
    icon: PillIcon,
    text: String,
    icon_color: [u8; 4],
    text_color: [u8; 4],
}

pub(crate) struct PlayerPillLabels {
    pub(crate) health: Option<f32>,
    pub(crate) health_color: [u8; 4],
    pub(crate) identity: Option<String>,
    pub(crate) user_id: Option<u64>,
    pub(crate) distance_studs: Option<f32>,
    pub(crate) detail: Option<String>,
    pub(crate) text_color: [u8; 4],
    pub(crate) text_size: Option<f32>,
    pub(crate) text_outline: bool,
}

pub(crate) fn draw_player_pills(
    frame: &mut RenderFrame,
    min: Vec2,
    max: Vec2,
    labels: PlayerPillLabels,
) {
    let avatar_height = max.y - min.y;
    let style = pill_style(avatar_height, labels.text_size, labels.text_outline);
    let mut pills = Vec::with_capacity(3);

    if let Some(health) = labels.health {
        pills.push(Pill {
            icon: PillIcon::Health,
            text: format!("{:.0}", health.max(0.0)),
            icon_color: labels.health_color,
            text_color: labels.text_color,
        });
    }
    if let Some(identity) = labels.identity {
        pills.push(Pill {
            icon: PillIcon::Player(avatar_cache::image(labels.user_id)),
            text: identity,
            icon_color: labels.text_color,
            text_color: labels.text_color,
        });
    }
    if let Some(distance) = labels.distance_studs {
        pills.push(Pill {
            icon: PillIcon::Distance,
            text: format!("{:.0}m", distance * __stud_meters),
            icon_color: labels.text_color,
            text_color: labels.text_color,
        });
    }

    let avatar_gap = (avatar_height * 0.12).clamp(8.0, 18.0);
    draw_pill_row(
        frame,
        &pills,
        style,
        (min.x + max.x) * 0.5,
        min.y - avatar_gap,
    );

    if let Some(detail) = labels.detail {
        draw_pill_row(
            frame,
            &[Pill {
                icon: PillIcon::Detail,
                text: detail,
                icon_color: labels.text_color,
                text_color: labels.text_color,
            }],
            style,
            (min.x + max.x) * 0.5,
            max.y + style.height + avatar_gap,
        );
    }
}

fn pill_style(avatar_height: f32, text_size: Option<f32>, text_outline: bool) -> PillStyle {
    let text_size = text_size
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(8.0, 24.0));
    let height = text_size.map_or_else(
        || (avatar_height * 0.13).clamp(18.0, 24.0),
        |size| (size / 0.56).max(18.0),
    );
    PillStyle {
        height,
        gap: (height * 0.22).clamp(4.0, 5.0),
        font_size: text_size.unwrap_or_else(|| (height * 0.56).clamp(10.0, 12.0).round()),
        padding: height * 0.34,
        icon_size: height * 0.56,
        icon_gap: height * 0.2,
        text_outline,
    }
}

fn draw_pill_row(
    frame: &mut RenderFrame,
    pills: &[Pill],
    style: PillStyle,
    center_x: f32,
    bottom: f32,
) {
    if pills.is_empty() {
        return;
    }

    let widths = pills
        .iter()
        .map(|pill| pill_width(pill, style))
        .collect::<Vec<_>>();
    let gaps = style.gap * pills.len().saturating_sub(1) as f32;
    let total_width = widths.iter().sum::<f32>() + gaps;
    let viewport_padding = 4.0;
    let maximum_left = (frame.width as f32 - total_width - viewport_padding).max(viewport_padding);
    let mut left = (center_x - total_width * 0.5).clamp(viewport_padding, maximum_left);
    let top = (bottom - style.height).max(viewport_padding);

    for (pill, width) in pills.iter().zip(widths) {
        draw_pill(frame, pill, style, left, top, width);
        left += width + style.gap;
    }
}

fn draw_pill(
    frame: &mut RenderFrame,
    pill: &Pill,
    style: PillStyle,
    left: f32,
    top: f32,
    width: f32,
) {
    let right = left + width;
    let center_y = top + style.height * 0.5;
    let icon_center = Vec2 {
        x: left + style.padding + style.icon_size * 0.5,
        y: center_y,
    };
    let text_left = left + style.padding + style.icon_size + style.icon_gap;
    let text_right = right - style.padding;

    frame.commands.push(DrawCommand::FilledRoundedRect {
        min: Vec2 { x: left, y: top },
        max: Vec2 {
            x: right,
            y: top + style.height,
        },
        radius: style.height * 0.5,
        color: __pill_background,
    });
    draw_pill_icon(
        &mut frame.commands,
        &pill.icon,
        icon_center,
        style.icon_size,
        pill.icon_color,
    );
    push_text_with_outline(
        &mut frame.commands,
        Vec2 {
            x: (text_left + text_right) * 0.5,
            y: top + (style.height + style.font_size) * 0.5,
        },
        pill.text.clone(),
        pill.text_color,
        true,
        style.font_size,
        style.text_outline,
    );
}

fn draw_pill_icon(
    commands: &mut Vec<DrawCommand>,
    icon: &PillIcon,
    center: Vec2,
    size: f32,
    color: [u8; 4],
) {
    match icon {
        PillIcon::Health => draw_heart(commands, center, size, color),
        PillIcon::Player(image) => commands.push(DrawCommand::AvatarCircle {
            center,
            radius: size * 0.5,
            alpha: 255,
            image: image.clone(),
            fallback_color: with_alpha(color, 180),
        }),
        PillIcon::Distance => draw_distance_icon(commands, center, size, color),
        PillIcon::Detail => draw_detail_icon(commands, center, size, color),
    }
}

fn draw_heart(commands: &mut Vec<DrawCommand>, center: Vec2, size: f32, color: [u8; 4]) {
    let icon = icons::heart(center, size);
    commands.push(DrawCommand::FilledMesh {
        points: icon.points,
        indices: icon.indices,
        color,
    });
}

fn draw_distance_icon(commands: &mut Vec<DrawCommand>, center: Vec2, size: f32, color: [u8; 4]) {
    let icon = icons::compass_pointer(center, size);
    commands.push(DrawCommand::FilledMesh {
        points: icon.points,
        indices: icon.indices,
        color,
    });
}

fn draw_detail_icon(commands: &mut Vec<DrawCommand>, center: Vec2, size: f32, color: [u8; 4]) {
    let offset = size * 0.37;
    let thickness = (size * 0.15).max(1.4);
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
            x: center.x - size * 0.06,
            y: center.y + size * 0.18,
        },
        end: Vec2 {
            x: center.x + size * 0.25,
            y: center.y + size * 0.5,
        },
        color,
        thickness,
    });
}

fn pill_width(pill: &Pill, style: PillStyle) -> f32 {
    style.padding * 2.0
        + style.icon_size
        + style.icon_gap
        + estimated_text_width(&pill.text, style.font_size)
}

fn estimated_text_width(text: &str, font_size: f32) -> f32 {
    text.chars()
        .map(|character| match character {
            'i' | 'j' | 'l' | 'I' | '.' | ',' | ':' | ';' | '!' | '|' => 0.28,
            'm' | 'w' | 'M' | 'W' | '@' => 0.86,
            ' ' => 0.32,
            character if character.is_ascii_uppercase() => 0.66,
            _ => 0.56,
        })
        .sum::<f32>()
        * font_size
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> RenderFrame {
        RenderFrame {
            width: 800,
            height: 600,
            commands: Vec::new(),
            exact_scene: None,
            world_scene: None,
        }
    }

    fn labels(text_size: Option<f32>) -> PlayerPillLabels {
        PlayerPillLabels {
            health: None,
            health_color: [255; 4],
            identity: Some("Target".to_string()),
            user_id: None,
            distance_studs: None,
            detail: None,
            text_color: [255; 4],
            text_size,
            text_outline: false,
        }
    }

    #[test]
    fn explicit_eight_and_nine_pixel_sizes_reach_the_pill_text() {
        for expected in [8.0, 9.0] {
            let mut frame = frame();
            draw_player_pills(
                &mut frame,
                Vec2 { x: 300.0, y: 200.0 },
                Vec2 { x: 360.0, y: 320.0 },
                labels(Some(expected)),
            );
            let sizes = frame.commands.iter().filter_map(|command| match command {
                DrawCommand::TextLine { size, .. } => Some(*size),
                _ => None,
            });

            assert_eq!(sizes.collect::<Vec<_>>(), vec![expected]);
        }
    }

    #[test]
    fn adaptive_text_size_keeps_its_existing_ten_to_twelve_pixel_range() {
        assert_eq!(pill_style(100.0, None, false).font_size, 10.0);
        assert_eq!(pill_style(200.0, None, false).font_size, 12.0);
    }
}
