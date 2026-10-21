import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { use_settings } from "../../lib/settings/__use_settings";

import {
  __settings_button as __Button,
  __settings_collapsible_controls as __BindingControls,
  __settings_keybind as __Keybind,
  __settings_toggle as __Toggle
} from "../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../components/layout/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../../lib/bridge/__bridge";
import { hotkey_patch } from "../../lib/input/__hotkeys";
import { redact_diagnostics } from "../../lib/settings/__privacy";
import type { app_state, settings_snapshot, settings_store } from "../../lib/settings/__store";
import type { runtime_perf } from "../../lib/__runtime_performance";
import { type universal_state } from "../../lib/__universal";

export type universal_settings_page = "universal_settings_diagnostics" | "universal_settings_general";

type props = {
  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  open_logs?: (() => Promise<void>) | undefined;
  page?: universal_settings_page;
  store?: settings_store | undefined;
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
    visibility: false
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
  wallcheck_supported: false

};

function select_snapshot(snapshot: settings_snapshot) {

  return snapshot;

}

function same_settings(left: settings_snapshot, right: settings_snapshot) {

  return (

    left.loading === right.loading &&
    Boolean(left.state) === Boolean(right.state) &&
    left.state?.settings.application === right.state?.settings.application &&
    left.state?.settings.universal === right.state?.settings.universal &&
    left.state?.connection === right.state?.connection &&
    left.state?.selected_game === right.state?.selected_game &&
    left.state?.profile_status === right.state?.profile_status &&
    left.state?.target_generation === right.state?.target_generation &&
    left.state?.target_pid === right.state?.target_pid

  );

}

function format_number(value: number | null | undefined, suffix = "") {

  return value === null || value === undefined || !Number.isFinite(value) ? "Waiting" : `${value.toFixed(1)}${suffix}`;

}

function vector(value: { x: number; y: number; z: number } | null | undefined) {

  if (!value) return "Waiting";

  return `${value.x.toFixed(1)}, ${value.y.toFixed(1)}, ${value.z.toFixed(1)}`;

}

function __value({ children, tone = "normal" }: { children: string; tone?: "normal" | "warning" }) {

  return (

    <span
      className={`max-w-[360px] truncate text-right text-[13px] leading-[18px] ${tone === "warning" ? "text-v2-warning" : "text-settings-text-secondary"}`}
    >
      {children}
    </span>

  );

}

function universal_session_generation(state: app_state | null | undefined) {

  return state?.connection === "attached" &&
    (state.selected_game === "universal" || state.selected_game === "hypershot") &&
    state.profile_status === "active" &&
    state.target_generation
    ? state.target_generation
    : null;

}

