import { lazy } from "react";

import type { dock_item } from "./__navigation";

let __explorer_module: Promise<typeof import("../explorer/__explorer")> | undefined;
let __features_module: Promise<typeof import("../__features")> | undefined;
let __settings_module: Promise<typeof import("../settings/__settings")> | undefined;
let __workspace_module: Promise<typeof import("../games/universal/luavm/__luavm")> | undefined;

export const __explorer  = lazy(() => load_explorer().then((module) => ({ default: module.__explorer })));
export const __features  = lazy(() => load_features().then((module) => ({ default: module.__features })));
export const __settings  = lazy(() => load_settings().then((module) => ({ default: module.__settings })));
export const __workspace = lazy(() => load_workspace().then((module) => ({ default: module.__universal_lua_vm })));

/**begin prepare_page */
export function prepare_page(id: dock_item["id"]) {

  if (id === "features") void load_features().catch(() => undefined);
  if (id === "settings") void load_settings().catch(() => undefined);
  if (id === "explorer") void load_explorer().catch(() => undefined);
  if (id === "workspace") void load_workspace().catch(() => undefined);

}

function load_explorer() {

  return (__explorer_module ??= import("../explorer/__explorer"));

}

function load_features() {

  return (__features_module ??= import("../__features"));

}

function load_settings() {

  return (__settings_module ??= import("../settings/__settings"));

}

function load_workspace() {

  return (__workspace_module ??= import("../games/universal/luavm/__luavm"));

}
