use super::{Action, Binding, ViolenceDistrictInputMode};

pub(super) fn plain(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut tag = false;
    for character in text.chars() {
        match character {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => result.push(character),
            _ => {}
        }
    }
    result
}

pub(super) fn parse_binding(text: &str, key_label: bool) -> Binding {
    let upper = text.trim().to_ascii_uppercase();
    let (mode, label) = if upper == "HOLD" {
        (Some(ViolenceDistrictInputMode::Hold), "")
    } else if matches!(upper.as_str(), "PRESS" | "TAP") {
        (Some(ViolenceDistrictInputMode::Press), "")
    } else if let Some(label) = upper.strip_prefix("HOLD ") {
        (Some(ViolenceDistrictInputMode::Hold), label)
    } else if let Some(label) = upper
        .strip_prefix("PRESS ")
        .or_else(|| upper.strip_prefix("TAP "))
    {
        (Some(ViolenceDistrictInputMode::Press), label)
    } else {
        (None, upper.as_str())
    };
    let label = label.split(" TO ").next().unwrap_or(label).trim();
    let action = (upper.contains("RECOVER")
        || upper.contains("SELF HEAL")
        || upper.contains("SELF-HEAL")
        || upper.contains("HEAL YOURSELF"))
    .then_some(Action::SelfHeal);
    let bracketed = (label.starts_with('[') && label.ends_with(']'))
        || (label.starts_with('(') && label.ends_with(')'));
    let key = match label.trim_matches(['[', ']', '(', ')']) {
        "SPACE" | "SPACEBAR" => Some(0x20),
        "LMB" | "MOUSE1" | "MOUSE 1" | "LEFT MOUSE" | "MOUSEBUTTON1" => Some(0x01),
        "RMB" | "MOUSE2" | "MOUSE 2" | "RIGHT MOUSE" | "MOUSEBUTTON2" => Some(0x02),
        "SHIFT" | "LEFT SHIFT" => Some(0xA0),
        "CTRL" | "LEFT CTRL" => Some(0xA2),
        value
            if (key_label || bracketed || mode.is_some())
                && value.len() == 1
                && value.as_bytes()[0].is_ascii_alphanumeric() =>
        {
            Some(u16::from(value.as_bytes()[0]))
        }
        _ => None,
    };
    Binding { key, mode, action }
}

pub(super) fn parse_input_image(image: &str) -> Binding {
    // observed on the current game's visible self-rescue prompt.
    let key = match image.trim() {
        "rbxassetid://123571635310131" => Some(0x01),
        _ => None,
    };
    Binding {
        key,
        mode: None,
        action: None,
    }
}
