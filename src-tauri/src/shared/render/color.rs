const __fallback: [u8; 4] = [255, 255, 255, 255];

pub(crate) fn parse_color(value: &str) -> [u8; 4] {
    if value.len() != 7 || !value.starts_with('#') {
        return __fallback;
    }

    let red = u8::from_str_radix(&value[1..3], 16);
    let green = u8::from_str_radix(&value[3..5], 16);
    let blue = u8::from_str_radix(&value[5..7], 16);
    match (red, green, blue) {
        (Ok(red), Ok(green), Ok(blue)) => [red, green, blue, 255],
        _ => __fallback,
    }
}

pub(crate) fn with_alpha(mut color: [u8; 4], alpha: u8) -> [u8; 4] {
    color[3] = alpha;
    color
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_six_digit_hex_colors() {
        assert_eq!(parse_color("#2fd4b1"), [47, 212, 177, 255]);
    }

    #[test]
    fn invalid_colors_fall_back_to_white() {
        assert_eq!(parse_color("transparent"), __fallback);
        assert_eq!(parse_color("#zzzzzz"), __fallback);
    }

    #[test]
    fn alpha_only_changes_the_alpha_channel() {
        assert_eq!(with_alpha([47, 212, 177, 255], 90), [47, 212, 177, 90]);
    }
}
