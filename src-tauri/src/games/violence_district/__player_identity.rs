use crate::services::players::PlayerSnapshot;
use crate::settings::ViolenceDistrictVisualSettings;
use crate::shared::avatar_cache;
use crate::shared::frame::{DrawCommand, RenderFrame};
use crate::shared::render::push_text_with_outline;
use crate::shared::shared_math::Vec2;

use super::super::player_role::ViolenceDistrictRole;

pub(super) fn draw(
    frame: &mut RenderFrame,
    player: &PlayerSnapshot,
    role: ViolenceDistrictRole,
    min: Vec2,
    max: Vec2,
    settings: &ViolenceDistrictVisualSettings,
) {
    let killer = role == ViolenceDistrictRole::Killer;
    let (show_avatar, show_name) = match role {
        ViolenceDistrictRole::Survivor => {
            (settings.survivor_avatar, settings.survivor_display_name)
        }
        ViolenceDistrictRole::Killer => (settings.killer_avatar, settings.killer_display_name),
        ViolenceDistrictRole::Unknown => return,
    };
    let avatar = show_avatar
        .then(|| avatar_cache::cached_image(player.user_id))
        .flatten();
    let name = if show_name {
        let display = player.display_name.trim();
        if display.is_empty() {
            player.name.trim()
        } else {
            display
        }
    } else {
        ""
    };
    let distance = (killer && settings.player_distance)
        .then(|| format!("{:.0}m", player.distance * super::__STUD_METERS));
    if avatar.is_none() && name.is_empty() && distance.is_none() {
        return;
    }
    if ![min.x, min.y, max.x, max.y, settings.text_size]
        .into_iter()
        .all(f32::is_finite)
    {
        return;
    }
    let font_size = settings.text_size.clamp(10.0, 24.0);
    let icon_size = font_size + 6.0;
    let height = icon_size + 6.0;
    let gap = if avatar.is_some() && !name.is_empty() {
        6.0
    } else {
        0.0
    };
    let icon_width = if avatar.is_some() { icon_size } else { 0.0 };
    let max_width = (if killer { 260.0_f32 } else { 220.0 }).min(frame.width as f32 - 8.0);
    let distance_width = distance
        .as_ref()
        .map_or(0.0, |text| text.len() as f32 * font_size * 0.64);
    let distance_gap = if distance.is_some() && (avatar.is_some() || !name.is_empty()) {
        16.0
    } else {
        0.0
    };
    let mut label = String::new();
    let mut text_width = 0.0;
    let available = (max_width - icon_width - gap - distance_width - distance_gap - 16.0).max(0.0);
    if (!name.is_empty() && available < font_size) || max_width < icon_width + distance_width + 16.0
    {
        return;
    }
    for character in name.chars() {
        let width = match character {
            'm' | 'w' | 'M' | 'W' | '@' => 1.0,
            character if character.is_ascii_uppercase() => 0.78,
            character if character.is_ascii() => 0.64,
            _ => 1.0,
        } * font_size;
        if text_width + width + font_size > available {
            label.push('…');
            text_width += font_size;
            break;
        }
        label.push(character);
        text_width += width;
    }
    let identity_width = icon_width + gap + text_width;
    let width = identity_width + distance_gap + distance_width + 16.0;
    if frame.width as f32 <= width + 8.0 || frame.height as f32 <= height + 8.0 {
        return;
    }
    let beside =
        killer && (max.x + 12.0 + width <= frame.width as f32 - 4.0 || min.x - 12.0 - width >= 4.0);
    let left = (if beside {
        if max.x + 12.0 + width <= frame.width as f32 - 4.0 {
            max.x + 12.0
        } else {
            min.x - width - 12.0
        }
    } else {
        (min.x + max.x - width) * 0.5
    })
    .clamp(4.0, frame.width as f32 - width - 4.0);
    let top = (if beside {
        min.y + (max.y - min.y) * 0.12 - height * 0.5
    } else {
        min.y - height - 9.0
    })
    .clamp(4.0, frame.height as f32 - height - 4.0);
    frame.commands.push(DrawCommand::FilledRoundedRect {
        min: Vec2 { x: left, y: top },
        max: Vec2 {
            x: left + width,
            y: top + height,
        },
        radius: height * 0.5,
        color: [8, 13, 16, 172],
    });
    if let Some(image) = avatar {
        frame.commands.push(DrawCommand::AvatarCircle {
            center: Vec2 {
                x: left + 8.0 + icon_size * 0.5,
                y: top + height * 0.5,
            },
            radius: icon_size * 0.5,
            image: Some(image),
            alpha: 255,
            fallback_color: [0; 4],
        });
    }
    if !label.is_empty() {
        push_text_with_outline(
            &mut frame.commands,
            Vec2 {
                x: left + 8.0 + icon_width + gap + text_width * 0.5,
                y: top + (height + font_size) * 0.5,
            },
            label,
            [229, 236, 238, 255],
            true,
            font_size,
            settings.text_outline,
        );
    }
    if let Some(distance) = distance {
        if distance_gap > 0.0 {
            let divider_x = left + 8.0 + identity_width + distance_gap * 0.5;
            frame.commands.push(DrawCommand::Line {
                start: Vec2 {
                    x: divider_x,
                    y: top + 7.0,
                },
                end: Vec2 {
                    x: divider_x,
                    y: top + height - 7.0,
                },
                color: [92, 103, 109, 130],
                thickness: 1.0,
            });
        }
        push_text_with_outline(
            &mut frame.commands,
            Vec2 {
                x: left + 8.0 + identity_width + distance_gap + distance_width * 0.5,
                y: top + (height + font_size) * 0.5,
            },
            distance,
            [229, 236, 238, 255],
            true,
            font_size,
            settings.text_outline,
        );
    }
}
