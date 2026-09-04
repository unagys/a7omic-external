import { useEffect, useState, useSyncExternalStore } from "react";

import {
  __SettingsButton as __Button,
  __SettingsColorPicker as __ColorPicker,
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
import type {
  app_state,
  settings_patch,
  settings_snapshot,
  settings_store,
} from "../lib/__settings_state";

type world_settings = {

  ambient: { color: string; enabled: boolean };
  brightness: { enabled: boolean; value: number };
  fog: { enabled: boolean; end: number; start: number };
  time: { enabled: boolean; value: number };

};

type world_controls = world_settings & {

  fov: number;
  fov_enabled: boolean;

};

type world_app_state = app_state & {

  settings: app_state["settings"] & {

    universal: {

      player_mods: {

        camera_fov: {

          binding: { enabled: boolean };
          value: number;

        };

      };
      world: world_settings;

    };

  };

};

const __defaults: world_controls = {

  ambient: { color: "#808080", enabled: false },
  brightness: { enabled: false, value: 2 },
  fog: { enabled: false, end: 1000, start: 0 },
  fov: 70,
  fov_enabled: false,
  time: { enabled: false, value: 12 },

};

const __empty_snapshot: settings_snapshot = {

  error: null,
  loading: false,
  pending_fields: [],
  revision: 0,
  save_state: "idle",
  state: null,

};

const __fov_presets = ["70°", "80°", "90°", "100°", "110°", "Custom"] as const;

function empty_subscribe() {

  return () => undefined;

}

function empty_snapshot() {

  return __empty_snapshot;

}

function fov_preset(value: number) {

  const match = __fov_presets.find((option) => option !== "Custom" && Number(option.slice(0, -1)) === value);
  return match ?? "Custom";

}

/**begin universal world */
export function __UniversalWorld({ store }: { store?: settings_store | undefined }) {

  const __mode                    = get_runtime_mode();
  const __snapshot                = useSyncExternalStore(
    store?.subscribe ?? empty_subscribe,
    store?.get_snapshot ?? empty_snapshot,
    store?.get_snapshot ?? empty_snapshot,
  );
  const __state                   = __snapshot.state as world_app_state | null;
  const [controls, set_controls]  = useState<world_controls>(__defaults);
  const [notice_hidden, set_notice_hidden] = useState(false);
  const __settings_ready          = __mode === "template" || Boolean(store && __state?.settings.universal && !__snapshot.loading);
  const __available               = __settings_ready && (__mode === "template" || (
    __state?.connection === "attached"
    && __state.selected_game === "universal"
    && __state.profile_status === "active"
  ));
  const __can_disable             = __mode !== "template" && __settings_ready && __state?.profile_status === "error"
    && (controls.fov_enabled || controls.time.enabled || controls.brightness.enabled || controls.ambient.enabled || controls.fog.enabled);

  useEffect(() => {

    const universal = (__snapshot.state as world_app_state | null)?.settings.universal;
    if (!universal) return;

    set_controls({

      ...universal.world,
      fov: universal.player_mods.camera_fov.value,
      fov_enabled: universal.player_mods.camera_fov.binding.enabled,

    });

  }, [__snapshot.revision, __snapshot.state]);

  useEffect(() => () => {

    void store?.flush_slider();

  }, [store]);

  function save(patch: settings_patch, next: Partial<world_controls>, delayed = false) {

    if (!__available) return;
    set_controls((current) => ({ ...current, ...next }));
    if (__mode === "template" || !store) return;

    if (delayed) store.queue_slider(patch);
    else void store.update(patch);

  }

  function save_world(patch: Record<string, unknown>, next: Partial<world_controls>, delayed = false) {

    save({ universal: { world: patch } }, next, delayed);

  }

  function save_fov(patch: Record<string, unknown>, next: Partial<world_controls>, delayed = false) {

    save({ universal: { player_mods: { camera_fov: patch } } }, next, delayed);

  }

  function disable_world() {

    if (!__can_disable || !store) return;
    void store.update({

      universal: {

        player_mods: { camera_fov: { binding: { enabled: false } } },
        world: {

          ambient: { enabled: false },
          brightness: { enabled: false },
          fog: { enabled: false },
          time: { enabled: false },

        },

      },

    });

  }

  const __unavailable_reason = __mode === "template" || __available
    ? null
    : __snapshot.loading
      ? "Checking the active Universal session."
      : __state?.profile_status === "error"
        ? __state.profile_error ?? "Universal world controls stopped after a runtime error."
      : __snapshot.error
        ?? (__state?.connection !== "attached"
          ? "Attach the verified Roblox target before changing world values."
          : "Run the Universal profile before changing world values.");
  const __notice_description = __snapshot.error ?? __unavailable_reason;
  const __notice_title       = __snapshot.error && __available
    ? "World settings were not saved"
    : "World controls unavailable";

  useEffect(() => {

    set_notice_hidden(false);

  }, [__notice_description, __notice_title]);

  return (

    <div className="flex min-w-0 flex-col gap-6" data-layout="grouped-rows" data-universal-page="world">
      {__notice_description && !notice_hidden ? <__Notice description={__notice_description} on_close={() => set_notice_hidden(true)} title={__notice_title} tone="warning" /> : null}
      {__can_disable && <__Card>
        <__Row description="Turn off saved camera and lighting overrides before starting Universal again." label="Saved overrides">
          <__Button disabled={__snapshot.save_state === "saving"} label="Disable world controls" on_click={disable_world} />
        </__Row>
      </__Card>}
      <fieldset aria-label="Universal world controls" className="contents" disabled={!__available}>
        <__SettingsGroup label="Camera">
          <__Card>
            <__Row description="Restores the original camera value when disabled or detached." label="Camera FOV"><__Toggle checked={controls.fov_enabled} label="Camera FOV enabled" on_change={(enabled) => save_fov({ binding: { enabled } }, { fov_enabled: enabled })} /></__Row>
            <__Row label="FOV Preset"><__Select disabled={!controls.fov_enabled} label="Camera FOV preset" on_change={(value) => {

              if (value === "Custom") return;
              const fov = Number(value.slice(0, -1));

              save_fov({ value: fov }, { fov });

            }} options={[...__fov_presets]} value={fov_preset(controls.fov)} /></__Row>
            <__Row label="FOV"><__Slider disabled={!controls.fov_enabled} label="Camera field of view" max={120} min={1} on_change={(fov) => save_fov({ value: fov }, { fov }, true)} suffix="°" value={controls.fov} /></__Row>
          </__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Lighting">
          <__Card>
            <__Row label="Time Control"><__Toggle checked={controls.time.enabled} label="Time control enabled" on_change={(enabled) => save_world({ time: { enabled } }, { time: { ...controls.time, enabled } })} /></__Row>
            <__Row label="Clock Time"><__Slider disabled={!controls.time.enabled} label="Clock time" max={24} min={0} on_change={(value) => save_world({ time: { value } }, { time: { ...controls.time, value } }, true)} step={0.25} suffix=" h" value={controls.time.value} /></__Row>
            <__Row label="Brightness"><__Toggle checked={controls.brightness.enabled} label="Brightness control enabled" on_change={(enabled) => save_world({ brightness: { enabled } }, { brightness: { ...controls.brightness, enabled } })} /></__Row>
            <__Row label="Brightness Value"><__Slider disabled={!controls.brightness.enabled} label="World brightness" max={10} min={0} on_change={(value) => save_world({ brightness: { value } }, { brightness: { ...controls.brightness, value } }, true)} step={0.1} suffix="" value={controls.brightness.value} /></__Row>
            <__Row label="Ambient"><div className="flex items-center gap-2"><__ColorPicker disabled={!controls.ambient.enabled} label="World ambient color" on_change={(color) => save_world({ ambient: { color } }, { ambient: { ...controls.ambient, color } })} value={controls.ambient.color} /><__Toggle checked={controls.ambient.enabled} label="Ambient control enabled" on_change={(enabled) => save_world({ ambient: { enabled } }, { ambient: { ...controls.ambient, enabled } })} /></div></__Row>
          </__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Fog">
          <__Card>
            <__Row description="Start cannot exceed end." label="Fog Control"><__Toggle checked={controls.fog.enabled} label="Fog control enabled" on_change={(enabled) => save_world({ fog: { enabled } }, { fog: { ...controls.fog, enabled } })} /></__Row>
            <__Row label="Fog Start"><__Slider disabled={!controls.fog.enabled || controls.fog.end <= 0} label="Fog start" max={Math.max(1, controls.fog.end)} min={0} on_change={(start) => save_world({ fog: { start } }, { fog: { ...controls.fog, start } }, true)} suffix=" studs" value={controls.fog.start} /></__Row>
            <__Row label="Fog End"><__Slider disabled={!controls.fog.enabled} label="Fog end" max={100000} min={controls.fog.start} on_change={(end) => save_world({ fog: { end } }, { fog: { ...controls.fog, end } }, true)} step={25} suffix=" studs" value={controls.fog.end} /></__Row>
          </__Card>
        </__SettingsGroup>
      </fieldset>
    </div>

  );

}
