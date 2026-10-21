import { AnimatePresence } from "motion/react";

import {
  __settings_notice as __Notice,
  __settings_range_slider as __RangeSlider,
  __settings_select as __Select,
  __settings_slider as __Slider,
  __settings_toggle as __Toggle
} from "../../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../../../components/layout/__settings_frame";
import {
  __ability_trigger_defaults,
  __trigger_defaults,
  type bladeball_ability_trigger_settings,
  type bladeball_patch,
  type bladeball_trigger_settings
} from "../../../../lib/__bladeball";
import type { settings_store } from "../../../../lib/settings/__store";
import type { bound_feature_settings } from "../../../../lib/__universal";
import { __blade_ball_bound_control as __BladeBallBoundControl } from "../__controls";
import { use_bladeball } from "../__use_bladeball";

type trigger_settings = bladeball_ability_trigger_settings | bladeball_trigger_settings;
type trigger_patch    = bladeball_patch<bladeball_ability_trigger_settings> | bladeball_patch<bladeball_trigger_settings>;

function binding(settings: trigger_settings): bound_feature_settings {

  return {
    enabled: settings.enabled,
    keybind: settings.keybind,
    mode: settings.mode,
    notify: settings.notify
  };

}

/**begin blade ball trigger */
export function __blade_ball_trigger({ ability, store }: { ability: boolean; store?: settings_store | undefined }) {

  const { settings, snapshot, notice, hide_notice } = use_bladeball(store);
  const key                                         = ability ? "ability_triggerbot" : "triggerbot";
  const value                                       = ability ? settings?.ability_triggerbot : settings?.triggerbot;
  const config                                      = value ?? (ability ? __ability_trigger_defaults : __trigger_defaults);
  const disabled                                    = snapshot.loading || !store || !value || settings?.assist.binding.enabled === true;
  const label                                       = ability ? "Ability Triggerbot" : "Triggerbot";

  function save(patch: trigger_patch, delayed = false) {

    if (disabled || !store) return;
    const update = { [key]: patch };

    if (delayed) store.queue_slider(update);
    else void store.update(update);

  }

  return (

    <div
      className            = "flex w-full flex-col gap-6"
      data-blade-ball-page = {ability ? "ability-triggerbot" : "triggerbot"}
      data-layout          = "grouped-rows"
    >
      <AnimatePresence>
        {notice && (
          <__Notice
            description = {notice}
            on_close    = {hide_notice}
            title       = {label + " settings unavailable"}
            tone        = "warning"
          />
        )}
      </AnimatePresence>
      <__SettingsGroup label={ability ? "Ability Trigger" : "Ball Trigger"}>
        <__Card>
          <__BladeBallBoundControl binding={binding(config)} disabled={disabled} label={label} on_change={save} />
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Timing">
        <__Card>
          {!ability && (
            <__Row label="Parry Type">
              <__Select
                disabled  = {disabled}
                label     = "Triggerbot parry type"
                on_change = {(parry_type) => save({ parry_type: parry_type === "Mouse" ? "mouse" : "keyboard" })}
                options   = {["Keyboard", "Mouse"]}
                value     = {(config as bladeball_trigger_settings).parry_type === "mouse" ? "Mouse" : "Keyboard"}
              />
            </__Row>
          )}
          <__Row label="Reaction Time">
            <__Slider
              disabled  = {disabled || config.randomized_reaction_time}
              label     = {label + " reaction time"}
              max       = {2000}
              min       = {0}
              on_change = {(reaction_time_ms) => save({ reaction_time_ms }, true)}
              suffix    = " ms"
              value     = {config.reaction_time_ms}
            />
          </__Row>
          <__Row label="Randomized Reaction">
            <__Toggle
              checked   = {config.randomized_reaction_time}
              disabled  = {disabled}
              label     = {label + " randomized reaction"}
              on_change = {(randomized_reaction_time) => save({ randomized_reaction_time })}
            />
          </__Row>
          <__Row label="Reaction Range">
            <__RangeSlider
              disabled = {disabled || !config.randomized_reaction_time}
              label    = {label + " reaction range"}
              max      = {2000}
              min      = {0}
              on_change={([min_reaction_time_ms, max_reaction_time_ms]) =>
                save({ min_reaction_time_ms, max_reaction_time_ms }, true)
              }
              suffix = " ms"
              value  = {[config.min_reaction_time_ms, config.max_reaction_time_ms]}
            />
          </__Row>
          <__Row label="No Click on Spawn">
            <__Toggle
              checked   = {config.no_click_on_spawn}
              disabled  = {disabled}
              label     = {label + " no click on spawn"}
              on_change = {(no_click_on_spawn) => save({ no_click_on_spawn })}
            />
          </__Row>
          {config.no_click_on_spawn && (
            <__Row label="Minimum Speed">
              <__Slider
                disabled  = {disabled}
                label     = {label + " minimum speed"}
                max       = {5000}
                min       = {0}
                on_change = {(minimum_speed) => save({ minimum_speed }, true)}
                step      = {1}
                suffix    = ""
                value     = {config.minimum_speed}
              />
            </__Row>
          )}
          {!ability && (
            <__Row
              description = "Disable Auto Parry on activation and restore only the state owned by Triggerbot"
              label       = "Auto Turn Off Auto Parry"
            >
              <__Toggle
                checked   = {(config as bladeball_trigger_settings).auto_turn_off_auto_parry}
                disabled  = {disabled}
                label     = "Triggerbot Auto Parry ownership"
                on_change = {(auto_turn_off_auto_parry) => save({ auto_turn_off_auto_parry })}
              />
            </__Row>
          )}
          <__Row label="No Double Click">
            <__Toggle checked disabled label="No Double Click is always enforced" on_change={() => undefined} />
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Detection">
        <__Card>
          <__BladeBallBoundControl
            binding   = {config.singularity_detection}
            disabled  = {disabled}
            label     = "Singularity Detection"
            on_change = {(singularity_detection) => save({ singularity_detection })}
          />
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
