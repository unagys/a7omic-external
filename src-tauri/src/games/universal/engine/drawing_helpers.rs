use super::*;

pub(crate) fn cursor_position(hwnd: HWND) -> Option<Vec2> {
    let mut point = POINT::default();
    unsafe {
        GetCursorPos(&mut point).ok()?;
        if !ScreenToClient(hwnd, &mut point).as_bool() {
            return None;
        }
    }
    Some(Vec2 {
        x: point.x as f32,
        y: point.y as f32,
    })
}

pub(crate) fn bezier_points(start: Vec2, end: Vec2, tension: f32) -> Vec<Vec2> {
    let tension = tension.clamp(0.0, 1.0);
    let control = Vec2 {
        x: start.x + (end.x - start.x) * tension,
        y: start.y + (end.y - start.y) * (1.0 - tension),
    };
    (0..=16)
        .map(|index| {
            let t = index as f32 / 16.0;
            let inverse = 1.0 - t;
            Vec2 {
                x: inverse * inverse * start.x + 2.0 * inverse * t * control.x + t * t * end.x,
                y: inverse * inverse * start.y + 2.0 * inverse * t * control.y + t * t * end.y,
            }
        })
        .collect()
}

pub(crate) fn push_text(
    commands: &mut Vec<DrawCommand>,
    position: Vec2,
    text: String,
    color: [u8; 4],
    centered: bool,
) {
    commands.push(DrawCommand::TextLine {
        position,
        segments: vec![TextSegment { text, color }],
        size: 13.0,
        font: TextFont::InterMedium,
        centered,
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

pub(crate) fn with_alpha(mut color: [u8; 4], alpha: u8) -> [u8; 4] {
    color[3] = alpha;
    color
}

pub(crate) fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
