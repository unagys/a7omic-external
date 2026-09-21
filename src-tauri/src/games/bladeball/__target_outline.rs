use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::process::WindowBounds;
use crate::services::players::PlayerSnapshot;
use crate::shared::frame::DrawCommand;
use crate::shared::math::{Mat4, Vec2, Vec3, world_to_screen};

use super::__target::CursorTarget;

const __BODY_PARTS: [&str; 21] = [
    "Head",
    "Torso",
    "Left Arm",
    "Right Arm",
    "Left Leg",
    "Right Leg",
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
    "HumanoidRootPart",
];

struct OutlineJob {
    epoch: u64,
    target: CursorTarget,
    player: PlayerSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
    sampled_at: Instant,
}

struct OutlineResult {
    epoch: u64,
    target: CursorTarget,
    bounds: WindowBounds,
    sampled_at: Instant,
    commands: Arc<[DrawCommand]>,
}

#[derive(Default)]
struct OutlineSlot {
    pending: Option<OutlineJob>,
    result: Option<OutlineResult>,
    stopped: bool,
}

pub(crate) struct OutlineWorker {
    slot: Arc<(Mutex<OutlineSlot>, Condvar)>,
    epoch: u64,
    active: bool,
}

impl Default for OutlineWorker {
    fn default() -> Self {
        Self {
            slot: Arc::new((Mutex::new(OutlineSlot::default()), Condvar::new())),
            epoch: 0,
            active: false,
        }
    }
}

impl OutlineWorker {
    pub(crate) fn submit(
        &mut self,
        target: &CursorTarget,
        player: &PlayerSnapshot,
        matrix: Mat4,
        bounds: WindowBounds,
    ) {
        if !self.active {
            let slot = self.slot.clone();
            if std::thread::Builder::new()
                .name("bladeball-outline".into())
                .spawn(move || {
                    loop {
                        let job = {
                            let (lock, wake) = &*slot;
                            let Ok(mut state) = lock.lock() else {
                                return;
                            };
                            while state.pending.is_none() && !state.stopped {
                                state = match wake.wait(state) {
                                    Ok(state) => state,
                                    Err(_) => return,
                                };
                            }
                            if state.stopped {
                                return;
                            }
                            state.pending.take().unwrap()
                        };
                        let commands = outline(&job.player, job.matrix, job.bounds);
                        if let Ok(mut state) = slot.0.lock() {
                            if state.stopped {
                                return;
                            }
                            state.result = Some(OutlineResult {
                                epoch: job.epoch,
                                target: job.target,
                                bounds: job.bounds,
                                sampled_at: job.sampled_at,
                                commands: commands.into(),
                            });
                        }
                    }
                })
                .is_err()
            {
                return;
            }
            self.active = true;
        }
        // replace pending geometry instead of queueing stale poses.
        if let Ok(mut state) = self.slot.0.try_lock() {
            state.pending = Some(OutlineJob {
                epoch: self.epoch,
                target: target.clone(),
                player: player.clone(),
                matrix,
                bounds,
                sampled_at: Instant::now(),
            });
            self.slot.1.notify_one();
        }
    }

    pub(crate) fn commands(&self, target: &CursorTarget, bounds: WindowBounds) -> Vec<DrawCommand> {
        let commands = self.slot.0.try_lock().ok().and_then(|state| {
            state
                .result
                .as_ref()
                .filter(|result| {
                    result.epoch == self.epoch
                        && result.target.same_identity(target)
                        && result.bounds == bounds
                        && result.sampled_at.elapsed() <= Duration::from_millis(100)
                })
                .map(|result| result.commands.clone())
        });
        commands
            .map(|commands| commands.to_vec())
            .unwrap_or_default()
    }

    pub(crate) fn clear(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        if let Ok(mut state) = self.slot.0.try_lock() {
            state.pending = None;
            state.result = None;
        }
    }
}

impl Drop for OutlineWorker {
    fn drop(&mut self) {
        if let Ok(mut state) = self.slot.0.lock() {
            state.stopped = true;
            state.pending = None;
            self.slot.1.notify_one();
        }
    }
}

