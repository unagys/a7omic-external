use crate::settings::ViolenceDistrictVisualSettings;
use crate::shared::frame::DrawCommand;

pub(super) fn player_limit(settings: &ViolenceDistrictVisualSettings) -> f32 {
    if !settings.player_max_distance.is_finite() || !settings.distance_culling.is_finite() {
        return 0.0;
    }
    settings.player_max_distance.min(settings.distance_culling)
}

pub(super) fn distance_opacity(distance: f32, limit: f32, fade: bool) -> f32 {
    if !distance.is_finite()
        || !limit.is_finite()
        || limit <= 0.0
        || distance < 0.0
        || distance > limit
    {
        return 0.0;
    }
    if fade {
        (1.0 - distance / limit).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

pub(super) fn fade_commands(commands: &mut [DrawCommand], opacity: f32) {
    if opacity.is_finite() && opacity >= 1.0 {
        return;
    }
    let opacity = if opacity.is_finite() {
        opacity.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let fade = |alpha: &mut u8| *alpha = (f32::from(*alpha) * opacity).round() as u8;
    for command in commands {
        match command {
            DrawCommand::TextLine { segments, .. } => {
                for segment in segments {
                    fade(&mut segment.color[3]);
                }
            }
            DrawCommand::AvatarCircle {
                alpha,
                fallback_color,
                ..
            } => {
                fade(alpha);
                fade(&mut fallback_color[3]);
            }
            DrawCommand::TextureRect { alpha, .. } => fade(alpha),
            DrawCommand::Line { color, .. }
            | DrawCommand::Rect { color, .. }
            | DrawCommand::FilledRoundedRect { color, .. }
            | DrawCommand::FilledMesh { color, .. }
            | DrawCommand::Circle { color, .. }
            | DrawCommand::FilledCircle { color, .. }
            | DrawCommand::Polygon { color, .. } => fade(&mut color[3]),
        }
    }
}
