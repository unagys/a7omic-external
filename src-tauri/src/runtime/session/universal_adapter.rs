use std::time::Instant;

use crate::games::universal::engine::{
    UniversalActivity, UniversalStateDto, build_runtime_frame, update_runtime,
};
use crate::process::WindowBounds;
use crate::settings::UniversalSettings;
use crate::shared::frame::RenderFrame;

use super::EngineSession;

impl EngineSession {
    pub fn update_universal(
        &mut self,
        settings: &UniversalSettings,
        activity: UniversalActivity,
        input_allowed: bool,
        bounds: WindowBounds,
        now: Instant,
    ) -> Result<UniversalStateDto, String> {
        self.refresh_positions();
        let players = self.services.players.snapshot();
        update_runtime(
            &mut self.universal,
            &self.process_session.process,
            self.process_session.addresses.workspace,
            self.process_session.addresses.render_engine,
            &players.players,
            self.local_position,
            settings,
            activity,
            input_allowed,
            bounds,
            now,
        )
    }

    pub fn clear_universal_input(&mut self) {
        self.universal.clear_input();
    }

    pub fn build_universal_frame(
        &mut self,
        settings: &UniversalSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {
        self.refresh_positions();
        let players = self.services.players.snapshot();
        build_runtime_frame(
            &self.universal,
            &self.process_session.process,
            self.process_session.addresses.render_engine,
            &players.players,
            settings,
            bounds,
        )
    }
}
