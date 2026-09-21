use serde::{Deserialize, Serialize};

use crate::games::esp::CoreProjection;
use crate::process::WindowBounds;
use crate::services::players::{PlayerKey, PlayerSnapshot};
use crate::settings::UniversalEspSettings;
use crate::shared::frame::{DrawCommand, TextFont};
use crate::shared::shared_math::{Mat3, Mat4, Vec2, Vec3};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum EspPreviewState {
    #[default]
    Enemy,
    Friend,
    Hidden,
    Offscreen,
    Target,
    Team,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct EspPreviewPartRequest {
    pub(crate) name: String,
    pub(crate) position: Vec2,
    pub(crate) size: Vec2,
    pub(crate) forward: Option<Vec2>,
    pub(crate) up: Option<Vec2>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct EspPreviewFrameRequest {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) min: Vec2,
    pub(crate) max: Vec2,
    #[serde(default)]
    pub(crate) state: EspPreviewState,
    #[serde(default)]
    pub(crate) parts: Vec<EspPreviewPartRequest>,
    pub(crate) settings: UniversalEspSettings,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct EspPreviewTextSegmentDto {
    pub(crate) text: String,
    pub(crate) color: [u8; 4],
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum EspPreviewDrawCommandDto {
    TextLine {
        position: Vec2,
        segments: Vec<EspPreviewTextSegmentDto>,
        size: f32,
        font: &'static str,
        centered: bool,
        outline: bool,
    },
    Line {
        start: Vec2,
        end: Vec2,
        color: [u8; 4],
        thickness: f32,
    },
    Rect {
        min: Vec2,
        max: Vec2,
        color: [u8; 4],
        thickness: f32,
    },
    FilledRoundedRect {
        min: Vec2,
        max: Vec2,
        radius: f32,
        color: [u8; 4],
    },
    FilledMesh {
        points: Vec<Vec2>,
        indices: Vec<u32>,
        color: [u8; 4],
    },
    AvatarCircle {
        center: Vec2,
        radius: f32,
        alpha: u8,
        fallback_color: [u8; 4],
    },
    TextureRect {
        min: Vec2,
        max: Vec2,
        alpha: u8,
    },
    Circle {
        center: Vec2,
        radius: f32,
        color: [u8; 4],
        thickness: f32,
    },
    FilledCircle {
        center: Vec2,
        radius: f32,
        color: [u8; 4],
    },
    Polygon {
        points: Vec<Vec2>,
        color: [u8; 4],
        filled: bool,
        thickness: f32,
    },
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct EspPreviewFrameDto {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) commands: Vec<EspPreviewDrawCommandDto>,
}

fn finite_point(point: Vec2) -> bool {
    point.x.is_finite() && point.y.is_finite()
}

fn screen_to_world(point: Vec2, bounds: WindowBounds) -> Vec3 {
    Vec3 {
        x: point.x / bounds.width as f32 * 2.0 - 1.0,
        y: 1.0 - point.y / bounds.height as f32 * 2.0,
        z: 0.0,
    }
}

fn size_to_world(size: Vec2, bounds: WindowBounds) -> Vec3 {
    Vec3 {
        x: size.x.abs() / bounds.width as f32 * 2.0,
        y: size.y.abs() / bounds.height as f32 * 2.0,
        z: 0.02,
    }
}

fn view_matrix() -> Mat4 {
    Mat4 {
        data: [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
    }
}

fn part_rotation(forward: Option<Vec2>, up: Option<Vec2>, bounds: WindowBounds) -> Mat3 {
    let forward = forward.unwrap_or_default();
    let up = up.unwrap_or(Vec2 { x: 0.0, y: -1.0 });
    let forward_x = forward.x / bounds.width as f32 * 2.0;
    let forward_y = -forward.y / bounds.height as f32 * 2.0;
    let up_x = up.x / bounds.width as f32 * 2.0;
    let up_y = -up.y / bounds.height as f32 * 2.0;

    Mat3 {
        data: [1.0, up_x, -forward_x, 0.0, up_y, -forward_y, 0.0, 0.0, 0.0],
    }
}

fn player(request: &EspPreviewFrameRequest, bounds: WindowBounds) -> PlayerSnapshot {
    let offscreen = request.state == EspPreviewState::Offscreen;
    let offset_x = if offscreen {
        bounds.width as f32 * 1.2
    } else {
        0.0
    };
    let mut player = PlayerSnapshot {
        key: PlayerKey {
            player_address: 1,
            generation: 1,
        },
        name: "x28bian".to_string(),
        display_name: "7IAN".to_string(),
        team_name: Some("Blue Team".to_string()),
        teammate: request.state == EspPreviewState::Team && request.settings.team_check,
        health: 100.0,
        max_health: 100.0,
        visible: Some(request.state != EspPreviewState::Hidden),
        distance: 19.0,
        ..Default::default()
    };

    player.control.friend = request.state == EspPreviewState::Friend;
    player.equipped_tool = Some("Unarmed".to_string());
    for part in &request.parts {
        let position = Vec2 {
            x: part.position.x + offset_x,
            y: part.position.y,
        };

        player
            .parts
            .insert(part.name.clone(), screen_to_world(position, bounds));
        player
            .part_sizes
            .insert(part.name.clone(), size_to_world(part.size, bounds));
        let forward = part.forward.filter(|point| finite_point(*point));
        let up = part.up.filter(|point| finite_point(*point));

        if forward.is_some() || up.is_some() {
            player
                .part_rotations
                .insert(part.name.clone(), part_rotation(forward, up, bounds));
        }
    }
    let center = Vec2 {
        x: (request.min.x + request.max.x) * 0.5 + offset_x,
        y: (request.min.y + request.max.y) * 0.5,
    };
    let size = Vec2 {
        x: request.max.x - request.min.x,
        y: request.max.y - request.min.y,
    };

    player.parts.insert(
        "__PreviewBounds".to_string(),
        screen_to_world(center, bounds),
    );
    player
        .part_sizes
        .insert("__PreviewBounds".to_string(), size_to_world(size, bounds));
    player
}

fn projection(request: &EspPreviewFrameRequest, bounds: WindowBounds) -> CoreProjection {
    let offset_x = if request.state == EspPreviewState::Offscreen {
        bounds.width as f32 * 1.2
    } else {
        0.0
    };
    let min = Vec2 {
        x: request.min.x + offset_x,
        y: request.min.y,
    };
    let max = Vec2 {
        x: request.max.x + offset_x,
        y: request.max.y,
    };
    let center = Vec2 {
        x: (min.x + max.x) * 0.5,
        y: (min.y + max.y) * 0.5,
    };

    CoreProjection {
        top: Vec2 {
            x: center.x,
            y: min.y,
        },
        bottom: Vec2 {
            x: center.x,
            y: max.y,
        },
        center,
        min,
        max,
    }
}

fn command(command: DrawCommand) -> EspPreviewDrawCommandDto {
    match command {
        DrawCommand::TextLine {
            position,
            segments,
            size,
            font,
            centered,
            outline,
        } => EspPreviewDrawCommandDto::TextLine {
            position,
            segments: segments
                .into_iter()
                .map(|segment| EspPreviewTextSegmentDto {
                    text: segment.text,
                    color: segment.color,
                })
                .collect(),
            size,
            font: match font {
                TextFont::Inter => "inter",
                TextFont::InterMedium => "inter_medium",
                TextFont::Monospace => "monospace",
            },
            centered,
            outline,
        },
        DrawCommand::Line {
            start,
            end,
            color,
            thickness,
        } => EspPreviewDrawCommandDto::Line {
            start,
            end,
            color,
            thickness,
        },
        DrawCommand::Rect {
            min,
            max,
            color,
            thickness,
        } => EspPreviewDrawCommandDto::Rect {
            min,
            max,
            color,
            thickness,
        },
        DrawCommand::FilledRoundedRect {
            min,
            max,
            radius,
            color,
        } => EspPreviewDrawCommandDto::FilledRoundedRect {
            min,
            max,
            radius,
            color,
        },
        DrawCommand::FilledMesh {
            points,
            indices,
            color,
        } => EspPreviewDrawCommandDto::FilledMesh {
            points,
            indices: indices.to_vec(),
            color,
        },
        DrawCommand::AvatarCircle {
            center,
            radius,
            alpha,
            fallback_color,
            ..
        } => EspPreviewDrawCommandDto::AvatarCircle {
            center,
            radius,
            alpha,
            fallback_color,
        },
        DrawCommand::TextureRect {
            min, max, alpha, ..
        } => EspPreviewDrawCommandDto::TextureRect { min, max, alpha },
        DrawCommand::Circle {
            center,
            radius,
            color,
            thickness,
        } => EspPreviewDrawCommandDto::Circle {
            center,
            radius,
            color,
            thickness,
        },
        DrawCommand::FilledCircle {
            center,
            radius,
            color,
        } => EspPreviewDrawCommandDto::FilledCircle {
            center,
            radius,
            color,
        },
        DrawCommand::Polygon {
            points,
            color,
            filled,
            thickness,
        } => EspPreviewDrawCommandDto::Polygon {
            points,
            color,
            filled,
            thickness,
        },
    }
}

pub(crate) fn build(request: EspPreviewFrameRequest) -> Result<EspPreviewFrameDto, String> {
    if request.width == 0
        || request.height == 0
        || request.width > 4096
        || request.height > 4096
        || !finite_point(request.min)
        || !finite_point(request.max)
        || request.max.x <= request.min.x
        || request.max.y <= request.min.y
        || request.parts.len() > 64
        || request.parts.iter().any(|part| {
            part.name.is_empty()
                || part.name.len() > 64
                || !finite_point(part.position)
                || !finite_point(part.size)
                || part.size.x < 0.0
                || part.size.y < 0.0
        })
    {
        return Err("invalid ESP preview geometry".to_string());
    }
    let bounds = WindowBounds {
        width: request.width,
        height: request.height,
        ..Default::default()
    };
    let player = player(&request, bounds);
    let projection = projection(&request, bounds);
    let head = player.parts.get("Head").and_then(|point| {
        crate::shared::shared_math::world_to_screen(
            *point,
            view_matrix(),
            bounds.width as f32,
            bounds.height as f32,
        )
    });
    let targeted = request.state == EspPreviewState::Target;
    let frame = super::visuals::build_preview_frame(
        &player,
        projection,
        view_matrix(),
        bounds,
        &request.settings,
        targeted,
        head,
        head.map(|point| Vec2 {
            x: point.x + 8.0,
            y: point.y - 3.0,
        }),
    );

    Ok(EspPreviewFrameDto {
        width: frame.width,
        height: frame.height,
        commands: frame.commands.into_iter().map(command).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> EspPreviewFrameRequest {
        EspPreviewFrameRequest {
            width: 400,
            height: 300,
            min: Vec2 { x: 140.0, y: 60.0 },
            max: Vec2 { x: 260.0, y: 250.0 },
            state: EspPreviewState::Enemy,
            parts: vec![
                EspPreviewPartRequest {
                    name: "Head".to_string(),
                    position: Vec2 { x: 200.0, y: 80.0 },
                    size: Vec2 { x: 30.0, y: 30.0 },
                    forward: Some(Vec2 { x: 1.0, y: 0.0 }),
                    up: Some(Vec2 { x: 0.0, y: -1.0 }),
                },
                EspPreviewPartRequest {
                    name: "Torso".to_string(),
                    position: Vec2 { x: 200.0, y: 145.0 },
                    size: Vec2 { x: 70.0, y: 85.0 },
                    forward: None,
                    up: None,
                },
                EspPreviewPartRequest {
                    name: "Left Arm".to_string(),
                    position: Vec2 { x: 155.0, y: 150.0 },
                    size: Vec2 { x: 20.0, y: 90.0 },
                    forward: None,
                    up: None,
                },
                EspPreviewPartRequest {
                    name: "Right Arm".to_string(),
                    position: Vec2 { x: 245.0, y: 150.0 },
                    size: Vec2 { x: 20.0, y: 90.0 },
                    forward: None,
                    up: None,
                },
                EspPreviewPartRequest {
                    name: "Left Leg".to_string(),
                    position: Vec2 { x: 180.0, y: 215.0 },
                    size: Vec2 { x: 28.0, y: 80.0 },
                    forward: None,
                    up: None,
                },
                EspPreviewPartRequest {
                    name: "Right Leg".to_string(),
                    position: Vec2 { x: 220.0, y: 215.0 },
                    size: Vec2 { x: 28.0, y: 80.0 },
                    forward: None,
                    up: None,
                },
            ],
            settings: UniversalEspSettings {
                enabled: true,
                skeleton: true,
                look_direction: true,
                ..Default::default()
            },
        }
    }

    #[test]
    fn preview_frame_comes_from_the_runtime_player_renderer() {
        let frame = build(request()).unwrap();

        assert!(
            frame
                .commands
                .iter()
                .any(|command| matches!(command, EspPreviewDrawCommandDto::Rect { .. }))
        );
        assert!(
            frame
                .commands
                .iter()
                .any(|command| matches!(command, EspPreviewDrawCommandDto::TextLine { .. }))
        );
        assert!(
            frame
                .commands
                .iter()
                .any(|command| matches!(command, EspPreviewDrawCommandDto::Line { .. }))
        );
    }

    #[test]
    fn r6_skeleton_uses_part_ends_instead_of_the_torso_star() {
        let request = request();
        let bounds = WindowBounds {
            width: request.width,
            height: request.height,
            ..Default::default()
        };
        let player = player(&request, bounds);
        let bones = crate::shared::render::skeleton_bones(&player);

        assert_eq!(bones.len(), 15);
        assert!(!bones.iter().any(|bone| {
            bone.from_name == "Torso"
                && matches!(
                    bone.to_name,
                    "Left Arm" | "Right Arm" | "Left Leg" | "Right Leg"
                )
        }));
        assert!(
            bones
                .iter()
                .any(|bone| bone.from_name == "Torso Top" && bone.to_name == "Left Arm Top")
        );
        assert!(
            bones
                .iter()
                .any(|bone| bone.from_name == "Torso Bottom" && bone.to_name == "Left Leg Top")
        );
    }

    #[test]
    fn r6_preview_skeleton_keeps_the_baked_elbow() {
        let mut request = request();

        request.parts.extend([
            EspPreviewPartRequest {
                name: "Left Arm Top".to_string(),
                position: Vec2 { x: 160.0, y: 115.0 },
                size: Vec2::default(),
                forward: None,
                up: None,
            },
            EspPreviewPartRequest {
                name: "Left Arm Elbow".to_string(),
                position: Vec2 { x: 150.0, y: 155.0 },
                size: Vec2::default(),
                forward: None,
                up: None,
            },
            EspPreviewPartRequest {
                name: "Left Arm Bottom".to_string(),
                position: Vec2 { x: 175.0, y: 205.0 },
                size: Vec2::default(),
                forward: None,
                up: None,
            },
        ]);
        let bounds = WindowBounds {
            width: request.width,
            height: request.height,
            ..Default::default()
        };
        let player = player(&request, bounds);
        let bones = crate::shared::render::skeleton_bones(&player);
        let upper = bones
            .iter()
            .find(|bone| bone.from_name == "Left Arm Top")
            .unwrap();
        let lower = bones
            .iter()
            .find(|bone| bone.from_name == "Left Arm Elbow")
            .unwrap();

        assert_eq!(upper.to_name, "Left Arm Elbow");
        assert_eq!(upper.to, player.parts["Left Arm Elbow"]);
        assert_eq!(lower.to_name, "Left Arm Bottom");
        assert_eq!(lower.to, player.parts["Left Arm Bottom"]);
    }

    #[test]
    fn preview_look_direction_starts_at_the_front_of_the_head() {
        let mut request = request();

        request.settings.skeleton = false;
        request.settings.direction_length = 24.0;
        request.parts.push(EspPreviewPartRequest {
            name: "__PreviewLookOrigin".to_string(),
            position: Vec2 { x: 210.0, y: 80.0 },
            size: Vec2::default(),
            forward: Some(Vec2 { x: 10.0, y: 0.0 }),
            up: Some(Vec2 { x: 0.0, y: -10.0 }),
        });
        let frame = build(request).unwrap();

        assert!(frame.commands.iter().any(|command| matches!(
            command,
            EspPreviewDrawCommandDto::Line { start, end, .. }
                if (start.x - 210.0).abs() < 0.01
                    && (start.y - 80.0).abs() < 0.01
                    && (end.x - 234.0).abs() < 0.01
                    && (end.y - 80.0).abs() < 0.01
        )));
    }
}
