use super::*;

#[test]
fn parses_six_digit_hex_colors() {

    assert_eq!(parse_color("#2fd4b1"), [47, 212, 177, 255]);

}

#[test]
fn invalid_colors_fall_back_to_white() {

    assert_eq!(parse_color("transparent"), fallback);
    assert_eq!(parse_color("#zzzzzz"), fallback);

}

#[test]
fn alpha_only_changes_the_alpha_channel() {

    assert_eq!(with_alpha([47, 212, 177, 255], 90), [47, 212, 177, 90]);

}

#[test]
fn colors_reject_unicode_at_every_byte_boundary() {

    for character in ['é', '€', '🦀'] {

        let padding = 6 - character.len_utf8();
        for before in 0..=padding {

            let value = format!("#{}{character}{}", "F".repeat(before), "F".repeat(padding - before));
            assert_eq!(parse_color(&value), fallback, "{value:?}");

        }

    }

}

#[test]
fn colors_preserve_ascii_values_and_invalid_fallbacks() {

    for (value, expected) in [
        ("#001122", [0, 17, 34, 255]),
        ("#aAbBcC", [170, 187, 204, 255]),
        ("#+1+2+3", [1, 2, 3, 255]),
        ("#GG1122", fallback),
        ("#123", fallback),
        ("001122", fallback),
        ("", fallback),
    ] {
        assert_eq!(parse_color(value), expected, "{value:?}");
    }

}
