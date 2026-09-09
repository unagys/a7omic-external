import type { app_state, settings_patch } from "./__settings_state";

export type hotkey_item = {

  id: string;
  keybind: number;
  label: string;

};

const __bindings = [

  { id: "menu", label: "Menu", path: ["application", "preferences", "keybinds", "menu_keybind"] },
  { id: "panic", label: "Panic stop", path: ["application", "preferences", "keybinds", "panic_keybind"] },
  { id: "open_external", label: "Open External", reserved: true, path: ["application", "preferences", "keybinds", "open_external"] },
  { id: "toggle_home", label: "Toggle Home", reserved: true, path: ["application", "preferences", "keybinds", "toggle_home"] },
  { id: "streamer_mode", label: "Streamer mode", reserved: true, path: ["application", "preferences", "keybinds", "streamer_mode"] },
  { id: "rescan_roblox", label: "Rescan Roblox", reserved: true, path: ["application", "preferences", "keybinds", "rescan_roblox"] },
  { id: "apply_active_config", label: "Apply active config", reserved: true, path: ["application", "preferences", "keybinds", "apply_active_config"] },
  { id: "quick_launch", label: "Quick launch", reserved: true, path: ["application", "preferences", "keybinds", "quick_launch"] },
  { id: "aimbot", label: "Aimbot", path: ["universal", "combat_v2", "aimbot", "binding", "keybind"] },
  { id: "silent", label: "Silent Aim", path: ["universal", "combat_v2", "silent", "binding", "keybind"] },
  { id: "trigger", label: "Trigger Bot", path: ["universal", "combat_v2", "trigger", "binding", "keybind"] },
  { id: "walkspeed", label: "Walkspeed", path: ["universal", "player_mods", "walkspeed", "binding", "keybind"] },
  { id: "jump_power", label: "Jump Power", path: ["universal", "player_mods", "jump_power", "binding", "keybind"] },
  { id: "camera_fov", label: "Camera FOV", path: ["universal", "player_mods", "camera_fov", "binding", "keybind"] },
  { id: "noclip", label: "Noclip", path: ["universal", "player_mods", "noclip", "keybind"] },
  { id: "fly", label: "Fly", path: ["universal", "player_mods", "fly", "binding", "keybind"] },
  { id: "spinbot", label: "Spinbot", path: ["universal", "player_mods", "spinbot", "binding", "keybind"] },
  { id: "anti_afk", label: "Anti-AFK", path: ["universal", "utilities", "anti_afk", "binding", "keybind"] },
  { id: "auto_clicker", label: "Auto Clicker", path: ["universal", "utilities", "auto_clicker", "binding", "keybind"] },
  { id: "freecam", label: "Freecam", path: ["universal", "utilities", "freecam", "binding", "keybind"] },
  { id: "vd_mouse_free", label: "Mouse Free", path: ["violence_district", "mouse_free", "keybind"] },

] as const;

/**begin get hotkeys */
export function get_hotkeys(state: app_state | null, include_reserved = false): hotkey_item[] {

  if (!state) return [];
  return __bindings.flatMap((binding) => {

    const { id, label, path } = binding;

    if ((!include_reserved && "reserved" in binding) || (path[0] === "universal" && state.selected_game !== "universal")) return [];
    if (path[0] === "violence_district" && state.selected_game !== "violence_district") return [];
    let value: unknown = state.settings;

    for (const key of path) {

      value = typeof value === "object" && value !== null ? (value as Record<string, unknown>)[key] : undefined;

    }
    return typeof value === "number" ? [{ id, keybind: value, label }] : [];

  });

}

/**begin hotkey patch */
export function hotkey_patch(id: string, keybind: number, release: readonly hotkey_item[] = []): settings_patch {

  const patch: Record<string, unknown> = {};

  if (!Number.isInteger(keybind) || keybind < 0 || keybind > 254) throw new Error("Invalid shortcut.");
  for (const change of [...release.map((item) => ({ id: item.id, keybind: 0 })), { id, keybind }]) {

    const binding = __bindings.find((entry) => entry.id === change.id);

    if (!binding) throw new Error("Unknown shortcut.");
    let value = patch;

    for (const key of binding.path.slice(0, -1)) {

      value[key] ??= {};
      value = value[key] as Record<string, unknown>;

    }
    const key = binding.path.at(-1);

    if (key) value[key] = change.keybind;

  }
  const settings = patch as settings_patch;

  if (["aimbot", "silent", "trigger"].includes(id)) {

    settings.universal = { ...settings.universal, combat_v2: { ...settings.universal?.combat_v2, runtime_mode: "v2" } };

  }
  return settings;

}

/**begin hotkey conflicts */
export function hotkey_conflicts(items: readonly hotkey_item[], id: string, keybind: number) {

  return keybind === 0 ? [] : items.filter((item) => item.id !== id && item.keybind === keybind);

}
