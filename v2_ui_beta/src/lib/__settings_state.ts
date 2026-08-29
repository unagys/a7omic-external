import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import { get_runtime_mode, invoke_backend } from "./__bridge";
import type { feature_mode } from "./__universal";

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

      auto_detect_roblox: boolean;
      auto_reconnect: boolean;
      display_fps: boolean;
      display_ping: boolean;
      fast_loading: boolean;
      hotkey_overlay_visible: boolean;
      staff_detection: boolean;

    };
    interface: {

      accent_color: string | null;
      background_dimming: boolean;
      compact_dock: boolean;
      dimming_strength: number;
      motion: boolean;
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

  visuals: {

    full_bright: boolean;
    no_blur: boolean;
    no_fog: boolean;

  };

};

export type app_state = {

  connection: "attached" | "error" | "searching" | "stopped";
  error: string | null;
  menu_open: boolean;
  profile_error: string | null;
  profile_status: "active" | "error" | "idle" | "switching";
  selected_game: "universal" | "violence_district" | null;
  settings: {

    application: application_settings;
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
    restore_last_server: false,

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
    volume: 70,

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
    sustained_samples: 3,

  },
  preferences: {

    behavior: {

      auto_detect_roblox: true,
      auto_reconnect: false,
      display_fps: false,
      display_ping: false,
      fast_loading: true,
      hotkey_overlay_visible: true,
      staff_detection: false,

    },
    interface: {

      accent_color: null,
      background_dimming: true,
      compact_dock: false,
      dimming_strength: 70,
      motion: true,
      scale: 1,
      wallpaper_source: "default",

    },
    keybinds: {

      allow_while_typing: false,
      apply_active_config: 0,
      global_shortcuts: true,
      menu_key_enabled: true,
      menu_key_mode: "toggle",
      menu_key_notify: false,
      menu_keybind: 45,
      open_external: 0,
      quick_launch: 0,
      rescan_roblox: 0,
      streamer_mode: 0,
      toggle_home: 36,

    },

  },
  security: {

    clipboard_protection: true,
    hide_account_details: false,
    hide_player_identity: false,
    hide_server_details: true,
    redact_diagnostics: true,
    sensitive_notification_previews: false,
    stealth_mode: false,
    stream_proof: true,
    streamer_mode: false,

  },

};

