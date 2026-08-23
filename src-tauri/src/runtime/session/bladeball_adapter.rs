use crate::games::bladeball::esp;
use crate::offsets;
use crate::process::WindowBounds;
use crate::settings::AppSettings;
use crate::shared::frame::RenderFrame;
use crate::shared::math::Mat4;

use super::{EngineSession, string_error};

impl EngineSession {
    pub fn build_frame(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {
        self.refresh_positions();
        let players = self.services.players.snapshot();
        let matrix: Mat4 = self
            .process
            .read(self.addresses.render_engine + offsets::visual_engine::VIEW_MATRIX)
            .map_err(string_error)?;
        Ok(esp::build_frame(
            &players.players,
            self.render_fps,
            self.ping_ms,
            &self.ball_telemetry,
            self.ball_peak_speed,
            matrix,
            settings,
            bounds,
        ))
    }
}
