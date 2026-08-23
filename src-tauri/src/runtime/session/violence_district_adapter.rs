use std::time::Instant;

use crate::games::universal::engine::{
    UniversalActivity, UniversalStateDto, build_runtime_frame, update_runtime,
};
use crate::games::violence_district::{ViolenceDistrictStateDto, esp};
use crate::process::WindowBounds;
use crate::settings::ViolenceDistrictSettings;
use crate::shared::frame::{DrawCommand, RenderFrame};
use crate::shared::math::Vec2;

use super::EngineSession;

impl EngineSession {
    pub(crate) fn update_violence_district(
        &mut self,
        settings: &ViolenceDistrictSettings,
        activity: UniversalActivity,
        input_allowed: bool,
        bounds: WindowBounds,
        now: Instant,
    ) -> Result<(UniversalStateDto, ViolenceDistrictStateDto), String> {
        self.refresh_positions();
        let players = self.services.players.snapshot();
        let universal_settings = settings.universal();
        let universal = update_runtime(
            &mut self.universal,
            &self.process_session.process,
            self.process_session.addresses.workspace,
            self.process_session.addresses.render_engine,
            &players.players,
            self.local_position,
            &universal_settings,
            activity,
            input_allowed,
            bounds,
            now,
        )?;
        let state = self.violence_district.update(
            &self.process_session.process,
            self.process_session.addresses.data_model,
            self.process_session.addresses.workspace,
            self.process_session.addresses.local_player,
            self.local_team,
            self.local_root_address,
            self.local_position,
            &players.players,
            self.ping_ms,
            settings,
            input_allowed,
            now,
        );
        Ok((universal, state))
    }

    pub(crate) fn violence_district_state(&self) -> ViolenceDistrictStateDto {
        self.violence_district.state()
    }

    pub(crate) fn build_violence_district_frame(
        &mut self,
        settings: &ViolenceDistrictSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {
        self.refresh_positions();
        let players = self.services.players.snapshot();
        let universal_settings = settings.universal();
        let mut frame = build_runtime_frame(
            &self.universal,
            &self.process_session.process,
            self.process_session.addresses.render_engine,
            &players.players,
            &universal_settings,
            bounds,
        )?;
        let object_frame = esp::build_object_frame(
            &self.process_session.process,
            self.process_session.addresses.render_engine,
            self.violence_district.objects(),
            self.local_position,
            &settings.world.object_esp,
            bounds,
        )?;
        frame.commands.extend(object_frame.commands);
        if settings.world.crosshair {
            let center = Vec2 {
                x: bounds.width as f32 * 0.5,
                y: bounds.height as f32 * 0.5,
            };
            for (start, end) in [
                (
                    Vec2 {
                        x: center.x - 6.0,
                        y: center.y,
                    },
                    Vec2 {
                        x: center.x + 6.0,
                        y: center.y,
                    },
                ),
                (
                    Vec2 {
                        x: center.x,
                        y: center.y - 6.0,
                    },
                    Vec2 {
                        x: center.x,
                        y: center.y + 6.0,
                    },
                ),
            ] {
                frame.commands.push(DrawCommand::Line {
                    start,
                    end,
                    color: [255, 255, 255, 230],
                    thickness: 1.0,
                });
            }
        }
        Ok(frame)
    }
}
