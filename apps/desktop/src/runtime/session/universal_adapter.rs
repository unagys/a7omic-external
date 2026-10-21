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

        let input_allowed = input_allowed && self.local_position.is_fresh(Instant::now(), intent_max_age);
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
            players.sample_time.map(|sample| sample.at),
            self.local_position.position,
            self.local_position.sampled_at(),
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

    pub fn clear_universal_input(&mut self) -> Result<(), String> {

        if let Err(error) = self.require_current_target() {

            self.universal.release_input();
            return Err(error);

        }

        let players = self.services.players.snapshot();
        let receipt = self.universal.emergency_restore_v2(&players.players, &self.process_session.process);
        let legacy = self.universal.emergency_restore(&players.players, &self.process_session.process);

        let v2_error = receipt
            .error
            .clone()
            .or_else(|| {

                receipt.blocked.then(|| "silent rollback remains blocked until reset".to_string())

            });
        let error = match (v2_error, legacy.err()) {

            (Some(first), Some(second)) => Some(format!("{first}; {second}")),
            (error, None) | (None, error) => error,

        };

        self.universal.state.combat_v2_dispatch = Some(receipt);
        self.universal.release_input();
        self.universal.state.input_allowed = false;

        if let Some(error) = error {

            self.universal.state.silent_aim_restore_error = Some(error.clone());
            return Err(error);

        }

        self.universal.clear_input();
        Ok(())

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
