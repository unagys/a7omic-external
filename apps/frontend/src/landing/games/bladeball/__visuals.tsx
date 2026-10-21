import { AnimatePresence } from "motion/react";

import {
  __settings_color_picker as __ColorPicker,
  __settings_notice as __Notice,
  __settings_select as __Select,
  __settings_toggle as __Toggle
} from "../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../../components/layout/__settings_frame";
import { __esp_defaults, type bladeball_esp_settings, type bladeball_patch } from "../../../lib/__bladeball";
import type { settings_store } from "../../../lib/settings/__store";
import type { bound_feature_settings } from "../../../lib/__universal";
import { __blade_ball_bound_control as __BladeBallBoundControl } from "./__controls";
import { use_bladeball } from "./__use_bladeball";

function ability_binding(settings: bladeball_esp_settings): bound_feature_settings {

  return {
    enabled: settings.ability_esp,
    keybind: settings.ability_esp_keybind,
    mode: settings.ability_esp_mode,
    notify: settings.ability_esp_notify
  };

}

function ability_patch(patch: Partial<bound_feature_settings>): bladeball_patch<bladeball_esp_settings> {

  return {
    ...(patch.enabled === undefined ? {} : { ability_esp: patch.enabled }),
    ...(patch.enabled ? { enabled: true } : {}),
    ...(patch.keybind === undefined ? {} : { ability_esp_keybind: patch.keybind }),
    ...(patch.mode === undefined ? {} : { ability_esp_mode: patch.mode }),
    ...(patch.notify === undefined ? {} : { ability_esp_notify: patch.notify })
  };

}

/**begin blade ball visuals */
export function __blade_ball_visuals({ store }: { store?: settings_store | undefined }) {

  const { settings: blade, snapshot, notice, hide_notice } = use_bladeball(store);
  const settings                                           = blade?.esp ?? __esp_defaults;
  const disabled                                           = snapshot.loading || !store || !blade?.esp;

  function save(patch: bladeball_patch<bladeball_esp_settings>, delayed = false) {

    if (disabled || !store) return;

    const update = { esp: patch };

    if (delayed) store.queue_slider(update);
    else void store.update(update);

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="ability-esp" data-layout="grouped-rows">
      <AnimatePresence>
        {notice && (
          <__Notice
            description = {notice}
            on_close    = {hide_notice}
            title       = "Blade Ball visual settings unavailable"
            tone        = "warning"
          />
        )}
      </AnimatePresence>
      <__SettingsGroup label="ESP">
        <__Card>
          <__Row label="Player ESP">
            <__Toggle
              checked   = {settings.enabled}
              disabled  = {disabled}
              label     = "Blade Ball Player ESP enabled"
              on_change = {(enabled) => save({ enabled })}
            />
          </__Row>
          <__Row label="Player Names">
            <__Toggle
              checked   = {settings.names}
              disabled  = {disabled}
              label     = "Blade Ball player names enabled"
              on_change = {(names) => save({ names, ...(names ? { enabled: true } : {}) })}
            />
          </__Row>
          <__BladeBallBoundControl
            binding     = {ability_binding(settings)}
            description = "Draw each tracked player's equipped ability and recovered icon"
            disabled    = {disabled}
            label       = "Ability ESP"
            on_change   = {(patch) => save(ability_patch(patch))}
          />
          <__Row label="Distance">
            <__Toggle
              checked   = {settings.distance}
              disabled  = {disabled}
              label     = "Blade Ball distance enabled"
              on_change = {(distance) => save({ distance, ...(distance ? { enabled: true } : {}) })}
            />
          </__Row>
          <__Row label="Layout">
            <__Select
              disabled  = {disabled}
              label     = "Blade Ball ESP layout"
              on_change = {(layout) => save({ layout: layout === "External 2" ? "external_2" : "combined" })}
              options   = {["Combined", "External 2"]}
              value     = {settings.layout === "external_2" ? "External 2" : "Combined"}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Colors">
        <__Card>
          <__Row label="Name Color">
            <__ColorPicker
              disabled  = {disabled || !settings.names}
              label     = "Blade Ball name color"
              on_change = {(names_color) => save({ names_color }, true)}
              value     = {settings.names_color}
            />
          </__Row>
          <__Row label="Ability Color">
            <__ColorPicker
              disabled  = {disabled || !settings.ability_esp}
              label     = "Blade Ball ability color"
              on_change = {(ability_esp_color) => save({ ability_esp_color }, true)}
              value     = {settings.ability_esp_color}
            />
          </__Row>
          <__Row label="Distance Color">
            <__ColorPicker
              disabled  = {disabled || !settings.distance}
              label     = "Blade Ball distance color"
              on_change = {(distance_color) => save({ distance_color }, true)}
              value     = {settings.distance_color}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
