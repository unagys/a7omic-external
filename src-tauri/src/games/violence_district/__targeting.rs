use crate::games::esp::point_on_screen;
use crate::process::WindowBounds;
use crate::services::players::{
    PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
};
use crate::settings::{ViolenceDistrictCombatSettings, ViolenceDistrictTargetMode};
use crate::shared::frame::DrawCommand;
use crate::shared::shared_math::{Mat4, Vec2, Vec3, world_to_screen};

use super::player_role::{ViolenceDistrictRole, detect_player_role};

const __MAX_AGE_MS: u64 = 1_000;

pub(super) struct Target<'a> {
    pub(super) player: &'a PlayerSnapshot,
    pub(super) distance: f32,
    screen: Option<Vec2>,
    score: f32,
}

pub(super) fn select<'a>(
    local: &PlayerSnapshot,
    roster: &'a PlayerRosterSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: ViolenceDistrictCombatSettings,
    now_ms: u64,
) -> Option<Target<'a>> {
    select_where(local, roster, matrix, bounds, settings, now_ms, |_| true)
}

pub(super) fn select_where<'a>(
    local: &PlayerSnapshot,
    roster: &'a PlayerRosterSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: ViolenceDistrictCombatSettings,
    now_ms: u64,
    mut eligible: impl FnMut(&PlayerSnapshot) -> bool,
) -> Option<Target<'a>> {
    if roster.status != PlayerRosterStatus::Ready
        || roster.sequence == 0
        || !fresh(roster.updated_at_ms, now_ms)
        || !fresh(local.updated_at_ms, now_ms)
        || !valid_local(local)
        || bounds.width == 0
        || bounds.height == 0
        || !(10.0..=1_000.0).contains(&settings.target_max_distance)
        || !(10.0..=360.0).contains(&settings.target_fov)
    {
        return None;
    }
    let local_position = local.position.filter(|position| finite(*position))?;
    let target_role = match detect_player_role(local) {
        ViolenceDistrictRole::Survivor => ViolenceDistrictRole::Killer,
        ViolenceDistrictRole::Killer => ViolenceDistrictRole::Survivor,
        ViolenceDistrictRole::Unknown => return None,
    };
    let view = View::from_matrix(matrix)?;
    let min_cosine = (settings.target_fov * 0.5).to_radians().cos();
    let center = Vec2 {
        x: bounds.width as f32 * 0.5,
        y: bounds.height as f32 * 0.5,
    };

    roster
        .players
        .iter()
        .filter_map(|player| {
            if !valid_player(player)
                || player.key.player_address == local.key.player_address
                || player.character_address == local.character_address
                || player.sequence != roster.sequence
                || player.updated_at_ms != roster.updated_at_ms
                || detect_player_role(player) != target_role
                || matches!(
                    player.life_state,
                    PlayerLifeState::Carried | PlayerLifeState::Hooked
                )
                || (target_role == ViolenceDistrictRole::Survivor
                    && settings.ignore_downed
                    && player.life_state == PlayerLifeState::Downed)
                || !eligible(player)
            {
                return None;
            }
            let position = player.position.filter(|position| finite(*position))?;
            let distance = local_position.distance(position);
            if !distance.is_finite() || distance <= 0.0 || distance > settings.target_max_distance {
                return None;
            }
            if view.cosine(position)? < min_cosine {
                return None;
            }
            let screen =
                world_to_screen(position, matrix, bounds.width as f32, bounds.height as f32)
                    .filter(|point| point_on_screen(*point, bounds));
            let score = match settings.target_mode {
                ViolenceDistrictTargetMode::Nearest => distance,
                ViolenceDistrictTargetMode::ClosestToCrosshair => {
                    let point = screen?;
                    (point.x - center.x).hypot(point.y - center.y)
                }
            };
            Some(Target {
                player,
                distance,
                screen,
                score,
            })
        })
        .min_by(|left, right| {
            left.score
                .total_cmp(&right.score)
                .then_with(|| left.distance.total_cmp(&right.distance))
                .then_with(|| {
                    left.player
                        .key
                        .player_address
                        .cmp(&right.player.key.player_address)
                })
                .then_with(|| left.player.key.generation.cmp(&right.player.key.generation))
        })
}

pub(super) fn draw(commands: &mut Vec<DrawCommand>, target: &Target<'_>) {
    let Some(center) = target.screen else { return };
    commands.push(DrawCommand::Circle {
        center,
        radius: 6.0,
        color: [0, 0, 0, 180],
        thickness: 3.0,
    });
    commands.push(DrawCommand::Circle {
        center,
        radius: 6.0,
        color: [255, 255, 255, 255],
        thickness: 1.25,
    });
}

pub(super) fn fresh(timestamp: u64, now_ms: u64) -> bool {
    timestamp != 0 && timestamp <= now_ms && now_ms - timestamp <= __MAX_AGE_MS
}

pub(super) fn valid_player(player: &PlayerSnapshot) -> bool {
    player.key.player_address != 0
        && player.key.generation != 0
        && player.character_address != 0
        && player.sequence != 0
        && player.health.is_finite()
        && player.max_health.is_finite()
        && player.health >= 0.0
        && player.max_health > 0.0
        && player.health <= player.max_health
        && (player.health > 0.0 || player.life_state == PlayerLifeState::Downed)
}

fn valid_local(player: &PlayerSnapshot) -> bool {
    valid_player(player)
        && player.health > 0.0
        && matches!(
            player.life_state,
            PlayerLifeState::Alive | PlayerLifeState::Injured | PlayerLifeState::Unknown
        )
}

fn finite(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

struct View {
    axes: [[f32; 4]; 3],
}

impl View {
    fn from_matrix(matrix: Mat4) -> Option<Self> {
        if !matrix.data.iter().all(|value| value.is_finite()) {
            return None;
        }
        let mut axes = [[0.0; 4]; 3];
        for (axis, offset) in axes.iter_mut().zip([0, 4, 12]) {
            let row = &matrix.data[offset..offset + 4];
            let length = row[0].hypot(row[1]).hypot(row[2]);
            if !length.is_finite() || length <= f32::EPSILON {
                return None;
            }
            for (value, source) in axis.iter_mut().zip(row) {
                *value = source / length;
                if !value.is_finite() {
                    return None;
                }
            }
        }
        // normalizing the shared perspective rows removes zoom without another camera read.
        for (left, right) in [(0, 1), (0, 2), (1, 2)] {
            let dot = axes[left][0] * axes[right][0]
                + axes[left][1] * axes[right][1]
                + axes[left][2] * axes[right][2];
            if dot.abs() > 0.001 {
                return None;
            }
        }
        Some(Self { axes })
    }

    fn cosine(&self, point: Vec3) -> Option<f32> {
        let [x, y, z] = self
            .axes
            .map(|row| row[0] * point.x + row[1] * point.y + row[2] * point.z + row[3]);
        let length = x.hypot(y).hypot(z);
        (length.is_finite() && length > f32::EPSILON).then(|| (z / length).clamp(-1.0, 1.0))
    }
}
