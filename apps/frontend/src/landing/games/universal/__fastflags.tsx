import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { use_settings } from "../../../lib/settings/__use_settings";

import {
  __settings_notice as __Notice,
  __settings_slider as __Slider,
  __settings_toggle as __Toggle
} from "../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../../components/layout/__settings_frame";
import { get_runtime_mode } from "../../../lib/bridge/__bridge";
import type { settings_snapshot, settings_store } from "../../../lib/settings/__store";
import {
  __universal_defaults,
  type fastflag_preset_state,
  type fastflag_state,
  type universal_fastflag_settings
} from "../../../lib/__universal";

type fastflag_key = Exclude<
  keyof universal_fastflag_settings,
  "continuously_set_fastflags" | "custom_values" | "disable_shadows_value" | "excluded_flags" | "low_quality_value"
>;

type fastflag_item = {
  description: string;
  key: fastflag_key;
  label: string;
};

const __presets: readonly fastflag_item[] = [

  { description: "Apply the bundled frame-rate preset.", key: "fps_boost", label: "FPS Boost" },
  {
    description: "Replace the sky rendering flags with the bundled gray-sky preset.",
    key: "gray_sky",
    label: "Gray Sky"
  },
  { description: "Apply the bundled ball-network preset.", key: "lag_ball", label: "Lag Ball" },
  { description: "Override the frame manager quality level.", key: "disable_shadows", label: "Disable Shadows" },
  { description: "Apply the bundled network latency preset.", key: "ping_boost", label: "Ping Boost" },
  {
    description: "Skip texture mip levels using the selected quality value.",
    key: "low_quality",
    label: "Low Quality"
  },
  { description: "Show Roblox's built-in FPS display.", key: "display_roblox_fps", label: "Display Roblox FPS" },
  {
    description: "Apply the bundled streamable FPS and ping preset.",
    key: "fps_ping_boost_streamable",
    label: "FPS + Ping Boost Streamable"
  }

];

function select_snapshot(snapshot: settings_snapshot) {

  return snapshot;

}

function same_fastflags(left: settings_snapshot, right: settings_snapshot) {

  return (

    left.loading === right.loading &&
    left.error === right.error &&
    left.state?.settings.universal.fastflags === right.state?.settings.universal.fastflags &&
    left.state?.connection === right.state?.connection &&
    left.state?.selected_game === right.state?.selected_game &&
    left.state?.profile_status === right.state?.profile_status &&
    left.state?.profile_error === right.state?.profile_error &&
    left.state?.target_generation === right.state?.target_generation

  );

}

function format_status(value: string) {

  if (!value) return "Waiting";

  return value
    .split("_")
    .map((part) => `${part.slice(0, 1).toUpperCase()}${part.slice(1)}`)
    .join(" ");

}

function preset_status(settings: universal_fastflag_settings, runtime: fastflag_state | null, key: fastflag_key) {

  const state = runtime?.presets.find((preset) => preset.key === key);

  if (state?.error) return state.error;
  if (settings[key] && state?.applied) return "Applied and verified";
  if (settings[key]) return runtime ? "Waiting for a verified write" : "Waiting for runtime status";
  if (state?.enabled || state?.applied) return "Restore pending";

  return "Off";

}

