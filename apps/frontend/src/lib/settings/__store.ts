import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import { get_runtime_mode, invoke_backend } from "../bridge/__bridge";
import {
  __ability_trigger_defaults,
  __assist_defaults,
  __auto_parry_defaults,
  __auto_spam_defaults,
  __ball_stats_defaults,
  __esp_defaults,
  __fastflag_defaults,
  __manual_spam_defaults,
  __player_bindings_defaults,
  __player_mods_defaults,
  __ranked_tracker_defaults,
  __trigger_defaults,
  type bladeball_assist_settings
} from "../__bladeball";
import { __vd_binding_defaults, type vd_bindings } from "./__vd_bindings";
import {
  __universal_defaults,
  type feature_mode,
  type bound_feature_settings,
  type universal_settings
} from "../__universal";

type deep_partial<value> = {
  [key in keyof value]?: value[key] extends readonly unknown[]
    ? value[key]
    : value[key] extends object
      ? deep_partial<value[key]>
      : value[key];
};

export type affinity_status = {
  affinity: number;
  applied: boolean;
  error: string | null;
  requested: boolean;
};

export type notification_receipt = {
  focused: boolean;
  notification_id: number | null;
  observed_at_ms: number | null;
  reason:
    | "busy"
    | "cancelled"
    | "disabled"
    | "invalid_payload"
    | "render_unavailable"
    | "stale_token"
    | "window_unavailable"
    | "wrong_token"
    | null;
  source_key: string | null;
  source_sequence: number | null;
  status: "error" | "idle" | "presented" | "submitted" | "unavailable";
  visible: boolean;
};

export type player_mods_state = {
  avatar_visuals?: { last_error: string | null; status: string; writes: number };
  anti_fling_applied?: boolean;
  anti_fling_ready?: boolean;
  camera_fov_applied: boolean;
  fly_applied: boolean;
  float_applied?: boolean;
  foreground: boolean;
  fall_guard_ready: boolean;
  jump_applied: boolean;
  jump_power_applied: boolean;
  infinite_jump_pulsed?: boolean;
  infinite_jump_ready?: boolean;
  last_error: string | null;
  noclip_applied: boolean;
  requested_jump: "disabled" | "height" | "power";
  spinbot_applied: boolean;
  status: string;
  stun_applied: boolean;
  updated_at_ms: number;
  walkspeed_applied: boolean;
  writes: number;
};

export type application_settings = {
  client: {
    auto_detect: boolean;
    client_log_policy: string;
    watch_process: boolean;
  };
  launch: {
    apply_active_config: boolean;
    auto_attach: boolean;
    default_join_link_handler: boolean;
    minimize_after_launch: boolean;
    mode: string;
    restore_last_server: boolean;
  };
  notifications: {
    client_connection: boolean;
    config_applied: boolean;
    enabled: boolean;
    feature_status: boolean;
    fflags_applied: boolean;
    performance_critical: boolean;
    performance_recovery: boolean;
    performance_warning: boolean;
    sounds: boolean;
    update_available: boolean;
    volume: number;
  };
  performance: {
    cooldown_seconds: number;
    cpu_critical: number;
    cpu_warning: number;
    fps_critical_ratio: number;
    fps_warning_ratio: number;
    ping_critical_ms: number;
    ping_warning_ms: number;
    present_critical_ratio: number;
    present_warning_ratio: number;
    ram_critical: number;
    ram_warning: number;
    recovery_notifications: boolean;
    sample_interval_ms: number;
    sustained_samples: number;
  };
  preferences: {
    behavior: {
      start_minimized: boolean;

      auto_detect_roblox: boolean;
      auto_reconnect: boolean;
      display_fps: boolean;
      display_ping: boolean;
      fast_loading: boolean;
      hotkey_overlay_visible: boolean;
      staff_detection: boolean;
    };
    interface: {
      always_on_top: boolean;

      theme: "light" | "dark";
      menu_opacity: number;
      accent_color: string | null;
      background_dimming: boolean;
      compact_dock: boolean;
      dimming_strength: number;
      motion: boolean;
      snow_effect: boolean;
      scale: number;
      wallpaper_source: string;
    };
    keybinds: {
      allow_while_typing: boolean;
      apply_active_config: number;
      global_shortcuts: boolean;
      menu_key_enabled: boolean;
      menu_key_mode: feature_mode;
      menu_key_notify: boolean;
      menu_keybind: number;
      panic_key_enabled: boolean;
      panic_key_notify: boolean;
      panic_keybind: number;
      open_external: number;
      quick_launch: number;
      rescan_roblox: number;
      streamer_mode: number;
      toggle_home: number;
    };
  };
  security: {
    clipboard_protection: boolean;
    hide_account_details: boolean;
    hide_player_identity: boolean;
    hide_server_details: boolean;
    redact_diagnostics: boolean;
    sensitive_notification_previews: boolean;
    stealth_mode: boolean;
    stream_proof: boolean;
    streamer_mode: boolean;
  };
};

