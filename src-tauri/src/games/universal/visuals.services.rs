use super::combat::{
    CameraAccess, CombatFrame, CombatTargetChannel, combat_fov_radius_pixels, resolve_fov_anchor,
};
use super::*;
use crate::games::game_runtime::GameFrameSource;
use crate::state::GameProfile;

mod visual_labels {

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
}
mod visual_render {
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
            project_players(players, matrix, bounds, settings.esp.indicator)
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
        let legacy_combat_overlay =
            settings.combat_v2.runtime_mode != UniversalCombatRuntimeMode::V2;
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
            draw_fov(frame, combat_frame, fov);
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

    pub(in super::super) fn draw_fov(
        frame: &mut RenderFrame,
        combat_frame: &CombatFrame,
        fov: &crate::settings::UniversalFovSettings,
    ) {
        let Some(radius) = combat_fov_radius_pixels(combat_frame, fov) else {
            return;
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
        if !point_on_screen(projection.center, bounds)
            && !crate::games::esp::Frustum::new(matrix).intersects_player(player)
        {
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
        let (min, max) = projected_avatar_bounds(player, matrix, bounds)
            .unwrap_or((projection.min, projection.max));
        if max.x < 0.0 || max.y < 0.0 || min.x > bounds.width as f32 || min.y > bounds.height as f32
        {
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
}
mod visual_shapes {

    use super::*;

    pub(super) fn draw_offscreen_indicator(
        commands: &mut Vec<DrawCommand>,
        target: Vec2,
        bounds: WindowBounds,
        color: [u8; 4],
    ) {
        if !target.x.is_finite() || !target.y.is_finite() || bounds.width < 40 || bounds.height < 40
        {
            return;
        }
        let center = screen_center(bounds);
        let delta = Vec2 {
            x: target.x - center.x,
            y: target.y - center.y,
        };
        let length = (delta.x * delta.x + delta.y * delta.y).sqrt();
        if length <= f32::EPSILON {
            return;
        }
        let direction = Vec2 {
            x: delta.x / length,
            y: delta.y / length,
        };
        let horizontal = (center.x - 18.0) / direction.x.abs().max(0.0001);
        let vertical = (center.y - 18.0) / direction.y.abs().max(0.0001);
        let scale = horizontal.min(vertical);
        let anchor = Vec2 {
            x: center.x + direction.x * scale,
            y: center.y + direction.y * scale,
        };
        let perpendicular = Vec2 {
            x: -direction.y,
            y: direction.x,
        };
        let base = Vec2 {
            x: anchor.x - direction.x * 5.0,
            y: anchor.y - direction.y * 5.0,
        };
        commands.push(DrawCommand::Polygon {
            points: vec![
                Vec2 {
                    x: anchor.x + direction.x * 7.0,
                    y: anchor.y + direction.y * 7.0,
                },
                Vec2 {
                    x: base.x + perpendicular.x * 5.0,
                    y: base.y + perpendicular.y * 5.0,
                },
                Vec2 {
                    x: base.x - perpendicular.x * 5.0,
                    y: base.y - perpendicular.y * 5.0,
                },
            ],
            color,
            filled: true,
            thickness: 1.0,
        });
    }

    pub(super) fn draw_tracer(
        commands: &mut Vec<DrawCommand>,
        top: Vec2,
        bottom: Vec2,
        bounds: WindowBounds,
        color: [u8; 4],
    ) {
        commands.push(DrawCommand::Line {
            start: Vec2 {
                x: bounds.width as f32 * 0.5,
                y: bounds.height as f32,
            },
            end: Vec2 {
                x: top.x,
                y: bottom.y,
            },
            color,
            thickness: 1.0,
        });
    }
}

use visual_labels::*;
use visual_shapes::*;

#[allow(clippy::too_many_arguments)]
pub(crate) fn update_runtime(
    engine: &mut UniversalEngine,
    process: &TargetProcess,
    workspace: usize,
    render_engine: usize,
    local_root_address: usize,
    players: &[PlayerData],
    local_preview: Option<&PlayerData>,
    world_generation: u64,
    world_updated_at_ms: u64,
    local_position: Vec3,
    settings: &UniversalSettings,
    settings_revision: u64,
    activity: UniversalActivity,
    input_allowed: bool,
    authenticated: bool,
    focused: bool,
    menu_open: bool,
    ping_ms: Option<f32>,
    ping_sampled_at: Option<Instant>,
    bounds: WindowBounds,
    visibility_interval: Duration,
    intent_max_age: Duration,
    render_interval: Duration,
    control_interval: Duration,
    now: Instant,
) -> Result<UniversalStateDto, String> {
    let viewport = engine
        .viewport
        .sample(process, render_engine, bounds, now)?;
    let matrix = viewport.matrix;
    let crosshair = viewport.anchor;
    if viewport.mode_changed {
        engine.clear_aim_lock();
        engine.trigger_target = None;
        engine.trigger_started = None;
        engine.trigger_fired = None;
        engine.mouse_remainder = Vec2::default();
        engine.last_aim_update = None;
    }
    engine.last_viewport = Some(viewport);
    let camera = process
        .read::<usize>(workspace + offsets::workspace::__current_camera)
        .ok()
        .filter(|address| *address != 0)
        .map(|address| CameraAccess { process, address });
    let camera_position = camera.and_then(|camera| {
        process
            .read::<Vec3>(camera.address + offsets::camera::__position)
            .ok()
    });
    let locked = engine.locked_player_key();
    let (players, visibility) = if visibility_required(settings, activity) {
        engine.visibility.update(
            process,
            workspace,
            local_root_address,
            players,
            camera_position,
            locked,
            visibility_interval,
            now,
        )
    } else {
        engine.visibility.idle(players, now)
    };
    engine
        .exact_scene
        .prepare(process, &players, local_preview, &settings.esp);
    let players = std::sync::Arc::<[PlayerData]>::from(players);
    engine.update(
        &players,
        world_generation,
        world_updated_at_ms,
        local_position,
        matrix,
        bounds,
        crosshair,
        process,
        camera,
        settings,
        settings_revision,
        activity,
        input_allowed,
        authenticated,
        focused,
        menu_open,
        ping_ms,
        ping_sampled_at,
        visibility,
        intent_max_age,
        render_interval,
        control_interval,
        now,
    );
    apply_exact_stats(&mut engine.state, engine.exact_scene.stats());
    let state = engine.state.clone();
    engine.render_players = Some((world_generation, players));
    Ok(state)
}

pub(crate) fn build_runtime_frame(
    engine: &mut UniversalEngine,
    source: Option<&GameFrameSource>,
    local_preview: Option<&PlayerData>,
    settings: &UniversalSettings,
    ability_esp: &crate::settings::BladeBallEspSettings,
    blade_ball_active: bool,
    bounds: WindowBounds,
    cursor: Option<Vec2>,
) -> RenderFrame {
    let source = source.filter(|source| {
        source.profile == GameProfile::Universal
            && source.roster_sequence != 0
            && source.roster.sequence == source.roster_sequence
            && source.bounds == bounds
    });
    let players = source
        .map(|source| source.roster.players.as_ref())
        .unwrap_or(&[]);
    let matrix = source
        .map(|source| source.view_projection)
        .or_else(|| {
            engine
                .last_viewport
                .filter(|viewport| viewport.bounds == bounds)
                .map(|viewport| viewport.matrix)
        })
        .unwrap_or_default();
    let (geometry, geometry_generation) = engine.visibility.exact_geometry();
    let exact = engine.exact_scene.build(
        players,
        local_preview,
        matrix,
        geometry,
        geometry_generation,
        &settings.esp,
    );
    apply_exact_build(&mut engine.state, &exact);
    let ability_esp_active = blade_ball_active && ability_esp.enabled && ability_esp.ability_esp;
    let projections = if settings.esp.enabled || ability_esp_active {
        project_players(
            players,
            matrix,
            bounds,
            settings.esp.enabled && settings.esp.indicator,
        )
    } else {
        Vec::new()
    };
    let mut frame = build_frame_with_exact(
        &projections,
        matrix,
        bounds,
        settings,
        &engine.state,
        cursor,
        &exact.players,
    );
    if let Some(combat_frame) = engine.combat_frame_v2.as_ref() {
        draw_combat_v2_overlay(&mut frame, combat_frame, settings, &engine.state);
    }
    if ability_esp_active {
        crate::games::bladeball::ability_esp::draw_frame(
            &mut frame,
            &projections,
            bounds,
            ability_esp,
        );
    }
    frame.exact_scene = exact.scene;
    frame
}

fn apply_exact_build(state: &mut UniversalStateDto, exact: &ExactSceneBuild) {
    state.exact_scene_ready = exact.scene.is_some();
    state.exact_players = exact.players.len();
    state.exact_parts = exact.parts;
    state.exact_mesh_parts = exact.mesh_parts;
    state.exact_block_parts = exact.block_parts;
    apply_exact_stats(
        state,
        ExactSceneStats {
            pending: exact.pending,
            assets: exact.assets,
            failed: exact.failed,
            mapped: exact.mapped,
            scan_status: exact.scan_status,
            asset_error: exact.asset_error.clone(),
        },
    );
}

fn apply_exact_stats(state: &mut UniversalStateDto, stats: ExactSceneStats) {
    state.exact_assets_pending = stats.pending;
    state.exact_assets_loaded = stats.assets;
    state.exact_assets_failed = stats.failed;
    state.exact_parts_mapped = stats.mapped;
    state.exact_scan_status = stats.scan_status.to_string();
    state.exact_asset_error = stats.asset_error;
}

#[cfg(test)]
pub(super) use visual_render::build_frame;
use visual_render::build_frame_with_exact;
pub(super) use visual_render::{draw_combat_v2_overlay, draw_fov};