/**begin universal fastflags */
export function __universal_fastflags({ store }: { store?: settings_store | undefined }) {

  const __mode                             = get_runtime_mode();
  const __snapshot                         = use_settings(store, select_snapshot, same_fastflags);
  const __state                            = __snapshot.state;
  const settings                           = __state?.settings.universal.fastflags ?? __universal_defaults.fastflags;
  const [runtime, set_runtime]             = useState<fastflag_state | null>(null);
  const [runtime_error, set_runtime_error] = useState<string | null>(null);
  const [notice_hidden, set_notice_hidden] = useState(false);
  const __settings_ready                   = Boolean(store && __state?.settings.universal.fastflags && !__snapshot.loading);
  const __session_active                   =
    __mode === "template" ||
    (__state?.connection === "attached" &&
      (__state.selected_game === "universal" || __state.selected_game === "hypershot") &&
      __state.profile_status === "active");
  const __runtime_supported                = __mode === "template" || runtime?.live_supported === true;
  const __can_enable                       = __settings_ready && __session_active && __runtime_supported;

  useEffect(() => {

    set_notice_hidden(false);

  }, [
    __snapshot.error,
    __snapshot.loading,
    __state?.connection,
    __state?.profile_error,
    __state?.profile_status,
    runtime?.last_error,
    runtime?.live_supported
  ]);

  useEffect(() => {

    set_runtime(null);
    set_runtime_error(null);

    if (__mode !== "native" || !__session_active) return;

    let active = true;
    let newest = 0;
    let unlisten: UnlistenFn | undefined;

    void listen<fastflag_state>("app://fastflags-state", (event) => {

      if (!active || event.payload.updated_at_ms < newest) return;
      newest = event.payload.updated_at_ms;
      set_runtime(event.payload);
      set_runtime_error(null);

    })
      .then((stop) => {

        if (active) unlisten = stop;
        else stop();

      })
      .catch((error) => {

        if (active) set_runtime_error(error instanceof Error ? error.message : String(error));

      });

    return () => {

      active = false;
      unlisten?.();

    };

  }, [__mode, __session_active, __state?.target_generation]);

  useEffect(
    () => () => {

      void store?.flush_slider();

    },
    [store]
  );

  function save_preset(key: fastflag_key, enabled: boolean) {

    if (!store || !__settings_ready || (enabled && !__can_enable)) return;

    const fastflags: Partial<universal_fastflag_settings> = { [key]: enabled };

    void store.update({ universal: { fastflags } });

  }

  function save_value(key: "disable_shadows_value" | "low_quality_value", value: number) {

    if (!store || !__can_enable) return;

    const fastflags: Partial<universal_fastflag_settings> = { [key]: value };

    store.queue_slider({ universal: { fastflags } });

  }

  const __unavailable_reason = !store
    ? "The shared settings owner is unavailable."
    : __snapshot.loading
      ? "Loading FastFlag settings."
      : !__session_active
        ? __state?.profile_status === "error"
          ? (__state.profile_error ?? "The Universal profile stopped after a runtime error.")
          : __state?.connection !== "attached"
            ? "Attach the verified Roblox target before enabling FastFlags."
            : "Run the Universal profile before enabling FastFlags."
        : __mode === "app"
          ? "FastFlag compatibility status is available in the native control panel."
          : runtime_error
            ? runtime_error
            : !runtime
              ? "Checking the attached Roblox version and FastFlag write access."
              : runtime.last_error
                ? runtime.last_error
                : !runtime.assets_ready
                  ? "One or more bundled FastFlag assets could not be loaded."
                  : !runtime.live_supported
                    ? `FastFlags are unavailable for ${runtime.target_version || "this Roblox version"}.`
                    : null;
  const __notice_title       = __snapshot.error
    ? "FastFlag settings were not saved"
    : runtime?.last_error
      ? "FastFlag write failed"
      : "FastFlags unavailable";

  return (

    <div
      aria-label  = "Universal FastFlag controls"
      className   = "flex min-w-0 flex-col gap-6"
      data-layout = "grouped-rows"
      role        = "group"
    >
      {!notice_hidden && (__snapshot.error ?? __unavailable_reason) ? (
        <__Notice
          description = {__snapshot.error ?? __unavailable_reason ?? "FastFlags are unavailable."}
          on_close    = {() => set_notice_hidden(true)}
          title       = {__notice_title}
          tone        = "warning"
        />
      ) : null}
      <__SettingsGroup label="General">
        <__Card>
          <__Row tooltip="A preset reports success after its changes are read back." label="Status">
            <span className="max-w-80 text-right text-[13px] text-settings-text-secondary" role="status">
              {__mode === "template" ? "Template preview" : format_status(runtime?.status ?? "waiting")}
            </span>
          </__Row>
          <__Row label="Target Version">
            <span className="max-w-80 text-right text-[13px] text-settings-text-secondary">
              {runtime?.target_version || __state?.target_version || "Waiting"}
            </span>
          </__Row>
          <__Row
            tooltip = "Changing profiles, detaching, or stopping restores the original values."
            label   = "Restore Status"
          >
            <span className="max-w-80 text-right text-[13px] text-settings-text-secondary">
              {__mode === "template" ? "Preview only" : format_status(runtime?.rollback_status ?? "waiting")}
            </span>
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Presets">
        <__Card>
          {__presets.map((item) => (
            <__Row
              description = {`${item.description} ${preset_status(settings, runtime, item.key)}`}
              key         = {item.key}
              label       = {item.label}
            >
              <__Toggle
                checked   = {settings[item.key]}
                disabled  = {!__settings_ready || (!settings[item.key] && !__can_enable)}
                label     = {`${item.label} enabled`}
                on_change = {(enabled) => save_preset(item.key, enabled)}
              />
            </__Row>
          ))}
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Values">
        <__Card>
          <__Row tooltip="Frame manager quality override used by Disable Shadows." label="Disable Shadows Value">
            <__Slider
              disabled  = {!__can_enable}
              label     = "Disable Shadows Value"
              max       = {21}
              min       = {0}
              on_change = {(value) => save_value("disable_shadows_value", value)}
              step      = {1}
              suffix    = ""
              value     = {settings.disable_shadows_value}
            />
          </__Row>
          <__Row tooltip="Texture mip levels skipped by Low Quality." label="Low Quality Value">
            <__Slider
              disabled  = {!__can_enable}
              label     = "Low Quality Value"
              max       = {255}
              min       = {0}
              on_change = {(value) => save_value("low_quality_value", value)}
              step      = {1}
              suffix    = ""
              value     = {settings.low_quality_value}
            />
          </__Row>
        </__Card>
        <p className="text-[12px] text-settings-text-secondary">
          {settings.continuously_set_fastflags
            ? "Enabled presets are reapplied every five seconds and restored when the Universal session ends."
            : "Enabled presets apply on change and are restored when the Universal session ends. Periodic reapply is disabled in this imported configuration."}
        </p>
      </__SettingsGroup>
    </div>

  );

}
