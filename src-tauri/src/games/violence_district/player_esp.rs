use crate::games::esp::{point_on_screen, project_player_core, projected_avatar_bounds};
use crate::process::WindowBounds;
use crate::services::players::{
    PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
};
use crate::settings::{ViolenceDistrictBoxMode, ViolenceDistrictVisualSettings};
use crate::shared::frame::{DrawCommand, RenderFrame};
use crate::shared::render::{
    draw_corner_box, draw_health_bar, draw_skeleton_with_thickness, parse_color,
    push_text_with_outline, with_alpha,
};
use crate::shared::shared_math::{Mat4, Vec2};

use super::player_role::{ViolenceDistrictRole, detect_player_role};

const __PLAYER_MAX_AGE_MS: u64 = 1_000;
const __R6_SKELETON: &[&str] = &[
    "Head",
    "Torso",
    "Left Arm",
    "Right Arm",
    "Left Leg",
    "Right Leg",
];
const __R15_SKELETON: &[&str] = &[
    "Head",
    "UpperTorso",
    "LowerTorso",
    "LeftUpperArm",
    "LeftLowerArm",
    "LeftHand",
    "RightUpperArm",
    "RightLowerArm",
    "RightHand",
    "LeftUpperLeg",
    "LeftLowerLeg",
    "LeftFoot",
    "RightUpperLeg",
    "RightLowerLeg",
    "RightFoot",
];

pub(super) fn build_frame(
    roster: &PlayerRosterSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &ViolenceDistrictVisualSettings,
    now_ms: u64,
) -> RenderFrame {
    let mut frame = RenderFrame {
        width: bounds.width,
        height: bounds.height,
        ..Default::default()
    };
    if !settings.esp || !roster_is_fresh(roster, now_ms) {
        return frame;
    }

    for player in roster.players.iter() {
        draw_player(&mut frame, player, roster, matrix, bounds, settings);
    }
    frame
}

fn draw_player(
    frame: &mut RenderFrame,
    player: &PlayerSnapshot,
    roster: &PlayerRosterSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &ViolenceDistrictVisualSettings,
) {
    if player.key.player_address == 0
        || player.character_address == 0
        || player.sequence != roster.sequence
        || player.updated_at_ms != roster.updated_at_ms
        || !player.distance.is_finite()
        || player.distance < 0.0
        || player.distance > settings.player_max_distance
    {
        return;
    }

    let (role, color, enabled) = match detect_player_role(player) {
        ViolenceDistrictRole::Survivor => {
            let color = if settings.downed_indicator && player.life_state == PlayerLifeState::Downed
            {
                parse_color(&settings.downed_survivor_color)
            } else {
                parse_color(&settings.survivor_color)
            };
            ("Survivor", color, settings.survivor_esp)
        }
        ViolenceDistrictRole::Killer => (
            "Killer",
            parse_color(&settings.killer_color),
            settings.killer_esp,
        ),
        ViolenceDistrictRole::Unknown => return,
    };
    if !enabled {
        return;
    }

    let Some(projection) = project_player_core(player, matrix, bounds) else {
        return;
    };
    if !point_on_screen(projection.center, bounds) {
        return;
    }
    let Some((min, max)) = projected_avatar_bounds(player, matrix, bounds) else {
        return;
    };
    let color = with_alpha(color, opacity(settings.esp_opacity));

    if settings.health_bar
        && player.health.is_finite()
        && player.max_health.is_finite()
        && player.health >= 0.0
        && player.max_health > 0.0
        && player.health <= player.max_health
    {
        draw_health_bar(
            &mut frame.commands,
            min,
            max,
            player.health,
            player.max_health,
            color,
        );
    }
    if settings.skeleton && has_complete_skeleton(player) {
        draw_skeleton_with_thickness(
            &mut frame.commands,
            player,
            matrix,
            bounds,
            color,
            settings.skeleton_thickness,
        );
    }
    if settings.tracer {
        frame.commands.push(DrawCommand::Line {
            start: Vec2 {
                x: bounds.width as f32 * 0.5,
                y: bounds.height as f32,
            },
            end: Vec2 {
                x: (min.x + max.x) * 0.5,
                y: max.y,
            },
            color,
            thickness: settings.tracer_thickness,
        });
    }
    if settings.box_enabled {
        match settings.box_mode {
            ViolenceDistrictBoxMode::Full => frame.commands.push(DrawCommand::Rect {
                min,
                max,
                color,
                thickness: settings.box_thickness,
            }),
            ViolenceDistrictBoxMode::Corner => {
                draw_corner_box(&mut frame.commands, min, max, color, settings.box_thickness)
            }
        }
    }
    draw_labels(frame, player, role, min, max, color, settings);
}

fn draw_labels(
    frame: &mut RenderFrame,
    player: &PlayerSnapshot,
    role: &str,
    min: Vec2,
    max: Vec2,
    color: [u8; 4],
    settings: &ViolenceDistrictVisualSettings,
) {
    let center = (min.x + max.x) * 0.5;
    if settings.name {
        push_text_with_outline(
            &mut frame.commands,
            Vec2 {
                x: center,
                y: min.y - 4.0,
            },
            player.name.clone(),
            color,
            true,
            settings.text_size,
            settings.text_outline,
        );
    }

    let mut line = 0.0;
    for text in [
        settings.role.then(|| role.to_string()),
        settings
            .player_distance
            .then(|| format!("{:.0} studs", player.distance)),
    ]
    .into_iter()
    .flatten()
    {
        line += settings.text_size + 2.0;
        push_text_with_outline(
            &mut frame.commands,
            Vec2 {
                x: center,
                y: max.y + line,
            },
            text,
            color,
            true,
            settings.text_size,
            settings.text_outline,
        );
    }
}

fn opacity(value: f32) -> u8 {
    (value.clamp(0.0, 100.0) * 2.55).round() as u8
}

fn has_complete_skeleton(player: &PlayerSnapshot) -> bool {
    let r6_complete = __R6_SKELETON
        .iter()
        .all(|part| player.parts.contains_key(*part));
    let r15_complete = __R15_SKELETON
        .iter()
        .all(|part| player.parts.contains_key(*part));
    let r6_exclusive = __R15_SKELETON
        .iter()
        .filter(|part| **part != "Head")
        .all(|part| !player.parts.contains_key(*part));
    let r15_exclusive = __R6_SKELETON
        .iter()
        .filter(|part| **part != "Head")
        .all(|part| !player.parts.contains_key(*part));

    (r6_complete && r6_exclusive) || (r15_complete && r15_exclusive)
}

fn roster_is_fresh(roster: &PlayerRosterSnapshot, now_ms: u64) -> bool {
    roster.status == PlayerRosterStatus::Ready
        && roster.sequence != 0
        && roster.updated_at_ms != 0
        && roster.updated_at_ms <= now_ms
        && now_ms - roster.updated_at_ms <= __PLAYER_MAX_AGE_MS
}
