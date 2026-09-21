use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::combat::UniversalEngine;
use super::{VisibilityCapability, segment_hit_obb};
use crate::offsets;
use crate::process::{TargetProcess, WindowBounds};
use crate::shared::shared_math::{Mat3, Vec2, Vec3};
use crate::shared::time::unix_ms;

const __viewport_max_age: Duration = Duration::from_millis(100);
const __geometry_max_age: Duration = Duration::from_millis(750);
const __root_clearance: f32 = 3.0;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ClickTpStateDto {
    pub status: String,
    pub sequence: u64,
    pub destination: Option<Vec3>,
    pub error: Option<String>,
    pub updated_at_ms: u64,
}

impl Default for ClickTpStateDto {
    fn default() -> Self {
        Self {
            status: "idle".to_string(),
            sequence: 0,
            destination: None,
            error: None,
            updated_at_ms: 0,
        }
    }
}

impl UniversalEngine {
    pub(crate) fn record_click_tp(&mut self, result: &Result<Vec3, String>) {
        self.click_tp_state.sequence = self.click_tp_state.sequence.wrapping_add(1).max(1);
        self.click_tp_state.updated_at_ms = unix_ms();
        match result {
            Ok(destination) => {
                self.click_tp_state.status = "applied".to_string();
                self.click_tp_state.destination = Some(*destination);
                self.click_tp_state.error = None;
            }
            Err(error) => {
                self.click_tp_state.status = "failed".to_string();
                self.click_tp_state.destination = None;
                self.click_tp_state.error = Some(error.clone());
            }
        }
        self.state.click_tp = self.click_tp_state.clone();
    }
}

pub(crate) fn click_tp_destination(
    engine: &UniversalEngine,
    process: &TargetProcess,
    workspace: usize,
    max_distance: f32,
    now: Instant,
) -> Result<Vec3, String> {
    if engine.state.visibility_capability != VisibilityCapability::Ready {
        return Err("Click TP world geometry is still scanning".to_string());
    }
    let viewport = engine
        .last_viewport
        .ok_or_else(|| "Click TP viewport is unavailable".to_string())?;
    if now.saturating_duration_since(viewport.captured_at) > __viewport_max_age {
        return Err("Click TP viewport is stale".to_string());
    }
    let published_at = engine
        .visibility
        .geometry_published_at()
        .ok_or_else(|| "Click TP world geometry is unavailable".to_string())?;
    if now.saturating_duration_since(published_at) > __geometry_max_age {
        return Err("Click TP world geometry is stale".to_string());
    }
    let current_camera = process
        .read::<usize>(workspace + offsets::workspace::__current_camera)
        .map_err(|error| error.to_string())?;
    if current_camera == 0 {
        return Err("Click TP camera is unavailable".to_string());
    }
    let position = process
        .read::<Vec3>(current_camera + offsets::camera::__position)
        .map_err(|error| error.to_string())?;
    let rotation = process
        .read::<Mat3>(current_camera + offsets::camera::__rotation)
        .map_err(|error| error.to_string())?;
    let fov = process
        .read::<f32>(current_camera + offsets::camera::__field_of_view)
        .map_err(|error| error.to_string())?;
    let direction = screen_ray(viewport.anchor, viewport.bounds, rotation, fov)?;
    let distance = max_distance.clamp(25.0, 10_000.0);
    let end = add(position, scale(direction, distance));
    let (geometry, _) = engine.visibility.exact_geometry();
    let (fraction, _) = geometry
        .iter()
        .filter_map(|part| segment_hit_obb(position, end, *part))
        .min_by(|left, right| left.0.total_cmp(&right.0))
        .ok_or_else(|| "Click TP did not hit a world surface".to_string())?;
    let hit = add(position, scale(direction, distance * fraction));
    let destination = Vec3 {
        x: hit.x,
        y: hit.y + __root_clearance,
        z: hit.z,
    };
    if !finite_vec3(destination) {
        return Err("Click TP destination is invalid".to_string());
    }
    Ok(destination)
}

fn screen_ray(
    cursor: Vec2,
    bounds: WindowBounds,
    rotation: Mat3,
    vertical_fov_radians: f32,
) -> Result<Vec3, String> {
    if bounds.width == 0
        || bounds.height == 0
        || !finite_vec2(cursor)
        || cursor.x < 0.0
        || cursor.y < 0.0
        || cursor.x > bounds.width as f32
        || cursor.y > bounds.height as f32
        || !rotation.data.iter().all(|value| value.is_finite())
        || !vertical_fov_radians.is_finite()
        || !(1.0_f32.to_radians()..=120.0_f32.to_radians()).contains(&vertical_fov_radians)
    {
        return Err("Click TP camera ray is invalid".to_string());
    }
    let width = bounds.width as f32;
    let height = bounds.height as f32;
    let x = cursor.x.mul_add(2.0 / width, -1.0);
    let y = 1.0 - cursor.y * (2.0 / height);
    let spread = (vertical_fov_radians * 0.5).tan();
    let aspect = width / height;
    let right = Vec3 {
        x: rotation.data[0],
        y: rotation.data[3],
        z: rotation.data[6],
    };
    let up = Vec3 {
        x: rotation.data[1],
        y: rotation.data[4],
        z: rotation.data[7],
    };
    let forward = Vec3 {
        x: -rotation.data[2],
        y: -rotation.data[5],
        z: -rotation.data[8],
    };
    normalize(add(
        forward,
        add(scale(right, x * spread * aspect), scale(up, y * spread)),
    ))
    .ok_or_else(|| "Click TP camera ray is invalid".to_string())
}

fn finite_vec2(value: Vec2) -> bool {
    value.x.is_finite() && value.y.is_finite()
}

fn finite_vec3(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

fn normalize(value: Vec3) -> Option<Vec3> {
    let length = (value.x * value.x + value.y * value.y + value.z * value.z).sqrt();
    (length > f32::EPSILON && length.is_finite()).then(|| scale(value, length.recip()))
}

fn add(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.x + right.x,
        y: left.y + right.y,
        z: left.z + right.z,
    }
}

fn scale(value: Vec3, amount: f32) -> Vec3 {
    Vec3 {
        x: value.x * amount,
        y: value.y * amount,
        z: value.z * amount,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity() -> Mat3 {
        Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        }
    }

    fn bounds() -> WindowBounds {
        WindowBounds {
            width: 1_600,
            height: 900,
            ..Default::default()
        }
    }

    #[test]
    fn center_cursor_uses_camera_forward() {
        let ray = screen_ray(
            Vec2 { x: 800.0, y: 450.0 },
            bounds(),
            identity(),
            70.0_f32.to_radians(),
        )
        .unwrap();
        assert!((ray.x).abs() < 1e-6);
        assert!((ray.y).abs() < 1e-6);
        assert!((ray.z + 1.0).abs() < 1e-6);
    }

    #[test]
    fn free_cursor_ray_tracks_both_viewport_axes() {
        let ray = screen_ray(
            Vec2 { x: 1_600.0, y: 0.0 },
            bounds(),
            identity(),
            70.0_f32.to_radians(),
        )
        .unwrap();
        assert!(ray.x > 0.0);
        assert!(ray.y > 0.0);
        assert!(ray.z < 0.0);
    }

    #[test]
    fn cursor_outside_the_client_is_rejected() {
        assert_eq!(
            screen_ray(
                Vec2 { x: -1.0, y: 450.0 },
                bounds(),
                identity(),
                70.0_f32.to_radians(),
            ),
            Err("Click TP camera ray is invalid".to_string())
        );
    }
}