export type violence_district_settings = {
  mouse_free: bound_feature_settings;

  aim: {
    mode: "off" | "assist" | "aimbot";
    style: "legit" | "blatant";
    activation: "weapon_aim" | "weapon_aim_keybind";
    keybind: number;
    show_prediction: boolean;
  };
  silent_aim: universal_settings["combat_v2"]["silent"];
  bindings: vd_bindings;

  alerts: {
    exit_gates_powered: boolean;

    killer_nearby: boolean;
    killer_nearby_range: number;
    killer_nearby_rearm_range: number;
    generator_completed: boolean;
    survivor_downed: boolean;
  };
  combat: {
    flashlight_assist: boolean;
    flashlight_key: number;
    lunge_assist: boolean;
    lunge_distance: number;
    auto_carry: boolean;
    auto_hook: boolean;
    auto_kick: boolean;
    auto_break: boolean;

    auto_attack: boolean;
    attack_range: number;
    attack_range_indicator: boolean;
    attack_interval_ms: number;
    auto_parry: boolean;
    parry_cooldown_ms: number;
    parry_distance: number;
    parry_key: number;
    parry_mode: "aggressive" | "legit" | "normal";
    prediction: boolean;
    prediction_strength: number;
    reaction_delay_ms: number;
    require_facing: boolean;
    target_mode: "nearest" | "closest_to_crosshair";
    target_max_distance: number;
    target_fov: number;
    ignore_downed: boolean;
    target_indicator: boolean;
  };

  external: {
    round_status: boolean;
    ability_hazard_esp: boolean;
    scp_esp: boolean;
    chase_assist: boolean;
    cure_predictor: boolean;
    hidden_assist: boolean;
    hidden_key: number;
    stalker_assist: boolean;
    stalker_key: number;
  };

  player: {
    auto_crouch: boolean;
    crouch_distance: number;
    crouch_key: number;
    auto_sprint: boolean;
    sprint_key: number;
    auto_wiggle: boolean;
    fov: number;
    fov_override: boolean;
    jump_height: number;
    jump_mode: "disabled" | "height" | "power";
    jump_power: number;
    no_camera_shake: boolean;
    no_fall_damage: boolean;
    no_slow: boolean;
    no_stun: boolean;
    speed: number;
    third_person: boolean;
    walk_speed: boolean;
  };

  visuals: {
    box_enabled: boolean;
    box_mode: "corner" | "full";
    box_thickness: number;
    downed_indicator: boolean;
    equipped_item: boolean;
    item_readiness: boolean;
    downed_survivor_color: string;
    esp: boolean;
    esp_opacity: number;
    esp_preset: "minimal" | "contextual" | "focus" | "detailed";
    exit_gate_color: string;
    exit_gates: boolean;
    facing_direction: boolean;
    full_bright: boolean;
    generator_color: string;
    generator_progress: boolean;
    generators: boolean;
    hatch: boolean;
    hatch_color: string;
    health_bar: boolean;
    hook_color: string;
    hooks: boolean;
    killer_color: string;
    killer_esp: boolean;
    silent_target_esp: boolean;
    silent_target_color: string;
    killer_avatar: boolean;
    killer_display_name: boolean;
    name: boolean;
    no_blur: boolean;
    no_fog: boolean;
    pallet_color: string;
    pallets: boolean;
    player_distance: boolean;
    player_max_distance: number;
    distance_culling: number;
    fade_by_distance: boolean;
    character_wallcheck: boolean;
    fade_during_interactions: boolean;
    role: boolean;
    skeleton: boolean;
    skeleton_thickness: number;
    survivor_color: string;
    survivor_esp: boolean;
    survivor_avatar: boolean;
    survivor_display_name: boolean;
    text_outline: boolean;
    text_size: number;
    tracer: boolean;
    tracer_thickness: number;
    window_color: string;
    windows: boolean;
    world_distance: boolean;
  };
  world: {
    auto_generator: boolean;
    auto_heal_skill_check: boolean;
    auto_heal_teammates: boolean;
    auto_open_exit_gate: boolean;
    auto_pallet: boolean;
    auto_self_heal: boolean;
    auto_self_unhook: boolean;
    auto_skill_check: boolean;
    auto_unhook: boolean;
    auto_vault: boolean;
    exit_gate_range: number;
    generator_range: number;
    heal_range: number;
    pallet_range: number;
    perfect_skill_check: boolean;
    skill_check_mode: "perfect" | "legit" | "randomize" | null;
    skill_check_delay_ms: number;
    unhook_range: number;
    vault_range: number;
  };
};

