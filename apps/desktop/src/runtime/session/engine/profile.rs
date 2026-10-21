use super::*;
use crate::services::player_mods::AvatarVisualStateDto;
use std::time::Instant;

impl EngineSession {
    pub(crate) fn suspend_target(&mut self) {

        self.motion_worker.clear();
        self.roster_worker.clear();
        self.local_position.available = false;

        self.clear_combat_input();
        // preserve restoration leases without writing through an unvalidated owner.
        self.universal.release_input();

    }

    pub fn reset_profile_state(&mut self) {

        self.motion_worker.clear();
        self.roster_worker.clear();

        // restoration belongs to a validated caller, never to an owner-change reset.
        self.combat.reset_profile();
        self.target_outline.clear();
        self.parry_visualizer.clear();
        self.bladeball_debug_target = false;
        self.cursor_viewport = Default::default();

        self.universal.reset_profile();
        self.violence_district.reset();
        self.ranked_tracker = RankedTrackerEngine::default();

        self.services.players.clear(SampleTime::barrier(crate::shared::time::unix_ms()));
        self.local_position = LocalPosition::default();
        self.local_root_address = 0;
        self.local_character_address = 0;
        self.local_team = 0;
        self.local_head = None;
        self.head_error = None;

        self.ball_telemetry = BallTelemetryDto::default();
        self.ball_peak_id = None;
        self.ball_peak_speed = None;

    }

    pub fn restore_violence_district(&mut self) -> Result<(), String> {

        let cleanup = self.process_session.process.cleanup();
        self.violence_district.restore(&cleanup)

    }

    pub fn update_player_mods_profile(
        &mut self,
        settings: &crate::settings::PlayerModsSettings,
        foreground: bool,
        keys: MovementKeys,
        now: std::time::Instant,
    ) -> PlayerModsStateDto {

        let mut state = self.player_mods.update(
            &self.process_session.process,
            self.process_session.addresses.workspace,
            self.process_session.addresses.local_player,
            settings,
            foreground,
            keys,
            now,
        );
        state.avatar_visuals = self.avatar_visuals.state();
        state

    }

    pub(crate) fn update_avatar_visuals(&mut self, enabled: bool) -> AvatarVisualStateDto {

        self.avatar_visuals.update(
            &self.process_session.process,
            (self.process_session.addresses.local_player, self.process_session.addresses.workspace),
            enabled,
            self.local_head,
            self.head_error.as_deref(),
        )

    }

    pub fn restore_player_mods(&mut self) -> PlayerModsStateDto {

        let cleanup = self.process_session.process.cleanup();
        let mut state = self.player_mods.restore(&cleanup);
        state.avatar_visuals = self.avatar_visuals.update(
            &cleanup,
            (self.process_session.addresses.local_player, self.process_session.addresses.workspace),
            false,
            None,
            None,
        );

        if let Some(error) = &state.avatar_visuals.last_error {

            state.last_error.get_or_insert_with(|| error.clone());
            state.status = "restore_failed".to_string();

        }
        state

    }

    pub fn update_fastflags_profile(&mut self, settings: &FastFlagSettings, now: Instant) -> FastFlagStateDto {

        self.fastflags.tick(&self.process_session.process, settings, now)

    }

    pub fn restore_fastflags(&mut self) -> FastFlagStateDto {

        let cleanup = self.process_session.process.cleanup();
        self.fastflags.restore_enabled(&cleanup)

    }

    pub fn update_ranked_tracker(&mut self, settings: &AppSettings) -> RankedTrackerStateDto {

        match self.ranked_snapshot(settings.ranked_tracker.enabled) {

            Ok(snapshot) => self.ranked_tracker.tick(snapshot, &settings.ranked_tracker),
            Err(_) => self.ranked_tracker.sample_failed(&settings.ranked_tracker),

        }

    }
}
