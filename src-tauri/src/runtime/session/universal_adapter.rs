use std::time::Instant;

use crate::games::universal::engine::{
    UniversalActivity, UniversalStateDto, WidgetContext, build_runtime_frame, update_runtime,
};
use crate::process::WindowBounds;
use crate::settings::UniversalSettings;
use crate::shared::frame::RenderFrame;

use super::EngineSession;

impl EngineSession {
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
        update_runtime(
            &mut self.universal,
            &self.process_session.process,
            self.process_session.addresses.workspace,
            self.process_session.addresses.render_engine,
            self.local_root_address,
            &players.players,
            players.sequence,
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
        )
    }

    pub fn clear_universal_input(&mut self) {
        let players = self.services.players.snapshot();
        self.universal
            .emergency_restore_v2(&players.players, &self.process_session.process);
        self.universal
            .emergency_restore(&players.players, &self.process_session.process);
        self.universal.clear_input();
    }

    pub fn build_universal_frame(
        &mut self,
        settings: &UniversalSettings,
        bounds: WindowBounds,
        hide_identity: bool,
    ) -> Result<RenderFrame, String> {
        let players = self.services.players.snapshot();
        build_runtime_frame(
            &mut self.universal,
            &self.process_session.process,
            self.process_session.addresses.render_engine,
            &players.players,
            settings,
            bounds,
            WidgetContext {
                tracked: self.home_player_actions.track.as_deref(),
                spectated: self.home_player_actions.spectate.as_deref(),
                hide_identity,
            },
        )
    }
}
