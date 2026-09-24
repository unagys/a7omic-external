use super::*;

const __PILL_BACKGROUND: [u8; 4] = [8, 9, 10, 232];
const __STUD_METERS: f32 = 0.28;

#[derive(Clone, Copy)]
struct PillStyle {
    height: f32,
    gap: f32,
    font_size: f32,
    padding: f32,
    icon_size: f32,
    icon_gap: f32,
}

#[derive(Clone)]
enum PillIcon {
    Health,
    Player(Option<crate::shared::frame::AvatarImage>),
    Distance,
    Weapon,
}

struct Pill {
    icon: PillIcon,
    text: String,
    icon_color: [u8; 4],
    text_color: [u8; 4],
}

pub(super) fn draw_labels(
    frame: &mut RenderFrame,
    player: &PlayerData,
    min: Vec2,
    max: Vec2,
    settings: &UniversalEspSettings,
    hide_identity: bool,
) {
    let text_color = parse_color(&settings.text_color);
    let health_color = parse_color(&settings.health_bar_color);
    let avatar_height = max.y - min.y;
    let style = pill_style(avatar_height);
    let mut pills = Vec::with_capacity(3);

    if settings.health_text {
        pills.push(Pill {
            icon: PillIcon::Health,
            text: format!("{:.0}", player.health.max(0.0)),
            icon_color: health_color,
            text_color,
        });
    }
    if let Some(identity) = (!hide_identity)
        .then(|| identity_label(player, settings))
        .flatten()
    {
        pills.push(Pill {
            icon: PillIcon::Player(crate::shared::avatar_cache::image(player.user_id)),
            text: identity,
            icon_color: text_color,
            text_color,
        });
    }
    if settings.distance {
        pills.push(Pill {
            icon: PillIcon::Distance,
            text: format!("{:.0}m", player.distance * __STUD_METERS),
            icon_color: text_color,
            text_color,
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

    if let Some(weapon) = weapon_label(player, settings) {
        draw_pill_row(
            frame,
            &[Pill {
                icon: PillIcon::Weapon,
                text: weapon,
                icon_color: text_color,
                text_color,
            }],
            style,
            (min.x + max.x) * 0.5,
            max.y + style.height + avatar_gap,
        );
    }
}

fn pill_style(avatar_height: f32) -> PillStyle {
    let height = (avatar_height * 0.13).clamp(18.0, 24.0);
    PillStyle {
        height,
        gap: (height * 0.22).clamp(4.0, 5.0),
        font_size: (height * 0.56).clamp(10.0, 12.0).round(),
        padding: height * 0.34,
        icon_size: height * 0.56,
        icon_gap: height * 0.2,
    }
}

fn identity_label(player: &PlayerData, settings: &UniversalEspSettings) -> Option<String> {
    let name = settings
        .name
        .then(|| player.name.trim())
        .filter(|value| !value.is_empty());
    let display_name = settings
        .display_name
        .then(|| player.display_name.trim())
        .filter(|value| !value.is_empty());
    match (name, display_name) {
        (Some(name), Some(display_name)) if name.eq_ignore_ascii_case(display_name) => {
            Some(name.to_string())
        }
        (Some(name), Some(display_name)) => Some(format!("{name} · {display_name}")),
        (Some(name), None) => Some(name.to_string()),
        (None, Some(display_name)) => Some(display_name.to_string()),
        (None, None) => None,
    }
}

fn weapon_label(player: &PlayerData, settings: &UniversalEspSettings) -> Option<String> {
    settings.weapons.then(|| {
        player
            .equipped_tool
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("Unarmed")
            .to_string()
    })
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
        color: __PILL_BACKGROUND,
    });
    draw_pill_icon(
        &mut frame.commands,
        &pill.icon,
        icon_center,
        style.icon_size,
        pill.icon_color,
    );
    push_text(
        &mut frame.commands,
        Vec2 {
            x: (text_left + text_right) * 0.5,
            y: top + (style.height + style.font_size) * 0.5,
        },
        pill.text.clone(),
        pill.text_color,
        true,
        style.font_size,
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
            image: image.clone(),
            fallback_color: with_alpha(color, 180),
        }),
        PillIcon::Distance => draw_distance_icon(commands, center, size, color),
        PillIcon::Weapon => draw_weapon_icon(commands, center, size, color),
    }
}

fn draw_heart(commands: &mut Vec<DrawCommand>, center: Vec2, size: f32, color: [u8; 4]) {
    let icon = central_icons::heart(center, size);
    commands.push(DrawCommand::FilledMesh {
        points: icon.points,
        indices: icon.indices,
        color,
    });
}

fn draw_distance_icon(commands: &mut Vec<DrawCommand>, center: Vec2, size: f32, color: [u8; 4]) {
    let icon = central_icons::compass_pointer(center, size);
    commands.push(DrawCommand::FilledMesh {
        points: icon.points,
        indices: icon.indices,
        color,
    });
}

fn draw_weapon_icon(commands: &mut Vec<DrawCommand>, center: Vec2, size: f32, color: [u8; 4]) {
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
mod privacy_tests {
    use super::*;

    #[test]
    fn privacy_removes_identity_and_avatar_but_keeps_health() {
        let player = PlayerData {
            name: "PrivateUser".to_string(),
            display_name: "Private Display".to_string(),
            health: 80.0,
            ..Default::default()
        };
        let settings = UniversalEspSettings {
            name: true,
            display_name: true,
            health_text: true,
            ..Default::default()
        };
        for hidden in [false, true] {
            let mut frame = RenderFrame {
                width: 800,
                height: 600,
                ..Default::default()
            };
            draw_labels(
                &mut frame,
                &player,
                Vec2 { x: 350.0, y: 250.0 },
                Vec2 { x: 450.0, y: 450.0 },
                &settings,
                hidden,
            );
            let texts = frame
                .commands
                .iter()
                .filter_map(|command| match command {
                    DrawCommand::TextLine { segments, .. } => Some(
                        segments
                            .iter()
                            .map(|segment| segment.text.as_str())
                            .collect::<String>(),
                    ),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(texts.iter().any(|text| text.contains("Private")), !hidden);
            assert!(texts.iter().any(|text| text == "80"));
            assert_eq!(
                frame
                    .commands
                    .iter()
                    .any(|command| matches!(command, DrawCommand::AvatarCircle { .. })),
                !hidden
            );
        }
    }
}
