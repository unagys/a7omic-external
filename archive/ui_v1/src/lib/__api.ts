import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type {
  app_state_dto,
  auth_state_dto,
  ball_telemetry_dto,
  combat_state_dto,
  config_entry_dto,
  feature_notice_dto,
  fastflag_state_dto,
  game_profile,
  game_profile_descriptor_dto,
  notification_test_dto,
  player_mods_state_dto,
  ranked_tracker_state_dto,
  recorder_state_dto,
  runtime_perf_dto,
  runtime_trace_event_dto,
  settings_patch,
  universal_state_dto,
  violence_district_state_dto,
  workspace_page_dto,
  workspace_scan_dto,
} from "./__types";

export async function get_app_state(): Promise<app_state_dto> {

  return invoke<app_state_dto>("get_app_state");

}

export async function get_auth_state(): Promise<auth_state_dto> {

  return invoke<auth_state_dto>("get_auth_state");

}

export async function get_runtime_performance(): Promise<runtime_perf_dto> {

  return invoke<runtime_perf_dto>("get_runtime_performance");

}

export async function get_runtime_trace(): Promise<runtime_trace_event_dto[]> {

  return invoke<runtime_trace_event_dto[]>("get_runtime_trace");

}

export async function restore_saved_login(): Promise<auth_state_dto> {

  return invoke<auth_state_dto>("restore_saved_login");

}

export async function login_with_license(license: string): Promise<auth_state_dto> {

  return invoke<auth_state_dto>("login_with_license", { license });

}

export async function sign_out(): Promise<auth_state_dto> {

  return invoke<auth_state_dto>("sign_out");

}

export async function update_settings(patch: settings_patch): Promise<app_state_dto> {

  return invoke<app_state_dto>("update_settings", { patch });

}

export async function set_menu_open(open: boolean): Promise<app_state_dto> {

  return invoke<app_state_dto>("set_menu_open", { open });

}

export async function select_game_profile(profile: game_profile | null): Promise<app_state_dto> {

  return invoke<app_state_dto>("select_game_profile", { profile });

}

export async function list_game_profiles(): Promise<game_profile_descriptor_dto[]> {

  return invoke<game_profile_descriptor_dto[]>("list_game_profiles");

}

export async function shutdown(): Promise<void> {

  await invoke("shutdown");

}

export async function rescan_game(): Promise<void> {

  await invoke("rescan_game");

}

export async function eject_game(): Promise<void> {

  await invoke("eject_game");

}

export async function list_configs(): Promise<config_entry_dto[]> {

  return invoke<config_entry_dto[]>("list_configs");

}

export async function save_config(name: string): Promise<void> {

  await invoke("save_config", { name });

}

export async function load_config(name: string): Promise<app_state_dto> {

  return invoke<app_state_dto>("load_config", { name });

}

export async function delete_config(name: string): Promise<void> {

  await invoke("delete_config", { name });

}

export async function set_config_auto_load(name: string | null): Promise<void> {

  await invoke("set_config_auto_load", { name });

}

export async function scan_workspace(): Promise<workspace_scan_dto> {

  return invoke<workspace_scan_dto>("scan_workspace");

}

export async function get_workspace_nodes(
  generation: number,
  parent_id: string | null,
  query: string,
  offset = 0,
  limit = 100,
): Promise<workspace_page_dto> {

  return invoke<workspace_page_dto>("get_workspace_nodes", {
    generation,
    limit,
    offset,
    parentId: parent_id,
    query: query || null,
  });

}

export async function export_workspace_dump(generation: number): Promise<string> {

  return invoke<string>("export_workspace_dump", { generation });

}

export async function start_gameplay_recording(): Promise<recorder_state_dto> {

  return invoke<recorder_state_dto>("start_gameplay_recording");

}

export async function stop_gameplay_recording(): Promise<recorder_state_dto> {

  return invoke<recorder_state_dto>("stop_gameplay_recording");

}

export async function get_gameplay_recorder_state(): Promise<recorder_state_dto> {

  return invoke<recorder_state_dto>("get_gameplay_recorder_state");

}

export async function listen_state(callback: (state: app_state_dto) => void): Promise<UnlistenFn> {

  return listen<app_state_dto>("app://state", ({ payload }) => callback(payload));

}

export async function listen_auth_state(callback: (state: auth_state_dto) => void): Promise<UnlistenFn> {

  return listen<auth_state_dto>("app://auth-state", ({ payload }) => callback(payload));

}

export async function listen_ball_state(callback: (state: ball_telemetry_dto) => void): Promise<UnlistenFn> {

  return listen<ball_telemetry_dto>("app://ball-state", ({ payload }) => callback(payload));

}

export async function listen_combat_state(callback: (state: combat_state_dto) => void): Promise<UnlistenFn> {

  return listen<combat_state_dto>("app://combat-state", ({ payload }) => callback(payload));

}

export async function listen_feature_notice(callback: (notice: feature_notice_dto) => void): Promise<UnlistenFn> {

  return listen<feature_notice_dto>("app://feature-notice", ({ payload }) => callback(payload));

}

export async function listen_test_notification(callback: (notice: notification_test_dto) => void): Promise<UnlistenFn> {

  return listen<notification_test_dto>("app://test-notification", ({ payload }) => callback(payload));

}

export async function take_test_notifications(): Promise<notification_test_dto[]> {

  return invoke<notification_test_dto[]>("take_test_notifications");

}

export async function listen_player_mods_state(callback: (state: player_mods_state_dto) => void): Promise<UnlistenFn> {

  return listen<player_mods_state_dto>("app://player-mods-state", ({ payload }) => callback(payload));

}

export async function listen_universal_state(callback: (state: universal_state_dto) => void): Promise<UnlistenFn> {

  return listen<universal_state_dto>("app://universal-state", ({ payload }) => callback(payload));

}

export async function listen_runtime_performance(callback: (state: runtime_perf_dto) => void): Promise<UnlistenFn> {

  return listen<runtime_perf_dto>("app://runtime-performance", ({ payload }) => callback(payload));

}

export async function listen_violence_district_state(callback: (state: violence_district_state_dto) => void): Promise<UnlistenFn> {

  return listen<violence_district_state_dto>("app://violence-district-state", ({ payload }) => callback(payload));

}

export async function listen_fastflags_state(callback: (state: fastflag_state_dto) => void): Promise<UnlistenFn> {

  return listen<fastflag_state_dto>("app://fastflags-state", ({ payload }) => callback(payload));

}

export async function listen_ranked_tracker_state(callback: (state: ranked_tracker_state_dto) => void): Promise<UnlistenFn> {

  return listen<ranked_tracker_state_dto>("app://ranked-tracker-state", ({ payload }) => callback(payload));

}

export async function listen_recorder_state(callback: (state: recorder_state_dto) => void): Promise<UnlistenFn> {

  return listen<recorder_state_dto>("app://recorder-state", ({ payload }) => callback(payload));

}
