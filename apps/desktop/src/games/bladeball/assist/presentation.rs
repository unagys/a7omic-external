use std::f32::consts::TAU;

use crate::settings::AssistSettings;
use crate::shared::frame::{DrawCommand, TextFont, TextSegment};
use crate::shared::math::Vec2;

use super::{AssistState, Cue};

pub(crate) fn draw_detection(
    commands: &mut Vec<DrawCommand>,
    players: &[crate::services::players::PlayerSnapshot],
    matrix: crate::shared::math::Mat4,
    bounds: crate::process::WindowBounds,
    state: &AssistState,
    settings: &AssistSettings,
    now_ms: u64,
) {

    if !settings.binding.enabled || !settings.dribble_detection || now_ms.saturating_sub(state.detection_at_ms) > 50 {
        return;
    }
    for detected in &state.dribblers {

        let Some(player) = players.iter().find(|player| detected.matches(player)
            && player.health.is_finite() && player.health > 0.0
            && now_ms.saturating_sub(player.updated_at_ms) <= 50) else {
            continue;
        };
        for points in crate::games::bladeball::target_outline::project_parts(player, matrix, bounds) {
            commands.push(DrawCommand::Polygon {
                points,
                color: [255, 38, 52, 165],
                filled: true,
                thickness: 1.0,
            });
        }

    }

}

pub(crate) fn draw_flash(
    commands: &mut Vec<DrawCommand>,
    width: f32,
    height: f32,
    state: &AssistState,
    settings: &AssistSettings,
    now_ms: u64,
) {

    if settings.binding.enabled
        && settings.singularity_detection
        && settings.singularity_response == crate::settings::SingularityResponse::WhiteFlash
        && state.singularity_flash_at_ms.is_some_and(|at| now_ms >= at && now_ms - at < 300)
        && width.is_finite()
        && height.is_finite()
        && width > 0.0
        && height > 0.0
    {
        commands.push(DrawCommand::FilledRoundedRect {
            min: Vec2::default(),
            max: Vec2 { x: width, y: height },
            radius: 0.0,
            color: [255; 4],
        });
    }

}

pub(crate) fn draw(
    commands: &mut Vec<DrawCommand>,
    width: f32,
    height: f32,
    state: &AssistState,
    settings: &AssistSettings,
    now_ms: u64,
) {

    if !settings.binding.enabled || !settings.cue_mode.visual() || state.status == Cue::Idle {
        return;
    }

    let age = now_ms.saturating_sub(state.updated_at_ms);
    let status = if age > 50 { Cue::Unknown } else { state.status };
    let (label, color) = match status {

        Cue::Wait => ("WAIT", [83, 218, 255, 235]),
        Cue::Prepare => ("PREPARE", [255, 201, 99, 245]),
        Cue::Parry => ("PARRY", [113, 255, 167, 245]),
        Cue::Cooldown => ("COOLDOWN", [255, 110, 122, 245]),
        Cue::Ability => ("ABILITY", [134, 176, 255, 245]),
        _ => ("UNKNOWN", [163, 169, 180, 220]),

    };

    let center = Vec2 { x: width * 0.5, y: height * 0.5 + 46.0 };
    commands.push(DrawCommand::Circle {
        center,
        radius: 14.0,
        color: [70, 76, 90, 160],
        thickness: 2.0,
    });

    let progress = if status == Cue::Unknown {
        0.0
    } else {
        state
            .tti_ms
            .zip(state.deadline_ms)
            .map_or(0.0, |(tti, deadline)| {
                (1.0 - (tti - age as f32 - deadline).max(0.0) / 900.0).clamp(0.0, 1.0)
            })
    };
    for index in 0..32 {

        if index as f32 / 32.0 >= progress {
            break;
        }
        let first = TAU * index as f32 / 32.0 - TAU * 0.25;
        let second = TAU * (index + 1) as f32 / 32.0 - TAU * 0.25;
        commands.push(DrawCommand::Line {
            start: Vec2 {
                x: center.x + first.cos() * 14.0,
                y: center.y + first.sin() * 14.0,
            },
            end: Vec2 {
                x: center.x + second.cos() * 14.0,
                y: center.y + second.sin() * 14.0,
            },
            color,
            thickness: 2.5,
        });

    }

    commands.push(DrawCommand::TextLine {
        position: Vec2 { x: center.x, y: center.y + 20.0 },
        segments: vec![TextSegment { text: label.into(), color }],
        size: 11.0,
        font: TextFont::InterMedium,
        centered: true,
    });

}
