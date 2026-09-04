use super::*;

pub(super) fn draw_labels(
    frame: &mut RenderFrame,
    player: &PlayerData,
    min: Vec2,
    max: Vec2,
    settings: &UniversalEspSettings,
) {
    let text_color = parse_color(&settings.text_color);
    let health_color = parse_color(&settings.health_bar_color);
    draw_player_pills(
        frame,
        min,
        max,
        PlayerPillLabels {
            health: settings.health_text.then_some(player.health),
            health_color,
            identity: identity_label(player, settings),
            user_id: player.user_id,
            distance_studs: settings.distance.then_some(player.distance),
            detail: weapon_label(player, settings),
            text_color,
            text_size: None,
            text_outline: false,
        },
    );
}

fn identity_label(player: &PlayerData, settings: &UniversalEspSettings) -> Option<String> {
    let name = settings
        .name
        .then(|| player.name.trim())
        .filter(|value| !value.is_empty());
    let display_name = settings
        .display_name
        .then(|| player.display_name.trim())
        .filter(|value| !value.is_empty());
    match (name, display_name) {
        (Some(name), Some(display_name)) if name.eq_ignore_ascii_case(display_name) => {
            Some(name.to_string())
        }
        (Some(name), Some(display_name)) => Some(format!("{name} · {display_name}")),
        (Some(name), None) => Some(name.to_string()),
        (None, Some(display_name)) => Some(display_name.to_string()),
        (None, None) => None,
    }
}

fn weapon_label(player: &PlayerData, settings: &UniversalEspSettings) -> Option<String> {
    settings.weapons.then(|| {
        player
            .equipped_tool
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("Unarmed")
            .to_string()
    })
}
