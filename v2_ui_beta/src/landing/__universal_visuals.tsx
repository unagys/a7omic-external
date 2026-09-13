import { AnimatePresence } from "motion/react";
import { lazy, Suspense, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";

import type { esp_preview_state, preview_view } from "./__esp_preview";

import {
  __SettingsNotice as __Notice,
  __SettingsSelect as __Select,
} from "../components/__settings_controls";
import type { settings_snapshot, settings_store } from "../lib/__settings_state";
import { shallow_equal, use_settings } from "../lib/__use_settings";
import {
  __universal_defaults,
  type universal_crosshair_settings,
  type universal_esp_settings,
} from "../lib/__universal";
import type { vd_radar_settings } from "../lib/__vd_radar";
import { __UniversalChams } from "./__universal_chams";
import { __UniversalCrosshair } from "./__universal_crosshair";
import { __UniversalIndicators } from "./__universal_indicators";
import { __UniversalPlayerEsp } from "./__universal_player_esp";
import { __UniversalRadar } from "./__universal_radar";

const __EspPreview = lazy(() => import("./__esp_preview").then((module) => ({ default: module.__EspPreview })));
const __RadarPreview = lazy(() => import("./__universal_radar_preview").then((module) => ({ default: module.__UniversalRadarPreview })));
const __CrosshairPreview = lazy(() => import("./__universal_crosshair_preview").then((module) => ({ default: module.__UniversalCrosshairPreview })));

export type universal_visual_page =
  | "universal_chams"
  | "universal_crosshair"
  | "universal_indicators"
  | "universal_player_esp"
  | "universal_radar";

function select_visuals(snapshot: settings_snapshot) {

  return {

    crosshair: snapshot.state?.settings.universal.utilities.crosshair ?? __universal_defaults.utilities.crosshair,
    error: snapshot.error,
    esp: snapshot.state?.settings.universal.esp ?? __universal_defaults.esp,
    has_state: Boolean(snapshot.state),
    loading: snapshot.loading,
    radar: snapshot.state?.settings.universal.radar ?? __universal_defaults.radar,
    save_state: snapshot.save_state,

  };

}

const __preview_states: Record<esp_preview_state, string> = {

  enemy: "Enemy",
  friend: "Friend",
  hidden: "Hidden",
  offscreen: "Offscreen",
  target: "Target",
  team: "Team",

};

function get_preview_state(value: string) {

  const __entry = Object.entries(__preview_states).find(([, label]) => label === value);

  return (__entry?.[0] ?? "enemy") as esp_preview_state;

}

function get_preview_settings(settings: universal_esp_settings, preview_state: esp_preview_state) {

  const __settings = { ...settings, enabled: true };

  if (preview_state === "friend") return { ...__settings, enemy_esp: true, ignore_friends: false };
  if (preview_state === "hidden") return { ...__settings, enemy_esp: true, wallcheck: true };
  if (preview_state === "offscreen") return { ...__settings, enemy_esp: true, indicator: true };
  if (preview_state === "target") return {

    ...__settings,
    enemy_esp: true,
    target_highlight: true,
    target_line: true,
    target_part_dot: true,

  };
  if (preview_state === "team") return { ...__settings, team_check: false, team_esp: true };
  return __settings;

}

/**begin universal visuals */
export function __UniversalVisuals({ page = "universal_player_esp", preview_active = true, preview_host_id, store }: {

  page?: universal_visual_page;
  preview_active?: boolean;
  preview_host_id: string;
  store?: settings_store | undefined;

}) {

  const __snapshot                                           = use_settings(store, select_visuals, shallow_equal);
  const settings                                             = __snapshot.esp;
  const radar                                                = __snapshot.radar;
  const crosshair                                            = __snapshot.crosshair;
  const [notice_hidden, set_notice_hidden]                   = useState(false);
  const [preview_host, set_preview_host]                     = useState<HTMLElement | null>(null);
  const [preview_state, set_preview_state]                   = useState<esp_preview_state>("enemy");
  const [crosshair_targeted, set_crosshair_targeted]         = useState(false);
  const __preview_view                                       = useRef<preview_view | null>(null);
  const __preview_settings                                   = useMemo(() => get_preview_settings(settings, preview_state), [preview_state, settings]);
  const __controls_ready                                     = Boolean(store && __snapshot.has_state && !__snapshot.loading);
  const __esp_preview_visible                                = page === "universal_player_esp" || page === "universal_chams" || page === "universal_indicators";
  const __preview_visible                                    = __esp_preview_visible || page === "universal_radar" || page === "universal_crosshair";
  const notice                                               = !notice_hidden && __snapshot.error ? {

    description: __snapshot.error,
    title: __snapshot.has_state ? "Visual settings were not saved" : "Visual settings could not be loaded",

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

  function save_esp(values: Partial<universal_esp_settings>, delayed = false) {

    if (!__controls_ready || !store) return;
    const __patch = { universal: { esp: values } };

    if (delayed) store.queue_slider(__patch);
    else void store.update(__patch);

  }

  function save_radar(values: Partial<vd_radar_settings>, delayed = false) {

    if (!__controls_ready || !store) return;
    const __patch = { universal: { radar: values } };

    if (delayed) store.queue_slider(__patch);
    else void store.update(__patch);

  }

  function save_crosshair(values: Partial<universal_crosshair_settings>, delayed = false) {

    if (!__controls_ready || !store) return;
    const __patch = { universal: { utilities: { crosshair: values } } };

    if (delayed) store.queue_slider(__patch);
    else void store.update(__patch);

  }

  return (

    <>
      <div className="flex min-w-0 flex-col gap-6" data-layout="grouped-rows">
        <AnimatePresence>
          {notice && <__Notice description={notice.description} key={notice.title} on_close={() => set_notice_hidden(true)} title={notice.title} tone="warning" />}
        </AnimatePresence>
        {page === "universal_player_esp" && <__UniversalPlayerEsp save={save_esp} settings={settings} />}
        {page === "universal_chams" && <__UniversalChams save={save_esp} settings={settings} />}
        {page === "universal_indicators" && <__UniversalIndicators save={save_esp} settings={settings} />}
        {page === "universal_radar" && <__UniversalRadar save={save_radar} settings={radar} />}
        {page === "universal_crosshair" && <__UniversalCrosshair save={save_crosshair} settings={crosshair} />}
      </div>
      {preview_host && preview_active && __preview_visible ? createPortal(

        <Suspense fallback={<div className="size-full bg-settings-full" />}>
          {__esp_preview_visible ? <__EspPreview
            controls={<__Select label="ESP preview target state" on_change={(value) => set_preview_state(get_preview_state(value))} options={Object.values(__preview_states)} pill size="sm" value={__preview_states[preview_state]} />}
            preview_state={preview_state}
            settings={__preview_settings}
            view={__preview_view}
          /> : page === "universal_radar" ? <__RadarPreview settings={radar} /> : <__CrosshairPreview
            controls={<__Select label="Crosshair preview state" on_change={(value) => set_crosshair_targeted(value === "Target")} options={["Normal", "Target"]} pill size="sm" value={crosshair_targeted ? "Target" : "Normal"} />}
            settings={crosshair}
            targeted={crosshair_targeted}
          />}
        </Suspense>,
        preview_host,

      ) : null}
    </>

  );

}
