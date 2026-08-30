import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { AnimatePresence } from "motion/react";
import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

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
import { get_runtime_mode, invoke_backend } from "../lib/__bridge";
import {
  __universal_defaults,
  create_patch_sender,
  merge_patch,
  type universal_app_state,
  type universal_esp_settings,
  type universal_patch,
} from "../lib/__universal";

const __UniversalPreview = lazy(() => import("./__esp_preview").then((module) => ({ default: module.__UniversalPreview })));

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

type notice_state = {

  description: string;
  title: string;

};

function error_text(error: unknown) {

  return error instanceof Error ? error.message : String(error);

}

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
export function __UniversalVisuals({ preview_host_id }: { preview_host_id: string }) {

  const __mode                                  = get_runtime_mode();
  const [settings, set_settings]                = useState<universal_esp_settings>(__universal_defaults.esp);
  const [notice, set_notice]                    = useState<notice_state | null>(null);
  const [settings_ready, set_settings_ready]    = useState(__mode === "template");
  const [preview_host, set_preview_host]        = useState<HTMLElement | null>(null);
  const __settings_ref                          = useRef(settings);
  const __revision_ref                          = useRef(0);
  const __dirty_ref                             = useRef(false);
  const __slider_patch_ref                      = useRef<universal_patch>({});
  const __slider_timer_ref                      = useRef<number | null>(null);
  const __active_ref                            = useRef(true);
  const __reload_ref                            = useRef<() => Promise<void>>(async () => undefined);
  const __sender_ref                            = useRef<ReturnType<typeof create_patch_sender<universal_app_state>> | null>(null);

  useEffect(() => {

    __settings_ref.current = settings;

  }, [settings]);

  useEffect(() => {

    set_preview_host(document.getElementById(preview_host_id));

  }, [preview_host_id]);

  const load_settings = useCallback(async () => {

    if (__mode === "template") return;

    try {

      const __state = await invoke_backend<universal_app_state>("get_app_state");

      if (!__dirty_ref.current) {

        __settings_ref.current = __state.settings.universal.esp;
        set_settings(__state.settings.universal.esp);

      }
      set_settings_ready(true);
      set_notice(null);

    } catch (error) {

      if (__slider_timer_ref.current !== null) window.clearTimeout(__slider_timer_ref.current);
      __dirty_ref.current        = false;
      __slider_patch_ref.current = {};
      __slider_timer_ref.current = null;
      set_settings_ready(false);
      set_notice({

        description: error_text(error),
        title: "Visual settings could not be loaded",

      });

    }

  }, [__mode]);

  __reload_ref.current = load_settings;

  if (__sender_ref.current === null) {

    __sender_ref.current = create_patch_sender<universal_app_state>(
      (patch) => invoke_backend("update_settings", { patch }),
      {

        on_error: (error, revision) => {

          if (!__active_ref.current || revision !== __revision_ref.current || __slider_timer_ref.current !== null) return;

          __dirty_ref.current = false;
          const __save_notice = {

            description: error_text(error),
            title: "Visual settings were not saved",

          };

          void __reload_ref.current().finally(() => set_notice(__save_notice));

        },
        on_success: (state, revision) => {

          if (!__active_ref.current || revision !== __revision_ref.current || __slider_timer_ref.current !== null) return;

          __dirty_ref.current    = false;
          __settings_ref.current = state.settings.universal.esp;
          set_settings(state.settings.universal.esp);
          set_notice(null);

        },

      },
    );

  }

  useEffect(() => {

    void load_settings();
    if (__mode === "template") return;

    let __active = true;
    let __poll: number | null = null;
    const __unlisten: UnlistenFn[] = [];

    if (__mode === "native") {

      void listen<universal_app_state>("app://state", (event) => {

        if (!__active || __dirty_ref.current) return;

        __settings_ref.current = event.payload.settings.universal.esp;
        set_settings(event.payload.settings.universal.esp);
        set_settings_ready(true);

      }).then((unlisten) => __unlisten.push(unlisten));

    } else {

      __poll = window.setInterval(() => void load_settings(), 750);

    }

    return () => {

      __active = false;
      if (__poll !== null) window.clearInterval(__poll);
      for (const unlisten of __unlisten) unlisten();

    };

  }, [__mode, load_settings]);

  useEffect(() => () => {

    if (__slider_timer_ref.current !== null) {

      window.clearTimeout(__slider_timer_ref.current);
      __slider_timer_ref.current = null;
      __sender_ref.current?.enqueue(__slider_patch_ref.current, __revision_ref.current);
      __slider_patch_ref.current = {};

    }
    __active_ref.current = false;

  }, []);

  const __controls_ready = __mode === "template" || settings_ready;

  function save(values: Partial<universal_esp_settings>, delayed = false) {

    if (!__controls_ready) return;

    const __revision = ++__revision_ref.current;
    const __next     = { ...__settings_ref.current, ...values };

    __settings_ref.current = __next;
    set_settings(__next);

    if (__mode === "template") return;

    __dirty_ref.current = true;

    const __patch = { universal: { esp: values } };

    if (!delayed) {

      if (__slider_timer_ref.current !== null) {

        window.clearTimeout(__slider_timer_ref.current);
        __slider_timer_ref.current = null;
        const __combined           = merge_patch(__slider_patch_ref.current, __patch);

        __slider_patch_ref.current = {};
        __sender_ref.current?.enqueue(__combined, __revision);
        return;

      }

      __sender_ref.current?.enqueue(__patch, __revision);
      return;

    }

    __slider_patch_ref.current = merge_patch(__slider_patch_ref.current, __patch);
    if (__slider_timer_ref.current !== null) window.clearTimeout(__slider_timer_ref.current);
    __slider_timer_ref.current = window.setTimeout(() => {

      __sender_ref.current?.enqueue(__slider_patch_ref.current, __revision_ref.current);
      __slider_patch_ref.current = {};
      __slider_timer_ref.current = null;

    }, 120);

  }

  return (

    <>
      <div className="flex min-w-0 flex-col gap-6" data-layout="grouped-rows">
        <AnimatePresence>
          {notice && <__Notice description={notice.description} key={notice.title} on_close={() => set_notice(null)} title={notice.title} tone="warning" />}
        </AnimatePresence>
        <fieldset aria-label="Universal visual controls" className="contents" disabled={!__controls_ready}>
        <__SettingsGroup label="General">
          <__Card>
            <__SettingRow description="Show the player overlay in Roblox." label="Enabled"><__Toggle checked={settings.enabled} label="ESP enabled" on_change={(enabled) => save({ enabled })} /></__SettingRow>
            <__SettingRow label="Team Check"><__Toggle checked={settings.team_check} label="ESP team check" on_change={(team_check) => save({ team_check })} /></__SettingRow>
            <__SettingRow description="Keep the avatar visible behind walls." label="Wall Check"><__Toggle checked={settings.wallcheck} label="ESP wall check" on_change={(wallcheck) => save({ wallcheck })} /></__SettingRow>
            <__SettingRow label="Max Distance"><__Slider label="ESP maximum distance" max={10000} min={1} on_change={(max_distance) => save({ max_distance }, true)} step={25} suffix=" studs" value={settings.max_distance} /></__SettingRow>
          </__Card>
        </__SettingsGroup>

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
          </__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Advanced Player ESP">
          <__Card>
            <__SettingRow description="Draw the tracked avatar rig." label="Skeleton"><__Toggle checked={settings.skeleton} label="Player skeleton" on_change={(skeleton) => save({ skeleton })} /></__SettingRow>
            <__SettingRow description="Draw a line from the screen edge to each player." label="Tracers"><__Toggle checked={settings.tracers} label="Player tracers" on_change={(tracers) => save({ tracers })} /></__SettingRow>
            <__SettingRow description="Point toward players outside the viewport." label="Off-screen Indicator"><__Toggle checked={settings.indicator} label="Player offscreen indicator" on_change={(indicator) => save({ indicator })} /></__SettingRow>
            <__SettingRow description="Include detected bot characters." label="Render Bots"><__Toggle checked={settings.render_bots} label="ESP render bots" on_change={(render_bots) => save({ render_bots })} /></__SettingRow>
          </__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Appearance">
          <__Card>
            <__SettingRow label="ESP Color"><__ColorPicker label="ESP color" on_change={(visible_color) => save({ visible_color })} value={settings.visible_color} /></__SettingRow>
            <__SettingRow label="Text Color"><__ColorPicker label="ESP text color" on_change={(text_color) => save({ text_color })} value={settings.text_color} /></__SettingRow>
            <__SettingRow description="Used when Wall Check is enabled." label="Wall Glow"><__ColorPicker disabled={!settings.wallcheck} label="ESP wall glow color" on_change={(not_visible_color) => save({ not_visible_color })} value={settings.not_visible_color} /></__SettingRow>
            <__SettingRow label="Health Color"><__ColorPicker disabled={!settings.health_bar} label="Player health color" on_change={(health_bar_color) => save({ health_bar_color })} value={settings.health_bar_color} /></__SettingRow>
          </__Card>
        </__SettingsGroup>
        </fieldset>
      </div>
      {preview_host ? createPortal(

        <Suspense fallback={<div className="size-full bg-settings-full" />}>
          <__UniversalPreview settings={settings} />
        </Suspense>,
        preview_host,

      ) : null}
    </>

  );

}
