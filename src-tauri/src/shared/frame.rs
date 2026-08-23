use super::math::Vec2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TextFont {
    Inter,
    InterMedium,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextSegment {
    pub text: String,
    pub color: [u8; 4],
}

#[derive(Clone, Debug)]
pub enum DrawCommand {
    TextLine {
        position: Vec2,
        segments: Vec<TextSegment>,
        size: f32,
        font: TextFont,
        centered: bool,
    },
    Line {
        start: Vec2,
        end: Vec2,
        color: [u8; 4],
        thickness: f32,
    },
    Polyline {
        points: Vec<Vec2>,
        color: [u8; 4],
        thickness: f32,
    },
    Rect {
        min: Vec2,
        max: Vec2,
        color: [u8; 4],
        thickness: f32,
    },
    FilledRect {
        min: Vec2,
        max: Vec2,
        color: [u8; 4],
    },
    Circle {
        center: Vec2,
        radius: f32,
        color: [u8; 4],
        thickness: f32,
    },
    FilledCircle {
        center: Vec2,
        radius: f32,
        color: [u8; 4],
    },
    Polygon {
        points: Vec<Vec2>,
        color: [u8; 4],
        filled: bool,
        thickness: f32,
    },
}

#[derive(Clone, Debug, Default)]
pub struct RenderFrame {
    pub width: u32,
    pub height: u32,
    pub commands: Vec<DrawCommand>,
}
