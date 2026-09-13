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

    pub(crate) fn stop_macros(&mut self) -> Result<(), String> {
        self.universal
            .session_tools
            .stop_all(&mut self.universal.input)
    }

    pub(crate) fn stop_session_tools(&mut self) -> Result<(), String> {
        let tools = self.stop_macros();
        let cursor = self.mouse_free.stop();
        let errors: Vec<_> = tools.err().into_iter().chain(cursor.err()).collect();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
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
        match self.universal.prepare_combat_mode(
            settings.combat_v2.runtime_mode,
            &players.players,
            &self.process_session.process,
        ) {
            Ok(Some(state)) => return Ok(state),
            Ok(None) => {}
            Err(error) => {
                return finish_universal_result(Err(error), || self.clear_universal_input(true));
            }
        }
        let district_local = activity
            .district_silent
            .then(|| self.services.players.local_snapshot())
            .flatten();
        let sampled_at_ms = crate::shared::time::unix_ms();
        if self.universal.district_aim.configure(
            activity.district_aim.unwrap_or_default(),
            district_local.clone(),
        ) {
            self.universal.dispatcher_v2.clear_pointer();
        }
        let district_input_error = activity
            .district_silent
            .then(|| {
                crate::games::violence_district::__silent::input_error(
                    district_local.as_deref(),
                    sampled_at_ms,
                )
            })
            .flatten();
        let world_generation = match players.status {
            PlayerRosterStatus::Ready | PlayerRosterStatus::Empty => players.sequence,
            _ => 0,
        };
        self.universal.district_silent.set_source(
            self.process_session.addresses.data_model,
            self.process_session.addresses.network_client,
            self.process_session.addresses.players,
            self.process_session.addresses.workspace,
        );
        self.universal.district_aim.set_source(
            self.process_session.addresses.data_model,
            self.process_session.addresses.players,
            self.process_session.addresses.workspace,
        );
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
            input_allowed && district_input_error.is_none(),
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
        let result = match result {
            Ok(mut state) => {
                state.input_block_reason = district_input_error.map(str::to_owned);
                state.spear_passive = crate::games::violence_district::__silent::passive(
                    district_local.as_deref(),
                    sampled_at_ms,
                );
                Ok(state)
            }
            Err(error) => Err(error),
        };
        finish_universal_result(result, || self.clear_universal_input(true))
    }

    pub fn clear_universal_input(&mut self, cancel_macro: bool) -> Result<(), String> {
        let cursor = self.mouse_free.stop();
        let players = self.services.players.snapshot();
        let v2 = self
            .universal
            .emergency_restore_v2(&players.players, &self.process_session.process);
        let legacy = self
            .universal
            .emergency_restore(&players.players, &self.process_session.process);
        let hitboxes = self
            .universal
            .hitbox_extender
            .restore(&self.process_session.process.cleanup());
        let desync = self
            .universal
            .desync
            .restore(&self.process_session.process.cleanup());
        let timer = self
            .universal
            .timer
            .restore(&self.process_session.process.cleanup());
        let release = self.universal.quiesce_input(cancel_macro);
        let mut errors = Vec::new();
        if let Some(error) = v2.error {
            errors.push(error);
        } else if v2.blocked {
            errors.push("silent restore is blocked".to_string());
        }
        errors.extend(legacy.err());
        errors.extend(hitboxes.err());
        errors.extend(desync.err());
        errors.extend(timer.err());
        errors.extend(release.err());
        errors.extend(cursor.err());
        if !errors.is_empty() {
            return Err(errors.join("; "));
        }
        self.universal.clear_input();
        Ok(())
    }

    pub(crate) fn quiesce_universal_input(&mut self) -> Result<(), String> {
        let cursor = self.mouse_free.stop();
        let players = self.services.players.snapshot();
        let v2 = self
            .universal
            .emergency_restore_v2(&players.players, &self.process_session.process);
        let legacy = self
            .universal
            .emergency_restore(&players.players, &self.process_session.process);
        let hitboxes = self
            .universal
            .hitbox_extender
            .restore(&self.process_session.process.cleanup());
        let desync = self
            .universal
            .desync
            .restore(&self.process_session.process.cleanup());
        let timer = self
            .universal
            .timer
            .restore(&self.process_session.process.cleanup());
        let input = self.universal.quiesce_input(true);
        let camera = self.stop_freecam();
        let mut errors = Vec::new();
        if let Some(error) = v2.error {
            errors.push(error);
        } else if v2.blocked {
            errors.push("silent restore is blocked".to_string());
        }
        errors.extend(legacy.err());
        errors.extend(hitboxes.err());
        errors.extend(desync.err());
        errors.extend(timer.err());
        errors.extend(input.err());
        errors.extend(camera.err());
        errors.extend(cursor.err());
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
        self.build_universal_frame_scoped(
            settings,
            bounds,
            crate::games::registry::default_profile(),
            true,
        )
    }

    pub fn build_universal_frame_scoped(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
        profile: crate::state::GameProfile,
        blade_ball_active: bool,
    ) -> Result<RenderFrame, String> {
        let blade_ball_active = blade_ball_active
            && crate::games::bladeball::auto_parry::blade_ball_loaded(
                &self.process_session.process,
                self.process_session.addresses.data_model,
            );
        let source = self.frame_source(profile, bounds)?;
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

fn finish_universal_result<T>(
    result: Result<T, String>,
    cleanup: impl FnOnce() -> Result<(), String>,
) -> Result<T, String> {
    match result {
        Ok(value) => Ok(value),
        Err(error) => match cleanup() {
            Ok(()) => Err(error),
            Err(cleanup) => Err(format!("{error}; input cleanup: {cleanup}")),
        },
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::finish_universal_result;

    #[test]
    fn blocked_state_skips_broad_cleanup_but_fatal_error_runs_it() {
        let cleanups = Cell::new(0);
        let blocked = finish_universal_result(Ok("blocked"), || {
            cleanups.set(cleanups.get() + 1);
            Ok(())
        });
        assert_eq!(blocked, Ok("blocked"));
        assert_eq!(cleanups.get(), 0);

        let fatal = finish_universal_result::<()>(Err("hook overflow".to_string()), || {
            cleanups.set(cleanups.get() + 1);
            Ok(())
        });
        assert_eq!(fatal, Err("hook overflow".to_string()));
        assert_eq!(cleanups.get(), 1);
    }
}
