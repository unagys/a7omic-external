use super::*;

pub(super) fn draw_labels(
    frame: &mut RenderFrame,
    player: &PlayerData,
    min: Vec2,
    max: Vec2,
    settings: &UniversalEspSettings,
) {
    let mut offsets = LabelOffsets::default();
    let label = if settings.display_name {
        &player.display_name
    } else {
        &player.name
    };
    if settings.name {
        push_positioned_text(
            &mut frame.commands,
            settings.name_position,
            min,
            max,
            label.clone(),
            parse_color(&settings.name_color),
            &mut offsets,
        );
    }
    if settings.health_text {
        push_positioned_text(
            &mut frame.commands,
            settings.health_text_position,
            min,
            max,
            format!("{:.0} HP", player.health.max(0.0)),
            parse_color(&settings.health_text_color),
            &mut offsets,
        );
    }
    if settings.weapons {
        push_positioned_text(
            &mut frame.commands,
            settings.weapon_position,
            min,
            max,
            player
                .equipped_tool
                .as_deref()
                .unwrap_or("Unarmed")
                .to_string(),
            parse_color(&settings.weapon_color),
            &mut offsets,
        );
    }
    if settings.distance {
        push_positioned_text(
            &mut frame.commands,
            settings.distance_position,
            min,
            max,
            format!("{:.0} studs", player.distance),
            parse_color(&settings.distance_color),
            &mut offsets,
        );
    }
    if settings.flags {
        let mut flags = Vec::new();
        if player.bot {
            flags.push("BOT");
        }
        if player.forcefield {
            flags.push("FF");
        }
        if player.teammate {
            flags.push("TEAM");
        }
        if !flags.is_empty() {
            push_positioned_text(
                &mut frame.commands,
                settings.flags_position,
                min,
                max,
                flags.join(" | "),
                parse_color(&settings.flags_color),
                &mut offsets,
            );
        }
    }
}
