use crate::shared::frame::{DrawCommand, TextFont, TextSegment};
use crate::shared::shared_math::Vec2;

pub(crate) fn push_text(
    commands: &mut Vec<DrawCommand>,
    position: Vec2,
    text: String,
    color: [u8; 4],
    centered: bool,
    size: f32,
) {
    push_text_with_outline(commands, position, text, color, centered, size, true);
}

pub(crate) fn push_text_with_outline(
    commands: &mut Vec<DrawCommand>,
    position: Vec2,
    text: String,
    color: [u8; 4],
    centered: bool,
    size: f32,
    outline: bool,
) {
    commands.push(DrawCommand::TextLine {
        position,
        segments: vec![TextSegment { text, color }],
        size,
        font: TextFont::InterMedium,
        centered,
        outline,
    });
}
