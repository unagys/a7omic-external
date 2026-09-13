fn section<'a>(source: &'a str, start: &str, next: &str) -> &'a str {
    let offset = source
        .find(start)
        .unwrap_or_else(|| panic!("missing {start}"));
    let tail = &source[offset..];
    let end = tail.find(next).unwrap_or(tail.len());
    &tail[..end]
}

#[test]
fn tauri_commands_keep_server_side_auth_gates() {
    let source = include_str!("app/commands.services.rs");
    for command in [
        "get_app_state",
        "get_esp_preview_scene",
        "get_fastflag_values",
        "update_settings",
        "set_menu_open",
        "list_game_profiles",
        "list_configs",
        "save_config",
        "load_config",
        "delete_config",
        "set_config_auto_load",
    ] {
        let signature = format!("fn {command}(");
        let body = section(&source, &signature, "#[tauri::command]");
        assert!(
            body.contains("auth.require_active()?;"),
            "{command} lost its native auth gate"
        );
    }
}

#[test]
fn privileged_os_calls_stay_behind_core_permits() {
    let process = include_str!("platform/process/memory.rs");
    assert_eq!(process.matches("WriteProcessMemory(").count(), 1);
    let writes = section(
        process,
        "impl ProcessWrite for TargetProcess",
        "impl TargetProcess",
    );
    assert!(writes.contains("authorize(CoreCapability::MemoryWrite)"));
    assert!(writes.find("authorize(").unwrap() < writes.find("raw_write_bytes(").unwrap());

    let input = include_str!("platform/platform_input.rs");
    assert_eq!(input.matches("unsafe { SendInput(").count(), 1);
    assert!(input.contains("run_if_valid(CoreCapability::Input"));
    assert!(!input.contains("keybd_event("));
    assert!(!input.contains("mouse_event("));
}

#[test]
fn luavm_private_writes_do_not_reenter_auth_while_the_permit_is_held() {
    let source = include_str!("services/external_luavm/__target.rs");
    let live = section(
        source,
        "impl LuaVmProcess for LiveLuaVmProcess",
        "pub(super) struct RunGuard",
    );
    let write = section(live, "fn write_private_data", "fn write_fastflag");

    assert!(write.contains("self.require_current()?;"));
    assert!(write.contains("|| self.require_target_current())"));
    assert!(!write.contains("|| self.require_current())"));
}

#[test]
fn active_product_registers_only_the_current_v2_game_runtimes() {
    let registry = include_str!("games/registry.rs");
    let runtime = include_str!("runtime/run.rs");
    let transition = include_str!("runtime/transition.rs");
    let settings = include_str!("settings/core.services.rs");
    let blade_ball = include_str!("games/bladeball.rs");
    let shared_esp = include_str!("games/esp.rs");
    let ability_esp = include_str!("games/bladeball/ability_esp.services.rs");
    let universal_esp = include_str!("games/universal/visuals.services.rs");
    let tauri = include_str!("../tauri.conf.json");

    assert!(registry.contains("descriptor(GameProfile::Universal)"));
    assert!(registry.contains("descriptor(GameProfile::Hypershot)"));
    assert!(registry.contains("descriptor(GameProfile::ViolenceDistrict)"));
    assert!(registry.contains("create(GameProfile::Universal)"));
    assert!(!registry.contains("BladeBall"));
    assert!(registry.contains("pub(crate) fn create_default()"));
    assert!(transition.contains("registry::create"));
    assert!(!runtime.contains("GameProfile::"));
    assert!(!runtime.contains("recorder"));
    assert!(settings.contains("blade_ball"));
    assert!(settings.contains("violence_district"));
    assert_eq!(
        blade_ball.replace("\r\n", "\n").trim(),
        "#[path = \"bladeball/ability_esp.services.rs\"]\npub(crate) mod ability_esp;\n#[path = \"bladeball/auto_parry.services.rs\"]\npub(crate) mod auto_parry;"
    );
    assert!(shared_esp.contains("pub(crate) fn project_players"));
    assert!(universal_esp.contains("project_players"));
    assert!(universal_esp.contains("ability_esp::draw_frame"));
    assert!(ability_esp.contains("ProjectedPlayer"));
    assert!(!ability_esp.contains("project_player_core"));
    assert!(tauri.contains("../v2_ui_beta/dist"));
}

#[test]
fn runtime_uses_latest_only_workers_and_display_cadence() {
    let runtime = include_str!("runtime/run.rs");
    let presentation = include_str!("runtime/presentation.rs");
    let cadence = include_str!("runtime/cadence.rs");
    let player_cache = include_str!("runtime/session/player_cache/player_cache_store.rs");

    assert!(runtime.contains("RuntimeCadence::for_system()"));
    assert!(runtime.contains("__cadence_refresh_interval"));
    assert!(presentation.contains("cadence.render_interval()"));
    assert!(presentation.contains("active.request_player_scan(settings,"));
    assert!(!presentation.contains("active.update_players("));
    assert!(cadence.contains("system_highest_refresh_hz"));
    assert!(player_cache.contains("RosterWorker"));
    assert!(player_cache.contains("MotionWorker"));
}
