import { AnimatePresence } from "motion/react";
import { lazy, Suspense, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";

import type { preview_view } from "./__esp_preview";

import {
  __SettingsColorPicker as __ColorPicker,
  __SettingsNotice as __Notice,
  __SettingsSelect as __Select,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __SettingRow,
} from "../components/__settings_frame";
import type { settings_snapshot, settings_store } from "../lib/__settings_state";
import {
  __universal_defaults,
  type universal_esp_settings,
} from "../lib/__universal";
import { __UniversalRadar } from "./__vd_radar";

const __EspPreview = lazy(() => import("./__esp_preview").then((module) => ({ default: module.__EspPreview })));

type name_mode = "both" | "display_name" | "hidden" | "username";
type health_mode = "bar" | "both" | "hidden" | "value";

const __name_labels: Record<name_mode, string> = {

  username: "Username",
  display_name: "Display Name",
  both: "Both",
  hidden: "Hidden",

};

const __health_labels: Record<health_mode, string> = {

  bar: "Bar",
  value: "Value",
  both: "Bar + Value",
  hidden: "Hidden",

};

const __empty_snapshot: settings_snapshot = {

  error: null,
  loading: false,
  pending_fields: [],
  revision: 0,
  save_state: "idle",
  state: null,

};

function option_value<value_type extends string>(labels: Record<value_type, string>, label: string, fallback: value_type) {

  return (Object.entries(labels).find(([, value]) => value === label)?.[0] ?? fallback) as value_type;

}

function get_name_mode(settings: universal_esp_settings): name_mode {

  if (settings.name && settings.display_name) return "both";
  if (settings.display_name) return "display_name";
  if (settings.name) return "username";
  return "hidden";

}

function get_health_mode(settings: universal_esp_settings): health_mode {

  if (settings.health_bar && settings.health_text) return "both";
  if (settings.health_bar) return "bar";
  if (settings.health_text) return "value";
  return "hidden";

}

/**begin universal visuals */
export function __UniversalVisuals({ preview_active = true, preview_host_id, store }: {

  preview_active?: boolean;
  preview_host_id: string;
  store?: settings_store | undefined;

}) {

  const __snapshot                        = useSyncExternalStore(
    store?.subscribe ?? (() => () => undefined),
    store?.get_snapshot ?? (() => __empty_snapshot),
    store?.get_snapshot ?? (() => __empty_snapshot),
  );
  const settings                          = __snapshot.state?.settings.universal.esp ?? __universal_defaults.esp;
  const [notice_hidden, set_notice_hidden] = useState(false);
  const [preview_host, set_preview_host]   = useState<HTMLElement | null>(null);
  const __preview_view                    = useRef<preview_view | null>(null);
  const __controls_ready                  = Boolean(store && __snapshot.state?.settings.universal && !__snapshot.loading);
  const notice                            = !notice_hidden && __snapshot.error ? {

    description: __snapshot.error,
    title: __snapshot.state ? "Visual settings were not saved" : "Visual settings could not be loaded",

  } : null;

  useEffect(() => {

    set_notice_hidden(false);

  }, [__snapshot.error, __snapshot.save_state]);

  useEffect(() => {

    set_preview_host(document.getElementById(preview_host_id));

  }, [preview_host_id]);

  useEffect(() => () => {

    void store?.flush_slider();

  }, [store]);

  function save(values: Partial<universal_esp_settings>, delayed = false) {

    if (!__controls_ready || !store) return;
    const __patch = { universal: { esp: values } };

    if (delayed) store.queue_slider(__patch);
    else void store.update(__patch);

  }

  return (

    <>
      <div className="flex min-w-0 flex-col gap-6" data-layout="grouped-rows">
        <AnimatePresence>
          {notice && <__Notice description={notice.description} key={notice.title} on_close={() => set_notice_hidden(true)} title={notice.title} tone="warning" />}
        </AnimatePresence>
        <__SettingsGroup label="General">
          <__Card>
            <__SettingRow description="Show the player overlay in Roblox." label="Enabled"><__Toggle checked={settings.enabled} label="ESP enabled" on_change={(enabled) => save({ enabled })} /></__SettingRow>
            <__SettingRow label="Team Check"><__Toggle checked={settings.team_check} label="ESP team check" on_change={(team_check) => save({ team_check })} /></__SettingRow>
            <__SettingRow description="Include detected bot players in targeting and ESP." label="Render Bots"><__Toggle checked={settings.render_bots} label="ESP render bots" on_change={(render_bots) => save({ render_bots })} /></__SettingRow>
            <__SettingRow description="Fill objects when hidden behind walls." label="Occluded Fill" tooltip="Fill objects when hidden behind walls."><__Toggle checked={settings.wallcheck} label="ESP occluded fill" on_change={(wallcheck) => save({ wallcheck })} /></__SettingRow>
            <__SettingRow label="Max Distance"><__Slider label="ESP maximum distance" max={10000} min={1} on_change={(max_distance) => save({ max_distance }, true)} step={25} suffix=" studs" value={settings.max_distance} /></__SettingRow>
          </__Card>
        </__SettingsGroup>

        <__UniversalRadar value={__snapshot.state?.settings.universal.radar ?? __universal_defaults.radar} on_change={(radar) => { if (store) void store.update({ universal: { radar } }); }} />

        <__SettingsGroup label="Elements">
          <__Card>
            <__SettingRow label="Box"><__Toggle checked={settings.box_enabled} label="Player box" on_change={(box_enabled) => save({ box_enabled })} /></__SettingRow>
            <__SettingRow label="Name"><__Select label="Player name" on_change={(value) => {

              const __name_mode = option_value<name_mode>(__name_labels, value, "username");

              save({

                display_name: __name_mode === "display_name" || __name_mode === "both",
                name: __name_mode === "username" || __name_mode === "both",

              });

            }} options={Object.values(__name_labels)} value={__name_labels[get_name_mode(settings)]} /></__SettingRow>
            <__SettingRow label="Health"><__Select label="Player health" on_change={(value) => {

              const __health_mode = option_value<health_mode>(__health_labels, value, "bar");

              save({

                health_bar: __health_mode === "bar" || __health_mode === "both",
                health_text: __health_mode === "value" || __health_mode === "both",

              });

            }} options={Object.values(__health_labels)} value={__health_labels[get_health_mode(settings)]} /></__SettingRow>
            <__SettingRow label="Distance"><__Toggle checked={settings.distance} label="Player distance" on_change={(distance) => save({ distance })} /></__SettingRow>
            <__SettingRow label="Weapon"><__Toggle checked={settings.weapons} label="Player weapon" on_change={(weapons) => save({ weapons })} /></__SettingRow>
            <__SettingRow label="Skeleton"><__Toggle checked={settings.skeleton} label="Player skeleton" on_change={(skeleton) => save({ skeleton })} /></__SettingRow>
            <__SettingRow label="Tracer"><__Toggle checked={settings.tracers} label="Player line" on_change={(tracers) => save({ tracers })} /></__SettingRow>
            <__SettingRow label="Offscreen Indicator"><__Toggle checked={settings.indicator} label="Player offscreen indicator" on_change={(indicator) => save({ indicator })} /></__SettingRow>
          </__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Appearance">
          <__Card>
            <__SettingRow label="ESP Color"><__ColorPicker label="ESP color" on_change={(visible_color) => save({ visible_color })} value={settings.visible_color} /></__SettingRow>
            <__SettingRow label="Text Color"><__ColorPicker label="ESP text color" on_change={(text_color) => save({ text_color })} value={settings.text_color} /></__SettingRow>
            <__SettingRow description="Used when Occluded Fill is enabled." label="Wall Glow"><__ColorPicker disabled={!settings.wallcheck} label="ESP wall glow color" on_change={(not_visible_color) => save({ not_visible_color })} value={settings.not_visible_color} /></__SettingRow>
            <__SettingRow label="Health Color"><__ColorPicker disabled={!settings.health_bar} label="Player health color" on_change={(health_bar_color) => save({ health_bar_color })} value={settings.health_bar_color} /></__SettingRow>
          </__Card>
        </__SettingsGroup>
      </div>
      {preview_host && preview_active ? createPortal(

        <Suspense fallback={<div className="size-full bg-settings-full" />}>
          <__EspPreview settings={settings} view={__preview_view} />
        </Suspense>,
        preview_host,

      ) : null}
    </>

  );

}