export type app_state = {
  avatar_visuals_state?: player_mods_state["avatar_visuals"];

  state_epoch: string;
  state_revision: number;
  connection: "attached" | "error" | "searching" | "stopped";
  error: string | null;
  menu_open: boolean;
  notification_receipt: notification_receipt;
  player_mods_state: player_mods_state;
  profile_error: string | null;
  profile_note?: string | null;
  panic_stopped?: boolean;
  cleanup_receipt?: {
    sequence: number;
    reason: string;
    status: "idle" | "pending" | "succeeded" | "failed";
    pending: string[];
    errors: string[];
  };
  profile_status: "active" | "error" | "idle" | "switching";
  selected_game: "blade_ball" | "hypershot" | "universal" | "violence_district" | null;
  settings: {
    application: application_settings;
    assist: bladeball_assist_settings;
    universal: universal_settings & Record<string, unknown>;
    violence_district: violence_district_settings;
    [key: string]: unknown;
  };
  settings_revision: number;
  streamproof: {
    menu: affinity_status;
    notifications: affinity_status;
    overlay: affinity_status;
  };
  target_pid: number | null;
  target_generation?: string | null;
  target_path?: string | null;
  target_identity_verified?: boolean;
  target_place_id: number | null;
  target_universe_id: number | null;
  target_version: string | null;
};

export type settings_patch = deep_partial<app_state["settings"]>;

export const __application_defaults: application_settings = {

  client: { auto_detect: true, client_log_policy: "errors_only", watch_process: true },
  launch: {
    apply_active_config: true,
    auto_attach: true,
    default_join_link_handler: false,
    minimize_after_launch: false,
    mode: "normal",
    restore_last_server: false
  },
  notifications: {
    client_connection: true,
    config_applied: true,
    enabled: true,
    feature_status: true,
    fflags_applied: true,
    performance_critical: true,
    performance_recovery: true,
    performance_warning: true,
    sounds: true,
    update_available: true,
    volume: 70
  },
  performance: {
    cooldown_seconds: 30,
    cpu_critical: 95,
    cpu_warning: 85,
    fps_critical_ratio: 0.6,
    fps_warning_ratio: 0.9,
    ping_critical_ms: 250,
    ping_warning_ms: 120,
    present_critical_ratio: 0.75,
    present_warning_ratio: 0.9,
    ram_critical: 95,
    ram_warning: 85,
    recovery_notifications: true,
    sample_interval_ms: 1_000,
    sustained_samples: 3
  },
  preferences: {
    behavior: {
      start_minimized: false,

      auto_detect_roblox: true,
      auto_reconnect: false,
      display_fps: true,
      display_ping: true,
      fast_loading: true,
      hotkey_overlay_visible: true,
      staff_detection: false
    },
    interface: {
      always_on_top: true,

      theme: "dark",
      menu_opacity: 100,
      accent_color: null,
      background_dimming: true,
      compact_dock: false,
      dimming_strength: 70,
      motion: true,
      snow_effect: false,
      scale: 1,
      wallpaper_source: "default"
    },
    keybinds: {
      allow_while_typing: false,
      apply_active_config: 0,
      global_shortcuts: true,
      menu_key_enabled: true,
      menu_key_mode: "toggle",
      menu_key_notify: false,
      menu_keybind: 186,
      panic_key_enabled: true,
      panic_key_notify: true,
      panic_keybind: 123,
      open_external: 0,
      quick_launch: 0,
      rescan_roblox: 0,
      streamer_mode: 0,
      toggle_home: 36
    }
  },
  security: {
    clipboard_protection: true,
    hide_account_details: false,
    hide_player_identity: false,
    hide_server_details: true,
    redact_diagnostics: true,
    sensitive_notification_previews: false,
    stealth_mode: false,
    stream_proof: false,
    streamer_mode: false
  }

};

