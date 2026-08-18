import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { app_state_dto, settings_patch } from "./__types";

export async function get_app_state(): Promise<app_state_dto> {

  return invoke<app_state_dto>("get_app_state");

}

export async function update_settings(patch: settings_patch): Promise<app_state_dto> {

  return invoke<app_state_dto>("update_settings", { patch });

}

export async function set_menu_open(open: boolean): Promise<app_state_dto> {

  return invoke<app_state_dto>("set_menu_open", { open });

}

export async function shutdown(): Promise<void> {

  await invoke("shutdown");

}

export async function listen_state(callback: (state: app_state_dto) => void): Promise<UnlistenFn> {

  return listen<app_state_dto>("app://state", ({ payload }) => callback(payload));

}
