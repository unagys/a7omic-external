use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use crate::math::{Mat4, Vec2, world_to_screen};
use crate::offsets;
use crate::process::WindowBounds;
use crate::settings::AppSettings;

use super::{EngineSession, string_error};

impl EngineSession {
    pub fn tick_aimbot(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<(), String> {
        if !settings.aimbot.enabled || !key_pressed(settings.aimbot.aimbot_key) {
            self.locked_player = 0;
            return Ok(());
        }
        let matrix: Mat4 = self
            .process
            .read(self.addresses.render_engine + offsets::visual_engine::VIEW_MATRIX)
            .map_err(string_error)?;
        let cursor = cursor_position().ok_or("cursor position is unavailable")?;
        let local_cursor = Vec2 {
            x: cursor.x as f32 - bounds.x as f32,
            y: cursor.y as f32 - bounds.y as f32,
        };

        if self.locked_player == 0 {
            let mut closest = f32::MAX;
            for player in &self.players {
                if settings.team_check && player.team != 0 && player.team == self.local_team {
                    continue;
                }
                let part_name = if settings.aimbot.aim_target == 0 {
                    "Head"
                } else {
                    "HumanoidRootPart"
                };
                let Some(position) = player.parts.get(part_name) else {
                    continue;
                };
                let Some(screen) =
                    world_to_screen(*position, matrix, bounds.width as f32, bounds.height as f32)
                else {
                    continue;
                };
                let dx = screen.x - local_cursor.x;
                let dy = screen.y - local_cursor.y;
                let distance = (dx * dx + dy * dy).sqrt();
                if distance < settings.aimbot.fov_radius && distance < closest {
                    closest = distance;
                    self.locked_player = player.player;
                }
            }
        }

        let Some(player) = self
            .players
            .iter()
            .find(|player| player.player == self.locked_player)
        else {
            self.locked_player = 0;
            return Ok(());
        };
        let part_name = if settings.aimbot.aim_target == 0 {
            "Head"
        } else {
            "HumanoidRootPart"
        };
        let Some(position) = player.parts.get(part_name) else {
            self.locked_player = 0;
            return Ok(());
        };
        let Some(screen) =
            world_to_screen(*position, matrix, bounds.width as f32, bounds.height as f32)
        else {
            self.locked_player = 0;
            return Ok(());
        };
        move_mouse(
            (screen.x - local_cursor.x) / settings.aimbot.smoothing,
            (screen.y - local_cursor.y) / settings.aimbot.smoothing,
        );
        Ok(())
    }
}
fn key_pressed(key: i32) -> bool {
    unsafe { GetAsyncKeyState(key) < 0 }
}

pub(super) fn cursor_position() -> Option<POINT> {
    let mut point = POINT::default();
    unsafe { GetCursorPos(&mut point).ok()? };
    Some(point)
}

fn move_mouse(x: f32, y: f32) {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: x as i32,
                dy: y as i32,
                dwFlags: MOUSEEVENTF_MOVE,
                ..Default::default()
            },
        },
    };
    unsafe {
        SendInput(&[input], size_of::<INPUT>() as i32);
    }
}
