import type { app_state, settings_patch } from "../settings/__store";

export type hotkey_item = {
  id: string;
  keybind: number;
  label: string;
};

export type hotkey_change = {
  id: string;
  keybind: number;
};

export type hotkey_batch_request = {
  changes: readonly hotkey_change[];
  patch: settings_patch;
};

const __bindings = [

  { id: "menu", label: "Menu", path: ["application", "preferences", "keybinds", "menu_keybind"] },
  { id: "panic", label: "Panic stop", path: ["application", "preferences", "keybinds", "panic_keybind"] },
  {
    id: "open_external",
    label: "Open External",
    reserved: true,
    path: ["application", "preferences", "keybinds", "open_external"]
  },
  {
    id: "toggle_home",
    label: "Toggle Home",
    reserved: true,
    path: ["application", "preferences", "keybinds", "toggle_home"]
  },
  {
    id: "streamer_mode",
    label: "Streamer mode",
    reserved: true,
    path: ["application", "preferences", "keybinds", "streamer_mode"]
  },
  {
    id: "rescan_roblox",
    label: "Rescan Roblox",
    reserved: true,
    path: ["application", "preferences", "keybinds", "rescan_roblox"]
  },
  {
    id: "apply_active_config",
    label: "Apply active config",
    reserved: true,
    path: ["application", "preferences", "keybinds", "apply_active_config"]
  },
  {
    id: "quick_launch",
    label: "Quick launch",
    reserved: true,
    path: ["application", "preferences", "keybinds", "quick_launch"]
  },
  { id: "aimbot", label: "Aimbot", path: ["universal", "combat_v2", "aimbot", "binding", "keybind"] },
  { id: "silent", label: "Silent Aim", path: ["universal", "combat_v2", "silent", "binding", "keybind"] },
  { id: "trigger", label: "Trigger Bot", path: ["universal", "combat_v2", "trigger", "binding", "keybind"] },
  { id: "walkspeed", label: "Walkspeed", path: ["universal", "player_mods", "walkspeed", "binding", "keybind"] },
  { id: "jump_power", label: "Jump Power", path: ["universal", "player_mods", "jump_power", "binding", "keybind"] },
  { id: "infinite_jump", label: "Infinite Jump", path: ["universal", "player_mods", "infinite_jump", "keybind"] },
  { id: "anti_fling", label: "Anti-Fling", path: ["universal", "player_mods", "anti_fling", "keybind"] },
  { id: "backtrack", label: "Backtrack", path: ["universal", "player_mods", "backtrack", "binding", "keybind"] },
  {
    id: "target_hovering",
    label: "Target Hovering",
    path: ["universal", "player_mods", "target_hovering", "binding", "keybind"]
  },
  { id: "desync", label: "Desync", path: ["universal", "player_mods", "desync", "binding", "keybind"] },
  { id: "timer", label: "Timer Manipulation", path: ["universal", "player_mods", "timer", "binding", "keybind"] },
  { id: "click_tp", label: "Click TP", path: ["universal", "player_mods", "click_tp", "keybind"] },
  { id: "camera_fov", label: "Camera FOV", path: ["universal", "player_mods", "camera_fov", "binding", "keybind"] },
  { id: "noclip", label: "Noclip", path: ["universal", "player_mods", "noclip", "keybind"] },
  { id: "fly", label: "Fly", path: ["universal", "player_mods", "fly", "binding", "keybind"] },
  { id: "float", label: "Float", path: ["universal", "player_mods", "float", "binding", "keybind"] },
  { id: "spinbot", label: "Spinbot", path: ["universal", "player_mods", "spinbot", "binding", "keybind"] },
  { id: "anti_afk", label: "Anti-AFK", path: ["universal", "utilities", "anti_afk", "binding", "keybind"] },
  { id: "auto_clicker", label: "Auto Clicker", path: ["universal", "utilities", "auto_clicker", "binding", "keybind"] },
  { id: "freecam", label: "Freecam", path: ["universal", "utilities", "freecam", "binding", "keybind"] },
  { id: "vd_mouse_free", label: "Mouse Free", path: ["violence_district", "mouse_free", "keybind"] }

] as const;

/**begin get hotkeys */
export function get_hotkeys(state: app_state | null, include_reserved = false): hotkey_item[] {

  if (!state) return [];

  return __bindings.flatMap((binding) => {

    const { id, label, path } = binding;

    if (
      (!include_reserved && "reserved" in binding) ||
      (path[0] === "universal" && state.selected_game !== "universal" && state.selected_game !== "hypershot")
    )
      return [];
    if (path[0] === "violence_district" && state.selected_game !== "violence_district") return [];
    let value: unknown = state.settings;

    for (const key of path) {
      value = typeof value === "object" && value !== null ? (value as Record<string, unknown>)[key] : undefined;
    }
    if (typeof value !== "number") return [];
    if (!include_reserved && value === 0 && id !== "menu" && id !== "panic") return [];
    return [{ id, keybind: value, label }];

  });

}

/**begin hotkey patch */
export function hotkey_patch(id: string, keybind: number, release: readonly hotkey_item[] = []): settings_patch {

  return hotkey_batch_patch([{ id, keybind }], release);

}

/**begin hotkey batch patch */
export function hotkey_batch_patch(
  changes: readonly hotkey_change[],
  release: readonly hotkey_item[] = [],
  base: settings_patch = {}
): settings_patch {

  const patch = structuredClone(base) as Record<string, unknown>;

  for (const change of [...release.map((item) => ({ id: item.id, keybind: 0 })), ...changes]) {
    const binding = __bindings.find((entry) => entry.id === change.id);

    if (!binding) throw new Error("Unknown shortcut.");
    if (!Number.isInteger(change.keybind) || change.keybind < 0 || change.keybind > 254)
      throw new Error("Invalid shortcut.");
    let value = patch;

    for (const key of binding.path.slice(0, -1)) {
      value[key] ??= {};
      value = value[key] as Record<string, unknown>;
    }
    const key = binding.path.at(-1);

    if (key) value[key] = change.keybind;
  }
  const settings = patch as settings_patch;

  if (changes.some((change) => ["aimbot", "silent", "trigger"].includes(change.id))) {
    settings.universal = { ...settings.universal, combat_v2: { ...settings.universal?.combat_v2, runtime_mode: "v2" } };
  }
  return settings;

}

/**begin hotkey batch conflicts */
export function hotkey_batch_conflicts(items: readonly hotkey_item[], changes: readonly hotkey_change[]) {

  const ids = new Set<string>();

  for (const change of changes) {
    if (ids.has(change.id)) throw new Error("A shortcut was requested more than once.");
    if (!items.some((item) => item.id === change.id)) throw new Error("Unknown shortcut.");
    if (!Number.isInteger(change.keybind) || change.keybind < 0 || change.keybind > 254)
      throw new Error("Invalid shortcut.");
    ids.add(change.id);
  }
  const assigned = new Map<number, string>();

  for (const change of changes) {
    if (change.keybind === 0) continue;
    const owner = assigned.get(change.keybind);

    if (owner) throw new Error("Requested shortcuts conflict with each other.");
    assigned.set(change.keybind, change.id);
  }
  const keys = new Set(changes.map((change) => change.keybind).filter((keybind) => keybind !== 0));

  return items.filter((item) => !ids.has(item.id) && keys.has(item.keybind));

}

/**begin hotkey conflicts */
export function hotkey_conflicts(items: readonly hotkey_item[], id: string, keybind: number) {

  return keybind === 0 ? [] : items.filter((item) => item.id !== id && item.keybind === keybind);

}
