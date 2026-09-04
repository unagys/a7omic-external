use crate::games::esp::{point_on_screen, project_player_core, projected_avatar_bounds};
use crate::process::WindowBounds;
use crate::services::players::{
    PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
};
use crate::settings::{ViolenceDistrictBoxMode, ViolenceDistrictVisualSettings};
use crate::shared::frame::{DrawCommand, RenderFrame};
use crate::shared::render::{
    PlayerPillLabels, draw_corner_box, draw_health_bar, draw_player_pills,
    draw_skeleton_with_thickness, parse_color, push_text_with_outline,
};
use crate::shared::shared_math::{Mat4, Vec2};

use super::__visibility::{distance_opacity, fade_commands, player_limit};
use super::player_role::{ViolenceDistrictRole, detect_player_role};

#[path = "__facing_direction.rs"]
mod __facing_direction;
#[path = "__player_identity.rs"]
mod __player_identity;

#[cfg(test)]
#[path = "__player_esp_tests.rs"]
mod __player_esp_tests;

const __PLAYER_MAX_AGE_MS: u64 = 1_000;
const __MAX_PLAYER_MARKERS: usize = 8;
const __MAX_PLAYER_LABELS: usize = 5;
const __HEALTH_COLOR: [u8; 4] = [53, 215, 179, 255];
const __SURVIVOR_ARC_START: f32 = -1.134_464;
const __SURVIVOR_ARC_END: f32 = 1.134_464;
const __SURVIVOR_ARC_SEGMENTS: usize = 28;
const __STUD_METERS: f32 = 0.28;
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
    let alpha = (settings.esp_opacity / 100.0).clamp(0.0, 1.0);
    if !settings.esp || !alpha.is_finite() || alpha <= 0.0 || !roster_is_fresh(roster, now_ms) {
        return frame;
    }

    let mut players = roster.players.iter().collect::<Vec<_>>();

    players.sort_by(|left, right| {
        player_priority(left)
            .cmp(&player_priority(right))
            .then_with(|| left.distance.total_cmp(&right.distance))
            .then_with(|| {
                (left.key.player_address, left.key.generation)
                    .cmp(&(right.key.player_address, right.key.generation))
            })
    });
    let mut facing_drawn = false;
    let mut rendered = 0;

    for player in players {
        if rendered == __MAX_PLAYER_MARKERS {
            break;
        }
        let fade = distance_opacity(
            player.distance,
            player_limit(settings),
            settings.fade_by_distance,
        );
        if fade <= 0.0 {
            continue;
        }
        let start = frame.commands.len();
        let draw_facing = settings.facing_direction
            && !facing_drawn
            && detect_player_role(player) == ViolenceDistrictRole::Killer;

        let drawn = draw_player(
            &mut frame,
            player,
            roster,
            matrix,
            bounds,
            settings,
            settings.tracer && rendered == 0,
            draw_facing,
            rendered < __MAX_PLAYER_LABELS,
        );
        rendered += usize::from(drawn);
        facing_drawn |= draw_facing;
        fade_commands(&mut frame.commands[start..], fade * alpha);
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
    draw_tracer: bool,
    draw_facing: bool,
    draw_label: bool,
) -> bool {

    if player.key.player_address == 0
        || player.character_address == 0
        || player.sequence != roster.sequence
        || player.updated_at_ms != roster.updated_at_ms
        || !player.distance.is_finite()
        || player.distance < 0.0
        || player.distance > settings.player_max_distance
    {
        return false;
    }

    let detected_role = detect_player_role(player);
    let (color, enabled) = match detected_role {
        ViolenceDistrictRole::Survivor => {
            let color = if settings.downed_indicator && player.life_state == PlayerLifeState::Downed
            {
                parse_color(&settings.downed_survivor_color)
            } else {
                parse_color(&settings.survivor_color)
            };
            (color, settings.survivor_esp)
        }
        ViolenceDistrictRole::Killer => (parse_color(&settings.killer_color), settings.killer_esp),
        ViolenceDistrictRole::Unknown => {
            (__HEALTH_COLOR, settings.survivor_esp || settings.killer_esp)
        }
    };
    if !enabled {
        return false;
    }
    if detected_role == ViolenceDistrictRole::Killer && draw_facing {
        __facing_direction::draw(frame, player, matrix, bounds);
    }

    let Some(projection) = project_player_core(player, matrix, bounds) else {
        return false;
    };
    if !point_on_screen(projection.center, bounds) {
        return false;
    }
    let Some((min, max)) = projected_avatar_bounds(player, matrix, bounds) else {
        return false;
    };
    let health = (settings.health_bar
        && player.health.is_finite()
        && player.max_health.is_finite()
        && player.health >= 0.0
        && player.max_health > 0.0
        && player.health <= player.max_health)
        .then_some(player.health);
    let health_color = if settings.downed_indicator && player.life_state == PlayerLifeState::Downed
    {
        color
    } else if detected_role == ViolenceDistrictRole::Survivor {
        color
    } else {
        __HEALTH_COLOR
    };
    if detected_role == ViolenceDistrictRole::Survivor {
        draw_survivor_reference(frame, player, min, max, health, health_color, settings);
    } else if detected_role == ViolenceDistrictRole::Unknown && health.is_some() {
        draw_health_bar(
            &mut frame.commands,
            min,
            max,
            player.health,
            player.max_health,
            health_color,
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
    if draw_tracer {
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
    if draw_label {
        draw_labels(
            frame,
            player,
            detected_role,
            min,
            max,
            health,
            health_color,
            settings,
        );
    }
    true

}

fn player_priority(player: &PlayerSnapshot) -> u8 {
    match detect_player_role(player) {
        ViolenceDistrictRole::Killer => 0,
        ViolenceDistrictRole::Survivor if player.life_state == PlayerLifeState::Downed => 1,
        ViolenceDistrictRole::Survivor => 2,
        ViolenceDistrictRole::Unknown => 3,
    }
}

fn draw_survivor_reference(
    frame: &mut RenderFrame,
    player: &PlayerSnapshot,
    min: Vec2,
    max: Vec2,
    health: Option<f32>,
    color: [u8; 4],
    settings: &ViolenceDistrictVisualSettings,
) {
    let avatar_height = (max.y - min.y).max(1.0);
    let radius = (avatar_height * 0.13).clamp(18.0, 40.0);
    let center = Vec2 {
        x: max.x + 8.0 - __SURVIVOR_ARC_START.cos() * radius,
        y: (min.y + max.y) * 0.5,
    };
    let ratio = health
        .map(|health| (health / player.max_health).clamp(0.0, 1.0))
        .unwrap_or(0.0);

    if settings.health_bar && health.is_some() {
        let thickness = 2.25;

        draw_survivor_arc(
            &mut frame.commands,
            center,
            radius,
            __SURVIVOR_ARC_START,
            __SURVIVOR_ARC_END,
            [7, 13, 16, 190],
            thickness + 1.5,
        );
        if ratio > 0.0 {
            let end = __SURVIVOR_ARC_START + (__SURVIVOR_ARC_END - __SURVIVOR_ARC_START) * ratio;
            draw_survivor_arc(
                &mut frame.commands,
                center,
                radius,
                __SURVIVOR_ARC_START,
                end,
                color,
                thickness,
            );
        }
    }
    if settings.player_distance {
        let text_size = (avatar_height * 0.045).clamp(11.0, 14.0) * (settings.text_size / 14.0);
        let arc_bottom = center.y + __SURVIVOR_ARC_END.sin() * radius;
        let text_color = [225, 234, 236, 255];

        push_text_with_outline(
            &mut frame.commands,
            Vec2 {
                x: center.x + radius * 0.7,
                y: if health.is_some() {
                    arc_bottom + 5.0 + text_size
                } else {
                    center.y + text_size * 0.5
                },
            },
            format!("{:.0}m", player.distance * __STUD_METERS),
            text_color,
            true,
            text_size,
            settings.text_outline,
        );
    }
}

fn draw_survivor_arc(
    commands: &mut Vec<DrawCommand>,
    center: Vec2,
    radius: f32,
    start: f32,
    end: f32,
    color: [u8; 4],
    thickness: f32,
) {
    let segments = ((__SURVIVOR_ARC_SEGMENTS as f32 * (end - start)
        / (__SURVIVOR_ARC_END - __SURVIVOR_ARC_START))
        .ceil() as usize)
        .max(1);

    for index in 0..segments {
        let from = start + (end - start) * index as f32 / segments as f32;
        let to = start + (end - start) * (index + 1) as f32 / segments as f32;

        commands.push(DrawCommand::Line {
            start: Vec2 {
                x: center.x + from.cos() * radius,
                y: center.y + from.sin() * radius,
            },
            end: Vec2 {
                x: center.x + to.cos() * radius,
                y: center.y + to.sin() * radius,
            },
            color,
            thickness,
        });
    }
}

fn draw_labels(
    frame: &mut RenderFrame,
    player: &PlayerSnapshot,
    role: ViolenceDistrictRole,
    min: Vec2,
    max: Vec2,
    health: Option<f32>,
    health_color: [u8; 4],
    settings: &ViolenceDistrictVisualSettings,
) {
    let known_role = role != ViolenceDistrictRole::Unknown;
    if known_role {
        __player_identity::draw(frame, player, role, min, max, settings);
        if !settings.role {
            return;
        }
    }
    let text_color = [245, 245, 245, 255];
    draw_player_pills(
        frame,
        min,
        max,
        PlayerPillLabels {
            health: if known_role { None } else { health },
            health_color,
            identity: (settings.name && !known_role)
                .then(|| player.name.trim())
                .filter(|name| !name.is_empty())
                .map(str::to_string),
            user_id: player.user_id,
            distance_studs: (settings.player_distance && !known_role).then_some(player.distance),
            detail: settings.role.then(|| {
                match role {
                    ViolenceDistrictRole::Survivor => "Survivor",
                    ViolenceDistrictRole::Killer => "Killer",
                    ViolenceDistrictRole::Unknown => "Player",
                }
                .to_string()
            }),
            text_color,
            text_size: Some(settings.text_size),
            text_outline: settings.text_outline,
        },
    );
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
