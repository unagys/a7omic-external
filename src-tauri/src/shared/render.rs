use crate::shared::frame::DrawCommand;
use crate::shared::shared_math::Vec2;

mod color;
pub(crate) mod icons;
mod text;

pub(crate) use color::{parse_color, with_alpha};
pub(crate) use text::push_text;

pub(crate) fn draw_health_bar(
    commands: &mut Vec<DrawCommand>,
    min: Vec2,
    max: Vec2,
    health: f32,
    max_health: f32,
    color: [u8; 4],
) {
    let ratio = (health / max_health.max(1.0)).clamp(0.0, 1.0);
    let height = max.y - min.y;
    let width = (height * 0.035).clamp(4.0, 7.0);
    let gap = (height * 0.015).clamp(3.0, 5.0);
    let inset = 1.0;
    let outline_min = Vec2 {
        x: min.x - gap - width,
        y: min.y - 1.0,
    };
    let outline_max = Vec2 {
        x: min.x - gap,
        y: max.y + 1.0,
    };
    let track_min = Vec2 {
        x: outline_min.x + inset,
        y: min.y,
    };
    let track_max = Vec2 {
        x: outline_max.x - inset,
        y: max.y,
    };
    let fill_min = Vec2 {
        x: track_min.x,
        y: track_max.y - (max.y - min.y) * ratio,
    };
    commands.push(DrawCommand::FilledRoundedRect {
        min: outline_min,
        max: outline_max,
        radius: width * 0.5,
        color: [0, 0, 0, 220],
    });
    commands.push(DrawCommand::FilledRoundedRect {
        min: track_min,
        max: track_max,
        radius: (width - inset * 2.0) * 0.5,
        color: [18, 20, 22, 230],
    });
    commands.push(DrawCommand::FilledRoundedRect {
        min: fill_min,
        max: track_max,
        radius: (width - inset * 2.0) * 0.5,
        color,
    });
}
