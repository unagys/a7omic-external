use crate::games::game_runtime::GameFrameSource;
use crate::services::players::PlayerRosterStatus;
use crate::settings::ViolenceDistrictCombatSettings;
use crate::shared::frame::DrawCommand;
use crate::shared::shared_math::{Vec3, world_to_screen};

use super::__targeting;
use super::player_role::{ViolenceDistrictRole, detect_player_role};

const __SEGMENTS: usize = 64;

pub(super) fn draw(
    commands: &mut Vec<DrawCommand>,
    source: &GameFrameSource,
    settings: ViolenceDistrictCombatSettings,
    now_ms: u64,
) {
    let Some(local) = source.local_player.as_deref() else {
        return;
    };
    if !settings.attack_range_indicator
        || detect_player_role(local) != ViolenceDistrictRole::Killer
        || !__targeting::valid_player(local)
        || !__targeting::fresh(local.updated_at_ms, now_ms)
        || !__targeting::fresh(source.roster.updated_at_ms, now_ms)
        || source.roster.status != PlayerRosterStatus::Ready
        || !(1.0..=50.0).contains(&settings.attack_range)
        || !source
            .view_projection
            .data
            .iter()
            .all(|value| value.is_finite())
    {
        return;
    }
    let Some(root) = local.position.filter(|position| {
        position.x.is_finite() && position.y.is_finite() && position.z.is_finite()
    }) else {
        return;
    };
    let ground = ["LeftFoot", "RightFoot", "Left Leg", "Right Leg"]
        .into_iter()
        .filter_map(|name| {
            let position = local.parts.get(name)?;
            let size = local.part_sizes.get(name)?;
            (position.y.is_finite() && size.y.is_finite() && size.y > 0.0)
                .then_some(position.y - size.y * 0.5)
        })
        .filter(|height| height.is_finite())
        .min_by(f32::total_cmp);
    let Some(ground) = ground else { return };
    let point = |index: usize| {
        let angle = (index % __SEGMENTS) as f32 * std::f32::consts::TAU / __SEGMENTS as f32;
        let (sin, cos) = angle.sin_cos();
        world_to_screen(
            Vec3 {
                x: root.x + cos * settings.attack_range,
                y: ground + 0.05,
                z: root.z + sin * settings.attack_range,
            },
            source.view_projection,
            source.bounds.width as f32,
            source.bounds.height as f32,
        )
        .filter(|position| position.x.is_finite() && position.y.is_finite())
    };
    let mut previous = point(0);
    for index in 1..=__SEGMENTS {
        let current = point(index);
        if let (Some(start), Some(end)) = (previous, current) {
            commands.push(DrawCommand::Line {
                start,
                end,
                color: [255, 255, 255, 180],
                thickness: 1.0,
            });
        }
        previous = current;
    }
}
