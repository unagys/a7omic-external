use super::*;

pub(super) fn tick_active_game(
    active_game: &mut Option<Box<dyn GameRuntime>>,
    state: &SharedState,
    settings: &AppSettings,
    writes_allowed: bool,
    now: Instant,
    last_maintenance: &mut Instant,
) -> Result<GameDemand, String> {
    if !default_profile_allowed(state) {
        return Ok(GameDemand::default());
    }
    let Some(game) = active_game.as_mut() else {
        return Ok(GameDemand::default());
    };
    let demand = game.demand(settings);
    if !writes_allowed {
        return Ok(demand);
    }
    let result = game.control(settings, now).and_then(|()| {
        if now.saturating_duration_since(*last_maintenance) >= demand.maintenance_interval {
            *last_maintenance = now;
            game.maintenance(settings, now)?;
        }
        Ok(())
    });
    match result {
        Ok(()) => Ok(demand),
        Err(error) => {
            let error = fail_game_runtime(active_game, error);
            state.update(|current| {
                current.selected_game = None;
                current.profile_status = ProfileStatus::Error;
                current.profile_error = Some(error.clone());
            });
            Err(error)
        }
    }
}

pub(super) fn fail_game_runtime(
    active_game: &mut Option<Box<dyn GameRuntime>>,
    error: String,
) -> String {
    match active_game.as_mut().map(|game| game.quiesce_input()) {
        Some(Err(cleanup_error)) => format!("{error}; input release failed: {cleanup_error}"),
        _ => error,
    }
}

fn runtime_input_allowed(
    auth_active: bool,
    target_focused: bool,
    menu_focused: bool,
    menu_open: bool,
) -> bool {
    auth_active && target_focused && !menu_focused && !menu_open
}

fn mouse_free_shortcuts_allowed(
    input_ready: bool,
    auth_active: bool,
    target_focused: bool,
    menu_focused: bool,
    menu_open: bool,
    input_captured: bool,
    macro_busy: bool,
) -> bool {
    input_ready
        && auth_active
        && (target_focused || menu_focused || menu_open)
        && !input_captured
        && !macro_busy
}

pub(super) struct GameplayFrame {
    pub(super) universal_player_mods: PlayerModsSettings,
    pub(super) settings: Arc<AppSettings>,
    pub(super) next_tick: Duration,
}

pub(super) struct GameplayContext<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) state: &'a SharedState,
    pub(super) auth: &'a AuthControl,
    pub(super) active: &'a mut EngineSession,
    pub(super) target_focused: bool,
    pub(super) menu_focused: bool,
    pub(super) input_ready: bool,
    pub(super) bounds: WindowBounds,
    pub(super) feature_keys: &'a mut FeatureKeys,
    pub(super) now: Instant,
    pub(super) last_universal_update: &'a mut Instant,
    pub(super) last_universal: &'a mut UniversalStateDto,
    pub(super) last_universal_emit: &'a mut Instant,
    pub(super) cadence: RuntimeCadence,
    pub(super) game_demand: GameDemand,
}