export const __violence_district_defaults: violence_district_settings = {

  visuals: {

    full_bright: false,
    no_blur: false,
    no_fog: false,

  },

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

export type settings_store = {

  flush_slider: () => Promise<void>;
  get_snapshot: () => settings_snapshot;
  queue_slider: (patch: settings_patch, delay_ms?: number) => void;
  retry: () => Promise<void>;
  start: () => Promise<void>;
  stop: () => void;
  subscribe: (listener: () => void) => () => void;
  update: (patch: settings_patch) => Promise<void>;

};

function is_object(value: unknown): value is Record<string, unknown> {

  return typeof value === "object" && value !== null && !Array.isArray(value);

}

function merge<value>(left: value, right: deep_partial<value>): value {

  if (!is_object(left) || !is_object(right)) return right as value;

  const next = { ...left } as Record<string, unknown>;

  for (const [key, value] of Object.entries(right)) {

    const current = next[key];

    next[key] = is_object(current) && is_object(value) ? merge(current, value) : value;

  }

  return next as value;

}

function field_paths(value: Record<string, unknown>, prefix = "") {

  const paths: string[] = [];

  for (const [key, child] of Object.entries(value)) {

    const path = prefix ? `${prefix}.${key}` : key;

    if (is_object(child)) paths.push(...field_paths(child, path));
    else paths.push(path);

  }

  return paths;

}

function error_text(error: unknown) {

  return error instanceof Error ? error.message : String(error);

}

/**begin settings store */
export function create_settings_store(port: settings_port): settings_store {

  const listeners = new Set<() => void>();
  let snapshot: settings_snapshot = {

    error: null,
    loading: true,
    pending_fields: [],
    revision: 0,
    save_state: "idle",
    state: null,

  };
  let stopped                     = false;
  let unlisten: (() => void) | null = null;
  let request_sequence            = 0;
  let retry_patch: settings_patch | null = null;
  let slider_patch: settings_patch | null = null;
  let slider_timer: number | null = null;

  function publish(next: Partial<settings_snapshot>) {

    snapshot = { ...snapshot, ...next };
    for (const listener of listeners) listener();

  }

  function accept_state(state: app_state) {

    if (state.settings_revision < snapshot.revision) return false;
    publish({ revision: state.settings_revision, state });
    return true;

  }

  async function start() {

    stopped = false;
    publish({ error: null, loading: true });

    try {

      unlisten = await port.subscribe((state) => {

        if (!stopped) accept_state(state);

      });
      accept_state(await port.get_state());
      publish({ loading: false });

    } catch (error) {

      publish({ error: error_text(error), loading: false, save_state: "failed" });

    }

  }

  async function update(patch: settings_patch) {

    const sequence = ++request_sequence;
    const previous = snapshot.state;
    retry_patch    = patch;

    publish({

      error: null,
      pending_fields: field_paths(patch as Record<string, unknown>),
      save_state: "saving",
      state: previous ? { ...previous, settings: merge(previous.settings, patch) } : previous,

    });

    try {

      const state = await port.update_settings(patch);

      if (sequence !== request_sequence || stopped) return;
      accept_state(state);
      retry_patch = null;
      publish({ error: null, pending_fields: [], save_state: "saved" });

    } catch (error) {

      if (sequence !== request_sequence || stopped) return;
      const message = error_text(error);

      try {

        accept_state(await port.get_state());

      } catch {

        publish({ state: previous });

      }
      publish({ error: message, pending_fields: [], save_state: "failed" });

    }

  }

  function queue_slider(patch: settings_patch, delay_ms = 160) {

    slider_patch = merge(slider_patch ?? {}, patch);
    if (slider_timer !== null) window.clearTimeout(slider_timer);
    slider_timer = window.setTimeout(() => {

      slider_timer = null;
      void flush_slider();

    }, delay_ms);

  }

  async function flush_slider() {

    if (slider_timer !== null) {

      window.clearTimeout(slider_timer);
      slider_timer = null;

    }
    if (!slider_patch) return;
    const patch  = slider_patch;
    slider_patch = null;
    await update(patch);

  }

  async function retry() {

    if (retry_patch) await update(retry_patch);

  }

  function stop() {

    stopped = true;
    if (slider_timer !== null) window.clearTimeout(slider_timer);
    slider_timer = null;
    slider_patch = null;
    unlisten?.();
    unlisten = null;

  }

  return {

    flush_slider,
    get_snapshot: () => snapshot,
    queue_slider,
    retry,
    start,
    stop,
    subscribe(listener) {

      listeners.add(listener);
      return () => listeners.delete(listener);

    },
    update,

  };

}

function create_template_settings_port(): settings_port {

  const affinity = { affinity: 0, applied: false, error: null, requested: false };
  let state: app_state = {

    connection: "searching",
    error: null,
    menu_open: true,
    profile_error: null,
    profile_status: "idle",
    selected_game: null,
    settings: {

      application: structuredClone(__application_defaults),
      violence_district: structuredClone(__violence_district_defaults),

    },
    settings_revision: 1,
    streamproof: {

      menu: { ...affinity },
      notifications: { ...affinity },
      overlay: { ...affinity },

    },
    target_identity_verified: false,
    target_path: null,
    target_pid: null,
    target_place_id: null,
    target_universe_id: null,
    target_version: null,

  };

  return {

    get_state: async () => state,
    subscribe: async () => () => undefined,
    update_settings: async (patch) => {

      state = {

        ...state,
        settings: merge(state.settings, patch),
        settings_revision: state.settings_revision + 1,

      };

      return state;

    },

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

        void invoke_backend<app_state>("get_app_state").then((state) => {

          if (active) listener(state);

        }).catch(() => undefined);

      }, 1_000);

      return () => {

        active = false;
        window.clearInterval(poll);

      };

    },
    update_settings: (patch) => invoke_backend("update_settings", { patch }),

  };

}