export const __violence_district_defaults: violence_district_settings = {

  mouse_free: { enabled: false, keybind: 0, mode: "toggle", notify: false },

  aim: { mode: "off", style: "legit", activation: "weapon_aim", keybind: 0, show_prediction: false },
  silent_aim: {
    ...__universal_defaults.combat_v2.silent,
    binding: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    targeting: {
      ...__universal_defaults.combat_v2.silent.targeting,
      air_part_enabled: false,
      render_bots: false,
      fov: { ...__universal_defaults.combat_v2.silent.targeting.fov, circle_visible: false }
    }
  },
  bindings: __vd_binding_defaults,

  alerts: {
    exit_gates_powered: false,

    killer_nearby: false,
    killer_nearby_range: 50,
    killer_nearby_rearm_range: 60,
    generator_completed: false,
    survivor_downed: false
  },
  combat: {
    flashlight_assist: false,
    flashlight_key: 0x02,
    lunge_assist: false,
    lunge_distance: 18,
    auto_carry: false,
    auto_hook: false,
    auto_kick: false,
    auto_break: false,

    auto_attack: false,
    attack_range: 12,
    attack_range_indicator: false,
    attack_interval_ms: 2000,
    auto_parry: false,
    parry_cooldown_ms: 650,
    parry_distance: 18,
    parry_key: 0,
    parry_mode: "normal",
    prediction: true,
    prediction_strength: 65,
    reaction_delay_ms: 40,
    require_facing: true,
    target_mode: "nearest",
    target_max_distance: 150,
    target_fov: 120,
    ignore_downed: true,
    target_indicator: false
  },

  external: {
    ability_hazard_esp: false,
    round_status: false,
    scp_esp: false,
    chase_assist: false,
    cure_predictor: false,
    hidden_assist: false,
    hidden_key: 0,
    stalker_assist: false,
    stalker_key: 0
  },

  player: {
    auto_crouch: false,
    crouch_distance: 12,
    crouch_key: 0x43,
    auto_sprint: false,
    sprint_key: 0xA0,
    auto_wiggle: false,
    fov: 70,
    fov_override: false,
    jump_height: 7.2,
    jump_mode: "disabled",
    jump_power: 50,
    no_camera_shake: false,
    no_fall_damage: false,
    no_slow: false,
    no_stun: false,
    speed: 32,
    third_person: false,
    walk_speed: false
  },

  visuals: {
    box_enabled: false,
    box_mode: "full",
    box_thickness: 1.5,
    downed_indicator: false,
    equipped_item: false,
    item_readiness: false,
    downed_survivor_color: "#E5AC55",
    esp: false,
    esp_opacity: 100,
    exit_gate_color: "#478AF7",
    exit_gates: false,
    facing_direction: true,
    full_bright: false,
    generator_color: "#478AF7",
    generator_progress: false,
    generators: false,
    hatch: false,
    hatch_color: "#A77BFF",
    health_bar: true,
    hook_color: "#9867E8",
    hooks: false,
    killer_color: "#E66B61",
    killer_esp: true,
    silent_target_esp: true,
    silent_target_color: "#89CFFF",
    killer_avatar: true,
    killer_display_name: true,
    name: true,
    no_blur: false,
    no_fog: false,
    pallet_color: "#57C786",
    pallets: false,
    player_distance: true,
    player_max_distance: 1000,
    distance_culling: 1500,
    fade_by_distance: false,
    character_wallcheck: false,
    fade_during_interactions: true,
    esp_preset: "detailed",
    role: false,
    skeleton: false,
    skeleton_thickness: 1.5,
    survivor_color: "#55E6EA",
    survivor_esp: true,
    survivor_avatar: true,
    survivor_display_name: true,
    text_outline: true,
    text_size: 14,
    tracer: false,
    tracer_thickness: 1.5,
    window_color: "#35D4FF",
    windows: false,
    world_distance: false
  },
  world: {
    auto_generator: false,
    auto_heal_skill_check: false,
    auto_heal_teammates: false,
    auto_open_exit_gate: false,
    auto_pallet: false,
    auto_self_heal: false,
    auto_self_unhook: false,
    auto_skill_check: false,
    auto_unhook: false,
    auto_vault: false,
    exit_gate_range: 15,
    generator_range: 12,
    heal_range: 10,
    pallet_range: 10,
    perfect_skill_check: false,
    skill_check_mode: null,
    skill_check_delay_ms: 40,
    unhook_range: 10,
    vault_range: 8
  }

};

