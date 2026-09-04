use super::*;

#[cfg(test)]
pub(in super::super) fn build_frame(
    players: &[PlayerData],
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &UniversalSettings,
    state: &UniversalStateDto,
    cursor: Option<Vec2>,
) -> RenderFrame {
    let projections = if settings.esp.enabled {
        project_players(players, matrix, bounds)
    } else {
        Vec::new()
    };
    build_frame_with_exact(
        &projections,
        matrix,
        bounds,
        settings,
        state,
        cursor,
        &HashSet::new(),
    )
}

pub(super) fn build_frame_with_exact(
    players: &[ProjectedPlayer<'_>],
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &UniversalSettings,
    state: &UniversalStateDto,
    cursor: Option<Vec2>,
    exact_players: &HashSet<PlayerKey>,
) -> RenderFrame {
    let mut frame = RenderFrame {
        width: bounds.width,
        height: bounds.height,
        commands: Vec::new(),
        exact_scene: None,
        world_scene: None,
    };
    let center = cursor.unwrap_or_else(|| screen_center(bounds));
    let legacy_combat_overlay = settings.combat_v2.runtime_mode != UniversalCombatRuntimeMode::V2;
    if legacy_combat_overlay && settings.aimbot.show_fov_circle {
        if settings.aimbot.fov_filled {
            frame.commands.push(DrawCommand::FilledCircle {
                center,
                radius: settings.aimbot.fov,
                color: with_alpha(parse_color(&settings.aimbot.fov_color), 28),
            });
        }
        if settings.aimbot.fov_glow {
            frame.commands.push(DrawCommand::Circle {
                center,
                radius: settings.aimbot.fov,
                color: with_alpha(parse_color(&settings.aimbot.fov_glow_color), 90),
                thickness: settings.aimbot.fov_glow_thickness.max(1.0) + 3.0,
            });
        }
        frame.commands.push(DrawCommand::Circle {
            center,
            radius: settings.aimbot.fov,
            color: parse_color(&settings.aimbot.fov_color),
            thickness: 1.0,
        });
    }
    if legacy_combat_overlay && settings.silent_aim.show_fov_circle {
        if settings.silent_aim.fov_filled {
            frame.commands.push(DrawCommand::FilledCircle {
                center,
                radius: settings.silent_aim.fov,
                color: with_alpha(parse_color(&settings.silent_aim.fov_color), 28),
            });
        }
        if settings.silent_aim.fov_glow {
            frame.commands.push(DrawCommand::Circle {
                center,
                radius: settings.silent_aim.fov,
                color: with_alpha(parse_color(&settings.silent_aim.fov_glow_color), 90),
                thickness: 4.0,
            });
        }
        frame.commands.push(DrawCommand::Circle {
            center,
            radius: settings.silent_aim.fov,
            color: parse_color(&settings.silent_aim.fov_color),
            thickness: 1.0,
        });
    }
    if legacy_combat_overlay
        && settings.aimbot.prediction_point
        && let Some(point) = state.aimbot_prediction_point
    {
        frame.commands.push(DrawCommand::FilledCircle {
            center: point,
            radius: 3.0,
            color: parse_color(&settings.aimbot.prediction_point_color),
        });
    }
    if legacy_combat_overlay
        && settings.triggerbot.prediction_point
        && let Some(point) = state.triggerbot_prediction_point
    {
        frame.commands.push(DrawCommand::FilledCircle {
            center: point,
            radius: 3.0,
            color: parse_color(&settings.triggerbot.prediction_point_color),
        });
    }
    draw_crosshair(&mut frame, bounds, &settings.utilities.crosshair);
    if !settings.esp.enabled {
        return frame;
    }
    for player in players {
        draw_player(
            &mut frame,
            player.player,
            player.projection,
            matrix,
            bounds,
            &settings.esp,
            exact_players.contains(&player.player.key),
        );
    }
    frame
}

fn draw_crosshair(
    frame: &mut RenderFrame,
    bounds: WindowBounds,
    settings: &crate::settings::UniversalCrosshairSettings,
) {

    if !settings.enabled {
        return;
    }
    let center = screen_center(bounds);
    let color = parse_color(&settings.color);
    let gap = settings.gap;
    let size = settings.size;
    let thickness = settings.thickness;
    for (start, end) in [
        (
            Vec2 {
                x: center.x - gap - size,
                y: center.y,
            },
            Vec2 {
                x: center.x - gap,
                y: center.y,
            },
        ),
        (
            Vec2 {
                x: center.x + gap,
                y: center.y,
            },
            Vec2 {
                x: center.x + gap + size,
                y: center.y,
            },
        ),
        (
            Vec2 {
                x: center.x,
                y: center.y - gap - size,
            },
            Vec2 {
                x: center.x,
                y: center.y - gap,
            },
        ),
        (
            Vec2 {
                x: center.x,
                y: center.y + gap,
            },
            Vec2 {
                x: center.x,
                y: center.y + gap + size,
            },
        ),
    ] {
        frame.commands.push(DrawCommand::Line {
            start,
            end,
            color,
            thickness,
        });
    }

}

pub(in super::super) fn draw_combat_v2_overlay(
    frame: &mut RenderFrame,
    combat_frame: &CombatFrame,
    settings: &UniversalSettings,
    state: &UniversalStateDto,
) {
    if settings.combat_v2.runtime_mode != UniversalCombatRuntimeMode::V2 {
        return;
    }
    for (enabled, fov) in [
        (
            settings.combat_v2.aimbot.binding.enabled,
            &settings.combat_v2.aimbot.targeting.fov,
        ),
        (
            settings.combat_v2.trigger.binding.enabled,
            &settings.combat_v2.trigger.targeting.fov,
        ),
        (
            settings.combat_v2.silent.binding.enabled,
            &settings.combat_v2.silent.targeting.fov,
        ),
    ] {
        if !enabled || !fov.circle_visible {
            continue;
        }
        let Some(radius) = combat_fov_radius_pixels(combat_frame, fov) else {
            continue;
        };
        let center = resolve_fov_anchor(combat_frame, fov.anchor);
        if fov.filled {
            frame.commands.push(DrawCommand::FilledCircle {
                center,
                radius,
                color: with_alpha(parse_color(&fov.color), 28),
            });
        }
        if fov.glow {
            frame.commands.push(DrawCommand::Circle {
                center,
                radius,
                color: with_alpha(parse_color(&fov.glow_color), 90),
                thickness: fov.glow_thickness.max(1.0) + 3.0,
            });
        }
        frame.commands.push(DrawCommand::Circle {
            center,
            radius,
            color: parse_color(&fov.color),
            thickness: 1.0,
        });
    }

    let Some(telemetry) = state.combat_v2_telemetry.as_ref() else {
        return;
    };
    let prediction = match telemetry.channel {
        Some(CombatTargetChannel::Aimbot) => &settings.combat_v2.aimbot.targeting.prediction,
        Some(CombatTargetChannel::Trigger) => &settings.combat_v2.trigger.targeting.prediction,
        Some(CombatTargetChannel::Silent) => &settings.combat_v2.silent.targeting.prediction,
        None => return,
    };
    if !prediction.debug_point {
        return;
    }
    let (Some(base), Some(predicted)) = (
        telemetry.current_screen_point,
        telemetry.predicted_screen_point,
    ) else {
        return;
    };
    let color = parse_color(&prediction.debug_point_color);
    frame.commands.push(DrawCommand::Line {
        start: base,
        end: predicted,
        color: with_alpha(color, 150),
        thickness: 1.0,
    });
    frame.commands.push(DrawCommand::Circle {
        center: base,
        radius: 3.0,
        color: with_alpha(color, 180),
        thickness: 1.0,
    });
    frame.commands.push(DrawCommand::FilledCircle {
        center: predicted,
        radius: 3.0,
        color,
    });
    for points in telemetry.trajectory_screen_points.windows(2) {
        frame.commands.push(DrawCommand::Line {
            start: points[0],
            end: points[1],
            color: with_alpha(color, 150),
            thickness: 1.0,
        });
    }
    if telemetry.selected_shape_points.len() >= 3 {
        for index in 0..telemetry.selected_shape_points.len() {
            frame.commands.push(DrawCommand::Line {
                start: telemetry.selected_shape_points[index],
                end: telemetry.selected_shape_points
                    [(index + 1) % telemetry.selected_shape_points.len()],
                color: with_alpha(color, 190),
                thickness: 1.0,
            });
        }
    } else if let (Some(min), Some(max)) =
        (telemetry.selected_shape_min, telemetry.selected_shape_max)
    {
        frame.commands.push(DrawCommand::Rect {
            min,
            max,
            color: with_alpha(color, 190),
            thickness: 1.0,
        });
    }
}

fn draw_player(
    frame: &mut RenderFrame,
    player: &PlayerData,
    projection: crate::games::esp::CoreProjection,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &UniversalEspSettings,
    exact: bool,
) {
    if player.health <= 0.0
        || (settings.team_check && player.teammate)
        || (!settings.render_bots && player.bot)
        || player.distance > settings.max_distance
        || (settings.wallcheck && player.visible != Some(false))
    {
        return;
    }
    if !point_on_screen(projection.center, bounds) {
        if settings.indicator {
            draw_offscreen_indicator(
                &mut frame.commands,
                projection.center,
                bounds,
                parse_color(&settings.visible_color),
            );
        }
        return;
    }
    let (min, max) =
        projected_avatar_bounds(player, matrix, bounds).unwrap_or((projection.min, projection.max));

    if !exact && !settings.wallcheck && settings.box_enabled {
        frame.commands.push(DrawCommand::Rect {
            min,
            max,
            color: [0, 0, 0, 210],
            thickness: 3.2,
        });
        frame.commands.push(DrawCommand::Rect {
            min,
            max,
            color: parse_color(&settings.visible_color),
            thickness: 1.2,
        });
    }
    if settings.health_bar {
        draw_health_bar(
            &mut frame.commands,
            min,
            max,
            player.health,
            player.max_health,
            parse_color(&settings.health_bar_color),
        );
    }
    if !settings.wallcheck && settings.skeleton {
        draw_skeleton(
            &mut frame.commands,
            player,
            matrix,
            bounds,
            parse_color(&settings.visible_color),
        );
    }
    if settings.tracers {
        draw_tracer(
            &mut frame.commands,
            projection.top,
            projection.bottom,
            bounds,
            parse_color(&settings.visible_color),
        );
    }
    draw_labels(frame, player, min, max, settings);
}
