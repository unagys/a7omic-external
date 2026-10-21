import { AnimatePresence } from "motion/react";
import { lazy, Suspense, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";

import type { esp_preview_state, preview_view } from "../../../previews/__esp_preview";

import {
  __settings_notice as __Notice,
  __settings_select as __Select
} from "../../../../components/controls/settings/__controls";
import type { settings_snapshot, settings_store } from "../../../../lib/settings/__store";
import { shallow_equal, use_settings } from "../../../../lib/settings/__use_settings";
import {
  __universal_defaults,
  type universal_crosshair_settings,
  type universal_esp_settings
} from "../../../../lib/__universal";
import type { vd_radar_settings } from "../../../../lib/__vd_radar";
import { __universal_chams as UniversalChams } from "./__chams";
import { __universal_avatar as UniversalAvatar } from "./__avatar";
import { __universal_crosshair as UniversalCrosshair } from "./__crosshair";
import { __universal_indicators as UniversalIndicators } from "./__indicators";
import { __universal_player_esp as UniversalPlayerEsp } from "./__player_esp";
import { __universal_radar as UniversalRadar } from "./__radar";

const __EspPreview       = lazy(() =>
  import("../../../previews/__esp_preview").then((module) => ({ default: module.__esp_preview }))
);
const __RadarPreview     = lazy(() =>
  import("./previews/__radar_preview").then((module) => ({ default: module.__universal_radar_preview }))
);
const __CrosshairPreview = lazy(() =>
  import("./previews/__crosshair_preview").then((module) => ({ default: module.__universal_crosshair_preview }))
);

export type universal_visual_page =
  | "universal_avatar"
  | "universal_chams"
  | "universal_crosshair"
  | "universal_indicators"
  | "universal_player_esp"
  | "universal_radar";

function select_visuals(snapshot: settings_snapshot, page: universal_visual_page) {

  return {
    avatar_visuals:
      page === "universal_avatar"
        ? (snapshot.state?.settings.universal.avatar_visuals ?? __universal_defaults.avatar_visuals)
        : __universal_defaults.avatar_visuals,
    avatar_state: page === "universal_avatar" ? snapshot.state?.avatar_visuals_state : undefined,
    attached:
      page === "universal_avatar" &&
      snapshot.state?.connection === "attached" &&
      snapshot.state?.profile_status === "active",
    crosshair: snapshot.state?.settings.universal.utilities.crosshair ?? __universal_defaults.utilities.crosshair,
    error: snapshot.error,
    esp: snapshot.state?.settings.universal.esp ?? __universal_defaults.esp,
    has_state: Boolean(snapshot.state),
    loading: snapshot.loading,
    radar: snapshot.state?.settings.universal.radar ?? __universal_defaults.radar,
    save_state: snapshot.save_state
  };

}

const __preview_states: Record<esp_preview_state, string> = {

  enemy: "Enemy",
  friend: "Friend",
  hidden: "Hidden",
  offscreen: "Offscreen",
  target: "Target",
  team: "Team"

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
  if (preview_state === "target")
    return {
      ...__settings,
      enemy_esp: true,
      target_highlight: true,
      target_line: true,
      target_part_dot: true
    };
  if (preview_state === "team") return { ...__settings, team_check: false, team_esp: true };
  return __settings;

}

/**begin universal visuals */
export function __universal_visuals({
  page = "universal_player_esp",
  preview_active = true,
  preview_host_id,
  store
}: {
  page?: universal_visual_page;
  preview_active?: boolean;
  preview_host_id: string;
  store?: settings_store | undefined;
}) {

  const __selector                                   = useMemo(() => (snapshot: settings_snapshot) => select_visuals(snapshot, page), [page]);
  const __snapshot                                   = use_settings(store, __selector, shallow_equal);
  const settings                                     = __snapshot.esp;
  const radar                                        = __snapshot.radar;
  const crosshair                                    = __snapshot.crosshair;
  const [notice_hidden, set_notice_hidden]           = useState(false);
  const [preview_host, set_preview_host]             = useState<HTMLElement | null>(null);
  const [preview_state, set_preview_state]           = useState<esp_preview_state>("enemy");
  const [crosshair_targeted, set_crosshair_targeted] = useState(false);
  const __preview_view                               = useRef<preview_view | null>(null);
  const __preview_settings                           = useMemo(() => get_preview_settings(settings, preview_state), [preview_state, settings]);
  const __controls_ready                             = Boolean(store && __snapshot.has_state && !__snapshot.loading);
  const __esp_preview_visible                        =
    page === "universal_player_esp" || page === "universal_chams" || page === "universal_indicators";
  const __preview_visible                            = __esp_preview_visible || page === "universal_radar" || page === "universal_crosshair";
  const notice                                       =
    !notice_hidden && __snapshot.error
      ? {
          description: __snapshot.error,
          title: __snapshot.has_state ? "Visual settings were not saved" : "Visual settings could not be loaded"
        }
      : null;

  useEffect(() => {

    set_notice_hidden(false);

  }, [__snapshot.error, __snapshot.save_state]);

  useEffect(() => {

    set_preview_host(document.getElementById(preview_host_id));

  }, [preview_host_id]);

  useEffect(
    () => () => {

      void store?.flush_slider();

    },
    [store]
  );

  function save_esp(values: Partial<universal_esp_settings>, delayed = false) {

    if (!__controls_ready || !store) return;
    const __patch = { universal: { esp: values } };

    if (delayed) store.queue_slider(__patch);
    else void store.update(__patch);

  }

  function save_avatar(headless: boolean) {

    if (!__controls_ready || !store) return;
    void store.update({ universal: { avatar_visuals: { headless } } });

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
          {notice && (
            <__Notice
              description = {notice.description}
              key         = {notice.title}
              on_close    = {() => set_notice_hidden(true)}
              title       = {notice.title}
              tone        = "warning"
            />
          )}
        </AnimatePresence>
        {page === "universal_player_esp" && <UniversalPlayerEsp save={save_esp} settings={settings} />}
        {page === "universal_chams" && <UniversalChams save={save_esp} settings={settings} />}
        {page === "universal_avatar" && (
          <UniversalAvatar
            attached  = {__snapshot.attached}
            disabled  = {!__controls_ready}
            headless  = {__snapshot.avatar_visuals.headless}
            on_change = {save_avatar}
            state     = {__snapshot.avatar_state}
          />
        )}
        {page === "universal_indicators" && <UniversalIndicators save={save_esp} settings={settings} />}
        {page === "universal_radar" && <UniversalRadar save={save_radar} settings={radar} />}
        {page === "universal_crosshair" && <UniversalCrosshair save={save_crosshair} settings={crosshair} />}
      </div>
      {preview_host && preview_active && __preview_visible
        ? createPortal(
            <Suspense fallback={<div className="size-full bg-settings-full" />}>
              {__esp_preview_visible ? (
                <__EspPreview
                  controls={
                    <__Select
                      label     = "ESP preview target state"
                      on_change = {(value) => set_preview_state(get_preview_state(value))}
                      options   = {Object.values(__preview_states)}
                      pill
                      size  = "sm"
                      value = {__preview_states[preview_state]}
                    />
                  }
                  preview_state = {preview_state}
                  settings      = {__preview_settings}
                  view          = {__preview_view}
                />
              ) : page === "universal_radar" ? (
                <__RadarPreview settings={radar} />
              ) : (
                <__CrosshairPreview
                  controls={
                    <__Select
                      label     = "Crosshair preview state"
                      on_change = {(value) => set_crosshair_targeted(value === "Target")}
                      options   = {["Normal", "Target"]}
                      pill
                      size  = "sm"
                      value = {crosshair_targeted ? "Target" : "Normal"}
                    />
                  }
                  settings = {crosshair}
                  targeted = {crosshair_targeted}
                />
              )}
            </Suspense>,
            preview_host
          )
        : null}
    </>

  );

}
