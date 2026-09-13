use super::combat::{
    __damage_reticle_lifetime, CameraAccess, CombatFrame, CombatTargetChannel, DamageReticle,
    TargetingTelemetryDto, combat_fov_radius_pixels, resolve_fov_anchor,
};
use super::*;
use crate::games::game_runtime::GameFrameSource;

fn health_color(player: &PlayerData, settings: &UniversalEspSettings) -> [u8; 4] {
    if !settings.health_based_color {
        return parse_color(&settings.health_bar_color);
    }
    let ratio =
        if player.health.is_finite() && player.max_health.is_finite() && player.max_health > 0.0 {
            (player.health / player.max_health).clamp(0.0, 1.0)
        } else {
            0.0
        };
    let low = parse_color(&settings.health_low_color);
    let high = parse_color(&settings.health_high_color);
    let mix = |start: u8, end: u8| {
        (f32::from(start) + (f32::from(end) - f32::from(start)) * ratio).round() as u8
    };
    [
        mix(low[0], high[0]),
        mix(low[1], high[1]),
        mix(low[2], high[2]),
        mix(low[3], high[3]),
    ]
}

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
        let health_color = health_color(player, settings);
        let health_in_pills = settings.health_text && settings.health_text_position == "top";
        draw_player_pills(
            frame,
            min,
            max,
            PlayerPillLabels {
                health: health_in_pills.then_some(player.health),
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
        if settings.health_text && !health_in_pills {
            let (position, centered) = match settings.health_text_position.as_str() {
                "bottom" => (
                    Vec2 {
                        x: (min.x + max.x) * 0.5,
                        y: max.y + settings.font_size + 6.0,
                    },
                    true,
                ),
                "left" => (
                    Vec2 {
                        x: min.x - 12.0,
                        y: (min.y + max.y + settings.font_size) * 0.5,
                    },
                    true,
                ),
                "right" => (
                    Vec2 {
                        x: max.x + 12.0,
                        y: (min.y + max.y + settings.font_size) * 0.5,
                    },
                    true,
                ),
                _ => (
                    Vec2 {
                        x: (min.x + max.x) * 0.5,
                        y: min.y - 8.0,
                    },
                    true,
                ),
            };
            crate::shared::render::push_text_with_outline(
                &mut frame.commands,
                position,
                format!("{:.0}", player.health.max(0.0)),
                health_color,
                centered,
                settings.font_size,
                settings.text_outline,
            );
        }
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
        let font = match settings.font.as_str() {
            "inter" => crate::shared::frame::TextFont::Inter,
            "monospace" => crate::shared::frame::TextFont::Monospace,
            _ => crate::shared::frame::TextFont::InterMedium,
        };
        let tail = frame.commands.split_off(start);
        for mut command in tail {
            if let DrawCommand::TextLine {
                position,
                segments,
                size,
                font: command_font,
                centered,
                ..
            } = &mut command
            {
                *command_font = font;
                if settings.text_gradient {
                    *segments = gradient_segments(
                        segments,
                        parse_color(&settings.text_color),
                        parse_color(&settings.text_gradient_color),
                    );
                }
                let position = *position;
                let size = *size;
                let centered = *centered;
                let segments = segments.clone();
                if settings.text_background {
                    let glyphs = segments
                        .iter()
                        .map(|segment| segment.text.chars().count())
                        .sum::<usize>() as f32;
                    let width = (glyphs * size * 0.56).max(size) + 8.0;
                    let left = if centered {
                        position.x - width * 0.5
                    } else {
                        position.x - 4.0
                    };
                    frame.commands.push(DrawCommand::FilledRoundedRect {
                        min: Vec2 {
                            x: left,
                            y: position.y - size - 3.0,
                        },
                        max: Vec2 {
                            x: left + width,
                            y: position.y + size * 0.3 + 2.0,
                        },
                        radius: 3.0,
                        color: with_alpha(parse_color(&settings.text_background_color), 180),
                    });
                }
                if settings.text_shadow {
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
                        size,
                        font,
                        centered,
                        outline: false,
                    });
                }
            }
            frame.commands.push(command);
        }
    }

    fn gradient_segments(
        segments: &[crate::shared::frame::TextSegment],
        start: [u8; 4],
        end: [u8; 4],
    ) -> Vec<crate::shared::frame::TextSegment> {
        let count = segments
            .iter()
            .map(|segment| segment.text.chars().count())
            .sum::<usize>()
            .max(1);
        let mut index = 0usize;
        let mut output = Vec::with_capacity(count);
        for segment in segments {
            for character in segment.text.chars() {
                let progress = index as f32 / count.saturating_sub(1).max(1) as f32;
                index += 1;
                output.push(crate::shared::frame::TextSegment {
                    text: character.to_string(),
                    color: [
                        (f32::from(start[0]) + (f32::from(end[0]) - f32::from(start[0])) * progress)
                            .round() as u8,
                        (f32::from(start[1]) + (f32::from(end[1]) - f32::from(start[1])) * progress)
                            .round() as u8,
                        (f32::from(start[2]) + (f32::from(end[2]) - f32::from(start[2])) * progress)
                            .round() as u8,
                        segment.color[3],
                    ],
                });
            }
        }
        output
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
    use crate::shared::shared_math::Mat3;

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
            None,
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
        local_key: Option<PlayerKey>,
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
            target.and_then(|target| {
                target
                    .telemetry
                    .predicted_screen_point
                    .or(target.telemetry.current_screen_point)
            }),
        );
        if !settings.esp.enabled && !custom_npc_visuals_enabled(settings) {
            return frame;
        }
        if settings.esp.profile_picture
            || settings.esp.indicator && settings.esp.offscreen_style == "avatar_chip"
        {
            crate::shared::avatar_cache::request(
                players.iter().filter_map(|player| player.player.user_id),
            );
        }
        for player in players {
            let npc_settings = custom_npc_profile(player.player, settings);
            let npc_esp = npc_settings
                .filter(|npc| npc.visuals.enabled)
                .map(custom_npc_esp);
            let player_settings = match npc_settings {
                Some(_) => npc_esp.as_ref(),
                None if settings.esp.enabled => Some(&settings.esp),
                None => None,
            };
            let Some(player_settings) = player_settings else {
                continue;
            };
            draw_player(
                &mut frame,
                player.player,
                player.projection,
                matrix,
                bounds,
                player_settings,
                exact_players.contains(&player.player.key),
                cursor,
                target.is_some_and(|target| target.key == player.player.key),
                local_key == Some(player.player.key),
            );
        }
        if settings.esp.enabled {
            draw_target_overlay(
                &mut frame,
                bounds,
                &settings.esp,
                target.map(|target| target.telemetry),
            );
        }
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

    pub(in super::super) fn draw_damage_reticles<'a>(
        frame: &mut RenderFrame,
        matrix: Mat4,
        bounds: WindowBounds,
        reticles: impl Iterator<Item = &'a DamageReticle>,
        now: Instant,
    ) {
        let lifetime = __damage_reticle_lifetime.as_secs_f32();
        for reticle in reticles {
            let age = now
                .saturating_duration_since(reticle.created_at)
                .as_secs_f32();
            if age >= lifetime {
                continue;
            }
            let Some(point) = world_to_screen(
                reticle.position,
                matrix,
                bounds.width as f32,
                bounds.height as f32,
            )
            .filter(|point| point_on_screen(*point, bounds)) else {
                continue;
            };
            let progress = (age / lifetime).clamp(0.0, 1.0);
            let alpha = ((1.0 - progress) * 255.0).round() as u8;
            let color = [255, 82, 104, alpha];
            let outer = 9.0 + progress * 3.0;
            let inner = 4.0 + progress * 2.0;
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                frame.commands.push(DrawCommand::Line {
                    start: Vec2 {
                        x: point.x + x * inner,
                        y: point.y + y * inner,
                    },
                    end: Vec2 {
                        x: point.x + x * outer,
                        y: point.y + y * outer,
                    },
                    color,
                    thickness: 1.5,
                });
            }
            let rounded = reticle.damage.round();
            let amount = if (reticle.damage - rounded).abs() < 0.05 {
                format!("-{}", rounded as i64)
            } else {
                format!("-{:.1}", reticle.damage)
            };
            let horizontal = (reticle.sequence % 3) as f32 * 8.0 - 8.0;
            frame.commands.push(DrawCommand::TextLine {
                position: Vec2 {
                    x: point.x + horizontal,
                    y: point.y - 16.0 - progress * 28.0,
                },
                segments: vec![crate::shared::frame::TextSegment {
                    text: amount,
                    color,
                }],
                size: 14.0,
                font: crate::shared::frame::TextFont::InterMedium,
                centered: true,
                outline: true,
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
        local: bool,
    ) {
        let chams_active = chams_layers_enabled(settings);
        if player.health <= 0.0
            || player.control.in_lobby == Some(true)
            || player.control.ignored
            || (!local && player.control.friend && settings.ignore_friends)
            || (!local && player.filtered_teammate() && !settings.team_esp)
            || (!local && !player.filtered_teammate() && !settings.enemy_esp)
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
        let (mut min, mut max) = projected_avatar_bounds(player, matrix, bounds)
            .unwrap_or((projection.min, projection.max));
        if settings.sizing_type == "fixed" {
            let height = settings.fixed_height.clamp(24.0, 320.0);
            let width = height * 0.42;
            min = Vec2 {
                x: projection.center.x - width * 0.5,
                y: projection.bottom.y - height,
            };
            max = Vec2 {
                x: projection.center.x + width * 0.5,
                y: projection.bottom.y,
            };
        }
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
            if settings.box_type == "cube" {
                draw_cube_box(
                    &mut frame.commands,
                    player,
                    projection.bottom,
                    matrix,
                    bounds,
                    color,
                    settings,
                );
            } else {
                draw_box(&mut frame.commands, min, max, color, settings);
            }
        }
        if settings.health_bar {
            draw_health_bar(
                &mut frame.commands,
                min,
                max,
                player.health,
                player.max_health,
                health_color(player, settings),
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
        if settings.profile_picture {
            let radius = (settings.font_size * 0.8).clamp(7.0, 16.0);
            frame.commands.push(DrawCommand::AvatarCircle {
                center: Vec2 {
                    x: min.x - radius - 5.0,
                    y: min.y - radius * 0.25,
                },
                radius,
                alpha: 255,
                image: crate::shared::avatar_cache::cached_image(player.user_id),
                fallback_color: [22, 25, 31, 255],
            });
        }
        if settings.glow {
            insert_glow(&mut frame.commands, start, settings);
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

    fn draw_cube_box(
        commands: &mut Vec<DrawCommand>,
        player: &PlayerData,
        anchor: Vec2,
        matrix: Mat4,
        bounds: WindowBounds,
        color: [u8; 4],
        settings: &UniversalEspSettings,
    ) {
        let Some(world) = cube_world_corners(player) else {
            return;
        };
        let Some(mut points) = world
            .into_iter()
            .map(|point| world_to_screen(point, matrix, bounds.width as f32, bounds.height as f32))
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
        if settings.sizing_type == "fixed" {
            scale_cube_points(
                &mut points,
                anchor,
                settings.fixed_height.clamp(24.0, 320.0),
            );
        }
        if settings.box_filled {
            for face in [
                [0, 1, 2, 3],
                [4, 5, 6, 7],
                [0, 1, 5, 4],
                [1, 2, 6, 5],
                [2, 3, 7, 6],
                [3, 0, 4, 7],
            ] {
                commands.push(DrawCommand::Polygon {
                    points: face.into_iter().map(|index| points[index]).collect(),
                    color: with_alpha(color, (settings.box_fill_opacity * 255.0).round() as u8),
                    filled: true,
                    thickness: 1.0,
                });
            }
        }
        for (from, to) in [
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 0),
            (4, 5),
            (5, 6),
            (6, 7),
            (7, 4),
            (0, 4),
            (1, 5),
            (2, 6),
            (3, 7),
        ] {
            if settings.box_outline {
                commands.push(DrawCommand::Line {
                    start: points[from],
                    end: points[to],
                    color: [0, 0, 0, 210],
                    thickness: settings.box_thickness + 2.0,
                });
            }
            commands.push(DrawCommand::Line {
                start: points[from],
                end: points[to],
                color,
                thickness: settings.box_thickness,
            });
        }
    }

    fn scale_cube_points(points: &mut [Vec2], anchor: Vec2, target_height: f32) {
        let minimum = points
            .iter()
            .map(|point| point.y)
            .fold(f32::INFINITY, f32::min);
        let maximum = points
            .iter()
            .map(|point| point.y)
            .fold(f32::NEG_INFINITY, f32::max);
        let height = maximum - minimum;
        if !height.is_finite() || height <= 0.001 {
            return;
        }
        let scale = target_height / height;
        for point in points {
            point.x = anchor.x + (point.x - anchor.x) * scale;
            point.y = anchor.y + (point.y - anchor.y) * scale;
        }
    }

    fn cube_world_corners(player: &PlayerData) -> Option<[Vec3; 8]> {
        let (pivot, basis) = ["HumanoidRootPart", "LowerTorso", "UpperTorso", "Torso"]
            .into_iter()
            .find_map(|name| {
                let position = player.parts.get(name).copied()?;
                let rotation = player.part_rotations.get(name).copied()?;
                valid_rotation(rotation).then_some((position, rotation))
            })
            .or_else(|| {
                player.parts.values().copied().find_map(|position| {
                    finite_vec3(position).then_some((
                        position,
                        Mat3 {
                            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                        },
                    ))
                })
            })?;
        let mut minimum = Vec3 {
            x: f32::INFINITY,
            y: f32::INFINITY,
            z: f32::INFINITY,
        };
        let mut maximum = Vec3 {
            x: f32::NEG_INFINITY,
            y: f32::NEG_INFINITY,
            z: f32::NEG_INFINITY,
        };
        let mut samples = 0usize;
        for (name, position) in &player.parts {
            let Some(size) = player.part_sizes.get(name).copied().filter(|size| {
                finite_vec3(*size)
                    && size.x.abs() > 0.001
                    && size.y.abs() > 0.001
                    && size.z.abs() > 0.001
            }) else {
                continue;
            };
            if !finite_vec3(*position) {
                continue;
            }
            let rotation = player
                .part_rotations
                .get(name)
                .copied()
                .filter(|rotation| valid_rotation(*rotation))
                .unwrap_or(basis);
            let half = Vec3 {
                x: size.x.abs() * 0.5,
                y: size.y.abs() * 0.5,
                z: size.z.abs() * 0.5,
            };
            for x in [-half.x, half.x] {
                for y in [-half.y, half.y] {
                    for z in [-half.z, half.z] {
                        let corner = add_vec3(*position, rotate(rotation, Vec3 { x, y, z }));
                        let local = inverse_rotate(basis, subtract_vec3(corner, pivot));
                        minimum.x = minimum.x.min(local.x);
                        minimum.y = minimum.y.min(local.y);
                        minimum.z = minimum.z.min(local.z);
                        maximum.x = maximum.x.max(local.x);
                        maximum.y = maximum.y.max(local.y);
                        maximum.z = maximum.z.max(local.z);
                        samples += 1;
                    }
                }
            }
        }
        if samples == 0
            || !finite_vec3(minimum)
            || !finite_vec3(maximum)
            || maximum.x - minimum.x <= 0.001
            || maximum.y - minimum.y <= 0.001
            || maximum.z - minimum.z <= 0.001
        {
            return None;
        }
        Some([
            oriented_corner(pivot, basis, minimum.x, minimum.y, minimum.z),
            oriented_corner(pivot, basis, maximum.x, minimum.y, minimum.z),
            oriented_corner(pivot, basis, maximum.x, maximum.y, minimum.z),
            oriented_corner(pivot, basis, minimum.x, maximum.y, minimum.z),
            oriented_corner(pivot, basis, minimum.x, minimum.y, maximum.z),
            oriented_corner(pivot, basis, maximum.x, minimum.y, maximum.z),
            oriented_corner(pivot, basis, maximum.x, maximum.y, maximum.z),
            oriented_corner(pivot, basis, minimum.x, maximum.y, maximum.z),
        ])
    }

    fn oriented_corner(pivot: Vec3, basis: Mat3, x: f32, y: f32, z: f32) -> Vec3 {
        add_vec3(pivot, rotate(basis, Vec3 { x, y, z }))
    }

    fn rotate(rotation: Mat3, value: Vec3) -> Vec3 {
        Vec3 {
            x: rotation.data[0] * value.x + rotation.data[1] * value.y + rotation.data[2] * value.z,
            y: rotation.data[3] * value.x + rotation.data[4] * value.y + rotation.data[5] * value.z,
            z: rotation.data[6] * value.x + rotation.data[7] * value.y + rotation.data[8] * value.z,
        }
    }

    fn inverse_rotate(rotation: Mat3, value: Vec3) -> Vec3 {
        Vec3 {
            x: value.x * rotation.data[0] + value.y * rotation.data[3] + value.z * rotation.data[6],
            y: value.x * rotation.data[1] + value.y * rotation.data[4] + value.z * rotation.data[7],
            z: value.x * rotation.data[2] + value.y * rotation.data[5] + value.z * rotation.data[8],
        }
    }

    fn valid_rotation(rotation: Mat3) -> bool {
        if !rotation.data.iter().all(|value| value.is_finite()) {
            return false;
        }
        let data = rotation.data;
        let determinant = data[0] * (data[4] * data[8] - data[5] * data[7])
            - data[1] * (data[3] * data[8] - data[5] * data[6])
            + data[2] * (data[3] * data[7] - data[4] * data[6]);
        determinant.abs() >= 0.5 && determinant.abs() <= 1.5
    }

    fn finite_vec3(value: Vec3) -> bool {
        value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
    }

    fn add_vec3(left: Vec3, right: Vec3) -> Vec3 {
        Vec3 {
            x: left.x + right.x,
            y: left.y + right.y,
            z: left.z + right.z,
        }
    }

    fn subtract_vec3(left: Vec3, right: Vec3) -> Vec3 {
        Vec3 {
            x: left.x - right.x,
            y: left.y - right.y,
            z: left.z - right.z,
        }
    }

    fn insert_glow(commands: &mut Vec<DrawCommand>, start: usize, settings: &UniversalEspSettings) {
        let tail = commands.split_off(start);
        let glow = settings.glow_thickness.clamp(1.0, 12.0);
        for (spread, alpha) in [(3.0, 18), (2.0, 32), (1.0, 54)] {
            let color = with_alpha(parse_color(&settings.glow_color), alpha);
            for (index, command) in tail.iter().enumerate() {
                if tail
                    .get(index + 1)
                    .is_some_and(|next| matching_inner_stroke(command, next))
                {
                    continue;
                }
                match command {
                    DrawCommand::Line {
                        start,
                        end,
                        thickness,
                        ..
                    } => commands.push(DrawCommand::Line {
                        start: *start,
                        end: *end,
                        color,
                        thickness: *thickness + glow * spread,
                    }),
                    DrawCommand::Rect {
                        min,
                        max,
                        thickness,
                        ..
                    } => commands.push(DrawCommand::Rect {
                        min: *min,
                        max: *max,
                        color,
                        thickness: *thickness + glow * spread,
                    }),
                    DrawCommand::Circle {
                        center,
                        radius,
                        thickness,
                        ..
                    } => commands.push(DrawCommand::Circle {
                        center: *center,
                        radius: *radius,
                        color,
                        thickness: *thickness + glow * spread,
                    }),
                    DrawCommand::Polygon {
                        points,
                        filled: false,
                        thickness,
                        ..
                    } => commands.push(DrawCommand::Polygon {
                        points: points.clone(),
                        color,
                        filled: false,
                        thickness: *thickness + glow * spread,
                    }),
                    _ => {}
                }
            }
        }
        commands.extend(tail);
    }

    fn matching_inner_stroke(outer: &DrawCommand, inner: &DrawCommand) -> bool {
        match (outer, inner) {
            (
                DrawCommand::Line {
                    start: outer_start,
                    end: outer_end,
                    thickness: outer_thickness,
                    ..
                },
                DrawCommand::Line {
                    start: inner_start,
                    end: inner_end,
                    thickness: inner_thickness,
                    ..
                },
            ) => {
                outer_start == inner_start
                    && outer_end == inner_end
                    && outer_thickness > inner_thickness
            }
            (
                DrawCommand::Rect {
                    min: outer_min,
                    max: outer_max,
                    thickness: outer_thickness,
                    ..
                },
                DrawCommand::Rect {
                    min: inner_min,
                    max: inner_max,
                    thickness: inner_thickness,
                    ..
                },
            ) => {
                outer_min == inner_min
                    && outer_max == inner_max
                    && outer_thickness > inner_thickness
            }
            (
                DrawCommand::Circle {
                    center: outer_center,
                    radius: outer_radius,
                    thickness: outer_thickness,
                    ..
                },
                DrawCommand::Circle {
                    center: inner_center,
                    radius: inner_radius,
                    thickness: inner_thickness,
                    ..
                },
            ) => {
                outer_center == inner_center
                    && outer_radius == inner_radius
                    && outer_thickness > inner_thickness
            }
            (
                DrawCommand::Polygon {
                    points: outer_points,
                    filled: false,
                    thickness: outer_thickness,
                    ..
                },
                DrawCommand::Polygon {
                    points: inner_points,
                    filled: false,
                    thickness: inner_thickness,
                    ..
                },
            ) => outer_points == inner_points && outer_thickness > inner_thickness,
            _ => false,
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
            if name == "Head" && settings.head_dot_glow {
                let radius = settings.head_dot_glow_size.clamp(3.0, 24.0);
                for (scale, alpha) in [(1.0, 20), (0.72, 32), (0.46, 52)] {
                    commands.push(DrawCommand::FilledCircle {
                        center: point,
                        radius: radius * scale,
                        color: with_alpha(parse_color(&settings.head_dot_glow_color), alpha),
                    });
                }
            }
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

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn glow_falloff_precedes_and_preserves_source_lines() {
            let source = DrawCommand::Line {
                start: Vec2 { x: 1.0, y: 2.0 },
                end: Vec2 { x: 3.0, y: 4.0 },
                color: [255, 255, 255, 255],
                thickness: 1.0,
            };
            let mut commands = vec![source.clone()];
            let settings = UniversalEspSettings {
                glow_color: "#5588FF".to_string(),
                glow_thickness: 3.0,
                ..Default::default()
            };

            insert_glow(&mut commands, 0, &settings);

            assert_eq!(commands.len(), 4);
            assert!(
                matches!(&commands[0], DrawCommand::Line { color, thickness, .. } if *color == [0x55, 0x88, 0xFF, 18] && *thickness == 10.0)
            );
            assert!(
                matches!(&commands[1], DrawCommand::Line { color, thickness, .. } if *color == [0x55, 0x88, 0xFF, 32] && *thickness == 7.0)
            );
            assert!(
                matches!(&commands[2], DrawCommand::Line { color, thickness, .. } if *color == [0x55, 0x88, 0xFF, 54] && *thickness == 4.0)
            );
            assert!(
                matches!(&commands[3], DrawCommand::Line { color, thickness, .. } if *color == [255, 255, 255, 255] && *thickness == 1.0)
            );
        }

        #[test]
        fn glow_does_not_repeat_falloff_for_an_outline_pair() {
            let mut commands = vec![
                DrawCommand::Line {
                    start: Vec2 { x: 1.0, y: 2.0 },
                    end: Vec2 { x: 3.0, y: 4.0 },
                    color: [0, 0, 0, 210],
                    thickness: 3.0,
                },
                DrawCommand::Line {
                    start: Vec2 { x: 1.0, y: 2.0 },
                    end: Vec2 { x: 3.0, y: 4.0 },
                    color: [255, 255, 255, 255],
                    thickness: 1.0,
                },
            ];

            insert_glow(
                &mut commands,
                0,
                &UniversalEspSettings {
                    glow_thickness: 3.0,
                    ..Default::default()
                },
            );

            assert_eq!(commands.len(), 5);
            assert!(matches!(
                &commands[0],
                DrawCommand::Line { thickness, .. } if *thickness == 10.0
            ));
            assert!(matches!(
                &commands[3],
                DrawCommand::Line { thickness, .. } if *thickness == 3.0
            ));
            assert!(matches!(
                &commands[4],
                DrawCommand::Line { thickness, .. } if *thickness == 1.0
            ));
        }

        #[test]
        fn cube_bounds_follow_the_character_root_rotation() {
            let rotation = Mat3 {
                data: [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0],
            };
            let player = PlayerData {
                parts: [("HumanoidRootPart".to_string(), Vec3::default())].into(),
                part_rotations: [("HumanoidRootPart".to_string(), rotation)].into(),
                part_sizes: [(
                    "HumanoidRootPart".to_string(),
                    Vec3 {
                        x: 4.0,
                        y: 2.0,
                        z: 2.0,
                    },
                )]
                .into(),
                ..Default::default()
            };

            let corners = cube_world_corners(&player).expect("rotated bounds");
            let root_x = subtract_vec3(corners[1], corners[0]);
            let root_y = subtract_vec3(corners[3], corners[0]);
            let root_z = subtract_vec3(corners[4], corners[0]);

            assert!(root_x.x.abs() < 0.001);
            assert!((root_x.z + 4.0).abs() < 0.001);
            assert!((root_y.y - 2.0).abs() < 0.001);
            assert!((root_z.x - 2.0).abs() < 0.001);
        }

        #[test]
        fn fixed_cube_scaling_preserves_shape_and_uses_requested_height() {
            let mut points = vec![
                Vec2 { x: 10.0, y: 20.0 },
                Vec2 { x: 30.0, y: 20.0 },
                Vec2 { x: 30.0, y: 60.0 },
                Vec2 { x: 10.0, y: 60.0 },
            ];

            scale_cube_points(&mut points, Vec2 { x: 20.0, y: 60.0 }, 100.0);

            let minimum = points
                .iter()
                .map(|point| point.y)
                .fold(f32::INFINITY, f32::min);
            let maximum = points
                .iter()
                .map(|point| point.y)
                .fold(f32::NEG_INFINITY, f32::max);
            assert!((maximum - minimum - 100.0).abs() < 0.001);
            assert_eq!(points[2], Vec2 { x: 45.0, y: 60.0 });
        }

        #[test]
        fn local_player_bypasses_remote_friend_and_team_filters() {
            let player = PlayerData {
                user_id: Some(1),
                health: 100.0,
                max_health: 100.0,
                distance: 10.0,
                control: crate::services::players::PlayerControlState {
                    friend: true,
                    ..Default::default()
                },
                ..Default::default()
            };
            let projection = crate::games::esp::CoreProjection {
                top: Vec2 { x: 50.0, y: 20.0 },
                bottom: Vec2 { x: 50.0, y: 80.0 },
                center: Vec2 { x: 50.0, y: 50.0 },
                min: Vec2 { x: 38.0, y: 20.0 },
                max: Vec2 { x: 62.0, y: 80.0 },
            };
            let bounds = WindowBounds {
                width: 100,
                height: 100,
                ..Default::default()
            };
            let settings = UniversalEspSettings {
                enemy_esp: false,
                team_esp: false,
                ignore_friends: true,
                health_bar: false,
                name: false,
                distance: false,
                ..Default::default()
            };
            let mut remote = RenderFrame::default();
            let mut local = RenderFrame::default();

            draw_player(
                &mut remote,
                &player,
                projection,
                Mat4::default(),
                bounds,
                &settings,
                false,
                None,
                false,
                false,
            );
            draw_player(
                &mut local,
                &player,
                projection,
                Mat4::default(),
                bounds,
                &settings,
                false,
                None,
                false,
                true,
            );

            assert!(remote.commands.is_empty());
            assert!(!local.commands.is_empty());
        }
    }
}

#[cfg(test)]
mod health_color_tests {
    use super::*;

    #[test]
    fn health_color_interpolates_between_configured_endpoints() {
        let player = PlayerData {
            health: 50.0,
            max_health: 100.0,
            ..Default::default()
        };
        let settings = UniversalEspSettings {
            health_based_color: true,
            health_low_color: "#FF0000".to_string(),
            health_high_color: "#00FF00".to_string(),
            ..Default::default()
        };

        assert_eq!(health_color(&player, &settings), [128, 128, 0, 255]);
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
        &mut frame, player, projection, matrix, bounds, settings, false, None, targeted, false,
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
        match settings.font.as_str() {
            "inter" => crate::shared::frame::TextFont::Inter,
            "monospace" => crate::shared::frame::TextFont::Monospace,
            _ => crate::shared::frame::TextFont::InterMedium,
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

fn custom_npc_profile<'a>(
    player: &PlayerData,
    settings: &'a UniversalSettings,
) -> Option<&'a UniversalNpcSettings> {
    settings.custom_npc(player.control.custom_npc_id.as_deref()?)
}

fn custom_npc_visuals_enabled(settings: &UniversalSettings) -> bool {
    settings
        .npcs
        .iter()
        .any(|npc| npc.enabled && npc.visuals.enabled)
}

fn custom_npc_esp(npc: &UniversalNpcSettings) -> UniversalEspSettings {
    let visuals = &npc.visuals;
    UniversalEspSettings {
        enabled: visuals.enabled,
        enemy_esp: true,
        team_esp: true,
        ignore_friends: false,
        render_bots: true,
        team_check: false,
        wallcheck: false,
        max_distance: visuals.max_distance,
        fade_distance: visuals.max_distance * 0.8,
        visible_color: visuals.color.clone(),
        not_visible_color: visuals.color.clone(),
        team_color: visuals.color.clone(),
        text_color: visuals.color.clone(),
        health_bar_color: visuals.color.clone(),
        target_highlight: false,
        box_enabled: visuals.box_enabled,
        name: visuals.name,
        display_name: false,
        distance: visuals.distance,
        health_bar: visuals.health_bar,
        health_text: false,
        weapons: false,
        tracers: visuals.tracers,
        skeleton: visuals.skeleton,
        indicator: false,
        joint_dots: false,
        head_dot: false,
        look_direction: false,
        snapline: false,
        prediction_dot: false,
        target_line: false,
        target_part_dot: false,
        team_label: false,
        chams_enabled: visuals.chams,
        chams_fill: visuals.chams,
        chams_outline: visuals.chams,
        chams_through_walls: visuals.chams,
        chams_hidden_fill_color: visuals.color.clone(),
        chams_team_fill_color: visuals.color.clone(),
        chams_target_fill_color: visuals.color.clone(),
        ..Default::default()
    }
}

fn custom_npc_chams(
    players: &[PlayerData],
    settings: &UniversalSettings,
) -> Vec<super::scene::ExactPlayerChams> {
    players
        .iter()
        .filter_map(|player| {
            let npc = custom_npc_profile(player, settings)?;
            let visuals = &npc.visuals;
            if !npc.enabled
                || !visuals.enabled
                || !visuals.chams
                || player.health <= 0.0
                || player.control.in_lobby == Some(true)
                || player.distance > visuals.max_distance
            {
                return None;
            }
            let fade = if player.distance <= visuals.max_distance * 0.8 {
                1.0
            } else {
                ((visuals.max_distance - player.distance) / (visuals.max_distance * 0.2))
                    .clamp(0.0, 1.0)
            };
            Some(super::scene::ExactPlayerChams {
                key: player.key,
                color: parse_color(&visuals.color),
                fill: true,
                fill_opacity: 0.82 * fade,
                outline: true,
                outline_opacity: fade,
            })
        })
        .collect()
}

fn visual_visibility_required(settings: &UniversalSettings, activity: UniversalActivity) -> bool {
    settings.esp.enabled
        || settings.player_mods.click_tp.enabled
        || settings
            .npcs
            .iter()
            .any(|npc| npc.enabled && npc.visuals.enabled && npc.visuals.chams)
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
    let npc_chams = custom_npc_chams(&players, settings);
    engine
        .exact_scene
        .prepare(process, &players, local_preview, &settings.esp, &npc_chams);
    let players = std::sync::Arc::<[PlayerData]>::from(players);
    engine.update(
        &players,
        world_generation,
        world_updated_at_ms,
        local_position,
        local_root_address,
        matrix,
        bounds,
        crosshair,
        process,
        camera,
        camera_position,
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
    let npc_chams = custom_npc_chams(players, settings);
    let exact = engine.exact_scene.build(
        players,
        local_preview,
        matrix,
        geometry,
        geometry_generation,
        &settings.esp,
        &npc_chams,
        target.map(|target| target.key),
    );
    let ability_esp_active = blade_ball_active && ability_esp.enabled && ability_esp.ability_esp;
    let hitbox_visuals = settings.player_mods.hitbox_extender.enabled
        && settings.player_mods.hitbox_extender.visualize;
    let local_player = source
        .and_then(|source| source.local_player.as_deref())
        .filter(|_| settings.esp.enabled && settings.esp.self_esp);
    let mut projections = if settings.esp.enabled
        || custom_npc_visuals_enabled(settings)
        || ability_esp_active
        || hitbox_visuals
    {
        project_players(
            players,
            matrix,
            bounds,
            settings.esp.enabled && settings.esp.indicator,
        )
    } else {
        Vec::new()
    };
    if let Some(local_player) = local_player
        && !projections
            .iter()
            .any(|projection| projection.player.key == local_player.key)
    {
        projections.extend(project_players(
            std::slice::from_ref(local_player),
            matrix,
            bounds,
            false,
        ));
    }
    let mut frame = build_frame_with_exact(
        &projections,
        matrix,
        bounds,
        settings,
        &engine.state,
        cursor,
        &exact.players,
        target,
        local_player.map(|player| player.key),
    );
    engine.hitbox_extender.draw(
        &mut frame,
        &projections,
        matrix,
        bounds,
        &settings.player_mods.hitbox_extender,
    );
    engine
        .backtrack
        .draw(&mut frame, matrix, bounds, &settings.player_mods.backtrack);
    engine.target_hovering.draw(
        &mut frame,
        matrix,
        bounds,
        &settings.player_mods.target_hovering,
    );
    engine
        .desync
        .draw(&mut frame, matrix, bounds, &settings.player_mods.desync);
    if let Some(combat_frame) = engine.combat_frame_v2.as_ref() {
        draw_combat_v2_overlay(&mut frame, combat_frame, settings, target);
    }
    if settings.utilities.damage_reticles_enabled {
        visual_render::draw_damage_reticles(
            &mut frame,
            matrix,
            bounds,
            engine.damage_reticles.active(),
            Instant::now(),
        );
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
pub(super) use visual_render::{build_frame, draw_damage_reticles, validated_target};
pub(super) use visual_render::{draw_combat_v2_overlay, draw_fov};
