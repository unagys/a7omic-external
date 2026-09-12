use super::combat::{
    CameraAccess, CombatFrame, CombatTargetChannel, TargetingTelemetryDto,
    combat_fov_radius_pixels, resolve_fov_anchor,
};
use super::*;
use crate::games::game_runtime::GameFrameSource;

mod visual_labels {

    use super::*;

    pub(super) fn draw_labels(
        frame: &mut RenderFrame,
        player: &PlayerData,
        min: Vec2,
        max: Vec2,
        settings: &UniversalEspSettings,
    ) {
        let start = frame.commands.len();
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
                detail: detail_label(player, settings),
                text_color,
                text_size: Some(settings.font_size),
                text_outline: settings.text_outline,
            },
        );
        style_text(frame, start, settings);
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

    fn detail_label(player: &PlayerData, settings: &UniversalEspSettings) -> Option<String> {
        let weapon = settings.weapons.then(|| {
            player
                .equipped_tool
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .unwrap_or("Unarmed")
        });
        let team = settings.team_label.then(|| {
            player
                .team_name
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .unwrap_or("No team")
        });
        match (weapon, team) {
            (Some(weapon), Some(team)) => Some(format!("{weapon} · {team}")),
            (Some(weapon), None) => Some(weapon.to_string()),
            (None, Some(team)) => Some(team.to_string()),
            (None, None) => None,
        }
    }

    fn style_text(frame: &mut RenderFrame, start: usize, settings: &UniversalEspSettings) {
        let font = if settings.font == "inter" {
            crate::shared::frame::TextFont::Inter
        } else {
            crate::shared::frame::TextFont::InterMedium
        };
        for command in &mut frame.commands[start..] {
            if let DrawCommand::TextLine {
                font: command_font, ..
            } = command
            {
                *command_font = font;
            }
        }
        if !settings.text_shadow {
            return;
        }
        let tail = frame.commands.split_off(start);
        for command in tail {
            if let DrawCommand::TextLine {
                position,
                segments,
                size,
                ..
            } = &command
            {
                frame.commands.push(DrawCommand::TextLine {
                    position: Vec2 {
                        x: position.x + 1.0,
                        y: position.y + 1.0,
                    },
                    segments: segments
                        .iter()
                        .map(|segment| crate::shared::frame::TextSegment {
                            text: segment.text.clone(),
                            color: [0, 0, 0, 180],
                        })
                        .collect(),
                    size: *size,
                    font,
                    centered: true,
                    outline: false,
                });
            }
            frame.commands.push(command);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn detail_label_preserves_single_and_combined_values() {
            let player = PlayerData {
                equipped_tool: Some("  Sword  ".to_string()),
                team_name: Some("  Red  ".to_string()),
                ..Default::default()
            };
            let mut settings = UniversalEspSettings::default();

            assert_eq!(detail_label(&player, &settings), None);
            settings.weapons = true;
            assert_eq!(detail_label(&player, &settings).as_deref(), Some("Sword"));
            settings.weapons = false;
            settings.team_label = true;
            assert_eq!(detail_label(&player, &settings).as_deref(), Some("Red"));
            settings.weapons = true;
            assert_eq!(
                detail_label(&player, &settings).as_deref(),
                Some("Sword · Red")
            );
        }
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
        let target = validated_target(players, state.combat_v2_telemetry.as_ref());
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
            target,
        )
    }

    #[derive(Clone, Copy)]
    pub(in super::super) struct ValidatedTarget<'a> {
        pub(super) key: PlayerKey,
        pub(super) telemetry: &'a TargetingTelemetryDto,
    }

    pub(in super::super) fn validated_target<'a>(
        players: &[PlayerData],
        telemetry: Option<&'a TargetingTelemetryDto>,
    ) -> Option<ValidatedTarget<'a>> {
        let telemetry = telemetry?;
        let key = telemetry_target_key(telemetry)?;
        players
            .iter()
            .any(|player| player.key == key)
            .then_some(ValidatedTarget { key, telemetry })
    }

    pub(super) fn build_frame_with_exact(
        players: &[ProjectedPlayer<'_>],
        matrix: Mat4,
        bounds: WindowBounds,
        settings: &UniversalSettings,
        state: &UniversalStateDto,
        cursor: Option<Vec2>,
        exact_players: &HashSet<PlayerKey>,
        target: Option<ValidatedTarget<'_>>,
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
        crate::shared::render::draw_crosshair_with_target(
            &mut frame,
            bounds,
            &settings.utilities.crosshair,
            target.is_some(),
        );
        if !settings.esp.enabled {
            return frame;
        }
        if settings.esp.indicator && settings.esp.offscreen_style == "avatar_chip" {
            crate::shared::avatar_cache::request(
                players.iter().filter_map(|player| player.player.user_id),
            );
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
                cursor,
                target.is_some_and(|target| target.key == player.player.key),
            );
        }
        draw_target_overlay(
            &mut frame,
            bounds,
            &settings.esp,
            target.map(|target| target.telemetry),
        );
        frame
    }

    pub(in super::super) fn draw_combat_v2_overlay(
        frame: &mut RenderFrame,
        combat_frame: &CombatFrame,
        settings: &UniversalSettings,
        target: Option<ValidatedTarget<'_>>,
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

        let Some(telemetry) = target.map(|target| target.telemetry) else {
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
                color: with_alpha(
                    parse_color(&fov.color),
                    (fov.opacity.clamp(0.0, 1.0) * 28.0).round() as u8,
                ),
            });
        }
        if fov.glow {
            frame.commands.push(DrawCommand::Circle {
                center,
                radius,
                color: with_alpha(
                    parse_color(&fov.glow_color),
                    (fov.opacity.clamp(0.0, 1.0) * 90.0).round() as u8,
                ),
                thickness: fov.glow_thickness.max(1.0) + 3.0,
            });
        }
        frame.commands.push(DrawCommand::Circle {
            center,
            radius,
            color: with_alpha(
                parse_color(&fov.color),
                (fov.opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
            ),
            thickness: fov.thickness,
        });
    }

    pub(super) fn draw_player(
        frame: &mut RenderFrame,
        player: &PlayerData,
        projection: crate::games::esp::CoreProjection,
        matrix: Mat4,
        bounds: WindowBounds,
        settings: &UniversalEspSettings,
        _exact: bool,
        cursor: Option<Vec2>,
        targeted: bool,
    ) {
        let chams_active = chams_layers_enabled(settings);
        if player.health <= 0.0
            || player.control.in_lobby == Some(true)
            || player.control.ignored
            || (player.control.friend && settings.ignore_friends)
            || (player.filtered_teammate() && !settings.team_esp)
            || (!player.filtered_teammate() && !settings.enemy_esp)
            || (!settings.render_bots && player.filtered_bot())
            || player.distance > settings.max_distance
            || (settings.wallcheck && !chams_active && player.visible != Some(false))
        {
            return;
        }
        let fade = fade_alpha(player.distance, settings);
        let color = player_color(player, settings, targeted);
        if !point_on_screen(projection.center, bounds)
            && !crate::games::esp::Frustum::new(matrix).intersects_player(player)
        {
            if settings.indicator {
                draw_offscreen_indicator(
                    &mut frame.commands,
                    player,
                    projection.center,
                    bounds,
                    scale_color(color, fade * settings.arrow_opacity),
                    settings,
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
                    player,
                    projection.center,
                    bounds,
                    scale_color(color, fade * settings.arrow_opacity),
                    settings,
                );
            }
            return;
        }

        let start = frame.commands.len();
        let legacy_wallcheck = settings.wallcheck && !chams_active;
        if !legacy_wallcheck && settings.box_enabled {
            draw_box(&mut frame.commands, min, max, color, settings);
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
        if !legacy_wallcheck && settings.skeleton {
            crate::shared::render::draw_skeleton_with_thickness(
                &mut frame.commands,
                player,
                matrix,
                bounds,
                color,
                settings.skeleton_thickness,
            );
        }
        if !legacy_wallcheck && (settings.head_dot || settings.joint_dots) {
            draw_skeleton_dots(&mut frame.commands, player, matrix, bounds, color, settings);
        }
        if !legacy_wallcheck && settings.look_direction {
            draw_look_direction(&mut frame.commands, player, matrix, bounds, color, settings);
        }
        if settings.tracers {
            draw_tracer(
                &mut frame.commands,
                projection.bottom,
                bounds,
                cursor,
                color,
                &settings.tracer_origin,
                settings.tracer_thickness,
            );
        }
        if settings.snapline {
            frame.commands.push(DrawCommand::Line {
                start: screen_center(bounds),
                end: projection.center,
                color,
                thickness: settings.tracer_thickness,
            });
        }
        draw_labels(frame, player, min, max, settings);
        scale_commands_alpha(&mut frame.commands[start..], fade);
    }

    fn player_color(
        player: &PlayerData,
        settings: &UniversalEspSettings,
        targeted: bool,
    ) -> [u8; 4] {
        if targeted && settings.target_highlight {
            parse_color(&settings.target_color)
        } else if player.filtered_teammate() {
            parse_color(&settings.team_color)
        } else if player.visible == Some(false) {
            parse_color(&settings.not_visible_color)
        } else {
            parse_color(&settings.visible_color)
        }
    }

    fn telemetry_target_key(telemetry: &TargetingTelemetryDto) -> Option<PlayerKey> {
        Some(PlayerKey {
            player_address: telemetry.target_player_address?,
            generation: telemetry.target_generation?,
        })
    }

    fn fade_alpha(distance: f32, settings: &UniversalEspSettings) -> f32 {
        if distance <= settings.fade_distance || settings.fade_distance >= settings.max_distance {
            return 1.0;
        }
        ((settings.max_distance - distance) / (settings.max_distance - settings.fade_distance))
            .clamp(0.0, 1.0)
    }

    fn draw_box(
        commands: &mut Vec<DrawCommand>,
        min: Vec2,
        max: Vec2,
        color: [u8; 4],
        settings: &UniversalEspSettings,
    ) {
        if settings.box_filled {
            commands.push(DrawCommand::FilledRoundedRect {
                min,
                max,
                radius: 0.0,
                color: with_alpha(
                    color,
                    (settings.box_fill_opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
                ),
            });
        }
        if settings.box_type == "corner" {
            if settings.box_outline {
                crate::shared::render::draw_corner_box(
                    commands,
                    min,
                    max,
                    [0, 0, 0, 210],
                    settings.box_thickness + 2.0,
                );
            }
            crate::shared::render::draw_corner_box(
                commands,
                min,
                max,
                color,
                settings.box_thickness,
            );
        } else {
            if settings.box_outline {
                commands.push(DrawCommand::Rect {
                    min,
                    max,
                    color: [0, 0, 0, 210],
                    thickness: settings.box_thickness + 2.0,
                });
            }
            commands.push(DrawCommand::Rect {
                min,
                max,
                color,
                thickness: settings.box_thickness,
            });
        }
    }

    fn draw_skeleton_dots(
        commands: &mut Vec<DrawCommand>,
        player: &PlayerData,
        matrix: Mat4,
        bounds: WindowBounds,
        color: [u8; 4],
        settings: &UniversalEspSettings,
    ) {
        let names = crate::shared::render::skeleton_joints(player);
        let mut drawn = HashSet::new();
        for (name, position) in names {
            if !drawn.insert(name) || name == "Head" && !settings.head_dot {
                continue;
            }
            if name != "Head" && !settings.joint_dots {
                continue;
            }
            let Some(point) =
                world_to_screen(position, matrix, bounds.width as f32, bounds.height as f32)
            else {
                continue;
            };
            commands.push(DrawCommand::FilledCircle {
                center: point,
                radius: if name == "Head" { 3.0 } else { 2.0 },
                color,
            });
        }
    }

    fn draw_look_direction(
        commands: &mut Vec<DrawCommand>,
        player: &PlayerData,
        matrix: Mat4,
        bounds: WindowBounds,
        color: [u8; 4],
        settings: &UniversalEspSettings,
    ) {
        let Some((position, rotation)) = [
            "__PreviewLookOrigin",
            "Head",
            "HumanoidRootPart",
            "UpperTorso",
            "Torso",
        ]
        .iter()
        .find_map(|name| {
            Some((
                *player.parts.get(*name)?,
                *player.part_rotations.get(*name)?,
            ))
        }) else {
            return;
        };
        let Some(start) =
            world_to_screen(position, matrix, bounds.width as f32, bounds.height as f32)
        else {
            return;
        };
        let forward = Vec3 {
            x: -rotation.data[2],
            y: -rotation.data[5],
            z: -rotation.data[8],
        };
        let Some(projected) = world_to_screen(
            Vec3 {
                x: position.x + forward.x,
                y: position.y + forward.y,
                z: position.z + forward.z,
            },
            matrix,
            bounds.width as f32,
            bounds.height as f32,
        ) else {
            return;
        };
        let delta = Vec2 {
            x: projected.x - start.x,
            y: projected.y - start.y,
        };
        let length = (delta.x * delta.x + delta.y * delta.y).sqrt();
        if !length.is_finite() || length <= f32::EPSILON {
            return;
        }
        commands.push(DrawCommand::Line {
            start,
            end: Vec2 {
                x: start.x + delta.x / length * settings.direction_length,
                y: start.y + delta.y / length * settings.direction_length,
            },
            color,
            thickness: settings.skeleton_thickness,
        });
    }

    pub(super) fn draw_target_overlay(
        frame: &mut RenderFrame,
        bounds: WindowBounds,
        settings: &UniversalEspSettings,
        telemetry: Option<&TargetingTelemetryDto>,
    ) {
        let Some(telemetry) = telemetry else {
            return;
        };
        let color = parse_color(&settings.target_color);
        if settings.target_line
            && let Some(point) = telemetry.current_screen_point
        {
            frame.commands.push(DrawCommand::Line {
                start: screen_center(bounds),
                end: point,
                color,
                thickness: settings.tracer_thickness,
            });
        }
        if settings.target_part_dot
            && let Some(point) = telemetry.current_screen_point
        {
            frame.commands.push(DrawCommand::FilledCircle {
                center: point,
                radius: 4.0,
                color,
            });
        }
        if settings.prediction_dot
            && let Some(point) = telemetry.predicted_screen_point
        {
            frame.commands.push(DrawCommand::FilledCircle {
                center: point,
                radius: 3.0,
                color,
            });
        }
    }

    fn scale_commands_alpha(commands: &mut [DrawCommand], scale: f32) {
        for command in commands {
            match command {
                DrawCommand::TextLine { segments, .. } => {
                    for segment in segments {
                        segment.color = scale_color(segment.color, scale);
                    }
                }
                DrawCommand::Line { color, .. }
                | DrawCommand::Rect { color, .. }
                | DrawCommand::FilledRoundedRect { color, .. }
                | DrawCommand::FilledMesh { color, .. }
                | DrawCommand::Circle { color, .. }
                | DrawCommand::FilledCircle { color, .. }
                | DrawCommand::Polygon { color, .. } => *color = scale_color(*color, scale),
                DrawCommand::AvatarCircle { alpha, .. }
                | DrawCommand::TextureRect { alpha, .. } => {
                    *alpha = ((*alpha as f32) * scale.clamp(0.0, 1.0)).round() as u8;
                }
            }
        }
    }

    fn scale_color(mut color: [u8; 4], scale: f32) -> [u8; 4] {
        color[3] = ((color[3] as f32) * scale.clamp(0.0, 1.0)).round() as u8;
        color
    }
}

pub(super) fn build_preview_frame(
    player: &PlayerData,
    projection: crate::games::esp::CoreProjection,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &UniversalEspSettings,
    targeted: bool,
    current_point: Option<Vec2>,
    predicted_point: Option<Vec2>,
) -> RenderFrame {
    let mut frame = RenderFrame {
        width: bounds.width,
        height: bounds.height,
        commands: Vec::new(),
        exact_scene: None,
        world_scene: None,
    };

    visual_render::draw_player(
        &mut frame, player, projection, matrix, bounds, settings, false, None, targeted,
    );
    if targeted {
        let telemetry = TargetingTelemetryDto {
            current_screen_point: current_point,
            predicted_screen_point: predicted_point,
            ..Default::default()
        };

        visual_render::draw_target_overlay(&mut frame, bounds, settings, Some(&telemetry));
    }
    frame
}
mod visual_shapes {

    use super::*;

    #[derive(Clone, Copy)]
    struct OffscreenBasis {
        anchor: Vec2,
        direction: Vec2,
        perpendicular: Vec2,
        size: f32,
    }

    pub(super) fn draw_offscreen_indicator(
        commands: &mut Vec<DrawCommand>,
        player: &PlayerData,
        target: Vec2,
        bounds: WindowBounds,
        color: [u8; 4],
        settings: &UniversalEspSettings,
    ) {
        let extent = match settings.offscreen_style.as_str() {
            "avatar_chip" => settings.arrow_size * 4.4,
            "segmented_arc" => settings.arrow_size * 5.4,
            _ => settings.arrow_size * 3.0,
        };
        let Some(basis) = offscreen_basis(
            target,
            bounds,
            settings.arrow_size,
            settings.arrow_distance,
            extent,
        ) else {
            return;
        };

        match settings.offscreen_style.as_str() {
            "avatar_chip" => draw_avatar_chip(commands, player, basis, color, settings),
            "segmented_arc" => draw_segmented_arc(commands, player, basis, color, settings),
            _ => draw_minimal_chevron(commands, player, basis, color, settings),
        }
    }

    fn offscreen_basis(
        target: Vec2,
        bounds: WindowBounds,
        size: f32,
        distance: f32,
        extent: f32,
    ) -> Option<OffscreenBasis> {
        if !target.x.is_finite() || !target.y.is_finite() || bounds.width < 40 || bounds.height < 40
        {
            return None;
        }
        let center = screen_center(bounds);
        let delta = Vec2 {
            x: target.x - center.x,
            y: target.y - center.y,
        };
        let length = (delta.x * delta.x + delta.y * delta.y).sqrt();
        if length <= f32::EPSILON {
            return None;
        }
        let direction = Vec2 {
            x: delta.x / length,
            y: delta.y / length,
        };
        let half_short_edge = center.x.min(center.y);
        let size = size.clamp(4.0, (half_short_edge / 6.0).max(4.0));
        let margin = (distance.max(0.0) + extent.max(size))
            .max(1.0)
            .min((half_short_edge - 1.0).max(1.0));
        let horizontal = (center.x - margin).max(0.0) / direction.x.abs().max(0.0001);
        let vertical = (center.y - margin).max(0.0) / direction.y.abs().max(0.0001);
        let scale = horizontal.min(vertical);
        let anchor = Vec2 {
            x: center.x + direction.x * scale,
            y: center.y + direction.y * scale,
        };
        let perpendicular = Vec2 {
            x: -direction.y,
            y: direction.x,
        };

        Some(OffscreenBasis {
            anchor,
            direction,
            perpendicular,
            size,
        })
    }

    fn draw_minimal_chevron(
        commands: &mut Vec<DrawCommand>,
        player: &PlayerData,
        basis: OffscreenBasis,
        color: [u8; 4],
        settings: &UniversalEspSettings,
    ) {
        let tip = add(basis.anchor, mul(basis.direction, basis.size * 0.82));
        let base = add(basis.anchor, mul(basis.direction, -basis.size * 0.56));
        let left = add(base, mul(basis.perpendicular, basis.size * 1.08));
        let right = add(base, mul(basis.perpendicular, -basis.size * 1.08));
        let glow = fade_color(color, 0.58);
        for end in [left, right] {
            commands.push(DrawCommand::Line {
                start: tip,
                end,
                color: glow,
                thickness: 7.0,
            });
        }
        for end in [left, right] {
            commands.push(DrawCommand::Line {
                start: tip,
                end,
                color: [255, 255, 255, color[3]],
                thickness: 3.0,
            });
        }
        draw_distance_pill(
            commands,
            player,
            add(
                basis.anchor,
                mul(basis.direction, -(basis.size * 3.0 + 22.0)),
            ),
            color,
            settings,
        );
    }

    fn draw_avatar_chip(
        commands: &mut Vec<DrawCommand>,
        player: &PlayerData,
        basis: OffscreenBasis,
        color: [u8; 4],
        settings: &UniversalEspSettings,
    ) {
        let radius = basis.size * 2.92;
        let ring_width = (basis.size * 0.42).max(3.0);
        let health = health_ratio(player);
        commands.push(DrawCommand::FilledCircle {
            center: basis.anchor,
            radius: radius + ring_width,
            color: [8, 10, 13, color[3].saturating_mul(3) / 4],
        });
        commands.push(DrawCommand::AvatarCircle {
            center: basis.anchor,
            radius: radius - ring_width,
            alpha: color[3],
            image: crate::shared::avatar_cache::cached_image(player.user_id),
            fallback_color: [22, 25, 31, color[3]],
        });
        commands.push(DrawCommand::Circle {
            center: basis.anchor,
            radius,
            color: [74, 78, 88, color[3].saturating_mul(3) / 4],
            thickness: ring_width,
        });
        let segments = 32;
        let visible = (segments as f32 * health).round() as usize;
        let health_color = fade_color(
            parse_color(&settings.health_bar_color),
            color[3] as f32 / 255.0,
        );
        for index in 0..visible {
            let start_angle = -std::f32::consts::FRAC_PI_2
                + std::f32::consts::TAU * index as f32 / segments as f32;
            let end_angle = -std::f32::consts::FRAC_PI_2
                + std::f32::consts::TAU * (index as f32 + 0.82) / segments as f32;
            commands.push(DrawCommand::Line {
                start: circle_point(basis.anchor, radius, start_angle),
                end: circle_point(basis.anchor, radius, end_angle),
                color: health_color,
                thickness: ring_width,
            });
        }
        let arrow_base = add(basis.anchor, mul(basis.direction, radius * 0.82));
        let arrow_tip = add(
            basis.anchor,
            mul(basis.direction, radius + basis.size * 1.62),
        );
        commands.push(DrawCommand::Polygon {
            points: vec![
                arrow_tip,
                add(arrow_base, mul(basis.perpendicular, basis.size * 0.92)),
                add(arrow_base, mul(basis.perpendicular, -basis.size * 0.92)),
            ],
            color,
            filled: true,
            thickness: 1.0,
        });
        commands.push(DrawCommand::Polygon {
            points: vec![
                arrow_tip,
                add(arrow_base, mul(basis.perpendicular, basis.size * 0.92)),
                add(arrow_base, mul(basis.perpendicular, -basis.size * 0.92)),
            ],
            color: [255, 255, 255, color[3].saturating_mul(3) / 4],
            filled: false,
            thickness: 1.2,
        });
        let inward = add(
            basis.anchor,
            mul(basis.direction, -(radius + basis.size * 2.35)),
        );
        draw_distance_pill(commands, player, inward, color, settings);
        if settings.health_bar {
            draw_offscreen_health(
                commands,
                inward,
                basis.perpendicular,
                health,
                health_color,
                color[3],
            );
        }
    }

    fn draw_segmented_arc(
        commands: &mut Vec<DrawCommand>,
        player: &PlayerData,
        basis: OffscreenBasis,
        color: [u8; 4],
        settings: &UniversalEspSettings,
    ) {
        let center = add(basis.anchor, mul(basis.direction, -basis.size * 0.45));
        let inner = basis.size * 3.55;
        let outer = basis.size * 4.65;
        let half_width = 5.5_f32.to_radians();
        for index in 0..9 {
            let angle = (-64.0 + index as f32 * 16.0).to_radians();
            let points = vec![
                arc_point(center, basis, inner, angle - half_width),
                arc_point(center, basis, outer, angle - half_width),
                arc_point(center, basis, outer, angle + half_width),
                arc_point(center, basis, inner, angle + half_width),
            ];
            let strength = 0.34 + (1.0 - (index as f32 - 4.0).abs() / 4.0) * 0.66;
            commands.push(DrawCommand::Polygon {
                points: points.clone(),
                color: fade_color(color, strength * 0.48),
                filled: false,
                thickness: 5.0,
            });
            commands.push(DrawCommand::Polygon {
                points,
                color: fade_color(color, strength),
                filled: true,
                thickness: 1.0,
            });
        }
        let arrow_base = add(center, mul(basis.direction, basis.size * 0.65));
        let arrow_tip = add(center, mul(basis.direction, basis.size * 2.75));
        commands.push(DrawCommand::Polygon {
            points: vec![
                arrow_tip,
                add(arrow_base, mul(basis.perpendicular, basis.size * 1.22)),
                add(arrow_base, mul(basis.perpendicular, -basis.size * 1.22)),
            ],
            color,
            filled: true,
            thickness: 1.0,
        });
        draw_distance_pill(
            commands,
            player,
            add(center, mul(basis.direction, -(outer + 30.0))),
            color,
            settings,
        );
    }

    fn draw_distance_pill(
        commands: &mut Vec<DrawCommand>,
        player: &PlayerData,
        center: Vec2,
        color: [u8; 4],
        settings: &UniversalEspSettings,
    ) {
        if !settings.distance {
            return;
        }
        let text = format!("{:.0} studs", player.distance.max(0.0));
        let font_size = settings.font_size.clamp(9.0, 12.0);
        let width = text.chars().count() as f32 * font_size * 0.56 + 16.0;
        let height = font_size + 9.0;
        commands.push(DrawCommand::FilledRoundedRect {
            min: Vec2 {
                x: center.x - width * 0.5,
                y: center.y - height * 0.5,
            },
            max: Vec2 {
                x: center.x + width * 0.5,
                y: center.y + height * 0.5,
            },
            radius: height * 0.5,
            color: [8, 9, 10, color[3].saturating_mul(9) / 10],
        });
        commands.push(DrawCommand::TextLine {
            position: Vec2 {
                x: center.x,
                y: center.y + font_size * 0.38,
            },
            segments: vec![crate::shared::frame::TextSegment {
                text,
                color: fade_color(parse_color(&settings.text_color), color[3] as f32 / 255.0),
            }],
            size: font_size,
            font: offscreen_font(settings),
            centered: true,
            outline: settings.text_outline,
        });
    }

    fn draw_offscreen_health(
        commands: &mut Vec<DrawCommand>,
        center: Vec2,
        axis: Vec2,
        health: f32,
        color: [u8; 4],
        alpha: u8,
    ) {
        let width = 68.0;
        let height = 7.0;
        let bar_center = Vec2 {
            x: center.x + axis.x * 17.0,
            y: center.y + axis.y * 17.0,
        };
        let min = Vec2 {
            x: bar_center.x - width * 0.5,
            y: bar_center.y - height * 0.5,
        };
        commands.push(DrawCommand::FilledRoundedRect {
            min,
            max: Vec2 {
                x: min.x + width,
                y: min.y + height,
            },
            radius: height * 0.5,
            color: [48, 52, 60, alpha.saturating_mul(4) / 5],
        });
        commands.push(DrawCommand::FilledRoundedRect {
            min: Vec2 {
                x: min.x + 1.0,
                y: min.y + 1.0,
            },
            max: Vec2 {
                x: min.x + 1.0 + (width - 2.0) * health,
                y: min.y + height - 1.0,
            },
            radius: (height - 2.0) * 0.5,
            color,
        });
    }

    fn health_ratio(player: &PlayerData) -> f32 {
        if player.max_health <= 0.0 {
            return 0.0;
        }
        (player.health / player.max_health).clamp(0.0, 1.0)
    }

    fn offscreen_font(settings: &UniversalEspSettings) -> crate::shared::frame::TextFont {
        if settings.font == "inter" {
            crate::shared::frame::TextFont::Inter
        } else {
            crate::shared::frame::TextFont::InterMedium
        }
    }

    fn fade_color(mut color: [u8; 4], scale: f32) -> [u8; 4] {
        color[3] = (color[3] as f32 * scale.clamp(0.0, 1.0)).round() as u8;
        color
    }

    fn add(left: Vec2, right: Vec2) -> Vec2 {
        Vec2 {
            x: left.x + right.x,
            y: left.y + right.y,
        }
    }

    fn mul(value: Vec2, scale: f32) -> Vec2 {
        Vec2 {
            x: value.x * scale,
            y: value.y * scale,
        }
    }

    fn circle_point(center: Vec2, radius: f32, angle: f32) -> Vec2 {
        Vec2 {
            x: center.x + angle.cos() * radius,
            y: center.y + angle.sin() * radius,
        }
    }

    fn arc_point(center: Vec2, basis: OffscreenBasis, radius: f32, angle: f32) -> Vec2 {
        add(
            center,
            add(
                mul(basis.direction, angle.cos() * radius),
                mul(basis.perpendicular, angle.sin() * radius),
            ),
        )
    }

    pub(super) fn draw_tracer(
        commands: &mut Vec<DrawCommand>,
        bottom: Vec2,
        bounds: WindowBounds,
        cursor: Option<Vec2>,
        color: [u8; 4],
        origin: &str,
        thickness: f32,
    ) {
        let start = match origin {
            "center" => screen_center(bounds),
            "mouse" => cursor.unwrap_or_else(|| screen_center(bounds)),
            _ => Vec2 {
                x: bounds.width as f32 * 0.5,
                y: bounds.height as f32,
            },
        };
        commands.push(DrawCommand::Line {
            start,
            end: bottom,
            color,
            thickness,
        });
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn oversized_arrow_distance_stays_inside_a_small_viewport() {
            let mut commands = Vec::new();
            let bounds = WindowBounds {
                width: 50,
                height: 50,
                ..Default::default()
            };

            draw_offscreen_indicator(
                &mut commands,
                &PlayerData::default(),
                Vec2 { x: 500.0, y: 25.0 },
                bounds,
                [255; 4],
                &UniversalEspSettings {
                    arrow_size: 32.0,
                    arrow_distance: 120.0,
                    distance: false,
                    ..Default::default()
                },
            );

            assert!(commands.iter().all(|command| match command {
                DrawCommand::Line { start, end, .. } => [start, end].iter().all(|point| {
                    point.x >= 0.0
                        && point.x <= bounds.width as f32
                        && point.y >= 0.0
                        && point.y <= bounds.height as f32
                }),
                _ => true,
            }));
        }
    }
}

use visual_labels::*;
use visual_shapes::*;

fn visual_visibility_required(settings: &UniversalSettings, activity: UniversalActivity) -> bool {
    settings.esp.enabled
        || settings.esp.chams_enabled
            && settings.esp.chams_through_walls
            && (settings.esp.chams_fill || settings.esp.chams_outline)
        || visibility_required(settings, activity)
}

#[cfg(test)]
mod visual_visibility_tests {
    use super::*;

    #[test]
    fn active_esp_samples_visibility_for_visible_and_hidden_colors() {
        let mut settings = UniversalSettings::default();

        assert!(!visual_visibility_required(
            &settings,
            UniversalActivity::default()
        ));
        settings.esp.enabled = true;
        settings.esp.wallcheck = false;
        assert!(visual_visibility_required(
            &settings,
            UniversalActivity::default()
        ));
    }
}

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
    let (players, visibility) = if visual_visibility_required(settings, activity) {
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
        source.profile.uses_universal_runtime()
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
    let target =
        visual_render::validated_target(players, engine.state.combat_v2_telemetry.as_ref());
    let (geometry, geometry_generation) = engine.visibility.exact_geometry();
    let exact = engine.exact_scene.build(
        players,
        local_preview,
        matrix,
        geometry,
        geometry_generation,
        &settings.esp,
        target.map(|target| target.key),
    );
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
        target,
    );
    if let Some(combat_frame) = engine.combat_frame_v2.as_ref() {
        draw_combat_v2_overlay(&mut frame, combat_frame, settings, target);
    }
    if ability_esp_active {
        crate::games::bladeball::ability_esp::draw_frame(
            &mut frame,
            &projections,
            bounds,
            ability_esp,
        );
    }
    apply_exact_build(&mut engine.state, &exact);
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

use visual_render::build_frame_with_exact;
#[cfg(test)]
pub(super) use visual_render::{build_frame, validated_target};
pub(super) use visual_render::{draw_combat_v2_overlay, draw_fov};
