import { RiRefreshLine } from "@remixicon/react";
import { useState } from "react";
import {
  __settings_button as __Button,
  __settings_notice as __Notice,
  __settings_select as __Select,
  __settings_slider as __Slider,
  __settings_toggle as __Toggle
} from "../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../components/layout/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../../lib/bridge/__bridge";
import { use_runtime_performance, type runtime_lane } from "../../lib/__runtime_performance";
import { __parry_trace as ParryTrace } from "../games/bladeball/combat/__parry_trace";
import { error_text, __unavailable as __Unavailable, __value as __Value } from "./__settings_common";
import type { application_page_props } from "./__settings_types";

const __empty_lane: runtime_lane = { deadline_misses: 0, p50_us: 0, p95_us: 0, p99_us: 0, samples: 0 };

function format_metric(value: number | null | undefined, suffix = "") {

  return value === null || value === undefined || !Number.isFinite(value)
    ? "Unavailable"
    : `${value.toFixed(1)}${suffix}`;

}

/**begin performance overview */
export function __performance_overview() {

  const perf  = use_runtime_performance();
  const value = perf.state;

  return (

    <div className="flex flex-col gap-6">
      {perf.error ? (
        <__Notice
          description = {perf.error}
          on_close    = {() => undefined}
          title       = "Runtime telemetry unavailable"
          tone        = "warning"
        />
      ) : null}
      <__SettingsGroup
        description = "Latest low-frequency runtime snapshot. Missing values are never synthesized."
        label       = "Overview"
      >
        <__Card>
          <__Row label="Roblox FPS">
            <__Value>{format_metric(value?.roblox_fps, " FPS")}</__Value>
          </__Row>
          <__Row label="Ping">
            <__Value>{format_metric(value?.ping_ms, " ms")}</__Value>
          </__Row>
          <__Row label="Refresh rate">
            <__Value>{format_metric(value?.refresh_hz, " Hz")}</__Value>
          </__Row>
          <__Row label="Present FPS">
            <__Value>{format_metric(value?.present_fps, " FPS")}</__Value>
          </__Row>
          <__Row label="Dropped frames">
            <__Value>{value ? String(value.dropped_frames) : "Unavailable"}</__Value>
          </__Row>
          <__Row label="Coalesced events">
            <__Value>{value ? String(value.coalesced_events) : "Unavailable"}</__Value>
          </__Row>
          <__Row label="Viewport age">
            <__Value>{format_metric(value?.viewport_age_ms, " ms")}</__Value>
          </__Row>
          <__Row label="World age">
            <__Value>{format_metric(value?.world_age_ms, " ms")}</__Value>
          </__Row>
          <__Row label="Output intent age">
            <__Value>{format_metric(value?.output_intent_age_ms, " ms")}</__Value>
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="System telemetry">
        <__Card>
          <__Row label="System CPU">
            <__Value>
              {value?.system_cpu?.available ? format_metric(value.system_cpu.value, "%") : "Unavailable"}
            </__Value>
          </__Row>
          <__Row label="A7OMIC CPU">
            <__Value>
              {value?.process_cpu?.available ? format_metric(value.process_cpu.value, "%") : "Unavailable"}
            </__Value>
          </__Row>
          <__Row label="Roblox CPU">
            <__Value>
              {value?.roblox_cpu?.available ? format_metric(value.roblox_cpu.value, "%") : "Unavailable"}
            </__Value>
          </__Row>
          <__Row label="RAM">
            <__Value>{value?.ram?.available ? format_metric(value.ram.value, "%") : "Unavailable"}</__Value>
          </__Row>
          <__Row label="Process memory">
            <__Value>
              {value?.process_memory_mb?.available
                ? format_metric(value.process_memory_mb.value, " MB")
                : "Unavailable"}
            </__Value>
          </__Row>
          <__Row label="GPU">
            <__Value>{value?.gpu?.available ? format_metric(value.gpu.value, "%") : "Unavailable"}</__Value>
          </__Row>
          <__Row label="GPU memory">
            <__Value>
              {value?.gpu_memory_mb?.available ? format_metric(value.gpu_memory_mb.value, " MB") : "Unavailable"}
            </__Value>
          </__Row>
          <__Row label="GPU temperature">
            <__Value>
              {value?.temperature_c?.available ? format_metric(value.temperature_c.value, " °C") : "Unavailable"}
            </__Value>
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

/**begin performance alerts page */
export function __performance_alerts_page({ flush_slider, queue_slider, state, update }: application_page_props) {

  const value = state.settings.application.performance;

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup
        description = "A condition must persist across the configured sample count before it can notify."
        label       = "Alert engine"
      >
        <__Card>
          <__Row label="Sampling interval">
            <__Select
              label={`${value.sample_interval_ms} ms`}
              on_change={(next) =>
                void update({ application: { performance: { sample_interval_ms: Number(next.split(" ")[0]) } } })
              }
              options = {["500 ms", "1000 ms", "2000 ms"]}
              value   = {`${value.sample_interval_ms} ms`}
            />
          </__Row>
          <__Row label="Sustained samples">
            <__Select
              label={`${value.sustained_samples} samples`}
              on_change={(next) =>
                void update({ application: { performance: { sustained_samples: Number(next.split(" ")[0]) } } })
              }
              options = {["2 samples", "3 samples", "4 samples", "5 samples"]}
              value   = {`${value.sustained_samples} samples`}
            />
          </__Row>
          <__Row label="Cooldown">
            <__Select
              label={`${value.cooldown_seconds} seconds`}
              on_change={(next) =>
                void update({ application: { performance: { cooldown_seconds: Number(next.split(" ")[0]) } } })
              }
              options = {["15 seconds", "30 seconds", "60 seconds", "120 seconds"]}
              value   = {`${value.cooldown_seconds} seconds`}
            />
          </__Row>
          <__Row label="Recovery notifications">
            <__Toggle
              checked = {value.recovery_notifications}
              label   = "Recovery notifications"
              on_change={(recovery_notifications) =>
                void update({ application: { performance: { recovery_notifications } } })
              }
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup
        description = "Warning must remain lower than critical. FPS ratios invert because lower is worse."
        label       = "Thresholds"
      >
        <__Card>
          {(
            [
              ["CPU warning", "cpu_warning", value.cpu_warning, "%", 1, 99],
              ["CPU critical", "cpu_critical", value.cpu_critical, "%", 2, 100],
              ["RAM warning", "ram_warning", value.ram_warning, "%", 1, 99],
              ["RAM critical", "ram_critical", value.ram_critical, "%", 2, 100],
              ["Ping warning", "ping_warning_ms", value.ping_warning_ms, " ms", 10, 1000],
              ["Ping critical", "ping_critical_ms", value.ping_critical_ms, " ms", 20, 2000]
            ] as const
          ).map(([label, key, current, suffix, min, max]) => (
            <__Row key={key} label={label}>
              <div onBlur={() => void flush_slider()} onPointerUp={() => void flush_slider()}>
                <__Slider
                  label     = {label}
                  max       = {max}
                  min       = {min}
                  on_change = {(next) => queue_slider({ application: { performance: { [key]: next } } })}
                  suffix    = {suffix}
                  value     = {current}
                />
              </div>
            </__Row>
          ))}
          <__Row label="FPS warning">
            <__Value>{`Below ${Math.round(value.fps_warning_ratio * 100)}% of refresh`}</__Value>
          </__Row>
          <__Row label="FPS critical">
            <__Value>{`Below ${Math.round(value.fps_critical_ratio * 100)}% of refresh`}</__Value>
          </__Row>
          <__Row label="Present warning">
            <__Value>{`Below ${Math.round(value.present_warning_ratio * 100)}% of refresh`}</__Value>
          </__Row>
          <__Row label="Present critical">
            <__Value>{`Below ${Math.round(value.present_critical_ratio * 100)}% of refresh`}</__Value>
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

/**begin performance runtime page */
export function __performance_runtime_page() {

  const perf  = use_runtime_performance();
  const value = perf.state;
  const lanes = [

    ["Control", value?.control ?? __empty_lane],
    ["Render", value?.render ?? __empty_lane],
    ["GPU frame", value?.present_render ?? __empty_lane],
    ["Maintenance", value?.maintenance ?? __empty_lane],
    ["Present interval", value?.present_interval ?? __empty_lane]

  ] as const;

  return (

    <div className="flex flex-col gap-6">
      {lanes.map(([label, lane]) => (
        <__SettingsGroup key={label} label={label}>
          <__Card>
            <__Row label="p50">
              <__Value>{lane.samples ? `${lane.p50_us} µs` : "Unavailable"}</__Value>
            </__Row>
            <__Row label="p95">
              <__Value>{lane.samples ? `${lane.p95_us} µs` : "Unavailable"}</__Value>
            </__Row>
            <__Row label="p99">
              <__Value>{lane.samples ? `${lane.p99_us} µs` : "Unavailable"}</__Value>
            </__Row>
            <__Row label="Deadline misses">
              <__Value>{lane.samples ? String(lane.deadline_misses) : "Unavailable"}</__Value>
            </__Row>
          </__Card>
        </__SettingsGroup>
      ))}
      <__SettingsGroup label="Trace">
        <__Card>
          <__Row label="Runtime trace">
            <__Value>{value?.trace_enabled ? `${value.trace_events_buffered} buffered` : "Unavailable"}</__Value>
          </__Row>
        </__Card>
      </__SettingsGroup>
      <ParryTrace status={value?.auto_parry_trace} />
    </div>

  );

}

/**begin client page */
export function __client_page({ state, update }: application_page_props) {

  const [rescanning, set_rescanning] = useState(false);
  const [error, set_error]           = useState<string | null>(null);
  const value                        = state.settings.application.client;
  const set                          = (patch: Partial<typeof value>) => void update({ application: { client: patch } });

  async function rescan() {

    if (rescanning) return;
    set_rescanning(true);
    set_error(null);
    try {
      await invoke_backend("rescan_game");
    } catch (error) {
      set_error(error_text(error));
    } finally {
      set_rescanning(false);
    }

  }

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup label="Discovery">
        <__Card>
          <__Row label="Auto-detect Roblox">
            <__Toggle
              checked   = {value.auto_detect}
              label     = "Auto-detect Roblox"
              on_change = {(auto_detect) => set({ auto_detect })}
            />
          </__Row>
          <__Row label="Watch Roblox process">
            <__Toggle
              checked   = {value.watch_process}
              label     = "Watch Roblox process"
              on_change = {(watch_process) => set({ watch_process })}
            />
          </__Row>
          <__Row description="Ask the backend watcher to rescan without restarting Roblox" label="Rescan">
            <__Button
              disabled = {rescanning || get_runtime_mode() === "template"}
              icon     = {RiRefreshLine}
              label    = {rescanning ? "Rescanning" : "Rescan"}
              on_click = {() => void rescan()}
            />
          </__Row>
        </__Card>
        {error ? (
          <__Notice description={error} on_close={() => set_error(null)} title="Rescan failed" tone="warning" />
        ) : null}
      </__SettingsGroup>
    </div>

  );

}

/**begin launch page */
export function __launch_page({ state, update }: application_page_props) {

  const value = state.settings.application.launch;
  const set   = (patch: Partial<typeof value>) => void update({ application: { launch: patch } });

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup
        description = "The watcher exists only while A7OMIC is running and never registers Windows startup."
        label       = "Launch behavior"
      >
        <__Card>
          <__Row
            description = "A7OMIC currently watches an existing Roblox process; it does not launch Roblox"
            label       = "Launch mode"
          >
            <__Unavailable />
          </__Row>
          <__Row
            description = "Per-scope auto-load is applied at A7OMIC startup; no Roblox launch command exists"
            label       = "Apply active config before launch"
          >
            <__Unavailable />
          </__Row>
          <__Row description="No Roblox launch lifecycle command is active" label="Minimize after launch">
            <__Unavailable />
          </__Row>
          <__Row description="No server restore consumer is active" label="Restore last server">
            <__Unavailable />
          </__Row>
          <__Row description="No OS join-link registration is installed" label="Default join-link handler">
            <__Unavailable />
          </__Row>
          <__Row description="Attach only after exact target identity succeeds" label="Auto-attach">
            <__Toggle
              checked   = {value.auto_attach}
              label     = "Auto-attach"
              on_change = {(auto_attach) => set({ auto_attach })}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Watcher">
        <__Card>
          <__Row label="Status">
            <__Value>{value.auto_attach ? state.connection : "Disabled"}</__Value>
          </__Row>
          <__Row label="Last detection">
            <__Value>
              {state.target_pid ? `PID ${state.target_pid}` : (state.profile_error ?? "No verified target")}
            </__Value>
          </__Row>
          <__Row
            description = "Game profile selection remains a separate explicit runtime action"
            label       = "Automatic profile selection"
          >
            <__Value>Disabled</__Value>
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
