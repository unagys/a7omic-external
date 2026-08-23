use super::*;
use crate::settings::UniversalEspStyle;

#[allow(clippy::too_many_arguments)]
pub(crate) fn update_runtime(
    engine: &mut UniversalEngine,
    process: &TargetProcess,
    workspace: usize,
    render_engine: usize,
    players: &[PlayerData],
    local_position: Vec3,
    settings: &UniversalSettings,
    activity: UniversalActivity,
    input_allowed: bool,
    bounds: WindowBounds,
    now: Instant,
) -> Result<UniversalStateDto, String> {
    let matrix: Mat4 = process
        .read(render_engine + offsets::visual_engine::VIEW_MATRIX)
        .map_err(string_error)?;
    let crosshair = cursor_position(process.hwnd).unwrap_or_else(|| screen_center(bounds));
    let camera = process
        .read::<usize>(workspace + offsets::workspace::CURRENT_CAMERA)
        .ok()
        .filter(|address| *address != 0)
        .map(|address| CameraAccess { process, address });
    Ok(engine.update(
        players,
        local_position,
        matrix,
        bounds,
        crosshair,
        camera,
        settings,
        activity,
        input_allowed,
        now,
    ))
}

pub(crate) fn build_runtime_frame(
    engine: &UniversalEngine,
    process: &TargetProcess,
    render_engine: usize,
    players: &[PlayerData],
    settings: &UniversalSettings,
    bounds: WindowBounds,
) -> Result<RenderFrame, String> {
    let matrix: Mat4 = process
        .read(render_engine + offsets::visual_engine::VIEW_MATRIX)
        .map_err(string_error)?;
    Ok(build_frame(
        players,
        matrix,
        bounds,
        settings,
        &engine.state,
        cursor_position(process.hwnd),
    ))
}

