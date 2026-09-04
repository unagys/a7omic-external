use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::offsets;
use crate::platform::raw_input;
use crate::process::TargetProcess;
use crate::services::player_mods::MovementKeys;
use crate::services::value_lease::ValueLease;
use crate::settings::UniversalFreecamSettings;
use crate::shared::shared_math::{Mat3, Vec3};

const __SCRIPTABLE: i32 = 6;

#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct CameraPose {
    rotation: Mat3,
    position: Vec3,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct FreecamStateDto {
    pub active: bool,
    pub cleanup_pending: bool,
    pub position: Option<Vec3>,
    pub revision: u64,
    pub error: Option<String>,
}

#[derive(Default)]
pub(crate) struct Freecam {
    camera: usize,
    pub(crate) root: usize,
    pose: Option<CameraPose>,
    yaw: f32,
    pitch: f32,
    updated: Option<Instant>,
    camera_type: ValueLease<i32>,
    camera_pose: ValueLease<CameraPose>,
    raw_owned: bool,
    pub(crate) state: FreecamStateDto,
}

impl Freecam {
    pub(crate) fn owns_camera(&self) -> bool {
        self.camera_type.active() || self.camera_pose.active() || self.raw_owned
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update(
        &mut self,
        process: &TargetProcess,
        workspace: usize,
        root: usize,
        settings: &UniversalFreecamSettings,
        keys: MovementKeys,
        boost: bool,
        now: Instant,
    ) -> Result<(), String> {
        let camera = current_camera(process, workspace)?;
        if root == 0 {
            return Err("freecam requires the current player character".to_string());
        }
        if !self.owns_camera() {
            return self.start(process, camera, root, now);
        }
        if camera != self.camera || root != self.root {
            return Err("the camera or character changed; Freecam stopped".to_string());
        }
        self.camera_type
            .ensure(process, camera + offsets::camera::CAMERA_TYPE, __SCRIPTABLE)
            .map_err(|error| format!("freecam camera type failed: {error}"))?;
        let mut pose = self
            .pose
            .ok_or_else(|| "the Freecam pose is unavailable".to_string())?;
        self.camera_pose
            .ensure(process, camera + offsets::camera::ROTATION, pose)
            .map_err(|error| format!("freecam pose failed: {error}"))?;
        if self.state.position != Some(pose.position) {
            self.state.revision = self.state.revision.wrapping_add(1).max(1);
        }
        self.state.position = Some(pose.position);
        let previous = pose;
        let (mouse_x, mouse_y) = raw_input::look_delta()?;
        let angle = settings.sensitivity.to_radians();
        let yaw = self.yaw - mouse_x as f32 * angle;
        let pitch = (self.pitch - mouse_y as f32 * angle).clamp(-1.553_343, 1.553_343);
        if mouse_x != 0 || mouse_y != 0 {
            pose.rotation = rotation(yaw, pitch);
        }
        let elapsed = now
            .saturating_duration_since(self.updated.unwrap_or(now))
            .min(Duration::from_millis(100));
        let rotation = pose.rotation;
        let forward = i8::from(keys.forward) - i8::from(keys.backward);
        let side = i8::from(keys.right) - i8::from(keys.left);
        let vertical = i8::from(keys.up) - i8::from(keys.down);
        let length = f32::from(forward * forward + side * side + vertical * vertical)
            .sqrt()
            .max(1.0);
        let step = settings.speed * if boost { 3.0 } else { 1.0 } * elapsed.as_secs_f32() / length;
        pose.position.x +=
            (f32::from(side) * rotation.data[0] - f32::from(forward) * rotation.data[2]) * step;
        pose.position.y += (f32::from(vertical) - f32::from(forward) * rotation.data[5]) * step;
        pose.position.z +=
            (f32::from(side) * rotation.data[6] - f32::from(forward) * rotation.data[8]) * step;
        if !finite(pose.position) || !rotation.data.iter().all(|value| value.is_finite()) {
            return Err("freecam position is invalid".to_string());
        }
        if pose != previous {
            // failed writes still need rollback, even when the pose is only partly changed.
            self.camera_pose
                .apply(process, camera + offsets::camera::ROTATION, pose)
                .map_err(|error| format!("freecam pose failed: {error}"))?;
        }
        self.pose = Some(pose);
        self.yaw = yaw;
        self.pitch = pitch;
        self.updated = Some(now);
        self.state.active = true;
        self.state.cleanup_pending = false;
        self.state.error = None;
        Ok(())
    }

    fn start(
        &mut self,
        process: &TargetProcess,
        camera: usize,
        root: usize,
        now: Instant,
    ) -> Result<(), String> {
        if offsets::camera::POSITION != offsets::camera::ROTATION + std::mem::size_of::<Mat3>() {
            return Err("the current camera pose layout is unavailable".to_string());
        }
        let camera_type: i32 = process
            .read(camera + offsets::camera::CAMERA_TYPE)
            .map_err(|error| error.to_string())?;
        let pose: CameraPose = process
            .read(camera + offsets::camera::ROTATION)
            .map_err(|error| error.to_string())?;
        let CameraPose { position, rotation } = pose;
        if !(0..=7).contains(&camera_type)
            || !finite(position)
            || !rotation.data.iter().all(|value| value.is_finite())
        {
            return Err("the current camera pose is invalid".to_string());
        }
        self.camera = camera;
        self.root = root;
        self.pose = None;
        self.state.position = None;
        self.state.revision = self.state.revision.wrapping_add(1).max(1);
        self.camera_type
            .apply(process, camera + offsets::camera::CAMERA_TYPE, __SCRIPTABLE)
            .map_err(|error| format!("freecam camera type failed: {error}"))?;
        let pose: CameraPose = process
            .read(camera + offsets::camera::ROTATION)
            .map_err(|error| format!("freecam initial pose is unreadable: {error}"))?;
        if !finite(pose.position) || !pose.rotation.data.iter().all(|value| value.is_finite()) {
            return Err("the current camera pose is invalid".to_string());
        }
        self.camera_pose
            .apply(process, camera + offsets::camera::ROTATION, pose)
            .map_err(|error| format!("freecam initial pose failed: {error}"))?;
        self.yaw = (-pose.rotation.data[2]).atan2(-pose.rotation.data[8]);
        self.pitch = (-pose.rotation.data[5]).clamp(-1.0, 1.0).asin();
        self.pose = Some(pose);
        self.updated = Some(now);
        raw_input::start_look(process.hwnd.0 as usize)?;
        self.raw_owned = true;
        self.state.active = true;
        self.state.cleanup_pending = false;
        self.state.error = None;
        Ok(())
    }

    pub(crate) fn stop(&mut self, process: &TargetProcess, workspace: usize) -> Result<(), String> {
        self.state.active = false;
        self.updated = None;
        let mut errors = Vec::new();
        if self.raw_owned {
            match raw_input::stop() {
                Ok(_) => self.raw_owned = false,
                Err(error) => errors.push(error),
            }
        }
        if self.camera_type.active() || self.camera_pose.active() {
            let current = current_camera(process, workspace);
            if current.as_ref() != Ok(&self.camera) {
                errors.push("camera changed; Freecam restoration is pending".to_string());
            } else {
                let cleanup = process.cleanup();
                let restored = self.camera_pose.restore(&cleanup);
                if restored.is_ok() {
                    self.pose = None;
                }
                errors.extend(restored.err());
                if !self.camera_pose.active() {
                    errors.extend(self.camera_type.restore(&cleanup).err());
                }
            }
        }
        self.state.cleanup_pending = self.owns_camera();
        if errors.is_empty() {
            self.camera = 0;
            self.pose = None;
            Ok(())
        } else {
            let error = errors.join("; ");
            self.state.position = None;
            self.state.error = Some(error.clone());
            Err(error)
        }
    }
}

impl Drop for Freecam {
    fn drop(&mut self) {
        if self.raw_owned {
            let _ = raw_input::stop();
        }
    }
}

fn current_camera(process: &TargetProcess, workspace: usize) -> Result<usize, String> {
    let camera = process
        .read::<usize>(workspace + offsets::workspace::CURRENT_CAMERA)
        .map_err(|error| error.to_string())?;
    if camera == 0 {
        return Err("the current camera is unavailable".to_string());
    }
    Ok(camera)
}

fn finite(position: Vec3) -> bool {
    position.x.is_finite() && position.y.is_finite() && position.z.is_finite()
}

fn rotation(yaw: f32, pitch: f32) -> Mat3 {
    let (yaw_sin, yaw_cos) = yaw.sin_cos();
    let (pitch_sin, pitch_cos) = pitch.sin_cos();
    let forward = Vec3 {
        x: yaw_sin * pitch_cos,
        y: pitch_sin,
        z: yaw_cos * pitch_cos,
    };
    let right = Vec3 {
        x: -yaw_cos,
        y: 0.0,
        z: yaw_sin,
    };
    let up = Vec3 {
        x: right.y * forward.z - right.z * forward.y,
        y: right.z * forward.x - right.x * forward.z,
        z: right.x * forward.y - right.y * forward.x,
    };
    Mat3 {
        data: [
            right.x, up.x, -forward.x, right.y, up.y, -forward.y, right.z, up.z, -forward.z,
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freecam_starts_with_the_camera_axes_and_turns_right() {
        let straight = rotation(std::f32::consts::PI, 0.0);
        for (actual, expected) in straight
            .data
            .into_iter()
            .zip([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0])
        {
            assert!((actual - expected).abs() < 0.00001);
        }
        let right = rotation(std::f32::consts::PI - 0.25, 0.0);
        assert!(-right.data[2] > 0.0);
        assert!(-right.data[8] < 0.0);
    }
}
