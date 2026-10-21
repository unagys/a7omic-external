const fallback: [u8; 4] = [255, 255, 255, 255];

pub(crate) fn parse_color(value: &str) -> [u8; 4] {

    if value.len() != 7 || !value.starts_with('#') || !value.is_ascii() {
        return fallback;
    }

    let red = u8::from_str_radix(&value[1..3], 16);
    let green = u8::from_str_radix(&value[3..5], 16);
    let blue = u8::from_str_radix(&value[5..7], 16);

    match (red, green, blue) {

        (Ok(red), Ok(green), Ok(blue)) => [red, green, blue, 255],
        _ => fallback,

    }

}

pub(crate) fn with_alpha(mut color: [u8; 4], alpha: u8) -> [u8; 4] {

    color[3] = alpha;
    color

}

#[cfg(test)]
#[path = "../../tests/unit/shared/color.rs"]
mod tests;
