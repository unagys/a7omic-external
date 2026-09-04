import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import {
  __SettingsColorPicker as __ColorPicker,
  __SettingsNotice as __Notice,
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
import type { settings_patch, settings_snapshot, settings_store } from "../lib/__settings_state";
import {
  __universal_defaults,
  type bound_feature_settings,
  type feature_mode,
  type universal_crosshair_settings,
  type universal_state,
  type session_tool_state,
  type macro_state,
  type freecam_teleport,
} from "../lib/__universal";

const __mode_labels: Record<feature_mode, string> = {

  hold: "Hold",
  toggle: "Toggle",

};

const __empty_snapshot: settings_snapshot = {

  error: null,
  loading: false,
  pending_fields: [],
  revision: 0,
  save_state: "idle",
  state: null,

};

function empty_subscribe() {

  return () => undefined;

}

function empty_snapshot() {

  return __empty_snapshot;

}

function input_status(receipt: session_tool_state | undefined) {

  if (!receipt) return "Waiting for a runtime receipt";
  if (receipt.error) return receipt.error;
  if (receipt.status === "submitted") return `${receipt.submitted} input requests submitted`;
  if (receipt.status === "paused") return "Paused while input is unavailable or combat is active";
  if (receipt.status === "waiting") return "Waiting for input";
  return receipt.status === "failed" ? "Input failed" : "Disabled";

}

function option_value(label: string) {

  return (Object.entries(__mode_labels).find(([, value]) => value === label)?.[0] ?? "hold") as feature_mode;

}

function __BindingOptions({ binding, feature, on_change, on_keybind }: {

  binding: bound_feature_settings;
  feature: string;
  on_change: (patch: Partial<bound_feature_settings>) => void;
  on_keybind: (keybind: number) => void;

}) {

  return (

    <>
      <__Row label="Shortcut">
        <div aria-label={`${feature} shortcut controls`} className="flex items-center justify-end gap-2">
          <__Keybind label={`${feature} keybind`} on_change={on_keybind} value={binding.keybind} />
          <__Select label={`${feature} activation`} on_change={(value) => on_change({ mode: option_value(value) })} options={Object.values(__mode_labels)} value={__mode_labels[binding.mode]} />
        </div>
      </__Row>
      <__Row description="Show a notification when the shortcut changes this feature." label="Notifications">
        <__Toggle checked={binding.notify} label={`${feature} notifications`} on_change={(notify) => on_change({ notify })} />
      </__Row>
    </>

  );

}

/**begin universal utilities */
export function __UniversalUtilities({ on_hotkey_change, store }: {

  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  store?: settings_store | undefined;

}) {

  const __mode                         = get_runtime_mode();
  const __snapshot                     = useSyncExternalStore(
    store?.subscribe ?? empty_subscribe,
    store?.get_snapshot ?? empty_snapshot,
    store?.get_snapshot ?? empty_snapshot,
  );
  const [panic_error, set_panic_error]  = useState<string | null>(null);
  const [stopping, set_stopping]        = useState(false);
  const [notice_hidden, set_notice_hidden] = useState(false);
  const [runtime, set_runtime]          = useState<universal_state | null>(null);
  const [runtime_error, set_runtime_error] = useState<string | null>(null);
  const [macro_error, set_macro_error]  = useState<string | null>(null);
  const [macro_pending, set_macro_pending] = useState(false);
  const [teleport, set_teleport]        = useState<freecam_teleport | null>(null);
  const [teleport_pending, set_teleport_pending] = useState(false);
  const [teleport_error, set_teleport_error] = useState<string | null>(null);
  const __state                        = __snapshot.state;
  const __generation                   = useRef(__state?.target_generation);
  __generation.current                 = __state?.target_generation;
  const utilities                      = __state?.settings.universal.utilities ?? __universal_defaults.utilities;
  const anti_afk                       = utilities.anti_afk ?? __universal_defaults.utilities.anti_afk;
  const auto_clicker                   = utilities.auto_clicker ?? __universal_defaults.utilities.auto_clicker;
  const freecam                        = utilities.freecam ?? __universal_defaults.utilities.freecam;
  const crosshair                      = __state?.settings.universal.utilities.crosshair ?? __universal_defaults.utilities.crosshair;
  const __available                    = Boolean(store) && (
    __mode === "template" || (
      __state?.connection === "attached"
      && __state.selected_game === "universal"
      && __state.profile_status === "active"
    )
  );
  const __tools_available              = __mode === "template" || Boolean(runtime?.session_tools);
  const macro                          = runtime?.session_tools?.macro_recorder;
  const __freecam_available             = __mode === "template" || Boolean(runtime?.freecam);
  const __freecam_ready                 = Boolean(runtime?.freecam?.position && !runtime.freecam.error && !runtime.freecam.cleanup_pending);
  const __macro_busy                   = macro?.status === "recording" || macro?.status === "playing" || macro?.status === "armed_record" || macro?.status === "armed_play";

  useEffect(() => {

    set_notice_hidden(false);

  }, [__snapshot.error, __snapshot.loading, __state?.connection, __state?.profile_error, __state?.profile_status]);

  useEffect(() => {

    set_runtime(null);
    set_runtime_error(null);
    set_macro_error(null);
    set_macro_pending(false);
    set_teleport(null);
    set_teleport_error(null);
    set_teleport_pending(false);
    if (!__available || __mode === "template") return;
    let active = true;
    let newest = 0;
    let unlisten: UnlistenFn | undefined;

    function receive(value: universal_state) {

      if (!active || (value.updated_at_ms ?? 0) < newest) return;
      newest = value.updated_at_ms ?? 0;
      set_runtime(value);
      set_runtime_error(null);
      if (!value.freecam?.position || value.freecam.error || value.freecam.cleanup_pending) {

        set_teleport((current) => current?.applied ? current : null);

      }

    }

    function failed(error: unknown) {

      if (active) set_runtime_error(error instanceof Error ? error.message : String(error));

    }

    if (__mode === "native") {

      void listen<universal_state>("app://universal-state", (event) => receive(event.payload)).then((stop) => {

        if (active) unlisten = stop;
        else stop();

      }).catch(failed);

    }
    void invoke_backend<universal_state>("get_universal_state").then(receive).catch(failed);
    return () => {

      active = false;
      unlisten?.();

    };

  }, [__available, __mode, __state?.target_generation]);

  useEffect(() => () => {

    void store?.flush_slider();

  }, [store]);

  function save_tools(patch: settings_patch, slider = false) {

    if (!__available || !__tools_available || !store) return;
    if (slider) store.queue_slider(patch);
    else void store.update(patch);

  }

  function save(values: Partial<universal_crosshair_settings>, delayed = false) {

    if (!__available || !store) return;
    const patch = { universal: { utilities: { crosshair: values } } };

    if (delayed) store.queue_slider(patch);
    else void store.update(patch);

  }

  async function stop_runtime() {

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

  async function macro_action(action: "record" | "play" | "stop" | "clear") {

    const target_generation = __state?.target_generation;

    if (!target_generation || macro_pending || !macro) return;
    set_macro_pending(true);
    set_macro_error(null);
    try {

      const receipt = await invoke_backend<macro_state>("set_macro_action", { action, targetGeneration: target_generation });

      if (__generation.current === target_generation) set_runtime((current) => current?.session_tools
        ? { ...current, session_tools: { ...current.session_tools, macro_recorder: receipt } }
        : current);

    } catch (error) {

      if (__generation.current === target_generation) set_macro_error(error instanceof Error ? error.message : String(error));

    } finally {

      if (__generation.current === target_generation) set_macro_pending(false);

    }

  }

  function save_freecam(patch: settings_patch, slider = false) {

    if (!__available || !__freecam_available || !store) return;
    if (slider) store.queue_slider(patch);
    else void store.update(patch);

  }

  async function move_to_camera(confirm: boolean) {

    const target_generation = __state?.target_generation;

    if (!target_generation || !__freecam_ready || teleport_pending || (confirm && !teleport)) return;
    set_teleport_pending(true);
    set_teleport_error(null);
    try {

      const receipt = await invoke_backend<freecam_teleport>("set_freecam_teleport", { targetGeneration: target_generation, ticket: confirm ? teleport?.ticket : null });

      if (__generation.current === target_generation) set_teleport(receipt);

    } catch (error) {

      if (__generation.current === target_generation) {

        set_teleport_error(error instanceof Error ? error.message : String(error));
        set_teleport(null);

      }

    } finally {

      if (__generation.current === target_generation) set_teleport_pending(false);

    }

  }

  const __unavailable_reason = __available
    ? null
    : !store
      ? "The shared settings owner is unavailable."
      : __snapshot.loading
        ? "Checking the active Universal session."
        : __state?.profile_status === "error"
          ? __state.profile_error ?? "Universal utilities stopped after a runtime error."
          : __snapshot.error
            ?? (__state?.connection !== "attached"
              ? "Attach the verified Roblox target before changing utilities."
              : "Run the Universal profile before changing utilities.");
  const __notice_description = __snapshot.error ?? __unavailable_reason;
  const __notice_title       = __snapshot.error && __available
    ? "Utility settings were not saved"
    : "Utilities unavailable";

  return (

    <div className="flex min-w-0 flex-col gap-6" data-layout="grouped-rows">
      <__SettingsGroup label="Session">
        <__Card>
          <__Row description="Stop active features and restore their changes. Select a profile to resume." label="Panic stop">
            <button className="rounded-lg bg-red-500/15 px-3 py-2 text-[13px] text-red-300 disabled:opacity-40" disabled={__mode === "template" || stopping} onClick={() => void stop_runtime()} type="button">{stopping ? "Stopping…" : "Stop features"}</button>
          </__Row>
        </__Card>
        {panic_error && <p className="text-[13px] text-red-300" role="alert">{panic_error}</p>}
      </__SettingsGroup>
      {!notice_hidden && __notice_description ? <__Notice
        description={__notice_description}
        on_close={() => set_notice_hidden(true)}
        title={__notice_title}
        tone="warning"
      /> : null}
      <fieldset aria-label="Universal utility controls" className="contents" disabled={!__available}>
        <fieldset aria-label="Session tool controls" className="contents" disabled={!__tools_available}>
        <__SettingsGroup label="Session tools">
          <__Card>
            <__Row description="Send left clicks while Roblox is focused. Combat takes priority." label="Auto Clicker">
              <__Toggle checked={auto_clicker.binding.enabled} label="Auto Clicker enabled" on_change={(enabled) => save_tools({ universal: { utilities: { auto_clicker: { binding: { enabled } } } } })} />
            </__Row>
            <__BindingOptions binding={auto_clicker.binding} feature="Auto Clicker" on_change={(binding) => save_tools({ universal: { utilities: { auto_clicker: { binding } } } })} on_keybind={(keybind) => on_hotkey_change ? on_hotkey_change("auto_clicker", keybind) : save_tools({ universal: { utilities: { auto_clicker: { binding: { keybind } } } } })} />
            <__Row label="Click rate">
              <__Slider label="Auto Clicker rate" max={30} min={1} on_change={(clicks_per_second) => save_tools({ universal: { utilities: { auto_clicker: { clicks_per_second } } } }, true)} step={1} suffix=" /s" value={auto_clicker.clicks_per_second} />
            </__Row>
            <__Row label="Last input receipt">
              <span className="max-w-80 text-right text-[13px] text-white/55" role="status">{runtime_error ?? runtime?.input_block_reason ?? input_status(runtime?.session_tools?.auto_clicker)}</span>
            </__Row>
          </__Card>
          <__Card>
            <__Row description="Press the selected key after you have been idle. Pauses outside Roblox, in the menu, or while combat is active." label="Anti-AFK">
              <__Toggle checked={anti_afk.binding.enabled} label="Anti-AFK enabled" on_change={(enabled) => save_tools({ universal: { utilities: { anti_afk: { binding: { enabled } } } } })} />
            </__Row>
            <__BindingOptions binding={anti_afk.binding} feature="Anti-AFK" on_change={(binding) => save_tools({ universal: { utilities: { anti_afk: { binding } } } })} on_keybind={(keybind) => on_hotkey_change ? on_hotkey_change("anti_afk", keybind) : save_tools({ universal: { utilities: { anti_afk: { binding: { keybind } } } } })} />
            <__Row label="Idle time">
              <__Slider label="Anti-AFK idle time" max={900} min={60} on_change={(idle_seconds) => save_tools({ universal: { utilities: { anti_afk: { idle_seconds } } } }, true)} step={30} suffix=" s" value={anti_afk.idle_seconds} />
            </__Row>
            <__Row label="Idle key">
              <__Keybind label="Anti-AFK key" on_change={(key) => save_tools({ universal: { utilities: { anti_afk: { key } } } })} value={anti_afk.key} />
            </__Row>
            <__Row label="Last input receipt">
              <span className="max-w-80 text-right text-[13px] text-white/55" role="status">{runtime_error ?? runtime?.input_block_reason ?? input_status(runtime?.session_tools?.anti_afk)}</span>
            </__Row>
          </__Card>
          <p className="text-[12px] text-white/45">Assign shortcuts in the Hotkeys panel.</p>
        </__SettingsGroup>
        </fieldset>
        <__SettingsGroup label="Macro Recorder">
          <__Card>
            <__Row description="Record keyboard and relative mouse input only in Roblox. Close this panel and focus Roblox within 10 seconds to begin. Combat must be disabled." label="Current clip">
              <span className="text-right text-[13px] text-white/55" role="status">{macro ? `${macro.events} events · ${(macro.duration_ms / 1000).toFixed(1)} s` : "Waiting for the macro recorder"}</span>
            </__Row>
            <__Row description="One clip stays in this session, up to 30 seconds or 8,192 events. Changing focus stops recording and playback. The menu and panic keys are excluded." label="Capture and playback">
              <div className="grid grid-cols-2 gap-2">
                {(["record", "play", "stop", "clear"] as const).map((action) => <button
                  className="rounded-lg bg-white/8 px-3 py-2 text-[13px] text-white/80 disabled:opacity-40"
                  disabled={__mode === "template" || !macro || macro_pending || ((action === "record" || action === "play") && __macro_busy) || (action === "play" && !macro.events) || (action === "clear" && __macro_busy)}
                  key={action}
                  onClick={() => void macro_action(action)}
                  type="button"
                >{action === "record" ? "Record macro" : action === "play" ? "Play once" : action === "stop" ? "Stop macro" : "Clear clip"}</button>)}
              </div>
            </__Row>
            <__Row label="Recorder status">
              <span className="max-w-96 text-right text-[13px] text-white/55" role="status">{macro_error ?? macro?.error ?? (macro?.status === "armed_record" || macro?.status === "armed_play" ? "Waiting for Roblox focus" : macro?.status === "playing" ? `Playing · ${macro.submitted} events submitted` : macro?.status === "recording" ? "Recording Roblox input" : macro?.status === "ready" ? "Ready to play" : macro?.status === "failed" ? "Recorder stopped" : "No clip recorded")}</span>
            </__Row>
          </__Card>
        </__SettingsGroup>
        <fieldset aria-label="Freecam controls" className="contents" disabled={!__freecam_available}>
          <__SettingsGroup label="Freecam">
            <__Card>
              <__Row description="WASD to move, Q/E to lower or raise, Shift to move faster, and hold the right mouse button to look. Player movement and combat pause while Freecam owns the camera." label="Enabled">
                <__Toggle checked={freecam.binding.enabled} label="Freecam enabled" on_change={(enabled) => save_freecam({ universal: { utilities: { freecam: { binding: { enabled } } } } })} />
              </__Row>
              <__BindingOptions binding={freecam.binding} feature="Freecam" on_change={(binding) => save_freecam({ universal: { utilities: { freecam: { binding } } } })} on_keybind={(keybind) => on_hotkey_change ? on_hotkey_change("freecam", keybind) : save_freecam({ universal: { utilities: { freecam: { binding: { keybind } } } } })} />
              <__Row label="Travel speed">
                <__Slider label="Freecam speed" min={1} max={200} step={1} suffix=" studs/s" value={freecam.speed} on_change={(speed) => save_freecam({ universal: { utilities: { freecam: { speed } } } }, true)} />
              </__Row>
              <__Row label="Mouse sensitivity">
                <__Slider label="Freecam sensitivity" min={0.01} max={2} step={0.01} suffix="" value={freecam.sensitivity} on_change={(sensitivity) => save_freecam({ universal: { utilities: { freecam: { sensitivity } } } }, true)} />
              </__Row>
              <__Row description="Opening the menu or changing focus restores the camera. After an error, turn Freecam off before enabling it again." label="Camera status">
                <span className="max-w-80 text-right text-[13px] text-white/55" role="status">{runtime?.freecam?.error ?? (runtime?.freecam?.cleanup_pending ? "Camera restoration pending" : runtime?.freecam?.active ? __freecam_ready ? "Freecam active" : "Waiting for camera" : freecam.binding.enabled ? "Waiting for Roblox focus" : "Camera released")}</span>
              </__Row>
              <__Row description="Review the last verified camera position before moving your character." label="Teleport to camera">
                <button className="rounded-lg bg-white/8 px-3 py-2 text-[13px] text-white/80 disabled:opacity-40" disabled={__mode === "template" || !__freecam_ready || teleport_pending} onClick={() => void move_to_camera(false)} type="button">Review destination</button>
              </__Row>
              {teleport && <__Row description={`X ${teleport.position.x.toFixed(1)} · Y ${teleport.position.y.toFixed(1)} · Z ${teleport.position.z.toFixed(1)}`} label={teleport.applied ? "Position written and read back" : "Confirm this destination"}>
                {!teleport.applied && <div className="flex gap-2">
                  <button className="rounded-lg bg-white/8 px-3 py-2 text-[13px] text-white/80" disabled={teleport_pending} onClick={() => set_teleport(null)} type="button">Cancel teleport</button>
                  <button className="rounded-lg bg-white/15 px-3 py-2 text-[13px] text-white" disabled={!__freecam_ready || teleport_pending} onClick={() => void move_to_camera(true)} type="button">Confirm teleport</button>
                </div>}
              </__Row>}
            </__Card>
            {teleport_error && <p className="text-[13px] text-red-300" role="alert">{teleport_error}</p>}
          </__SettingsGroup>
        </fieldset>
        <__SettingsGroup label="Target HUD">
          <__Card>
            <__Row description="Show health and distance for the tracked, spectated, or current combat target." label="Enabled">
              <__Toggle checked={utilities.target_hud_enabled ?? false} disabled={__mode !== "template" && typeof __state?.settings.universal.utilities.target_hud_enabled !== "boolean"} label="Target HUD enabled" on_change={(target_hud_enabled) => {

                if (__available && store) void store.update({ universal: { utilities: { target_hud_enabled } } });

              }} />
            </__Row>
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Crosshair">
          <__Card>
            <__Row description="Draw a fixed crosshair at the center of the Roblox viewport." label="Enabled">
              <__Toggle checked={crosshair.enabled} label="Crosshair enabled" on_change={(enabled) => save({ enabled })} />
            </__Row>
            <__Row label="Color">
              <__ColorPicker label="Crosshair color" on_change={(color) => save({ color })} value={crosshair.color} />
            </__Row>
            <__Row label="Size">
              <__Slider label="Crosshair size" max={30} min={2} on_change={(size) => save({ size }, true)} step={1} suffix=" px" value={crosshair.size} />
            </__Row>
            <__Row label="Gap">
              <__Slider label="Crosshair gap" max={20} min={0} on_change={(gap) => save({ gap }, true)} step={1} suffix=" px" value={crosshair.gap} />
            </__Row>
            <__Row label="Thickness">
              <__Slider label="Crosshair thickness" max={5} min={1} on_change={(thickness) => save({ thickness }, true)} step={0.5} suffix=" px" value={crosshair.thickness} />
            </__Row>
          </__Card>
        </__SettingsGroup>
      </fieldset>
    </div>

  );

}