fn cross(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn hull(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.retain(|point| point.x.is_finite() && point.y.is_finite());
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
    points.dedup();
    if points.len() < 3 {
        return Vec::new();
    }
    let mut result = Vec::with_capacity(points.len() * 2);
    for point in &points {
        while result.len() >= 2
            && cross(result[result.len() - 2], result[result.len() - 1], *point) <= 0.0
        {
            result.pop();
        }
        result.push(*point);
    }
    let lower = result.len();
    for point in points.iter().rev().skip(1) {
        while result.len() > lower
            && cross(result[result.len() - 2], result[result.len() - 1], *point) <= 0.0
        {
            result.pop();
        }
        result.push(*point);
    }
    result.pop();
    result
}

fn project_parts(player: &PlayerSnapshot, matrix: Mat4, bounds: WindowBounds) -> Vec<Vec<Vec2>> {
    let names: Vec<_> = if player.parts.contains_key("Torso") {
        __BODY_PARTS[..6].to_vec()
    } else if player.parts.contains_key("UpperTorso") {
        std::iter::once("Head")
            .chain(__BODY_PARTS[6..20].iter().copied())
            .collect()
    } else {
        return Vec::new();
    };
    names
        .iter()
        .map(|name| {
            let position = player.parts.get(*name)?;
            let size = player.part_sizes.get(*name)?;
            let rotation = player.part_rotations.get(*name)?;
            if [size.x, size.y, size.z]
                .iter()
                .any(|v| !v.is_finite() || *v <= 0.0)
                || rotation.data.iter().any(|v| !v.is_finite())
            {
                return None;
            }
            let mut points = Vec::with_capacity(8);
            for x in [-0.5, 0.5] {
                for y in [-0.5, 0.5] {
                    for z in [-0.5, 0.5] {
                        let x = x * size.x;
                        let y = y * size.y;
                        let z = z * size.z;
                        let r = rotation.data;
                        let corner = Vec3 {
                            x: position.x + r[0] * x + r[1] * y + r[2] * z,
                            y: position.y + r[3] * x + r[4] * y + r[5] * z,
                            z: position.z + r[6] * x + r[7] * y + r[8] * z,
                        };
                        points.push(world_to_screen(
                            corner,
                            matrix,
                            bounds.width as f32,
                            bounds.height as f32,
                        )?);
                    }
                }
            }
            let polygon = hull(points);
            (polygon.len() >= 3).then_some(polygon)
        })
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

fn inside(point: Vec2, polygon: &[Vec2], strict: bool) -> bool {
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .all(|(a, b)| {
            let side = cross(*a, *b, point);
            if strict { side > 0.001 } else { side >= -0.001 }
        })
}

fn interpolate(a: Vec2, b: Vec2, t: f32) -> Vec2 {
    Vec2 {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
    }
}

fn boundary(polygons: &[Vec<Vec2>]) -> Vec<(Vec2, Vec2)> {
    let mut edges = Vec::new();
    for (index, polygon) in polygons.iter().enumerate() {
        for (a, b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
            let mut cuts = vec![0.0_f32, 1.0];
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            let length_squared = dx * dx + dy * dy;
            if length_squared < 0.001 {
                continue;
            }
            for (other_index, other) in polygons.iter().enumerate() {
                if other_index == index {
                    continue;
                }
                for (c, d) in other.iter().zip(other.iter().cycle().skip(1)) {
                    let ex = d.x - c.x;
                    let ey = d.y - c.y;
                    let denominator = dx * ey - dy * ex;
                    if denominator.abs() < 0.0001 {
                        if cross(*a, *b, *c).abs() < 0.001 {
                            for point in [c, d] {
                                cuts.push(
                                    (((point.x - a.x) * dx + (point.y - a.y) * dy)
                                        / length_squared)
                                        .clamp(0.0, 1.0),
                                );
                            }
                        }
                        continue;
                    }
                    let t = ((c.x - a.x) * ey - (c.y - a.y) * ex) / denominator;
                    let u = ((c.x - a.x) * dy - (c.y - a.y) * dx) / denominator;
                    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                        cuts.push(t);
                    }
                }
            }
            cuts.sort_by(f32::total_cmp);
            cuts.dedup_by(|a, b| (*a - *b).abs() < 0.00001);
            for pair in cuts.windows(2) {
                let midpoint = interpolate(*a, *b, (pair[0] + pair[1]) * 0.5);
                // the exterior side removes touching seams without hiding shared outer edges.
                let length = length_squared.sqrt();
                let outside = Vec2 {
                    x: midpoint.x + dy / length * 0.01,
                    y: midpoint.y - dx / length * 0.01,
                };
                let covered = polygons.iter().enumerate().any(|(other_index, other)| {
                    other_index != index
                        && (inside(midpoint, other, true)
                            || inside(outside, other, true)
                            || (other_index < index && inside(midpoint, other, false)))
                });
                if !covered {
                    edges.push((interpolate(*a, *b, pair[0]), interpolate(*a, *b, pair[1])));
                }
            }
        }
    }
    edges
}

fn outline(player: &PlayerSnapshot, matrix: Mat4, bounds: WindowBounds) -> Vec<DrawCommand> {
    let polygons = project_parts(player, matrix, bounds);
    let edges = boundary(&polygons);
    let mut commands = Vec::with_capacity(edges.len() * 4);
    for (thickness, alpha) in [(12.0, 8), (8.0, 13), (4.0, 25), (2.0, 166)] {
        for (start, end) in &edges {
            commands.push(DrawCommand::Line {
                start: *start,
                end: *end,
                color: [139, 30, 45, alpha],
                thickness,
            });
        }
    }
    commands
}

#[cfg(test)]
#[path = "__target_outline_tests.rs"]
mod tests;
