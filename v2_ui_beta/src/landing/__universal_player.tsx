import { useEffect, useState, useSyncExternalStore } from "react";

import {
  __SettingsKeybind as __Keybind,
  __SettingsNotice as __Notice,
  __SettingsSelect as __Select,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __Row,
} from "../components/__settings_frame";
import { get_runtime_mode } from "../lib/__bridge";
import type { player_mods_state, settings_patch, settings_snapshot, settings_store } from "../lib/__settings_state";
import {
  __universal_defaults,
  type bound_feature_settings,
  type feature_mode,
  type universal_player_mods_settings,
} from "../lib/__universal";

type player_mod_key = keyof universal_player_mods_settings;
type valued_player_mod_key = Exclude<player_mod_key, "noclip">;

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

function option_value(label: string) {

  return (Object.entries(__mode_labels).find(([, value]) => value === label)?.[0] ?? "hold") as feature_mode;

}

function applied_status(enabled: boolean, applied: boolean, state: player_mods_state | undefined) {

  if (state?.last_error) return state.last_error;
  if (applied) return "Applied and verified";
  if (enabled) return "Waiting for Roblox focus and a verified write";

  return "Restored";

}

function __BindingRows({ binding, feature, on_change, on_keybind }: {

  binding: bound_feature_settings;
  feature: string;
  on_change: (patch: Partial<bound_feature_settings>) => void;
  on_keybind: (keybind: number) => void;

}) {

  return (

    <>
      <__Row label="Enabled">
        <__Toggle checked={binding.enabled} label={`${feature} enabled`} on_change={(enabled) => on_change({ enabled })} />
      </__Row>
      <__Row label="Shortcut">
        <div aria-label={`${feature} shortcut controls`} className="flex items-center justify-end gap-2">
          <__Keybind label={`${feature} keybind`} on_change={on_keybind} value={binding.keybind} />
          <__Select label={`${feature} activation`} on_change={(value) => on_change({ mode: option_value(value) })} options={Object.values(__mode_labels)} value={__mode_labels[binding.mode]} />
        </div>
      </__Row>
      <__Row description="Show a notification when the shortcut changes this modifier." label="Notifications">
        <__Toggle checked={binding.notify} label={`${feature} notifications`} on_change={(notify) => on_change({ notify })} />
      </__Row>
    </>

  );

}

