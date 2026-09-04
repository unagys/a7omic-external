use std::time::Instant;

use crate::games::game_runtime::GameFrameSourceHost;
use crate::games::universal::engine::{
    UniversalActivity, UniversalStateDto, build_runtime_frame, update_runtime,
};
use crate::process::WindowBounds;
use crate::services::players::PlayerRosterStatus;
use crate::settings::{AppSettings, UniversalSettings};
use crate::shared::frame::RenderFrame;

use super::EngineSession;

impl EngineSession {
    pub(crate) fn macro_action(
        &mut self,
        action: crate::games::universal::engine::MacroAction,
        excluded: [u16; 2],
    ) -> Result<crate::games::universal::engine::MacroStateDto, String> {
        self.universal
            .session_tools
            .macro_action(&mut self.universal.input, action, excluded)
    }

    pub(crate) fn macro_busy(&self) -> bool {
        self.universal.session_tools.macro_busy()
    }

    pub(crate) fn stop_session_tools(&mut self) -> Result<(), String> {
        self.universal
            .session_tools
            .stop_all(&mut self.universal.input)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_universal(
        &mut self,
        settings: &UniversalSettings,
        settings_revision: u64,
        activity: UniversalActivity,
        input_allowed: bool,
        authenticated: bool,
        focused: bool,
        menu_open: bool,
        bounds: WindowBounds,
        visibility_interval: std::time::Duration,
        intent_max_age: std::time::Duration,
        render_interval: std::time::Duration,
        control_interval: std::time::Duration,
        now: Instant,
    ) -> Result<UniversalStateDto, String> {
        let players = self.services.players.snapshot();
        let world_generation = match players.status {
            PlayerRosterStatus::Ready | PlayerRosterStatus::Empty => players.sequence,
            _ => 0,
        };
        let result = update_runtime(
            &mut self.universal,
            &self.process_session.process,
            self.process_session.addresses.workspace,
            self.process_session.addresses.render_engine,
            self.local_root_address,
            &players.players,
            self.local_preview.as_ref(),
            world_generation,
            players.updated_at_ms,
            self.local_position,
            settings,
            settings_revision,
            activity,
            input_allowed,
            authenticated,
            focused,
            menu_open,
            self.ping_ms,
            self.ping_sampled_at,
            bounds,
            visibility_interval,
            intent_max_age,
            render_interval,
            control_interval,
            now,
        );
        match result {
            Ok(state) => Ok(state),
            Err(error) => match self.clear_universal_input(true) {
                Ok(()) => Err(error),
                Err(cleanup) => Err(format!("{error}; input cleanup: {cleanup}")),
            },
        }
    }

    pub fn clear_universal_input(&mut self, cancel_macro: bool) -> Result<(), String> {
        let players = self.services.players.snapshot();
        let v2 = self
            .universal
            .emergency_restore_v2(&players.players, &self.process_session.process);
        let legacy = self
            .universal
            .emergency_restore(&players.players, &self.process_session.process);
        let release = self.universal.quiesce_input(cancel_macro);
        let mut errors = Vec::new();
        if let Some(error) = v2.error {
            errors.push(error);
        } else if v2.blocked {
            errors.push("silent restore is blocked".to_string());
        }
        errors.extend(legacy.err());
        errors.extend(release.err());
        if !errors.is_empty() {
            return Err(errors.join("; "));
        }
        self.universal.clear_input();
        Ok(())
    }

    pub(crate) fn quiesce_universal_input(&mut self) -> Result<(), String> {
        let players = self.services.players.snapshot();
        let v2 = self
            .universal
            .emergency_restore_v2(&players.players, &self.process_session.process);
        let legacy = self
            .universal
            .emergency_restore(&players.players, &self.process_session.process);
        let input = self.universal.quiesce_input(true);
        let camera = self.stop_freecam();
        let mut errors = Vec::new();
        if let Some(error) = v2.error {
            errors.push(error);
        } else if v2.blocked {
            errors.push("silent restore is blocked".to_string());
        }
        errors.extend(legacy.err());
        errors.extend(input.err());
        errors.extend(camera.err());
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    pub fn build_universal_frame(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {

        self.build_universal_frame_scoped(settings, bounds, true)

    }

    pub fn build_universal_frame_scoped(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
        blade_ball_active: bool,
    ) -> Result<RenderFrame, String> {
        let blade_ball_active = blade_ball_active
            && crate::games::bladeball::auto_parry::blade_ball_loaded(
                &self.process_session.process,
                self.process_session.addresses.data_model,
            );
        let source = self.frame_source(crate::games::registry::default_profile(), bounds)?;
        let cursor = self
            .universal
            .last_viewport
            .filter(|viewport| viewport.bounds == bounds)
            .map(|viewport| viewport.anchor)
            .or_else(|| {
                crate::platform::platform_input::cursor_position(self.process_session.process.hwnd)
            });
        let mut frame = build_runtime_frame(
            &mut self.universal,
            source.as_ref(),
            self.local_preview.as_ref(),
            &settings.universal,
            &settings.blade_ball.esp,
            blade_ball_active,
            bounds,
            cursor,
        );
        if let Some(source) = source.as_ref() {
            self.draw_home_target(
                &mut frame,
                source,
                settings.universal.utilities.target_hud_enabled,
            );
        }
        Ok(frame)
    }
}