export type settings_port = {
  get_state: () => Promise<app_state>;
  subscribe: (listener: (state: app_state) => void) => Promise<() => void>;
  update_settings: (patch: settings_patch) => Promise<app_state>;
};

export type settings_snapshot = {
  error: string | null;
  loading: boolean;
  pending_fields: readonly string[];
  revision: number;
  save_state: "failed" | "idle" | "saved" | "saving";
  state: app_state | null;
};

export type settings_receipt = {
  error: string | null;
  state: app_state | null;
  status: "failed" | "saved" | "superseded";
};

export type settings_store = {
  barrier?: () => Promise<settings_receipt>;
  flush_slider: () => Promise<void>;
  get_snapshot: () => settings_snapshot;
  install?: (state: app_state) => void;
  queue_slider: (patch: settings_patch) => void;
  retry: () => Promise<void>;
  start: () => Promise<void>;
  stop: () => void;
  subscribe: (listener: () => void) => () => void;
  update: (patch: settings_patch) => Promise<settings_receipt>;
};

function is_object(value: unknown): value is Record<string, unknown> {

  return typeof value === "object" && value !== null && !Array.isArray(value);

}

/**begin merge settings */
export function merge_settings<value>(left: value, right: deep_partial<value>): value {

  if (Object.is(left, right)) return left;
  if (!is_object(left) || !is_object(right)) return right as value;

  let next: Record<string, unknown> = left;

  for (const [key, value] of Object.entries(right)) {
    const current = left[key];
    const merged  =
      key !== "custom_values" && is_object(current) && is_object(value) ? merge_settings(current, value) : value;

    if (Object.is(current, merged)) continue;
    if (next === left) next = { ...left };
    next[key] = merged;
  }

  return next as value;

}

const __merge = merge_settings;

/**begin check settings receipt */
export function settings_patch_applied(settings: unknown, patch: unknown): boolean {

  if (!is_object(patch)) {
    if (Array.isArray(patch))
      return (

        Array.isArray(settings) &&
        settings.length === patch.length &&
        patch.every((item, index) => settings_patch_applied(settings[index], item))

      );
    return Object.is(settings, patch);
  }
  if (!is_object(settings)) return false;
  return Object.entries(patch).every(
    ([key, value]) =>
      (key !== "custom_values" ||
        (is_object(settings[key]) &&
          is_object(value) &&
          Object.keys(settings[key]).length === Object.keys(value).length)) &&
      settings_patch_applied(settings[key], value)
  );

}

function reuse<value>(previous: value, next: value): value {

  if (Object.is(previous, next)) return previous;
  if (Array.isArray(previous) && Array.isArray(next)) {
    const shared = next.map((value, index) => reuse(previous[index], value));

    return previous.length === shared.length && shared.every((value, index) => Object.is(value, previous[index]))
      ? previous
      : (shared as value);
  }
  if (!is_object(previous) || !is_object(next)) return next;
  const keys                          = Object.keys(next);
  let same                            = Object.keys(previous).length === keys.length;
  let shared: Record<string, unknown> = next;

  for (const key of keys) {
    const value = reuse(previous[key], next[key]);

    same &&= Object.hasOwn(previous, key) && Object.is(value, previous[key]);
    if (Object.is(value, next[key])) continue;
    if (shared === next) shared = { ...next };
    shared[key] = value;
  }

  return same ? previous : (shared as value);

}

function field_paths(value: Record<string, unknown>, prefix = "") {

  const paths: string[] = [];

  for (const [key, child] of Object.entries(value)) {
    const path = prefix ? `${prefix}.${key}` : key;

    if (key !== "custom_values" && is_object(child)) paths.push(...field_paths(child, path));
    else paths.push(path);
  }

  return paths;

}

function remove_fields(patch: settings_patch | null, newer: settings_patch | undefined): settings_patch | null {

  if (!patch || !newer) return patch;
  const remaining = { ...patch } as Record<string, unknown>;

  for (const [key, value] of Object.entries(newer)) {
    const current = remaining[key];
    const child   =
      key !== "custom_values" && is_object(current) && is_object(value) ? remove_fields(current, value) : null;

    if (child) remaining[key] = child;
    else delete remaining[key];
  }

  return Object.keys(remaining).length ? (remaining as settings_patch) : null;

}

function error_text(error: unknown) {

  return error instanceof Error ? error.message : String(error);

}

