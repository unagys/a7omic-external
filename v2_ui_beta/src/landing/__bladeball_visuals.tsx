import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { AnimatePresence } from "motion/react";
import { useCallback, useEffect, useRef, useState } from "react";

import {
  __SettingsColorPicker as __ColorPicker,
  __SettingsNotice as __Notice,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __SettingRow,
} from "../components/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../lib/__bridge";
import { create_patch_sender } from "../lib/__universal";

export type bladeball_esp_settings = {

  ability_esp: boolean;
  ability_esp_color: string;
  enabled: boolean;
  names: boolean;
  names_color: string;

};

type bladeball_app_state = {

  settings: {

    esp: bladeball_esp_settings;

  };

};

type notice_state = {

  description: string;
  title: string;

};

const __defaults: bladeball_esp_settings = {

  ability_esp: false,
  ability_esp_color: "#FFFFFF",
  enabled: false,
  names: false,
  names_color: "#FFFFFF",

};

function error_text(error: unknown) {

  return error instanceof Error ? error.message : String(error);

}

/**begin blade ball visuals */
export function __BladeBallVisuals() {

  const __mode                   = get_runtime_mode();
  const [settings, set_settings] = useState<bladeball_esp_settings>(__defaults);
  const [notice, set_notice]     = useState<notice_state | null>(null);
  const __settings_ref           = useRef(settings);
  const __revision_ref           = useRef(0);
  const __dirty_ref              = useRef(false);
  const __reload_ref             = useRef<() => Promise<void>>(async () => undefined);
  const __sender_ref             = useRef<ReturnType<typeof create_patch_sender<bladeball_app_state>> | null>(null);

  useEffect(() => {

    __settings_ref.current = settings;

  }, [settings]);

  const load_settings = useCallback(async () => {

    if (__mode === "template") return;

    try {

      const __state = await invoke_backend<bladeball_app_state>("get_app_state");

      if (!__dirty_ref.current) {

        __settings_ref.current = __state.settings.esp;
        set_settings(__state.settings.esp);

      }
      set_notice(null);

    } catch (error) {

      set_notice({

        description: error_text(error),
        title: "Blade Ball visual settings could not be loaded",

      });

    }

  }, [__mode]);

  __reload_ref.current = load_settings;

  if (__sender_ref.current === null) {

    __sender_ref.current = create_patch_sender<bladeball_app_state>(
      (patch) => invoke_backend("update_settings", { patch }),
      {

        on_error: (error, revision) => {

          if (revision !== __revision_ref.current) return;

          __dirty_ref.current = false;
          const __save_notice = {

            description: error_text(error),
            title: "Blade Ball visual settings were not saved",

          };

          void __reload_ref.current().finally(() => set_notice(__save_notice));

        },
        on_success: (state, revision) => {

          if (revision !== __revision_ref.current) return;

          __dirty_ref.current    = false;
          __settings_ref.current = state.settings.esp;
          set_settings(state.settings.esp);
          set_notice(null);

        },

      },
    );

  }

  useEffect(() => {

    void load_settings();
    if (__mode === "template") return;

    let __active                       = true;
    let __poll: number | null          = null;
    const __unlisten: UnlistenFn[]     = [];

    if (__mode === "native") {

      void listen<bladeball_app_state>("app://state", (event) => {

        if (!__active || __dirty_ref.current) return;

        __settings_ref.current = event.payload.settings.esp;
        set_settings(event.payload.settings.esp);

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

  function save(values: Partial<bladeball_esp_settings>) {

    const __revision = ++__revision_ref.current;
    const __next     = { ...__settings_ref.current, ...values };

    __settings_ref.current = __next;
    set_settings(__next);

    if (__mode === "template") return;

    __dirty_ref.current = true;
    __sender_ref.current?.enqueue({ esp: values }, __revision);

  }

  return (

    <div className="flex w-full flex-col gap-6" data-layout="grouped-rows">
      <AnimatePresence>
        {notice && <__Notice description={notice.description} key={notice.title} on_close={() => set_notice(null)} title={notice.title} tone="warning" />}
      </AnimatePresence>

      <__SettingsGroup label="Player ESP">
        <__Card>
          <__SettingRow description="Draw the Blade Ball player overlay above other players" label="Enabled"><__Toggle checked={settings.enabled} label="Blade Ball ESP enabled" on_change={(enabled) => save({ enabled })} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Elements">
        <__Card>
          <__SettingRow description="Show the target account username with its avatar" label="Username"><__Toggle checked={settings.names} label="Blade Ball username" on_change={(names) => save({ names })} /></__SettingRow>
          <__SettingRow description="Show the target's equipped ability and its icon" label="Ability"><__Toggle checked={settings.ability_esp} label="Blade Ball ability" on_change={(ability_esp) => save({ ability_esp })} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Colors">
        <__Card>
          <__SettingRow description="Username pill text color" label="Username Color"><__ColorPicker disabled={!settings.names} label="Blade Ball username color" on_change={(names_color) => save({ names_color })} value={settings.names_color} /></__SettingRow>
          <__SettingRow description="Ability pill text color" label="Ability Color"><__ColorPicker disabled={!settings.ability_esp} label="Blade Ball ability color" on_change={(ability_esp_color) => save({ ability_esp_color })} value={settings.ability_esp_color} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
