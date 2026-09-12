import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect, useState, useSyncExternalStore } from "react";

import {
  __SettingsButton as __Button,
  __SettingsKeybind as __Keybind,
  __SettingsSelect as __Select,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __Row,
} from "../components/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../lib/__bridge";
import { hotkey_patch } from "../lib/__hotkeys";
import type { app_state, settings_snapshot, settings_store } from "../lib/__settings_state";
import { type universal_state } from "../lib/__universal";
import { active_universal_preset, __universal_presets } from "../lib/__universal_presets";

export type universal_settings_page =
  | "universal_settings_appearance"
  | "universal_settings_compatibility"
  | "universal_settings_diagnostics"
  | "universal_settings_general"
  | "universal_settings_overlay"
  | "universal_settings_performance";

type props = {

  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  open_logs?: (() => Promise<void>) | undefined;
  page?: universal_settings_page;
  store?: settings_store | undefined;

};

type runtime_lane = {

  deadline_misses: number;
  p50_us: number;
  p95_us: number;
  p99_us: number;
  samples: number;

};

type system_metric = { available: boolean; value: number | null };

type runtime_perf = {

  control: runtime_lane;
  dropped_frames: number;
  maintenance: runtime_lane;
  ping_ms: number | null;
  present_fps: number;
  present_interval: runtime_lane;
  process_cpu?: system_metric;
  process_memory_mb?: system_metric;
  refresh_hz: number;
  render: runtime_lane;
  roblox_fps: number | null;
  trace_enabled: boolean;
  updated_at_ms: number;

};

type runtime_state = universal_state & {

  esp_players?: number;
  exact_players?: number;
  world_snapshot?: {

    age_ms: number;
    generation: number;
    player_count: number;
    sampled_at_ms: number;

  };

};

type support = "Partial" | "Supported" | "Unsupported";

const __empty_snapshot: settings_snapshot = {

  error: null,
  loading: false,
  pending_fields: [],
  revision: 0,
  save_state: "idle",
  state: null,

};

const __empty_runtime: runtime_state = {

  active: false,
  combat_v2_capabilities: {

    camera_read: false,
    camera_write: false,
    precise_parts: false,
    primitive_read: false,
    primitive_write: false,
    relative_mouse: false,
    trajectory: false,
    visibility: false,

  },
  combat_v2_dispatch: null,
  combat_v2_drop_reason: null,
  combat_v2_mode: "shadow",
  combat_v2_shadow: null,
  combat_v2_telemetry: null,
  input_allowed: false,
  silent_aim_restore_error: null,
  silent_aim_status: "disabled",
  triggerbot_status: "disabled",
  visibility_capability: "unsupported",
  wallcheck_supported: false,

};

function empty_subscribe() {

  return () => undefined;

}

function empty_snapshot() {

  return __empty_snapshot;

}

function format_number(value: number | null | undefined, suffix = "") {

  return value === null || value === undefined || !Number.isFinite(value) ? "Waiting" : `${value.toFixed(1)}${suffix}`;

}

function vector(value: { x: number; y: number; z: number } | null | undefined) {

  if (!value) return "Waiting";

  return `${value.x.toFixed(1)}, ${value.y.toFixed(1)}, ${value.z.toFixed(1)}`;

}

function __Value({ children, tone = "normal" }: { children: string; tone?: "normal" | "warning" }) {

  return <span className={`max-w-[360px] truncate text-right text-[13px] leading-[18px] ${tone === "warning" ? "text-amber-300" : "text-settings-text-secondary"}`}>{children}</span>;

}

function universal_session_generation(state: app_state | null | undefined) {

  return state?.connection === "attached"
    && (state.selected_game === "universal" || state.selected_game === "hypershot")
    && state.profile_status === "active"
    && state.target_generation
    ? state.target_generation
    : null;

}