pub(super) fn build_frame(
    players: &[PlayerData],
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &UniversalSettings,
    state: &UniversalStateDto,
    cursor: Option<Vec2>,
) -> RenderFrame {
    let mut frame = RenderFrame {
        width: bounds.width,
        height: bounds.height,
        commands: Vec::new(),
    };
    let center = cursor.unwrap_or_else(|| screen_center(bounds));
    if settings.aimbot.enabled && settings.aimbot.show_fov_circle {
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
    if settings.aimbot.prediction_point
        && let Some(point) = state.aimbot_prediction_point
    {
        frame.commands.push(DrawCommand::FilledCircle {
            center: point,
            radius: 3.0,
            color: parse_color(&settings.aimbot.prediction_point_color),
        });
    }
    if settings.triggerbot.prediction_point
        && let Some(point) = state.triggerbot_prediction_point
    {
        frame.commands.push(DrawCommand::FilledCircle {
            center: point,
            radius: 3.0,
            color: parse_color(&settings.triggerbot.prediction_point_color),
        });
    }
    if !settings.esp.enabled {
        return frame;
    }
    let sonar_phase = (state.updated_at_ms % 1_000) as f32 / 1_000.0;
    for player in players {
        draw_player(
            &mut frame,
            player,
            matrix,
            bounds,
            &settings.esp,
            cursor,
            sonar_phase,
        );
    }
    frame
}

fn draw_player(
    frame: &mut RenderFrame,
    player: &PlayerData,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &UniversalEspSettings,
    cursor: Option<Vec2>,
    sonar_phase: f32,
) {
    if player.health <= 0.0
        || (settings.team_check && player.teammate)
        || (!settings.render_bots && player.bot)
        || player.distance > settings.max_distance
    {
        return;
    }
    let visible = player.visible == Some(true);
    if settings.wallcheck && !visible && settings.wallcheck_action == UniversalWallcheckAction::Hide
    {
        return;
    }
    let Some(head) = player.parts.get("Head") else {
        return;
    };
    let Some(root) = player.parts.get("HumanoidRootPart") else {
        return;
    };
    let Some(top) = world_to_screen(
        Vec3 {
            y: head.y + 0.65,
            ..*head
        },
        matrix,
        bounds.width as f32,
        bounds.height as f32,
    ) else {
        return;
    };
    let Some(bottom) = world_to_screen(
        Vec3 {
            y: root.y - 2.7,
            ..*root
        },
        matrix,
        bounds.width as f32,
        bounds.height as f32,
    ) else {
        return;
    };
    let target_center = Vec2 {
        x: (top.x + bottom.x) * 0.5,
        y: (top.y + bottom.y) * 0.5,
    };
    if !point_on_screen(target_center, bounds) {
        if settings.indicator {
            draw_offscreen_indicator(
                &mut frame.commands,
                target_center,
                bounds,
                parse_color(&settings.indicator_color),
            );
        }
        return;
    }
    let height = bottom.y - top.y;
    if height <= 2.0 {
        return;
    }
    let width = height * 0.42;
    let min = Vec2 {
        x: top.x - width * 0.5,
        y: top.y,
    };
    let max = Vec2 {
        x: top.x + width * 0.5,
        y: bottom.y,
    };

    if settings.style == UniversalEspStyle::External2 {
        draw_external_2_player(frame, player, matrix, bounds, settings, min, max, visible);
        return;
    }

    let visibility_color = if settings.wallcheck && !visible {
        parse_color(&settings.not_visible_color)
    } else {
        parse_color(&settings.visible_color)
    };

    if settings.chams {
        frame.commands.push(DrawCommand::FilledRect {
            min,
            max,
            color: with_alpha(parse_color(&settings.chams_color), 54),
        });
    }
    if settings.box_fill {
        frame.commands.push(DrawCommand::FilledRect {
            min,
            max,
            color: with_alpha(parse_color(&settings.box_fill_color), 32),
        });
    }
    if settings.glow {
        frame.commands.push(DrawCommand::Rect {
            min,
            max,
            color: with_alpha(parse_color(&settings.glow_color), 100),
            thickness: settings.glow_value,
        });
    }
    if settings.box_glow {
        frame.commands.push(DrawCommand::Rect {
            min,
            max,
            color: with_alpha(parse_color(&settings.box_glow_color), 100),
            thickness: 4.0,
        });
    }
    if settings.box_enabled {
        match settings.box_type {
            UniversalBoxType::Full => frame.commands.push(DrawCommand::Rect {
                min,
                max,
                color: visibility_color,
                thickness: 1.2,
            }),
            UniversalBoxType::Corner => {
                draw_corner_box(&mut frame.commands, min, max, visibility_color, 1.2)
            }
        }
    }
    if settings.health_bar {
        draw_health_bar(
            &mut frame.commands,
            min,
            max,
            player.health,
            player.max_health,
            settings.health_bar_position,
            parse_color(&settings.health_bar_color),
        );
    }
    if settings.skeleton {
        draw_skeleton(
            &mut frame.commands,
            player,
            matrix,
            bounds,
            parse_color(&settings.skeleton_color),
        );
    }
    if settings.tracers {
        draw_tracer(&mut frame.commands, top, bottom, bounds, settings, cursor);
    }
    if settings.china_hat {
        let color = parse_color(&settings.china_hat_color);
        frame.commands.push(DrawCommand::Polygon {
            points: vec![
                Vec2 {
                    x: top.x - width * 0.32,
                    y: top.y + 1.0,
                },
                Vec2 {
                    x: top.x,
                    y: top.y - height * 0.16,
                },
                Vec2 {
                    x: top.x + width * 0.32,
                    y: top.y + 1.0,
                },
            ],
            color,
            filled: false,
            thickness: 1.2,
        });
    }
    if settings.sonar {
        frame.commands.push(DrawCommand::Circle {
            center: bottom,
            radius: settings.sonar_base_radius
                * (1.0 + sonar_phase * settings.sonar_pulse_multiplier),
            color: with_alpha(
                parse_color(&settings.sonar_color),
                (190.0 * (1.0 - sonar_phase)).clamp(35.0, 190.0) as u8,
            ),
            thickness: settings.sonar_thickness,
        });
    }
    draw_labels(frame, player, min, max, settings);
}
