import { AnimatePresence } from "motion/react";
import { useEffect, useState, useSyncExternalStore } from "react";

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
import type { settings_snapshot, settings_store } from "../lib/__settings_state";

export type bladeball_esp_settings = {

  ability_esp: boolean;
  ability_esp_color: string;
  enabled: boolean;

};

const __defaults: bladeball_esp_settings = {

  ability_esp: false,
  ability_esp_color: "#FFFFFF",
  enabled: false,

};

const __empty_snapshot: settings_snapshot = {

  error: null,
  loading: false,
  pending_fields: [],
  revision: 0,
  save_state: "idle",
  state: null,

};

function __subscribe() {

  return () => undefined;

}

function __snapshot() {

  return __empty_snapshot;

}

function read_settings(snapshot: settings_snapshot) {

  const __blade = snapshot.state?.settings.blade_ball as { esp?: bladeball_esp_settings } | undefined;

  return __blade?.esp ?? null;

}

/**begin blade ball visuals */
export function __BladeBallVisuals({ store }: { store?: settings_store | undefined }) {

  const __state    = useSyncExternalStore(store?.subscribe ?? __subscribe, store?.get_snapshot ?? __snapshot, store?.get_snapshot ?? __snapshot);
  const __settings = read_settings(__state);
  const __disabled = __settings === null || __state.loading;
  const settings   = __settings ?? __defaults;
  const __enabled  = settings.enabled && settings.ability_esp;
  const [notice_hidden, set_notice_hidden] = useState(false);

  useEffect(() => {

    set_notice_hidden(false);

  }, [__state.error]);

  function save(values: Partial<bladeball_esp_settings>) {

    if (!store || __disabled) return;
    void store.update({ blade_ball: { esp: values } });

  }

  return (

    <div className="flex w-full flex-col gap-6" data-layout="grouped-rows">
      <AnimatePresence>
        {__state.error && !notice_hidden ? <__Notice description={__state.error} key={__state.error} on_close={() => set_notice_hidden(true)} title="Blade Ball visual settings unavailable" tone="warning" /> : null}
      </AnimatePresence>

      <__SettingsGroup label="Ability ESP">
        <__Card>
          <__SettingRow description="Draw each player's equipped ability and icon" label="Ability ESP"><__Toggle checked={__enabled} disabled={__disabled} label="Blade Ball Ability ESP enabled" on_change={(enabled) => save({ ability_esp: enabled, enabled })} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Colors">
        <__Card>
          <__SettingRow description="Ability pill text color" label="Ability Color"><__ColorPicker disabled={__disabled || !__enabled} label="Blade Ball ability color" on_change={(ability_esp_color) => save({ ability_esp_color })} value={settings.ability_esp_color} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