pub(super) fn update_gameplay(context: GameplayContext<'_>) -> GameplayFrame {
    let GameplayContext {
        app,
        state,
        auth,
        active,
        target_focused,
        menu_focused,
        input_ready,
        bounds,
        feature_keys,
        now,
        last_universal_update,
        last_universal,
        last_universal_emit,
        cadence,
        game_demand,
    } = context;
    let previous_mouse_free = last_universal.mouse_free.clone();
    if game_demand.dynamic_world || game_demand.full_skeleton {
        active.refresh_player_motion(game_demand.full_skeleton);
    }
    let menu_open = state.read(|current| current.menu_open);
    let input_allowed = input_ready
        && runtime_input_allowed(auth.is_active(), target_focused, menu_focused, menu_open)
        && !state.input_captured()
        && !active.input_captured;
    let mouse_free_shortcuts_allowed = mouse_free_shortcuts_allowed(
        input_ready,
        auth.is_active(),
        target_focused,
        menu_focused,
        menu_open,
        state.input_captured() || active.input_captured,
        active.macro_busy(),
    );
    let (mut activity, mut player_mods, settings) = update_universal_keys(
        app,
        state,
        feature_keys,
        game_demand.universal_tools,
        game_demand.silent_aim_only,
        input_allowed && !active.macro_busy(),
        mouse_free_shortcuts_allowed,
        active.freecam.state.active,
    );
    let was_freecam = active.freecam.state.active;
    active.mouse_free.update(
        active.process_session.addresses.data_model,
        game_demand.silent_aim_only && activity.mouse_free,
        key_down(0x02),
        input_allowed && !active.macro_busy(),
    );
    active.update_freecam(
        &settings.universal.utilities.freecam,
        game_demand.universal_tools && activity.freecam,
        input_allowed && !game_demand.input_busy,
        MovementKeys {
            forward: key_down(0x57),
            backward: key_down(0x53),
            left: key_down(0x41),
            right: key_down(0x44),
            up: key_down(0x45),
            down: key_down(0x51),
        },
        key_down(0x10),
        now,
    );
    if was_freecam && !active.freecam.state.active {
        let restored = active.restore_player_mods();
        if let Some(error) = &restored.last_error {
            active.freecam.state.error = Some(error.clone());
            active.freecam.state.cleanup_pending = true;
        }
        let _ = app.emit("app://player-mods-state", &restored);
    } else if !was_freecam && active.freecam.state.active {
        let generation = state.read(|current| current.target_generation.clone());
        let _ = app.emit(
            "app://player-actions",
            &(generation, active.home_player_actions()),
        );
    }
    if activity.freecam || active.freecam.owns_camera() {
        activity.aimbot = false;
        activity.silent_aim = false;
        activity.triggerbot = false;
        activity.target_hovering = false;
    }
    if activity.target_hovering {
        player_mods.fly_enabled = false;
        player_mods.float_enabled = false;
    }
    activity.session_input_blocked =
        game_demand.input_busy || activity.freecam || active.freecam.owns_camera();
    activity.camera_input_blocked = game_demand.camera_busy
        || activity.freecam
        || active.freecam.owns_camera()
        || active.mouse_free.state.camera_blocked;
    let control_interval = cadence.control_interval(
        game_demand.full_rate_control || game_demand.universal_tools || game_demand.silent_aim_only,
        false,
        game_demand.universal_tools && activity.busy(),
        false,
        None,
    );
    if (game_demand.universal_tools || game_demand.silent_aim_only)
        && frame_due(now, last_universal_update, control_interval)
    {
        let revision = feature_keys.settings_revision.unwrap_or_default();
        let combat_settings = if game_demand.silent_aim_only {
            if feature_keys
                .district_combat
                .as_ref()
                .is_none_or(|(cached, _)| *cached != revision)
            {
                feature_keys.district_combat =
                    Some((revision, district_combat_settings(&settings)));
            }
            &feature_keys.district_combat.as_ref().unwrap().1
        } else {
            &settings.universal
        };
        *last_universal = active
            .update_universal(
                combat_settings,
                revision,
                activity,
                input_allowed,
                auth.is_active(),
                target_focused,
                menu_open,
                bounds,
                Duration::ZERO,
                cadence.render_interval().saturating_mul(2),
                cadence.render_interval(),
                control_interval,
                now,
            )
            .unwrap_or_else(|error| UniversalStateDto {
                active: true,
                input_allowed,
                aimbot_active: activity.aimbot,
                aimbot_status: "read_error".to_string(),
                aimbot_input_result: Some(error.clone()),
                silent_aim_active: activity.silent_aim,
                silent_aim_status: "read_error".to_string(),
                silent_aim_restore_error: Some(error.clone()),
                triggerbot_active: activity.triggerbot,
                triggerbot_status: "read_error".to_string(),
                triggerbot_input_result: Some(error),
                updated_at_ms: unix_ms(),
                ..Default::default()
            });
    } else if !game_demand.universal_tools && !game_demand.silent_aim_only {
        *last_universal = UniversalStateDto::default();
    }
    if game_demand.universal_tools && activity.click_tp {
        let result =
            active.click_teleport(settings.universal.player_mods.click_tp.max_distance, now);
        last_universal.click_tp = active.universal.state.click_tp.clone();
        last_universal.updated_at_ms = last_universal
            .updated_at_ms
            .max(crate::shared::time::unix_ms());
        if settings.universal.player_mods.click_tp.notify {
            emit_feature_notice(
                app,
                state,
                FeatureNoticeDto {
                    label: if result.is_ok() {
                        "Click TP applied".to_string()
                    } else {
                        "Click TP failed".to_string()
                    },
                    enabled: result.is_ok(),
                },
            );
        }
    }
    last_universal.freecam = active.freecam.state.clone();
    last_universal.mouse_free = active.mouse_free.state.clone();
    last_universal.input_block_reason = if !auth.is_active() {
        Some("Authentication is inactive".to_string())
    } else if !target_focused {
        Some("Roblox is not focused".to_string())
    } else if menu_focused || menu_open {
        Some("A7OMIC menu is active".to_string())
    } else if active.input_captured {
        Some(
            active
                .input_capture_reason
                .clone()
                .unwrap_or_else(|| "Roblox input is captured".to_string()),
        )
    } else if state.input_captured() {
        Some("A7OMIC input capture is active".to_string())
    } else if !input_ready {
        Some("Input cleanup is pending".to_string())
    } else {
        last_universal.input_block_reason.take()
    };
    if previous_mouse_free != last_universal.mouse_free
        || now.duration_since(*last_universal_emit) >= Duration::from_millis(50)
    {
        *last_universal_emit = now;
        let _ = app.emit("app://universal-state", &last_universal);
    }
    GameplayFrame {
        universal_player_mods: player_mods,
        settings,
        next_tick: control_interval.min(cadence.render_interval()),
    }
}