/**begin settings store */
export function create_settings_store(port: settings_port): settings_store {

  const listeners                 = new Set<() => void>();
  let snapshot: settings_snapshot = {
    error: null,
    loading: true,
    pending_fields: [],
    revision: 0,
    save_state: "idle",
    state: null
  };
  type request = {
    patch: settings_patch;
    resolve: (receipt: settings_receipt) => void;
  };
  let stopped                             = false;
  let lifecycle                           = 0;
  let unlisten: (() => void) | null       = null;
  let confirmed: app_state | null         = null;
  let active: request | null              = null;
  let queued: request | null              = null;
  let retry_patch: settings_patch | null  = null;
  let slider_patch: settings_patch | null = null;
  let slider_frame: number | null         = null;
  const retired_epochs                    = new Set<string>();
  const drain_waiters                     = new Set<() => void>();
  let composed_base: app_state["settings"] | undefined;
  let composed_settings: app_state["settings"] | undefined;
  let composed_patches: readonly (settings_patch | null | undefined)[] = [];

  function settle_drain() {

    if (active || queued) return;
    for (const resolve of drain_waiters) resolve();
    drain_waiters.clear();

  }

  function wait_for_drain() {

    if (!active && !queued) return Promise.resolve();
    return new Promise<void>((resolve) => drain_waiters.add(resolve));

  }

  function publish(next: Partial<settings_snapshot>) {

    let settings  = confirmed?.settings;
    const layers  = [active?.patch, queued?.patch, slider_patch];
    const patches = layers.filter((patch): patch is settings_patch => Boolean(patch));

    if (settings === composed_base && layers.every((patch, index) => patch === composed_patches[index])) {
      settings = composed_settings;
    } else {
      composed_base = settings;
      composed_patches = layers;
      for (const patch of patches) {
        if (settings) settings = __merge(settings, patch);
      }
      settings = reuse(snapshot.state?.settings, settings);
      composed_settings = settings;
    }
    const updated = reuse(snapshot, {
      ...snapshot,
      ...next,
      pending_fields: [...new Set(patches.flatMap((patch) => field_paths(patch as Record<string, unknown>)))],
      revision: confirmed?.settings_revision ?? snapshot.revision,
      state: confirmed && settings && settings !== confirmed.settings ? { ...confirmed, settings } : confirmed
    });
    if (updated === snapshot) return;
    snapshot = updated;
    for (const listener of listeners) listener();

  }

  function cancel_pending() {

    const receipt: settings_receipt = { error: null, state: confirmed, status: "superseded" };

    active?.resolve(receipt);
    queued?.resolve(receipt);
    active = null;
    queued = null;
    retry_patch = null;
    slider_patch = null;
    if (slider_frame !== null) window.cancelAnimationFrame(slider_frame);
    slider_frame = null;
    settle_drain();

  }

  function state_is_current(state: app_state, allow_equal = false) {

    if (!confirmed) return true;
    if (state.state_epoch === confirmed.state_epoch) {
      if (state.state_revision < confirmed.state_revision) return false;
      if (!allow_equal && state.state_revision === confirmed.state_revision) return false;

      return true;
    }

    return !retired_epochs.has(state.state_epoch);

  }

  function accept_state(state: app_state, allow_equal = false) {

    if (!state_is_current(state, allow_equal)) return false;
    if (confirmed && state.state_epoch !== confirmed.state_epoch) {
      retired_epochs.add(confirmed.state_epoch);
      cancel_pending();
    }
    const epoch_changed = confirmed !== null && state.state_epoch !== confirmed.state_epoch;

    const settings =
      confirmed &&
      state.state_epoch === confirmed.state_epoch &&
      state.settings_revision === confirmed.settings_revision
        ? confirmed.settings
        : reuse(confirmed?.settings, state.settings)!;

    confirmed = { ...state, settings };
    publish(epoch_changed ? { error: null, save_state: "idle" } : {});
    return true;

  }

  async function start() {

    const generation = ++lifecycle;

    stopped = false;
    unlisten?.();
    unlisten = null;
    publish({ error: null, loading: true });

    try {
      const stop_listening = await port.subscribe((state) => {

        if (!stopped && generation === lifecycle) accept_state(state);

      });
      if (stopped || generation !== lifecycle) {
        stop_listening();
        return;
      }
      unlisten = stop_listening;
      const state = await port.get_state();

      if (stopped || generation !== lifecycle) return;
      accept_state(state, true);
      publish({ loading: false });
    } catch (error) {
      if (!stopped && generation === lifecycle)
        publish({ error: error_text(error), loading: false, save_state: "failed" });
    }

  }

  async function send(request: request) {

    let receipt: settings_receipt;

    try {
      const state = await port.update_settings(request.patch);

      if (active !== request || stopped) return;
      accept_state(state, true);
      if (active !== request) return;
      receipt = { error: null, state, status: "saved" };
    } catch (error) {
      if (active !== request || stopped) return;
      const message = error_text(error);

      try {
        const state = await port.get_state();

        if (active !== request || stopped) return;
        accept_state(state, true);
      } catch {
        // keep the last confirmed state when the reload also fails.
      }
      if (active !== request || stopped) return;
      receipt = { error: message, state: confirmed, status: "failed" };
    }

    request.resolve(receipt);
    if (receipt.status === "failed") {
      retry_patch = __merge(retry_patch ?? {}, request.patch);
      retry_patch = remove_fields(remove_fields(retry_patch, queued?.patch), slider_patch ?? undefined);
    }
    active = queued;
    queued = null;
    publish({
      error: receipt.error ?? (retry_patch || active || slider_patch ? snapshot.error : null),
      save_state: active || slider_patch ? "saving" : retry_patch || receipt.status === "failed" ? "failed" : "saved"
    });
    if (active) void send(active);
    else settle_drain();

  }

  function update(patch: settings_patch): Promise<settings_receipt> {

    if (stopped) return Promise.resolve({ error: null, state: confirmed, status: "superseded" });
    if (!confirmed) return Promise.resolve({ error: "Settings are not loaded.", state: null, status: "failed" });
    if (slider_patch) {
      patch = __merge(slider_patch, patch);
      slider_patch = null;
      if (slider_frame !== null) window.cancelAnimationFrame(slider_frame);
      slider_frame = null;
    }
    retry_patch = remove_fields(retry_patch, patch);

    return new Promise((resolve) => {

      const request = { patch, resolve };

      if (active) {
        if (queued) {
          request.patch = __merge(queued.patch, patch);
          queued.resolve({ error: null, state: confirmed, status: "superseded" });
        }
        queued = request;
        publish({ save_state: "saving" });
        return;
      }
      active = request;
      publish({ save_state: "saving" });
      void send(request);

    });

  }

  function queue_slider(patch: settings_patch) {

    if (stopped || !confirmed) return;
    retry_patch = remove_fields(retry_patch, patch);
    slider_patch = __merge(slider_patch ?? {}, patch);
    publish({ save_state: "saving" });
    if (slider_frame !== null) return;
    slider_frame = window.requestAnimationFrame(() => {

      slider_frame = null;
      void flush_slider();

    });

  }

  async function flush_slider() {

    if (slider_frame !== null) window.cancelAnimationFrame(slider_frame);
    slider_frame = null;
    if (!slider_patch) return;
    const patch = slider_patch;

    slider_patch = null;
    await update(patch);

  }

  async function retry() {

    if (retry_patch) await update(retry_patch);
    else if (!confirmed) await start();

  }

  async function barrier(): Promise<settings_receipt> {

    if (stopped) return { error: "Settings store is stopped.", state: confirmed, status: "failed" };
    if (!confirmed) return { error: "Settings are not loaded.", state: null, status: "failed" };
    let retried = false;

    while (true) {
      await flush_slider();
      await wait_for_drain();
      if (slider_patch || active || queued) continue;
      if (retry_patch && !retried) {
        retried = true;
        await update(retry_patch);
        continue;
      }
      if (retry_patch) {
        return {
          error: snapshot.error ?? "Settings could not be saved.",
          state: confirmed,
          status: "failed"
        };
      }
      return { error: null, state: confirmed, status: "saved" };
    }

  }

  function install(state: app_state) {

    if (!state_is_current(state, true)) return;
    const previous_epoch = confirmed?.state_epoch;

    cancel_pending();
    if (previous_epoch && previous_epoch !== state.state_epoch) retired_epochs.add(previous_epoch);
    retired_epochs.delete(state.state_epoch);
    confirmed = { ...state, settings: reuse(confirmed?.settings, state.settings)! };
    publish({ error: null, loading: false, save_state: "saved" });

  }

  function stop() {

    stopped = true;
    lifecycle += 1;
    cancel_pending();
    unlisten?.();
    unlisten = null;

  }

  return {
    barrier,
    flush_slider,
    get_snapshot: () => snapshot,
    install,
    queue_slider,
    retry,
    start,
    stop,
    subscribe(listener) {

      listeners.add(listener);
      return () => listeners.delete(listener);

    },
    update
  };

}

