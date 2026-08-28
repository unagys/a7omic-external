import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { AnimatePresence } from "motion/react";
import { useCallback, useEffect, useRef, useState } from "react";

import {
  __SettingsButton as __ActionButton,
  __SettingsColorPicker as __ColorPicker,
  __SettingsNotice as __Notice,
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

type notice_state = {

  description: string;
  title: string;

};

function error_text(error: unknown) {

  return error instanceof Error ? error.message : String(error);

}

/**begin universal visuals */
export function __UniversalVisuals() {

  const __mode                                  = get_runtime_mode();
  const [settings, set_settings]                = useState<universal_esp_settings>(__universal_defaults.esp);
  const [notice, set_notice]                    = useState<notice_state | null>(null);
  const __settings_ref                          = useRef(settings);
  const __revision_ref                          = useRef(0);
  const __dirty_ref                             = useRef(false);
  const __slider_patch_ref                      = useRef<universal_patch>({});
  const __slider_timer_ref                      = useRef<number | null>(null);
  const __reload_ref                            = useRef<() => Promise<void>>(async () => undefined);
  const __sender_ref                            = useRef<ReturnType<typeof create_patch_sender<universal_app_state>> | null>(null);

  useEffect(() => {

    __settings_ref.current = settings;

  }, [settings]);

  const load_settings = useCallback(async () => {

    if (__mode === "template") return;

    try {

      const __state = await invoke_backend<universal_app_state>("get_app_state");

      if (!__dirty_ref.current) {

        __settings_ref.current = __state.settings.universal.esp;
        set_settings(__state.settings.universal.esp);

      }
      set_notice(null);

    } catch (error) {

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

          if (revision !== __revision_ref.current || __slider_timer_ref.current !== null) return;

          __dirty_ref.current = false;
          const __save_notice = {

            description: error_text(error),
            title: "Visual settings were not saved",

          };

          void __reload_ref.current().finally(() => set_notice(__save_notice));

        },
        on_success: (state, revision) => {

          if (revision !== __revision_ref.current || __slider_timer_ref.current !== null) return;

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

    if (__slider_timer_ref.current !== null) window.clearTimeout(__slider_timer_ref.current);

  }, []);

  function save(values: Partial<universal_esp_settings>, delayed = false) {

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

  function open_preview() {

    const __url = new URL(__mode === "native" ? "http://localhost:1111/app" : "/app", __mode === "native" ? undefined : window.location.origin);

    __url.searchParams.set("view", "esp-preview");
    window.open(__url, "fatomic-esp-preview", "noopener,noreferrer");

  }

  return (

    <div className="flex w-full flex-col gap-6" data-layout="grouped-rows">
      <AnimatePresence>
        {notice && <__Notice description={notice.description} key={notice.title} on_close={() => set_notice(null)} title={notice.title} tone="warning" />}
      </AnimatePresence>

      <__SettingsGroup label="Player ESP">
        <__Card>
          <__SettingRow description="Open the complete Three.js wall and overlay test scene" label="Preview Lab"><__ActionButton label="Open preview" on_click={open_preview} /></__SettingRow>
          <__SettingRow description="Draw the shared player overlay" label="Enabled"><__Toggle checked={settings.enabled} label="ESP enabled" on_change={(enabled) => save({ enabled })} /></__SettingRow>
          <__SettingRow description="Reject players on the local team" label="Team Check"><__Toggle checked={settings.team_check} label="ESP team check" on_change={(team_check) => save({ team_check })} /></__SettingRow>
          <__SettingRow description="Glow only when a player is behind a wall" label="Wall Check"><__Toggle checked={settings.wallcheck} label="ESP wall check" on_change={(wallcheck) => save({ wallcheck })} /></__SettingRow>
          <__SettingRow description="Include externally observed bot characters" label="Bots"><__Toggle checked={settings.render_bots} label="ESP render bots" on_change={(render_bots) => save({ render_bots })} /></__SettingRow>
          <__SettingRow description="Hide player visuals past this range" label="Max Distance"><__Slider label="ESP maximum distance" max={10000} min={1} on_change={(max_distance) => save({ max_distance }, true)} step={25} suffix=" studs" value={settings.max_distance} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Elements">
        <__Card>
          <__SettingRow description="Draw a screen-space player box" label="Box"><__Toggle checked={settings.box_enabled} label="Player box" on_change={(box_enabled) => save({ box_enabled })} /></__SettingRow>
          <__SettingRow description="Draw the account username" label="Username"><__Toggle checked={settings.name} label="Player username" on_change={(name) => save({ name })} /></__SettingRow>
          <__SettingRow description="Draw the in-game display name" label="Display Name"><__Toggle checked={settings.display_name} label="Player display name" on_change={(display_name) => save({ display_name })} /></__SettingRow>
          <__SettingRow description="Draw the health bar" label="Health"><__Toggle checked={settings.health_bar} label="Player health" on_change={(health_bar) => save({ health_bar })} /></__SettingRow>
          <__SettingRow description="Draw the numeric health value" label="Health Value"><__Toggle checked={settings.health_text} label="Player health value" on_change={(health_text) => save({ health_text })} /></__SettingRow>
          <__SettingRow description="Draw the player distance" label="Distance"><__Toggle checked={settings.distance} label="Player distance" on_change={(distance) => save({ distance })} /></__SettingRow>
          <__SettingRow description="Draw the equipped tool name" label="Weapon"><__Toggle checked={settings.weapons} label="Player weapon" on_change={(weapons) => save({ weapons })} /></__SettingRow>
          <__SettingRow description="Draw the projected R6 or R15 rig" label="Skeleton"><__Toggle checked={settings.skeleton} label="Player skeleton" on_change={(skeleton) => save({ skeleton })} /></__SettingRow>
          <__SettingRow description="Draw a line from the bottom of the screen" label="Line"><__Toggle checked={settings.tracers} label="Player line" on_change={(tracers) => save({ tracers })} /></__SettingRow>
          <__SettingRow description="Point toward players outside the viewport" label="Offscreen"><__Toggle checked={settings.indicator} label="Player offscreen indicator" on_change={(indicator) => save({ indicator })} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Colors">
        <__Card>
          <__SettingRow description="Box, skeleton, and line color" label="ESP Color"><__ColorPicker label="ESP color" on_change={(visible_color) => save({ visible_color })} value={settings.visible_color} /></__SettingRow>
          <__SettingRow description="Username, health, distance, and weapon text color" label="Text Color"><__ColorPicker label="ESP text color" on_change={(text_color) => save({ text_color })} value={settings.text_color} /></__SettingRow>
          <__SettingRow description="Silhouette glow shown only behind walls" label="Wall Glow"><__ColorPicker disabled={!settings.wallcheck} label="ESP wall glow color" on_change={(not_visible_color) => save({ not_visible_color })} value={settings.not_visible_color} /></__SettingRow>
          <__SettingRow description="Health bar color" label="Health Color"><__ColorPicker disabled={!settings.health_bar} label="Player health color" on_change={(health_bar_color) => save({ health_bar_color })} value={settings.health_bar_color} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