fn district_combat_settings(settings: &AppSettings) -> crate::settings::UniversalSettings {
    let mut scoped = crate::settings::UniversalSettings::default();
    scoped.combat_v2.runtime_mode = crate::settings::UniversalCombatRuntimeMode::V2;
    scoped.combat_v2.silent = settings.violence_district.silent_aim.clone();
    scoped.combat_v2.aimbot =
        crate::games::violence_district::__aim::preset(settings.violence_district.aim);
    scoped.combat_v2.trigger.binding.enabled = false;
    scoped.utilities.anti_afk = settings.universal.utilities.anti_afk.clone();
    scoped.esp.enabled = false;
    scoped
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::games::game_runtime::GameCapabilities;

    struct FailingControl {
        controls: Arc<AtomicUsize>,
        restores: Arc<AtomicUsize>,
    }

    impl GameRuntime for FailingControl {
        fn profile(&self) -> GameProfile {
            crate::games::list_profiles()[0].profile
        }

        fn capabilities(&self) -> GameCapabilities {
            GameCapabilities::default()
        }

        fn fastflags(&self, _settings: &AppSettings) -> FastFlagSettings {
            FastFlagSettings::default()
        }

        fn control(&mut self, _settings: &AppSettings, _now: Instant) -> Result<(), String> {
            self.controls.fetch_add(1, Ordering::Relaxed);
            Err("control failed".to_string())
        }

        fn restore(&mut self) -> Result<(), String> {
            self.restores.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
    }

    #[test]
    fn control_error_retains_the_runtime_without_another_write() {
        let controls = Arc::new(AtomicUsize::new(0));
        let restores = Arc::new(AtomicUsize::new(0));
        let mut active_game: Option<Box<dyn GameRuntime>> = Some(Box::new(FailingControl {
            controls: controls.clone(),
            restores: restores.clone(),
        }));
        let state = SharedState::default();
        state.update(|current| {
            current.selected_game = Some(crate::games::list_profiles()[0].profile);
            current.profile_status = ProfileStatus::Active;
        });
        let now = Instant::now();
        let mut last_maintenance = now - Duration::from_secs(1);

        let error = tick_active_game(
            &mut active_game,
            &state,
            &AppSettings::default(),
            true,
            now,
            &mut last_maintenance,
        )
        .unwrap_err();
        tick_active_game(
            &mut active_game,
            &state,
            &AppSettings::default(),
            true,
            now,
            &mut last_maintenance,
        )
        .unwrap();

        assert_eq!(error, "control failed");
        assert!(active_game.is_some());
        assert_eq!(controls.load(Ordering::Relaxed), 1);
        assert_eq!(restores.load(Ordering::Relaxed), 0);
        assert_eq!(state.snapshot().selected_game, None);
        assert_eq!(state.snapshot().profile_status, ProfileStatus::Error);
        crate::games::game_runtime::deactivate(&mut active_game).unwrap();
        assert!(active_game.is_none());
        assert_eq!(restores.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn open_menu_blocks_control_before_it_can_write() {
        let controls = Arc::new(AtomicUsize::new(0));
        let restores = Arc::new(AtomicUsize::new(0));
        let mut active_game: Option<Box<dyn GameRuntime>> = Some(Box::new(FailingControl {
            controls: controls.clone(),
            restores: restores.clone(),
        }));
        let now = Instant::now();
        let mut last_maintenance = now - Duration::from_secs(1);

        let result = tick_active_game(
            &mut active_game,
            &SharedState::default(),
            &AppSettings::default(),
            false,
            now,
            &mut last_maintenance,
        );

        assert!(result.is_ok());
        assert_eq!(controls.load(Ordering::Relaxed), 0);
        assert_eq!(restores.load(Ordering::Relaxed), 0);
        assert!(active_game.is_some());
    }

    #[test]
    fn authoritative_open_menu_blocks_input_before_focus_arrives() {
        assert!(!runtime_input_allowed(true, true, false, true));
        assert!(runtime_input_allowed(true, true, false, false));
    }

    #[test]
    fn mouse_free_shortcut_works_in_the_game_and_a7omic_menu_only() {
        assert!(mouse_free_shortcuts_allowed(
            true, true, true, false, false, false, false,
        ));
        assert!(mouse_free_shortcuts_allowed(
            true, true, false, true, true, false, false,
        ));
        assert!(!mouse_free_shortcuts_allowed(
            true, true, false, false, false, false, false,
        ));
        assert!(!mouse_free_shortcuts_allowed(
            true, true, true, false, false, true, false,
        ));
    }

    #[test]
    fn district_silent_settings_do_not_enable_universal_channels() {
        let mut settings = AppSettings::default();
        settings.universal.combat_v2.aimbot.binding.enabled = true;
        settings.universal.combat_v2.trigger.binding.enabled = true;
        settings.universal.combat_v2.silent.targeting.range = 999.0;
        settings.violence_district.silent_aim.binding.enabled = true;
        settings.violence_district.silent_aim.targeting.range = 75.0;
        let scoped = district_combat_settings(&settings);
        assert!(scoped.combat_v2.silent.binding.enabled);
        assert_eq!(
            scoped.combat_v2.silent.targeting,
            settings.violence_district.silent_aim.targeting
        );
        assert!(settings.violence_district.silent_aim.binding.enabled);
        assert_eq!(
            scoped.combat_v2.runtime_mode,
            crate::settings::UniversalCombatRuntimeMode::V2
        );
        assert!(!scoped.combat_v2.aimbot.binding.enabled);
        assert!(!scoped.combat_v2.trigger.binding.enabled);
        assert!(!scoped.esp.enabled);
        assert_eq!(settings.universal.combat_v2.silent.targeting.range, 999.0);
    }

    #[test]
    fn district_preserves_anti_afk_without_enabling_other_session_tools() {
        let mut settings = AppSettings::default();
        settings.universal.utilities.anti_afk.binding.enabled = true;
        settings.universal.utilities.anti_afk.idle_seconds = 120;
        settings.universal.utilities.anti_afk.key = 0x41;
        settings.universal.utilities.auto_clicker.binding.enabled = true;
        settings.universal.utilities.freecam.binding.enabled = true;
        let scoped = district_combat_settings(&settings);
        assert_eq!(
            scoped.utilities.anti_afk,
            settings.universal.utilities.anti_afk
        );
        assert!(!scoped.utilities.auto_clicker.binding.enabled);
        assert!(!scoped.utilities.freecam.binding.enabled);
    }

    #[test]
    fn district_silent_patch_validates_and_round_trips() {
        let mut settings = crate::settings::ViolenceDistrictSettings::default();
        let old: crate::settings::ViolenceDistrictSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(old.silent_aim, settings.silent_aim);
        assert_eq!(settings.silent_aim.binding.keybind, 0);
        settings
            .apply(
                serde_json::from_value(serde_json::json!({
                    "silent_aim": { "binding": { "enabled": true }, "targeting": { "range": 75.0 } }
                }))
                .unwrap(),
            )
            .unwrap();
        assert!(settings.silent_aim.binding.enabled);
        assert_eq!(settings.silent_aim.targeting.range, 75.0);
        let saved = serde_json::to_string(&settings).unwrap();
        assert_eq!(
            serde_json::from_str::<crate::settings::ViolenceDistrictSettings>(&saved).unwrap(),
            settings
        );
        assert!(
            settings
                .apply(
                    serde_json::from_value(serde_json::json!({
                        "silent_aim": { "targeting": { "range": -1.0 } }
                    }))
                    .unwrap()
                )
                .is_err()
        );
        assert_eq!(settings.silent_aim.targeting.range, 75.0);
    }
}