/**begin universal player */
export function __UniversalPlayer({ on_hotkey_change, store }: {

  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  store?: settings_store | undefined;

}) {

  const __mode                            = get_runtime_mode();
  const __snapshot                        = useSyncExternalStore(
    store?.subscribe ?? empty_subscribe,
    store?.get_snapshot ?? empty_snapshot,
    store?.get_snapshot ?? empty_snapshot,
  );
  const __state                           = __snapshot.state;
  const settings                          = __state?.settings.universal.player_mods ?? __universal_defaults.player_mods;
  const runtime                           = __state?.player_mods_state;
  const [notice_hidden, set_notice_hidden] = useState(false);
  const __available                       = Boolean(store && __state?.settings.universal.player_mods && !__snapshot.loading) && (
    __mode === "template" || (
      __state?.connection === "attached"
      && __state.selected_game === "universal"
      && __state.profile_status === "active"
    )
  );

  useEffect(() => {

    set_notice_hidden(false);

  }, [__snapshot.error, __snapshot.loading, __state?.connection, __state?.profile_error, __state?.profile_status, runtime?.last_error]);

  useEffect(() => () => {

    void store?.flush_slider();

  }, [store]);

  function save_binding(key: player_mod_key, binding: Partial<bound_feature_settings>) {

    if (!__available || !store) return;

    const player_mods = key === "noclip" ? { noclip: binding } : { [key]: { binding } };

    void store.update({ universal: { player_mods } } as settings_patch);

  }

  function save_keybind(key: player_mod_key, keybind: number) {

    if (on_hotkey_change) on_hotkey_change(key, keybind);
    else save_binding(key, { keybind });

  }

  function save_value(key: valued_player_mod_key, value: number) {

    if (!__available || !store) return;

    store.queue_slider({ universal: { player_mods: { [key]: { value } } } } as settings_patch);

  }

  const __unavailable_reason = __available
    ? null
    : !store
      ? "The shared settings owner is unavailable."
      : __snapshot.loading
        ? "Loading player modifier settings."
        : __state?.profile_status === "error"
          ? __state.profile_error ?? "Universal player modifiers stopped after a runtime error."
          : __snapshot.error
            ?? (__state?.connection !== "attached"
              ? "Attach the verified Roblox target before changing player modifiers."
              : "Run the Universal profile before changing player modifiers.");
  const __notice_description = __snapshot.error ?? runtime?.last_error ?? __unavailable_reason;
  const __notice_title       = __snapshot.error
    ? "Player modifier settings were not saved"
    : runtime?.last_error
      ? "Player modifier write failed"
      : "Player modifiers unavailable";

  return (

    <div className="flex min-w-0 flex-col gap-6" data-layout="grouped-rows">
      {!notice_hidden && __notice_description ? <__Notice description={__notice_description} on_close={() => set_notice_hidden(true)} title={__notice_title} tone="warning" /> : null}
      <fieldset aria-label="Universal player modifier controls" className="contents" disabled={!__available}>
        <__SettingsGroup label="Movement">
          <__Card>
            <__BindingRows binding={settings.walkspeed.binding} feature="Walkspeed" on_change={(binding) => save_binding("walkspeed", binding)} on_keybind={(keybind) => save_keybind("walkspeed", keybind)} />
            <__Row label="Speed"><__Slider label="Walkspeed value" max={500} min={0} on_change={(value) => save_value("walkspeed", value)} step={1} suffix=" studs/s" value={settings.walkspeed.value} /></__Row>
            <__Row label="Status"><span className="max-w-80 text-right text-[13px] text-white/55" role="status">{__mode === "template" ? "Template preview" : applied_status(settings.walkspeed.binding.enabled, runtime?.walkspeed_applied ?? false, runtime)}</span></__Row>
          </__Card>
          <__Card>
            <__BindingRows binding={settings.jump_power.binding} feature="Jump Power" on_change={(binding) => save_binding("jump_power", binding)} on_keybind={(keybind) => save_keybind("jump_power", keybind)} />
            <__Row label="Power"><__Slider label="Jump Power value" max={500} min={0} on_change={(value) => save_value("jump_power", value)} step={1} suffix="" value={settings.jump_power.value} /></__Row>
            <__Row label="Status"><span className="max-w-80 text-right text-[13px] text-white/55" role="status">{__mode === "template" ? "Template preview" : applied_status(settings.jump_power.binding.enabled, runtime?.jump_power_applied ?? false, runtime)}</span></__Row>
          </__Card>
          <__Card>
            <__BindingRows binding={settings.fly.binding} feature="Fly" on_change={(binding) => save_binding("fly", binding)} on_keybind={(keybind) => save_keybind("fly", keybind)} />
            <__Row label="Speed"><__Slider label="Fly speed" max={500} min={1} on_change={(value) => save_value("fly", value)} step={1} suffix=" studs/s" value={settings.fly.value} /></__Row>
            <__Row label="Status"><span className="max-w-80 text-right text-[13px] text-white/55" role="status">{__mode === "template" ? "Template preview" : applied_status(settings.fly.binding.enabled, runtime?.fly_applied ?? false, runtime)}</span></__Row>
          </__Card>
          <__Card>
            <__BindingRows binding={settings.noclip} feature="Noclip" on_change={(binding) => save_binding("noclip", binding)} on_keybind={(keybind) => save_keybind("noclip", keybind)} />
            <__Row label="Status"><span className="max-w-80 text-right text-[13px] text-white/55" role="status">{__mode === "template" ? "Template preview" : applied_status(settings.noclip.enabled, runtime?.noclip_applied ?? false, runtime)}</span></__Row>
          </__Card>
          <__Card>
            <__BindingRows binding={settings.spinbot.binding} feature="Spinbot" on_change={(binding) => save_binding("spinbot", binding)} on_keybind={(keybind) => save_keybind("spinbot", keybind)} />
            <__Row label="Rotation speed"><__Slider label="Spinbot speed" max={50} min={-50} on_change={(value) => save_value("spinbot", value)} step={0.5} suffix=" rad/s" value={settings.spinbot.value} /></__Row>
            <__Row label="Status"><span className="max-w-80 text-right text-[13px] text-white/55" role="status">{__mode === "template" ? "Template preview" : applied_status(settings.spinbot.binding.enabled, runtime?.spinbot_applied ?? false, runtime)}</span></__Row>
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Camera">
          <__Card>
            <__BindingRows binding={settings.camera_fov.binding} feature="Camera FOV" on_change={(binding) => save_binding("camera_fov", binding)} on_keybind={(keybind) => save_keybind("camera_fov", keybind)} />
            <__Row label="Field of view"><__Slider label="Camera FOV value" max={120} min={1} on_change={(value) => save_value("camera_fov", value)} step={1} suffix="°" value={settings.camera_fov.value} /></__Row>
            <__Row label="Status"><span className="max-w-80 text-right text-[13px] text-white/55" role="status">{__mode === "template" ? "Template preview" : applied_status(settings.camera_fov.binding.enabled, runtime?.camera_fov_applied ?? false, runtime)}</span></__Row>
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Runtime">
          <__Card>
            <__Row description="Applied fields only become true after their writes succeed." label="Runtime state"><span className="max-w-80 text-right text-[13px] text-white/55">{__mode === "template" ? "Template preview" : runtime?.status || "Waiting"}</span></__Row>
            <__Row label="Verified writes"><span className="max-w-80 text-right text-[13px] text-white/55">{runtime?.writes ?? 0}</span></__Row>
          </__Card>
        </__SettingsGroup>
      </fieldset>
    </div>

  );

}