function use_runtime_diagnostics(enabled: boolean, session_generation: string | null, store?: settings_store | undefined) {

  const [performance, set_performance] = useState<{ generation: string; value: runtime_perf } | null>(null);
  const [runtime, set_runtime]         = useState<{ generation: string; value: runtime_state } | null>(null);
  const [error, set_error]             = useState<{ generation: string; value: string | null } | null>(null);

  useEffect(() => {

    const mode = get_runtime_mode();

    if (!enabled || mode === "template" || !session_generation || !store) {

      set_performance(null);
      set_runtime(null);
      set_error(null);
      return;

    }
    const settings_store                     = store;
    let active                               = true;
    let loading                              = false;
    let load_pending                         = false;
    let performance_generation               = 0;
    let runtime_generation                   = 0;
    let performance_updated_at_ms            = -1;
    let runtime_updated_at_ms                = -1;
    let performance_error: string | null     = null;
    let runtime_error: string | null         = null;
    let poll: number | null                  = null;
    let stop_performance: UnlistenFn | null  = null;
    let stop_runtime: UnlistenFn | null      = null;
    const subscription_errors: string[]      = [];
    const expected_generation                = session_generation;

    function is_current() {

      return active && universal_session_generation(settings_store.get_snapshot().state) === expected_generation;

    }

    function publish_error() {

      if (!is_current()) return;
      set_error({ generation: expected_generation, value: [performance_error, runtime_error, ...subscription_errors].filter(Boolean).join(" · ") || null });

    }

    function listen_failed(reason: unknown) {

      if (!is_current()) return;
      const message = reason instanceof Error ? reason.message : String(reason);

      if (!subscription_errors.includes(message)) subscription_errors.push(message);
      publish_error();

    }

    async function load() {

      if (loading) {

        load_pending = true;
        return;

      }
      loading = true;
      load_pending = false;
      const next_performance_generation = ++performance_generation;
      const next_runtime_generation     = ++runtime_generation;
      const results = await Promise.allSettled([

        invoke_backend<runtime_perf>("get_runtime_performance"),
        invoke_backend<runtime_state>("get_universal_state"),

      ]);

      const [next_performance, next_runtime] = results;

      if (is_current() && next_performance_generation === performance_generation) {

        if (next_performance.status === "fulfilled") {

          performance_error = null;
          accept_performance(next_performance.value, false);

        } else performance_error = next_performance.reason instanceof Error ? next_performance.reason.message : String(next_performance.reason);

      }
      if (is_current() && next_runtime_generation === runtime_generation) {

        if (next_runtime.status === "fulfilled") {

          runtime_error = null;
          accept_runtime(next_runtime.value, false);

        } else runtime_error = next_runtime.reason instanceof Error ? next_runtime.reason.message : String(next_runtime.reason);

      }
      loading = false;
      publish_error();
      if (is_current() && load_pending) void load();

    }

    function accept_performance(value: runtime_perf, advance = true) {

      if (!is_current()) return;
      if (value.updated_at_ms < performance_updated_at_ms) return;
      performance_updated_at_ms = value.updated_at_ms;
      if (advance) performance_generation += 1;
      performance_error = null;
      set_performance({ generation: expected_generation, value });
      publish_error();

    }

    function accept_runtime(value: runtime_state, advance = true) {

      if (!is_current()) return;
      const updated_at_ms = value.updated_at_ms ?? 0;

      if (updated_at_ms < runtime_updated_at_ms) return;
      runtime_updated_at_ms = updated_at_ms;
      if (advance) runtime_generation += 1;
      runtime_error = null;
      set_runtime({ generation: expected_generation, value: { ...__empty_runtime, ...value } });
      publish_error();

    }

    async function start() {

      if (mode === "native") {

        const listeners = await Promise.allSettled([

          listen<runtime_perf>("app://runtime-performance", (event) => accept_performance(event.payload)),
          listen<runtime_state>("app://universal-state", (event) => accept_runtime(event.payload)),

        ]);

        if (!is_current()) {

          for (const result of listeners) if (result.status === "fulfilled") result.value();
          return;

        }
        const [performance_listener, runtime_listener] = listeners;

        if (performance_listener.status === "fulfilled") stop_performance = performance_listener.value;
        else listen_failed(performance_listener.reason);
        if (runtime_listener.status === "fulfilled") stop_runtime = runtime_listener.value;
        else listen_failed(runtime_listener.reason);
        if (listeners.some((result) => result.status === "rejected")) poll = window.setInterval(() => void load(), 1_000);
        await load();
        return;

      }
      void load();
      poll = window.setInterval(() => void load(), 1_000);

    }

    void start();

    return () => {

      active = false;
      if (poll !== null) window.clearInterval(poll);
      stop_performance?.();
      stop_runtime?.();

    };

  }, [enabled, session_generation, store]);

  return {

    error: error?.generation === session_generation ? error.value : null,
    performance: performance?.generation === session_generation ? performance.value : null,
    runtime: runtime?.generation === session_generation ? runtime.value : __empty_runtime,

  };

}

