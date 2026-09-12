import {
  __SettingsButton as __Button,
  __SettingsKeybind as __Keybind,
  __SettingsNotify as __Notify,
  __SettingsSelect as __Select,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __Row,
} from "../components/__settings_frame";
import type { settings_patch } from "../lib/__settings_state";
import type {
  bound_feature_settings,
  feature_mode,
  macro_state,
  session_tool_state,
  universal_state,
  universal_utilities_settings,
} from "../lib/__universal";

export type universal_macro_action = "clear" | "play" | "record" | "stop";

type props = {

  available: boolean;
  command_available: boolean;
  macro_error: string | null;
  macro_pending: boolean;
  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  on_macro_action: (action: universal_macro_action) => void;
  runtime: universal_state | null;
  runtime_error: string | null;
  save: (patch: settings_patch, slider?: boolean) => void;
  settings: universal_utilities_settings;
  tools_available: boolean;

};

const __mode_labels: Record<feature_mode, string> = {

  hold: "Hold",
  toggle: "Toggle",

};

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

function macro_status(macro: macro_state | undefined, error: string | null) {

  if (error) return error;
  if (!macro) return "Waiting for the macro recorder";
  if (macro.error) return macro.error;
  if (macro.status === "armed_record" || macro.status === "armed_play") return "Waiting for Roblox focus";
  if (macro.status === "playing") return `Playing · ${macro.submitted} events submitted`;
  if (macro.status === "recording") return "Recording Roblox input";
  if (macro.status === "ready") return "Ready to play";
  if (macro.status === "failed") return "Recorder stopped";
  return "No clip recorded";

}

function __BindingOptions({ binding, description, feature, on_change, on_keybind }: {

  binding: bound_feature_settings;
  description: string;
  feature: string;
  on_change: (patch: Partial<bound_feature_settings>) => void;
  on_keybind: (keybind: number) => void;

}) {

  return (

    <__Row description={description} label={feature}>
      <div aria-label={`${feature} shortcut controls`} className="flex items-center justify-end gap-2">
        <__Notify checked={binding.notify} label={`${feature} notifications`} on_change={(notify) => on_change({ notify })} />
        <__Select label={`${feature} activation`} on_change={(value) => on_change({ mode: option_value(value) })} options={Object.values(__mode_labels)} value={__mode_labels[binding.mode]} />
        <__Keybind label={`${feature} keybind`} on_change={on_keybind} value={binding.keybind} />
        <__Toggle checked={binding.enabled} label={`${feature} enabled`} on_change={(enabled) => on_change({ enabled })} />
      </div>
    </__Row>

  );

}

/**begin universal automation */
export function __UniversalAutomation({ available, command_available, macro_error, macro_pending, on_hotkey_change, on_macro_action, runtime, runtime_error, save, settings, tools_available }: props) {

  const auto_clicker = settings.auto_clicker;
  const anti_afk     = settings.anti_afk;
  const macro        = runtime?.session_tools?.macro_recorder;
  const __macro_busy = macro?.status === "recording" || macro?.status === "playing" || macro?.status === "armed_record" || macro?.status === "armed_play";

  function save_auto_clicker(patch: Record<string, unknown>, slider = false) {

    save({ universal: { utilities: { auto_clicker: patch } } }, slider);

  }

  function save_anti_afk(patch: Record<string, unknown>, slider = false) {

    save({ universal: { utilities: { anti_afk: patch } } }, slider);

  }

  function macro_disabled(action: universal_macro_action) {

    if (!command_available || !macro || macro_pending) return true;
    if (action === "record") return __macro_busy;
    if (action === "play") return __macro_busy || macro.events === 0;
    if (action === "stop") return !__macro_busy;
    return __macro_busy || macro.events === 0;

  }

  return (

    <div className="flex min-w-0 flex-col gap-6" data-misc-page="automation">
      <fieldset aria-label="Universal automation controls" className="contents" disabled={!available}>
        <fieldset aria-label="Universal automation runtime controls" className="contents" disabled={!tools_available}>
          <__SettingsGroup label="Auto Clicker">
            <__Card>
              <__BindingOptions binding={auto_clicker.binding} description="Send left clicks while Roblox is focused. Combat takes priority." feature="Auto Clicker" on_change={(binding) => save_auto_clicker({ binding })} on_keybind={(keybind) => on_hotkey_change
                ? on_hotkey_change("auto_clicker", keybind)
                : save_auto_clicker({ binding: { keybind } })} />
              <__Row label="CPS">
                <__Slider label="Auto Clicker CPS" max={30} min={1} on_change={(clicks_per_second) => save_auto_clicker({ clicks_per_second }, true)} step={1} suffix=" /s" value={auto_clicker.clicks_per_second} />
              </__Row>
              <__Row label="Status">
                <span className="max-w-80 text-right text-[13px] text-settings-text-secondary" role="status">{runtime_error ?? runtime?.input_block_reason ?? input_status(runtime?.session_tools?.auto_clicker)}</span>
              </__Row>
            </__Card>
          </__SettingsGroup>
          <__SettingsGroup label="Macro">
            <__Card>
              <__Row description="One session clip, up to 30 seconds or 8,192 events." label="Record / Stop / Play">
                <div className="flex items-center gap-2">
                  <__Button disabled={macro_disabled("record")} label="Record macro" on_click={() => on_macro_action("record")} />
                  <__Button disabled={macro_disabled("stop")} label="Stop macro" on_click={() => on_macro_action("stop")} />
                  <__Button disabled={macro_disabled("play")} label="Play macro" on_click={() => on_macro_action("play")} />
                  <__Button disabled={macro_disabled("clear")} label="Clear macro" on_click={() => on_macro_action("clear")} />
                </div>
              </__Row>
              <__Row description={macro ? `${macro.events} events · ${(macro.duration_ms / 1000).toFixed(1)} s` : "No current session clip receipt."} label="Status">
                <span className="max-w-96 text-right text-[13px] text-settings-text-secondary" role="status">{macro_status(macro, macro_error)}</span>
              </__Row>
            </__Card>
          </__SettingsGroup>
          <__SettingsGroup label="Anti-AFK">
            <__Card>
              <__BindingOptions binding={anti_afk.binding} description="Press a key after idling. Pauses outside Roblox and during combat." feature="Anti-AFK" on_change={(binding) => save_anti_afk({ binding })} on_keybind={(keybind) => on_hotkey_change
                ? on_hotkey_change("anti_afk", keybind)
                : save_anti_afk({ binding: { keybind } })} />
              <__Row label="Idle Time">
                <__Slider label="Anti-AFK idle time" max={900} min={60} on_change={(idle_seconds) => save_anti_afk({ idle_seconds }, true)} step={30} suffix=" s" value={anti_afk.idle_seconds} />
              </__Row>
              <__Row label="Idle Key">
                <__Keybind label="Anti-AFK key" on_change={(key) => save_anti_afk({ key })} value={anti_afk.key} />
              </__Row>
              <__Row label="Status">
                <span className="max-w-80 text-right text-[13px] text-settings-text-secondary" role="status">{runtime_error ?? runtime?.input_block_reason ?? input_status(runtime?.session_tools?.anti_afk)}</span>
              </__Row>
            </__Card>
          </__SettingsGroup>
        </fieldset>
      </fieldset>
    </div>

  );

}
