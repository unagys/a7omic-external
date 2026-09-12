mod freecam {

    use std::time::{Duration, Instant};

    use serde::{Deserialize, Serialize};

    use crate::offsets;
    use crate::platform::raw_input;
    use crate::process::TargetProcess;
    use crate::services::player_mods::MovementKeys;
    use crate::services::value_lease::ValueLease;
    use crate::settings::UniversalFreecamSettings;
    use crate::shared::shared_math::{Mat3, Vec3};

    const __scriptable: i32 = 6;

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
                .ensure(
                    process,
                    camera + offsets::camera::__camera_type,
                    __scriptable,
                )
                .map_err(|error| format!("freecam camera type failed: {error}"))?;
            let mut pose = self
                .pose
                .ok_or_else(|| "the Freecam pose is unavailable".to_string())?;
            self.camera_pose
                .ensure(process, camera + offsets::camera::__rotation, pose)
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
            let step =
                settings.speed * if boost { 3.0 } else { 1.0 } * elapsed.as_secs_f32() / length;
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
                    .apply(process, camera + offsets::camera::__rotation, pose)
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
            if offsets::camera::__position
                != offsets::camera::__rotation + std::mem::size_of::<Mat3>()
            {
                return Err("the current camera pose layout is unavailable".to_string());
            }
            let camera_type: i32 = process
                .read(camera + offsets::camera::__camera_type)
                .map_err(|error| error.to_string())?;
            let pose: CameraPose = process
                .read(camera + offsets::camera::__rotation)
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
                .apply(
                    process,
                    camera + offsets::camera::__camera_type,
                    __scriptable,
                )
                .map_err(|error| format!("freecam camera type failed: {error}"))?;
            let pose: CameraPose = process
                .read(camera + offsets::camera::__rotation)
                .map_err(|error| format!("freecam initial pose is unreadable: {error}"))?;
            if !finite(pose.position) || !pose.rotation.data.iter().all(|value| value.is_finite()) {
                return Err("the current camera pose is invalid".to_string());
            }
            self.camera_pose
                .apply(process, camera + offsets::camera::__rotation, pose)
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

        pub(crate) fn stop(
            &mut self,
            process: &TargetProcess,
            workspace: usize,
        ) -> Result<(), String> {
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
            .read::<usize>(workspace + offsets::workspace::__current_camera)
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
}

pub(crate) use freecam::Freecam;
pub use freecam::FreecamStateDto;

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::platform::platform_input::{
    InputDispatchReceipt, InputRequest, InputSink, MouseButton, WindowsInput, input_idle_for,
    physical_key,
};
use crate::platform::raw_input::{self, MacroClip};
use crate::settings::UniversalUtilitiesSettings;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MacroAction {
    Record,
    Play,
    Stop,
    Clear,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct MacroStateDto {
    pub status: String,
    pub events: usize,
    pub duration_ms: u64,
    pub submitted: usize,
    pub error: Option<String>,
}

impl Default for MacroStateDto {
    fn default() -> Self {
        Self {
            status: "empty".to_string(),
            events: 0,
            duration_ms: 0,
            submitted: 0,
            error: None,
        }
    }
}

#[derive(Clone, Copy, Default)]
enum MacroMode {
    #[default]
    Idle,
    ArmedRecord(Instant),
    Recording(Instant),
    ArmedPlay(Instant),
    Playing(Instant),
}

impl SessionTools {
    pub(crate) fn macro_action(
        &mut self,
        input: &mut WindowsInput,
        action: MacroAction,
        excluded: [u16; 2],
    ) -> Result<MacroStateDto, String> {
        self.stop_all(input)?;
        self.macro_excluded = excluded;
        match action {
            MacroAction::Record => {
                self.macro_mode = MacroMode::ArmedRecord(Instant::now());
                self.state.macro_recorder.status = "armed_record".to_string();
                self.state.macro_recorder.error = None;
            }
            MacroAction::Play => {
                if self.macro_clip.events.is_empty() {
                    return Err("record a macro before playing it".to_string());
                }
                self.macro_mode = MacroMode::ArmedPlay(Instant::now());
                self.state.macro_recorder.status = "armed_play".to_string();
                self.state.macro_recorder.submitted = 0;
                self.state.macro_recorder.error = None;
            }
            MacroAction::Clear => {
                self.macro_clip = MacroClip::default();
                self.state.macro_recorder = MacroStateDto::default();
            }
            MacroAction::Stop => {}
        }
        Ok(self.state.macro_recorder.clone())
    }

    pub(crate) fn macro_busy(&self) -> bool {
        !matches!(self.macro_mode, MacroMode::Idle) || self.capture_pending
    }

    fn finish_macro(&mut self, input: &mut WindowsInput) -> Result<(), String> {
        if self.capture_pending {
            match raw_input::stop() {
                Ok(clip) => {
                    self.capture_pending = false;
                    self.macro_clip = clip;
                    self.state.macro_recorder.events = self.macro_clip.events.len();
                    self.state.macro_recorder.duration_ms =
                        self.macro_clip.duration.as_millis() as u64;
                }
                Err(error) => {
                    self.state.macro_recorder.status = "failed".to_string();
                    self.state.macro_recorder.error = Some(error.clone());
                    return Err(error);
                }
            }
        }
        if self.owner == Some(Tool::Macro)
            && let Err(error) = input.quiesce()
        {
            self.state.macro_recorder.status = "failed".to_string();
            self.state.macro_recorder.error = Some(error.clone());
            return Err(error);
        }
        self.macro_mode = MacroMode::Idle;
        if self.state.macro_recorder.error.is_none() {
            self.state.macro_recorder.status = if self.macro_clip.events.is_empty() {
                "empty"
            } else {
                "ready"
            }
            .to_string();
        }
        Ok(())
    }

    fn update_macro(
        &mut self,
        input: &mut WindowsInput,
        target: usize,
        now: Instant,
    ) -> Result<(), String> {
        match self.macro_mode {
            MacroMode::ArmedRecord(_) => {
                raw_input::start_recording(target, self.macro_excluded)?;
                self.capture_pending = true;
                self.macro_mode = MacroMode::Recording(now);
                self.state.macro_recorder = MacroStateDto {
                    status: "recording".to_string(),
                    ..Default::default()
                };
            }
            MacroMode::Recording(started) => {
                let (events, finished) = raw_input::progress();
                self.state.macro_recorder.events = events;
                self.state.macro_recorder.duration_ms =
                    now.saturating_duration_since(started).as_millis() as u64;
                if finished || now.saturating_duration_since(started) >= raw_input::__max_duration {
                    self.stop(input)?;
                }
            }
            MacroMode::ArmedPlay(_) => {
                self.macro_mode = MacroMode::Playing(now);
                self.state.macro_recorder.status = "playing".to_string();
            }
            MacroMode::Playing(started) => {
                let elapsed = now.saturating_duration_since(started);
                for _ in 0..128 {
                    let Some(event) = self
                        .macro_clip
                        .events
                        .get(self.state.macro_recorder.submitted)
                    else {
                        break;
                    };
                    if event.at > elapsed {
                        break;
                    }
                    if elapsed.saturating_sub(event.at) > Duration::from_millis(100) {
                        return Err("macro playback fell behind and was stopped".to_string());
                    }
                    input.replay(event.input, target)?;
                    self.state.macro_recorder.submitted += 1;
                }
                if elapsed >= self.macro_clip.duration
                    && self.state.macro_recorder.submitted == self.macro_clip.events.len()
                {
                    self.stop(input)?;
                }
            }
            MacroMode::Idle => {}
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionToolStatus {
    #[default]
    Disabled,
    Paused,
    Waiting,
    Submitted,
    Failed,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SessionToolStateDto {
    pub status: SessionToolStatus,
    pub submitted: u64,
    pub sequence: Option<u64>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SessionToolsStateDto {
    pub anti_afk: SessionToolStateDto,
    pub auto_clicker: SessionToolStateDto,
    pub macro_recorder: MacroStateDto,
}

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    AntiAfk,
    AutoClicker,
    Macro,
}

#[derive(Default)]
pub(crate) struct SessionTools {
    owner: Option<Tool>,
    last_click: Option<Instant>,
    last_anti_afk: Option<Instant>,
    retry_at: Option<Instant>,
    macro_mode: MacroMode,
    macro_clip: MacroClip,
    capture_pending: bool,
    macro_excluded: [u16; 2],
    pub(crate) state: SessionToolsStateDto,
}

impl Drop for SessionTools {
    fn drop(&mut self) {
        if self.capture_pending {
            let _ = raw_input::stop();
        }
    }
}

impl SessionTools {
    fn receipt(&mut self, tool: Tool) -> &mut SessionToolStateDto {
        match tool {
            Tool::AntiAfk => &mut self.state.anti_afk,
            Tool::AutoClicker => &mut self.state.auto_clicker,
            Tool::Macro => unreachable!("macro has its own receipt"),
        }
    }

    pub(crate) fn stop(&mut self, input: &mut WindowsInput) -> Result<(), String> {
        let Some(owner) = self.owner else {
            return Ok(());
        };
        if owner == Tool::Macro {
            self.finish_macro(input)?;
            self.owner = None;
            return Ok(());
        }
        if let Err(error) = input.quiesce() {
            let receipt = self.receipt(owner);
            receipt.status = SessionToolStatus::Failed;
            receipt.error = Some(error.clone());
            return Err(error);
        }
        self.owner = None;
        self.last_click = None;
        self.retry_at = None;
        let receipt = self.receipt(owner);
        receipt.status = SessionToolStatus::Paused;
        receipt.error = None;
        Ok(())
    }

    pub(crate) fn stop_all(&mut self, input: &mut WindowsInput) -> Result<(), String> {
        self.finish_macro(input)?;
        self.stop(input)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update(
        &mut self,
        input: &mut WindowsInput,
        settings: &UniversalUtilitiesSettings,
        anti_afk: bool,
        auto_clicker: bool,
        allowed: bool,
        target_hwnd: usize,
        now: Instant,
    ) {
        if matches!(self.macro_mode, MacroMode::ArmedRecord(started) | MacroMode::ArmedPlay(started) if now.saturating_duration_since(started) > Duration::from_secs(10))
        {
            self.macro_mode = MacroMode::Idle;
            self.state.macro_recorder.status = "failed".to_string();
            self.state.macro_recorder.error = Some(
                "macro start expired; focus Roblox with combat disabled and try again".to_string(),
            );
        }
        let selected = if !allowed {
            None
        } else if !matches!(self.macro_mode, MacroMode::Idle) {
            Some(Tool::Macro)
        } else if auto_clicker {
            Some(Tool::AutoClicker)
        } else {
            anti_afk.then_some(Tool::AntiAfk)
        };
        for (tool, enabled) in [(Tool::AntiAfk, anti_afk), (Tool::AutoClicker, auto_clicker)] {
            let receipt = self.receipt(tool);
            if receipt.error.is_none() {
                receipt.status = if !enabled {
                    SessionToolStatus::Disabled
                } else if selected != Some(tool) {
                    SessionToolStatus::Paused
                } else if receipt.sequence.is_some() {
                    SessionToolStatus::Submitted
                } else {
                    SessionToolStatus::Waiting
                };
            }
        }
        if self.owner != selected {
            if self.stop(input).is_err() {
                return;
            }
            if let Some(tool) = selected {
                if let Err(error) = input.quiesce() {
                    if tool == Tool::Macro {
                        self.state.macro_recorder.status = "failed".to_string();
                        self.state.macro_recorder.error = Some(error);
                        return;
                    }
                    let receipt = self.receipt(tool);
                    receipt.status = SessionToolStatus::Failed;
                    receipt.error = Some(error);
                    return;
                }
                self.owner = Some(tool);
            }
        }
        let Some(tool) = selected else {
            return;
        };
        if tool == Tool::Macro {
            if let Err(error) = self.update_macro(input, target_hwnd, now) {
                self.state.macro_recorder.status = "failed".to_string();
                self.state.macro_recorder.error = Some(error);
                let _ = self.stop(input);
            }
            return;
        }
        if self.retry_at.is_some_and(|retry| now < retry) {
            return;
        }
        let result = if let Some(error) = input.take_error() {
            let _ = self.stop(input);
            Err(error)
        } else {
            self.dispatch(input, settings, tool, target_hwnd, now)
        };
        match result {
            Ok(Some(sequence)) => {
                self.retry_at = None;
                let receipt = self.receipt(tool);
                receipt.status = SessionToolStatus::Submitted;
                receipt.sequence = Some(sequence);
                receipt.submitted = receipt.submitted.saturating_add(1);
                receipt.error = None;
            }
            Ok(None) => {}
            Err(error) => {
                self.retry_at = Some(now + Duration::from_secs(1));
                let receipt = self.receipt(tool);
                receipt.status = SessionToolStatus::Failed;
                receipt.error = Some(error);
            }
        }
    }

    fn dispatch(
        &mut self,
        input: &mut WindowsInput,
        settings: &UniversalUtilitiesSettings,
        tool: Tool,
        target_hwnd: usize,
        now: Instant,
    ) -> Result<Option<u64>, String> {
        let request = match tool {
            Tool::Macro => unreachable!("macro playback uses recorded input"),
            Tool::AutoClicker => {
                let rate = settings.auto_clicker.clicks_per_second.clamp(1, 30);
                let interval = Duration::from_secs_f64(1.0 / f64::from(rate));
                if self
                    .last_click
                    .is_some_and(|last| now.saturating_duration_since(last) < interval)
                {
                    return Ok(None);
                }
                // missed clicks are discarded instead of replayed in a burst.
                self.last_click = Some(now);
                InputRequest::TimedMouse {
                    owner: crate::platform::platform_input::PrimaryInputOwner::SessionTools,
                    button: MouseButton::Left,
                    release_ms: 10,
                    target_hwnd,
                }
            }
            Tool::AntiAfk => {
                let interval =
                    Duration::from_secs(u64::from(settings.anti_afk.idle_seconds.clamp(60, 900)));
                if self
                    .last_anti_afk
                    .is_some_and(|last| now.saturating_duration_since(last) < interval)
                    || input_idle_for()? < interval
                {
                    return Ok(None);
                }
                InputRequest::TimedKey {
                    key: physical_key(settings.anti_afk.key)?,
                    release_ms: 100,
                    target_hwnd,
                }
            }
        };
        match input.send_input(request)? {
            InputDispatchReceipt::TimedMouse(receipt) => {
                Ok(receipt.down_sent.then_some(receipt.sequence))
            }
            InputDispatchReceipt::TimedKey(receipt) => {
                if receipt.down_sent {
                    self.last_anti_afk = Some(now);
                }
                Ok(receipt.down_sent.then_some(receipt.sequence))
            }
            _ => Err("session tool received an unexpected input receipt".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_arm_survives_menu_input_release_but_not_cleanup() {
        let mut tools = SessionTools::default();
        let mut input = WindowsInput::default();
        let receipt = tools
            .macro_action(&mut input, MacroAction::Record, [45, 123])
            .unwrap();
        assert_eq!(receipt.status, "armed_record");
        tools.stop(&mut input).unwrap();
        assert!(tools.macro_busy());
        tools.stop_all(&mut input).unwrap();
        assert!(!tools.macro_busy());
        assert_eq!(tools.state.macro_recorder.status, "empty");
    }
}