function use_runtime_diagnostics(
  enabled: boolean,
  session_generation: string | null,
  store?: settings_store | undefined
) {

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
    const settings_store                    = store;
    let active                              = true;
    let loading                             = false;
    let load_pending                        = false;
    let performance_generation              = 0;
    let runtime_generation                  = 0;
    let performance_updated_at_ms           = -1;
    let runtime_updated_at_ms               = -1;
    let performance_error: string | null    = null;
    let runtime_error: string | null        = null;
    let poll: number | null                 = null;
    let stop_performance: UnlistenFn | null = null;
    let stop_runtime: UnlistenFn | null     = null;
    const subscription_errors: string[]     = [];
    const expected_generation               = session_generation;

    function is_current() {

      return active && universal_session_generation(settings_store.get_snapshot().state) === expected_generation;

    }

    function publish_error() {

      if (!is_current()) return;
      set_error({
        generation: expected_generation,
        value: [performance_error, runtime_error, ...subscription_errors].filter(Boolean).join(" · ") || null
      });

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
      const results                     = await Promise.allSettled([
        invoke_backend<runtime_perf>("get_runtime_performance"),
        invoke_backend<runtime_state>("get_universal_state")
      ]);

      const [next_performance, next_runtime] = results;

      if (is_current() && next_performance_generation === performance_generation) {
        if (next_performance.status === "fulfilled") {
          performance_error = null;
          accept_performance(next_performance.value, false);
        } else
          performance_error =
            next_performance.reason instanceof Error
              ? next_performance.reason.message
              : String(next_performance.reason);
      }
      if (is_current() && next_runtime_generation === runtime_generation) {
        if (next_runtime.status === "fulfilled") {
          runtime_error = null;
          accept_runtime(next_runtime.value, false);
        } else
          runtime_error =
            next_runtime.reason instanceof Error ? next_runtime.reason.message : String(next_runtime.reason);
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
          listen<runtime_state>("app://universal-state", (event) => accept_runtime(event.payload))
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
        if (listeners.some((result) => result.status === "rejected"))
          poll = window.setInterval(() => void load(), 1_000);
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
    runtime: runtime?.generation === session_generation ? runtime.value : __empty_runtime
  };

}

function __general({
  on_hotkey_change,
  snapshot,
  store
}: {
  on_hotkey_change?: props["on_hotkey_change"];
  snapshot: settings_snapshot;
  store?: settings_store | undefined;
}) {

  const application = snapshot.state?.settings.application;
  const ready       = Boolean(store && application && !snapshot.loading);
  const keybinds    = application?.preferences.keybinds;

  function keybind(id: "menu" | "panic", value: number) {

    if (on_hotkey_change) on_hotkey_change(id, value);
    else void store?.update(hotkey_patch(id, value));

  }

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup label="Shortcuts">
        <__Card>
          <__Row label="Menu Key">
            <__BindingControls disabled={!ready} label="Menu Key">
              <__Keybind
                disabled  = {!ready}
                label     = "Menu Key"
                on_change = {(value) => keybind("menu", value)}
                value     = {keybinds?.menu_keybind ?? 186}
              />
            </__BindingControls>
          </__Row>
          <__Row label="Panic Key">
            <__BindingControls disabled={!ready} label="Panic Key">
              <__Keybind
                disabled  = {!ready}
                label     = "Panic Key"
                on_change = {(value) => keybind("panic", value)}
                value     = {keybinds?.panic_keybind ?? 123}
              />
            </__BindingControls>
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

type universal_overlay_props = {
  snapshot: settings_snapshot;
  update: settings_store["update"] | undefined;
};

function __overlay({ snapshot, update }: universal_overlay_props) {

  const application                    = snapshot.state?.settings.application;
  const behavior                       = application?.preferences.behavior;
  const utilities                      = snapshot.state?.settings.universal.utilities;
  const ready                          = Boolean(update && application && !snapshot.loading);
  const widgets_ready                  = ready && Boolean(utilities);
  const [panic_error, set_panic_error] = useState<string | null>(null);
  const [stopping, set_stopping]       = useState(false);

  function set_behavior(values: Partial<NonNullable<typeof behavior>>) {

    void update?.({ application: { preferences: { behavior: values } } });

  }

  async function stop_runtime() {

    if (get_runtime_mode() === "template" || stopping) return;
    set_stopping(true);
    set_panic_error(null);
    try {
      await invoke_backend("panic_stop");
    } catch (error) {
      set_panic_error(error instanceof Error ? error.message : String(error));
    } finally {
      set_stopping(false);
    }

  }

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup label="UI Elements">
        <__Card>
          <__Row label="Keybind List">
            <__Toggle
              checked   = {behavior?.hotkey_overlay_visible ?? false}
              disabled  = {!ready}
              label     = "Keybind List"
              on_change = {(hotkey_overlay_visible) => set_behavior({ hotkey_overlay_visible })}
            />
          </__Row>
          <__Row label="FPS Counter">
            <__Toggle
              checked   = {behavior?.display_fps ?? false}
              disabled  = {!ready}
              label     = "FPS Counter"
              on_change = {(display_fps) => set_behavior({ display_fps })}
            />
          </__Row>
          <__Row label="Ping">
            <__Toggle
              checked   = {behavior?.display_ping ?? false}
              disabled  = {!ready}
              label     = "Ping"
              on_change = {(display_ping) => set_behavior({ display_ping })}
            />
          </__Row>
          <__Row label="Notifications">
            <__Toggle
              checked   = {application?.notifications.enabled ?? false}
              disabled  = {!ready}
              label     = "Notifications"
              on_change = {(enabled) => void update?.({ application: { notifications: { enabled } } })}
            />
          </__Row>
          <__Row
            tooltip = "Show health and distance for the tracked, spectated, or current combat target in Universal profiles."
            label   = "Target HUD"
          >
            <__Toggle
              checked   = {utilities?.target_hud_enabled ?? false}
              disabled  = {!widgets_ready}
              label     = "Target HUD enabled"
              on_change = {(target_hud_enabled) => void update?.({ universal: { utilities: { target_hud_enabled } } })}
            />
          </__Row>
          <__Row tooltip="Show every currently enabled Universal feature in a compact overlay." label="Array List">
            <__Toggle
              checked   = {utilities?.array_list_enabled ?? false}
              disabled  = {!widgets_ready}
              label     = "Array List enabled"
              on_change = {(array_list_enabled) => void update?.({ universal: { utilities: { array_list_enabled } } })}
            />
          </__Row>
          <__Row
            tooltip = "Show observed health loss at the player's world position in Universal profiles."
            label   = "Damage Reticles"
          >
            <__Toggle
              checked  = {utilities?.damage_reticles_enabled ?? false}
              disabled = {!widgets_ready}
              label    = "Damage Reticles enabled"
              on_change={(damage_reticles_enabled) =>
                void update?.({ universal: { utilities: { damage_reticles_enabled } } })
              }
            />
          </__Row>
          <__Row
            tooltip = "Show a persistent warning while the native performance engine reports sustained high ping."
            label   = "Lag Notifier"
          >
            <__Toggle
              checked  = {utilities?.lag_notifier_enabled ?? false}
              disabled = {!widgets_ready}
              label    = "Lag Notifier enabled"
              on_change={(lag_notifier_enabled) =>
                void update?.({ universal: { utilities: { lag_notifier_enabled } } })
              }
            />
          </__Row>
          <__Row tooltip="Show the local audio player over the game." label="Music Player">
            <__Toggle
              checked  = {utilities?.music_player_enabled ?? false}
              disabled = {!widgets_ready}
              label    = "Music Player enabled"
              on_change={(music_player_enabled) =>
                void update?.({ universal: { utilities: { music_player_enabled } } })
              }
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Session">
        <__Card>
          <__Row
            description = "Stop active features and restore their changes. Select a profile to resume."
            label       = "Panic Stop"
          >
            <__Button
              disabled = {get_runtime_mode() === "template" || stopping}
              label    = {stopping ? "Stopping…" : "Stop features"}
              on_click = {() => void stop_runtime()}
              tone     = "danger"
            />
          </__Row>
          {panic_error && (
            <__Row label="Panic Stop Status">
              <span className="max-w-80 text-right text-[13px] text-v2-danger" role="alert">
                {panic_error}
              </span>
            </__Row>
          )}
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __diagnostics({
  diagnostics,
  open_logs,
  snapshot,
  store
}: {
  diagnostics: ReturnType<typeof use_runtime_diagnostics>;
  open_logs?: props["open_logs"];
  snapshot: settings_snapshot;
  store?: settings_store | undefined;
}) {

  const __Value = __value;

  const [copy_status, set_copy_status] = useState("Ready");
  const performance                    = diagnostics.performance;
  const telemetry                      = diagnostics.runtime.combat_v2_telemetry;
  const target                         = telemetry?.target_player_address;

  async function copy() {

    try {
      const current  = store?.get_snapshot() ?? snapshot;
      const security = current.state?.settings.application?.security;

      if (security?.clipboard_protection)
        throw new Error("Clipboard protection blocks copying diagnostics. Change Settings > Security to allow it.");
      const details = {

        application: {
          connection: current.state?.connection ?? null,
          profile_status: current.state?.profile_status ?? null,
          selected_game: current.state?.selected_game ?? null,
          state_epoch: current.state?.state_epoch ?? null,
          state_revision: current.state?.state_revision ?? null,
          target_pid: current.state?.target_pid ?? null
        },
        performance,
        universal: diagnostics.runtime

      };
      await navigator.clipboard.writeText(
        JSON.stringify(
          security?.redact_diagnostics || security?.streamer_mode ? redact_diagnostics(details) : details,
          null,
          2
        )
      );
      set_copy_status("Copied");
    } catch (error) {
      set_copy_status(error instanceof Error ? error.message : "Copy failed");
    }

  }

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup label="Performance">
        <__Card>
          <__Row label="Roblox FPS">
            <__Value>{format_number(performance?.roblox_fps, " FPS")}</__Value>
          </__Row>
          <__Row label="Overlay FPS">
            <__Value>{format_number(performance?.present_fps, " FPS")}</__Value>
          </__Row>
          <__Row label="CPU Usage">
            <__Value>
              {performance?.process_cpu?.available ? format_number(performance.process_cpu.value, "%") : "Waiting"}
            </__Value>
          </__Row>
          <__Row label="Memory Usage">
            <__Value>
              {performance?.process_memory_mb?.available
                ? format_number(performance.process_memory_mb.value, " MB")
                : "Waiting"}
            </__Value>
          </__Row>
          <__Row label="Players Tracked">
            <__Value>{format_number(diagnostics.runtime.world_snapshot?.player_count)}</__Value>
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Aiming Debug">
        <__Card>
          <__Row label="Current Target">
            <__Value>
              {target === null || target === undefined ? "No target" : `0x${target.toString(16).toUpperCase()}`}
            </__Value>
          </__Row>
          <__Row label="Target Part">
            <__Value>{telemetry?.target_part ?? "No target"}</__Value>
          </__Row>
          <__Row description="Normalized world-distance / configured-range score" label="Distance Score">
            <__Value>{format_number(telemetry?.score?.distance)}</__Value>
          </__Row>
          <__Row label="Visibility">
            <__Value>
              {telemetry?.visibility === null || telemetry?.visibility === undefined
                ? "Waiting"
                : telemetry.visibility
                  ? "Visible"
                  : "Hidden"}
            </__Value>
          </__Row>
          <__Row label="FOV Distance">
            <__Value>{format_number(telemetry?.fov_metric, telemetry?.fov_unit === "degrees" ? "°" : " px")}</__Value>
          </__Row>
          <__Row label="Velocity">
            <__Value>{vector(telemetry?.raw_velocity ?? telemetry?.history_velocity)}</__Value>
          </__Row>
          <__Row label="Prediction">
            <__Value>
              {telemetry?.effective_lead_ms === null || telemetry?.effective_lead_ms === undefined
                ? "Waiting"
                : `${telemetry.effective_lead_ms.toFixed(1)} ms lead`}
            </__Value>
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="ESP Debug">
        <__Card>
          <__Row label="ESP Eligible Players">
            <__Value>{format_number(diagnostics.runtime.esp_players)}</__Value>
          </__Row>
          <__Row label="Exact Players">
            <__Value>{format_number(diagnostics.runtime.exact_players)}</__Value>
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Debug">
        <__Card>
          <__Row label="Copy Debug Info">
            <div className="flex items-center gap-2">
              <__Value>{copy_status}</__Value>
              <__Button label="Copy Debug Info" on_click={() => void copy()} />
            </div>
          </__Row>
          {open_logs ? (
            <__Row description="Open the native diagnostics directory" label="Open Logs">
              <__Button label="Open Logs" on_click={() => void open_logs()} />
            </__Row>
          ) : null}
        </__Card>
      </__SettingsGroup>
      {diagnostics.error ? (
        <__SettingsGroup label="Runtime Status">
          <__Card>
            <__Row label="Telemetry">
              <__Value tone="warning">{diagnostics.error}</__Value>
            </__Row>
          </__Card>
        </__SettingsGroup>
      ) : null}
    </div>

  );

}

/**begin universal overlay */
export function __universal_overlay({ snapshot, update }: universal_overlay_props) {

  const __Overlay = __overlay;

  return <__Overlay snapshot={snapshot} update={update} />;

}

/**begin universal settings */
export function __universal_settings({
  on_hotkey_change,
  open_logs,
  page = "universal_settings_general",
  store
}: props) {

  const __Diagnostics = __diagnostics;
  const __General     = __general;

  const snapshot      = use_settings(store, select_snapshot, same_settings);
  const needs_runtime = page === "universal_settings_diagnostics";
  const session       = universal_session_generation(snapshot.state);
  const diagnostics   = use_runtime_diagnostics(needs_runtime, session, store);

  useEffect(
    () => () => {

      void store?.flush_slider();

    },
    [store]
  );

  if (page === "universal_settings_diagnostics")
    return <__Diagnostics diagnostics={diagnostics} open_logs={open_logs} snapshot={snapshot} store={store} />;

  return <__General on_hotkey_change={on_hotkey_change} snapshot={snapshot} store={store} />;

}
