use super::*;

pub(crate) fn cursor_position(hwnd: HWND) -> Option<Vec2> {

    let mut point = POINT::default();
    unsafe {

        GetCursorPos(&mut point).ok()?;
        if !ScreenToClient(hwnd, &mut point).as_bool() {
            return None;
        }

    }

    Some(Vec2 { x: point.x as f32, y: point.y as f32 })

}

pub(crate) fn push_text(
    commands: &mut Vec<DrawCommand>,
    position: Vec2,
    text: String,
    color: [u8; 4],
    centered: bool,
    size: f32,
) {

    commands.push(DrawCommand::TextLine {
        position,
        segments: vec![TextSegment { text, color }],
        size,
        font: TextFont::InterMedium,
        centered,
    });

}

pub(crate) fn unix_ms() -> u64 {

    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64

}