function create_template_settings_port(): settings_port {

  const affinity       = { affinity: 0, applied: false, error: null, requested: false };
  let state: app_state = {
    state_epoch: "template",
    state_revision: 1,
    connection: "searching",
    error: null,
    menu_open: true,
    notification_receipt: {
      focused: false,
      notification_id: null,
      observed_at_ms: null,
      reason: null,
      source_key: null,
      source_sequence: null,
      status: "idle",
      visible: false
    },
    player_mods_state: {
      camera_fov_applied: false,
      fall_guard_ready: false,
      fly_applied: false,
      foreground: false,
      jump_applied: false,
      jump_power_applied: false,
      last_error: null,
      noclip_applied: false,
      requested_jump: "disabled",
      spinbot_applied: false,
      status: "",
      stun_applied: false,
      updated_at_ms: 0,
      walkspeed_applied: false,
      writes: 0
    },
    profile_error: null,
    profile_status: "idle",
    selected_game: null,
    settings: {
      ability_triggerbot: structuredClone(__ability_trigger_defaults),
      assist: structuredClone(__assist_defaults),
      application: structuredClone(__application_defaults),
      auto_parry: structuredClone(__auto_parry_defaults),
      auto_spam: structuredClone(__auto_spam_defaults),
      ball_stats: structuredClone(__ball_stats_defaults),
      esp: structuredClone(__esp_defaults),
      fastflags: structuredClone(__fastflag_defaults),
      manual_spam: structuredClone(__manual_spam_defaults),
      player_bindings: structuredClone(__player_bindings_defaults),
      player_mods: structuredClone(__player_mods_defaults),
      ranked_tracker: structuredClone(__ranked_tracker_defaults),
      triggerbot: structuredClone(__trigger_defaults),
      universal: structuredClone(__universal_defaults),
      violence_district: structuredClone(__violence_district_defaults)
    },
    settings_revision: 1,
    streamproof: {
      menu: { ...affinity },
      notifications: { ...affinity },
      overlay: { ...affinity }
    },
    target_identity_verified: false,
    target_path: null,
    target_pid: null,
    target_place_id: null,
    target_universe_id: null,
    target_version: null
  };

  return {
    get_state: async () => state,
    subscribe: async () => () => undefined,
    update_settings: async (patch) => {

      let next = __merge(state.settings, patch);
      if (next.assist.binding.enabled) {
        const autos     = ["auto_parry", "triggerbot", "ability_triggerbot", "auto_spam", "manual_spam"] as const;
        const automatic = autos.some((key) => is_object(next[key]) && next[key].enabled === true);
        const parry     = is_object(next.auto_parry) ? next.auto_parry : {};
        if (
          patch.assist?.binding?.enabled !== true &&
          (automatic ||
            parry.auto_curve_enabled === true ||
            parry.preparry_enabled === true ||
            parry.kill_pre_parry === true)
        ) {
          throw new Error("Turn off Assist before enabling automatic input");
        }
        next = __merge(next, {
          auto_parry: { enabled: false, auto_curve_enabled: false, preparry_enabled: false, kill_pre_parry: false },
          triggerbot: { enabled: false },
          ability_triggerbot: { enabled: false },
          auto_spam: { enabled: false },
          manual_spam: { enabled: false }
        });
      }
      state = {
        ...state,
        settings: next,
        settings_revision: state.settings_revision + 1,
        state_revision: state.state_revision + 1
      };

      return state;

    }
  };

}

/**begin native settings port */
export function create_settings_port(): settings_port {

  if (get_runtime_mode() === "template") return create_template_settings_port();

  return {
    get_state: () => invoke_backend("get_app_state"),
    async subscribe(listener) {

      if (get_runtime_mode() === "native") {
        const unlisten = await listen<app_state>("app://state", (event) => listener(event.payload));

        return unlisten;
      }
      if (get_runtime_mode() === "template") return () => undefined;

      let active = true;
      const poll = window.setInterval(() => {

        void invoke_backend<app_state>("get_app_state")
          .then((state) => {

            if (active) listener(state);

          })
          .catch(() => undefined);

      }, 1_000);

      return () => {

        active = false;
        window.clearInterval(poll);

      };

    },
    update_settings: (patch) => invoke_backend("update_settings", { patch })
  };

}