function __General({ on_hotkey_change, snapshot, store }: { on_hotkey_change?: props["on_hotkey_change"]; snapshot: settings_snapshot; store?: settings_store | undefined }) {

  const application = snapshot.state?.settings.application;
  const ready       = Boolean(store && application && !snapshot.loading);
  const keybinds    = application?.preferences.keybinds;
  const behavior    = application?.preferences.behavior;
  const launch      = application?.launch;

  function keybind(id: "menu" | "panic", value: number) {

    if (on_hotkey_change) on_hotkey_change(id, value);
    else void store?.update(hotkey_patch(id, value));

  }

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup label="Shortcuts">
        <__Card>
          <__Row label="Menu Key"><__Keybind disabled={!ready} label="Menu Key" on_change={(value) => keybind("menu", value)} value={keybinds?.menu_keybind ?? 186} /></__Row>
          <__Row label="Panic Key"><__Keybind disabled={!ready} label="Panic Key" on_change={(value) => keybind("panic", value)} value={keybinds?.panic_keybind ?? 123} /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Startup">
        <__Card>
          <__Row label="Auto Attach"><__Toggle checked={launch?.auto_attach ?? false} disabled={!ready} label="Auto Attach" on_change={(auto_attach) => void store?.update({ application: { launch: { auto_attach } } })} /></__Row>
          <__Row label="Start Minimized"><__Toggle checked={behavior?.start_minimized ?? false} disabled={!ready} label="Start Minimized" on_change={(start_minimized) => void store?.update({ application: { preferences: { behavior: { start_minimized } } } })} /></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __Appearance({ snapshot, store }: { snapshot: settings_snapshot; store?: settings_store | undefined }) {

  const value = snapshot.state?.settings.application.preferences.interface;
  const ready = Boolean(store && value && !snapshot.loading);

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup label="Interface">
        <__Card>
          <__Row label="UI Scale"><__Slider disabled={!ready} label="UI Scale" max={1.25} min={0.75} on_change={(scale) => store?.queue_slider({ application: { preferences: { interface: { scale } } } })} step={0.05} suffix="x" value={value?.scale ?? 1} /></__Row>
          <__Row label="UI Opacity"><__Slider disabled={!ready} label="UI Opacity" max={100} min={35} on_change={(menu_opacity) => store?.queue_slider({ application: { preferences: { interface: { menu_opacity } } } })} suffix="%" value={value?.menu_opacity ?? 100} /></__Row>
          <__Row label="Animations"><__Toggle checked={value?.motion ?? true} disabled={!ready} label="Animations" on_change={(motion) => void store?.update({ application: { preferences: { interface: { motion } } } })} /></__Row>
          <__Row label="Reduced Motion"><__Toggle checked={!(value?.motion ?? true)} disabled={!ready} label="Reduced Motion" on_change={(reduced) => void store?.update({ application: { preferences: { interface: { motion: !reduced } } } })} /></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __Overlay({ snapshot, store }: { snapshot: settings_snapshot; store?: settings_store | undefined }) {

  const application = snapshot.state?.settings.application;
  const behavior    = application?.preferences.behavior;
  const ready       = Boolean(store && application && !snapshot.loading);

  function set_behavior(values: Partial<NonNullable<typeof behavior>>) {

    void store?.update({ application: { preferences: { behavior: values } } });

  }

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup label="Overlay items">
        <__Card>
          <__Row label="Keybind List"><__Toggle checked={behavior?.hotkey_overlay_visible ?? false} disabled={!ready} label="Keybind List" on_change={(hotkey_overlay_visible) => set_behavior({ hotkey_overlay_visible })} /></__Row>
          <__Row label="FPS Counter"><__Toggle checked={behavior?.display_fps ?? false} disabled={!ready} label="FPS Counter" on_change={(display_fps) => set_behavior({ display_fps })} /></__Row>
          <__Row label="Ping"><__Toggle checked={behavior?.display_ping ?? false} disabled={!ready} label="Ping" on_change={(display_ping) => set_behavior({ display_ping })} /></__Row>
          <__Row label="Notifications"><__Toggle checked={application?.notifications.enabled ?? false} disabled={!ready} label="Notifications" on_change={(enabled) => void store?.update({ application: { notifications: { enabled } } })} /></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __Performance({ snapshot, store }: { snapshot: settings_snapshot; store?: settings_store | undefined }) {

  const application = snapshot.state?.settings.application;
  const universal   = snapshot.state?.settings.universal;
  const ready       = Boolean(store && application && universal && !snapshot.loading);
  const active      = universal ? active_universal_preset("performance", universal) : "custom";

  function apply(value: string) {

    const id     = value.toLowerCase() as "balanced" | "efficiency" | "maximum";
    const preset = __universal_presets.performance[id];

    if (ready && preset) void store?.update(preset.patch);

  }

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup description="Presentation follows the highest active display refresh rate" label="Presentation">
        <__Card>
          <__Row description="The native presentation worker follows the highest active display refresh rate." label="Overlay Cadence"><__Value>Native refresh</__Value></__Row>
          <__Row label="Reduced Animations"><__Toggle checked={!(application?.preferences.interface.motion ?? true)} disabled={!ready} label="Reduced Animations" on_change={(reduced) => void store?.update({ application: { preferences: { interface: { motion: !reduced } } } })} /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Performance preset">
        <__Card>
          <__Row description="Changes supported ESP detail and tracking distance only; presentation cadence stays native" label="Performance Mode"><__Select disabled={!ready} disabled_options={["Custom"]} label="Performance Mode" on_change={apply} option_reasons={{ Custom: "Current values do not match a named performance preset." }} options={["Efficiency", "Balanced", "Maximum", "Custom"]} value={active === "custom" ? "Custom" : `${active.charAt(0).toUpperCase()}${active.slice(1)}`} /></__Row>
          <__Row label="Preset Status"><__Value>{active === "custom" ? "Custom" : "Supported"}</__Value></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function support_from(value: boolean, partial = false): support {

  if (value) return "Supported";

  return partial ? "Partial" : "Unsupported";

}

function __SupportRow({ label, value }: { label: string; value: support }) {

  return <__Row label={label}><__Value tone={value === "Supported" ? "normal" : "warning"}>{value}</__Value></__Row>;

}

function __Compatibility({ diagnostics, snapshot, store }: { diagnostics: ReturnType<typeof use_runtime_diagnostics>; snapshot: settings_snapshot; store?: settings_store | undefined }) {

  const state        = snapshot.state;
  const session      = universal_session_generation(state);
  const capabilities = session === null ? __empty_runtime.combat_v2_capabilities : diagnostics.runtime.combat_v2_capabilities;
  const attached     = state?.connection === "attached" && state.target_pid !== null;
  const profile      = session !== null;
  const ready        = Boolean(store && state && !snapshot.loading);
  const profile_only = profile ? "Partial" : "Unsupported";
  const aimbot       = capabilities.camera_read && (capabilities.camera_write || capabilities.relative_mouse);
  const aimbot_hint  = capabilities.camera_read || capabilities.camera_write || capabilities.relative_mouse;
  const silent       = capabilities.primitive_read && capabilities.primitive_write;
  const silent_hint  = capabilities.primitive_read || capabilities.primitive_write;

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup label="Connection">
        <__Card>
          <__SupportRow label="Roblox" value={support_from(attached, Boolean(state))} />
          <__SupportRow label="Character" value={profile_only} />
          <__SupportRow label="Camera" value={support_from(capabilities.camera_read, capabilities.camera_write)} />
          <__SupportRow label="Rig" value={profile_only} />
          <__SupportRow label="Humanoid" value={profile_only} />
          <__SupportRow label="Teams" value={profile_only} />
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Feature support">
        <__Card>
          <__SupportRow label="Aimbot" value={support_from(aimbot, aimbot_hint)} />
          <__SupportRow label="Silent Aim" value={support_from(silent, silent_hint)} />
          <__SupportRow label="Triggerbot" value={profile_only} />
          <__SupportRow label="ESP" value={profile_only} />
          <__SupportRow label="Movement" value={profile_only} />
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Detection">
        <__Card>
          <__Row label="Auto Reconnect"><__Toggle checked={state?.settings.application.preferences.behavior.auto_reconnect ?? false} disabled={!ready} label="Auto Reconnect" on_change={(auto_reconnect) => void store?.update({ application: { preferences: { behavior: { auto_reconnect } } } })} /></__Row>
        </__Card>
      </__SettingsGroup>
      {diagnostics.error ? <__SettingsGroup label="Runtime Status"><__Card><__Row label="Telemetry"><__Value tone="warning">{diagnostics.error}</__Value></__Row></__Card></__SettingsGroup> : null}
    </div>

  );

}

function __Diagnostics({ diagnostics, open_logs, snapshot }: { diagnostics: ReturnType<typeof use_runtime_diagnostics>; open_logs?: props["open_logs"]; snapshot: settings_snapshot }) {

  const [copy_status, set_copy_status] = useState("Ready");
  const performance                    = diagnostics.performance;
  const telemetry                      = diagnostics.runtime.combat_v2_telemetry;
  const target                         = telemetry?.target_player_address;

  async function copy() {

    try {

      await navigator.clipboard.writeText(JSON.stringify({

        application: {

          connection: snapshot.state?.connection ?? null,
          profile_status: snapshot.state?.profile_status ?? null,
          selected_game: snapshot.state?.selected_game ?? null,
          state_epoch: snapshot.state?.state_epoch ?? null,
          state_revision: snapshot.state?.state_revision ?? null,
          target_pid: snapshot.state?.target_pid ?? null,

        },
        performance,
        universal: diagnostics.runtime,

      }, null, 2));
      set_copy_status("Copied");

    } catch (error) {

      set_copy_status(error instanceof Error ? error.message : "Copy failed");

    }

  }

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup label="Performance">
        <__Card>
          <__Row label="Roblox FPS"><__Value>{format_number(performance?.roblox_fps, " FPS")}</__Value></__Row>
          <__Row label="Overlay FPS"><__Value>{format_number(performance?.present_fps, " FPS")}</__Value></__Row>
          <__Row label="CPU Usage"><__Value>{performance?.process_cpu?.available ? format_number(performance.process_cpu.value, "%") : "Waiting"}</__Value></__Row>
          <__Row label="Memory Usage"><__Value>{performance?.process_memory_mb?.available ? format_number(performance.process_memory_mb.value, " MB") : "Waiting"}</__Value></__Row>
          <__Row label="Players Tracked"><__Value>{format_number(diagnostics.runtime.world_snapshot?.player_count)}</__Value></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Aiming Debug">
        <__Card>
          <__Row label="Current Target"><__Value>{target === null || target === undefined ? "No target" : `0x${target.toString(16).toUpperCase()}`}</__Value></__Row>
          <__Row label="Target Part"><__Value>{telemetry?.target_part ?? "No target"}</__Value></__Row>
          <__Row description="Normalized world-distance / configured-range score" label="Distance Score"><__Value>{format_number(telemetry?.score?.distance)}</__Value></__Row>
          <__Row label="Visibility"><__Value>{telemetry?.visibility === null || telemetry?.visibility === undefined ? "Waiting" : telemetry.visibility ? "Visible" : "Hidden"}</__Value></__Row>
          <__Row label="FOV Distance"><__Value>{format_number(telemetry?.fov_metric, telemetry?.fov_unit === "degrees" ? "°" : " px")}</__Value></__Row>
          <__Row label="Velocity"><__Value>{vector(telemetry?.raw_velocity ?? telemetry?.history_velocity)}</__Value></__Row>
          <__Row label="Prediction"><__Value>{telemetry?.effective_lead_ms === null || telemetry?.effective_lead_ms === undefined ? "Waiting" : `${telemetry.effective_lead_ms.toFixed(1)} ms lead`}</__Value></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="ESP Debug">
        <__Card>
          <__Row label="ESP Eligible Players"><__Value>{format_number(diagnostics.runtime.esp_players)}</__Value></__Row>
          <__Row label="Exact Players"><__Value>{format_number(diagnostics.runtime.exact_players)}</__Value></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Debug">
        <__Card>
          <__Row label="Copy Debug Info"><div className="flex items-center gap-2"><__Value>{copy_status}</__Value><__Button label="Copy Debug Info" on_click={() => void copy()} /></div></__Row>
          {open_logs ? <__Row description="Open the native diagnostics directory" label="Open Logs"><__Button label="Open Logs" on_click={() => void open_logs()} /></__Row> : null}
        </__Card>
      </__SettingsGroup>
      {diagnostics.error ? <__SettingsGroup label="Runtime Status"><__Card><__Row label="Telemetry"><__Value tone="warning">{diagnostics.error}</__Value></__Row></__Card></__SettingsGroup> : null}
    </div>

  );

}

/**begin universal settings */
export function __UniversalSettings({ on_hotkey_change, open_logs, page = "universal_settings_general", store }: props) {

  const snapshot = useSyncExternalStore(
    store?.subscribe ?? empty_subscribe,
    store?.get_snapshot ?? empty_snapshot,
    store?.get_snapshot ?? empty_snapshot,
  );
  const needs_runtime = page === "universal_settings_compatibility" || page === "universal_settings_diagnostics";
  const session       = universal_session_generation(snapshot.state);
  const diagnostics   = use_runtime_diagnostics(needs_runtime, session, store);

  useEffect(() => () => {

    void store?.flush_slider();

  }, [store]);

  if (page === "universal_settings_appearance") return <__Appearance snapshot={snapshot} store={store} />;
  if (page === "universal_settings_overlay") return <__Overlay snapshot={snapshot} store={store} />;
  if (page === "universal_settings_performance") return <__Performance snapshot={snapshot} store={store} />;
  if (page === "universal_settings_compatibility") return <__Compatibility diagnostics={diagnostics} snapshot={snapshot} store={store} />;
  if (page === "universal_settings_diagnostics") return <__Diagnostics diagnostics={diagnostics} open_logs={open_logs} snapshot={snapshot} />;

  return <__General on_hotkey_change={on_hotkey_change} snapshot={snapshot} store={store} />;

}
