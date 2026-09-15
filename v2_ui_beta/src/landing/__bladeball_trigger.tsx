import { AnimatePresence } from "motion/react";

import {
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
import {
  __ability_trigger_defaults,
  __trigger_defaults,
  use_bladeball,
  type bladeball_ability_trigger_settings,
  type bladeball_patch,
  type bladeball_trigger_settings,
} from "../lib/__bladeball";
import type { settings_store } from "../lib/__settings_state";
import type { bound_feature_settings } from "../lib/__universal";
import { __BladeBallBoundControl } from "./__bladeball_controls";

type trigger_settings = bladeball_ability_trigger_settings | bladeball_trigger_settings;
type trigger_patch = bladeball_patch<bladeball_ability_trigger_settings> | bladeball_patch<bladeball_trigger_settings>;

function binding(settings: trigger_settings): bound_feature_settings {

  return {

    enabled: settings.enabled,
    keybind: settings.keybind,
    mode: settings.mode,
    notify: settings.notify,

  };

}

/**begin blade ball trigger */
export function __BladeBallTrigger({ ability, store }: { ability: boolean; store?: settings_store | undefined }) {

  const { settings, snapshot, notice, hide_notice } = use_bladeball(store);
  const key      = ability ? "ability_triggerbot" : "triggerbot";
  const value    = ability ? settings?.ability_triggerbot : settings?.triggerbot;
  const config   = value ?? (ability ? __ability_trigger_defaults : __trigger_defaults);
  const disabled = snapshot.loading || !store || !value;
  const label    = ability ? "Ability Triggerbot" : "Triggerbot";

  function save(patch: trigger_patch, delayed = false) {

    if (disabled || !store) return;
    const update = { [key]: patch };

    if (delayed) store.queue_slider(update);
    else void store.update(update);

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page={ability ? "ability-triggerbot" : "triggerbot"} data-layout="grouped-rows">
      <AnimatePresence>
        {notice && <__Notice description={notice} on_close={hide_notice} title={label + " settings unavailable"} tone="warning" />}
      </AnimatePresence>
      <__SettingsGroup label={ability ? "Ability Trigger" : "Ball Trigger"}>
        <__Card>
          <__BladeBallBoundControl binding={binding(config)} description={ability ? "Send one bounded Q pulse for each accepted selected-ball target edge" : "React once for each accepted selected-ball target edge"} disabled={disabled} label={label} on_change={save} />
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Timing">
        <__Card>
          {!ability && <__Row description="Select the physical input used by Triggerbot" label="Parry Type"><__Select disabled={disabled} label="Triggerbot parry type" on_change={(parry_type) => save({ parry_type: parry_type === "Mouse" ? "mouse" : "keyboard" })} options={["Keyboard", "Mouse"]} value={(config as bladeball_trigger_settings).parry_type === "mouse" ? "Mouse" : "Keyboard"} /></__Row>}
          <__Row description="Fixed delay in whole milliseconds" label="Reaction Time"><__Slider disabled={disabled || config.randomized_reaction_time} label={label + " reaction time"} max={2000} min={0} on_change={(reaction_time_ms) => save({ reaction_time_ms }, true)} suffix=" ms" value={config.reaction_time_ms} /></__Row>
          <__Row description="Choose one delay from the configured range for each accepted trigger" label="Randomized Reaction"><__Toggle checked={config.randomized_reaction_time} disabled={disabled} label={label + " randomized reaction"} on_change={(randomized_reaction_time) => save({ randomized_reaction_time })} /></__Row>
          <__Row description="Lowest delay used by randomized reaction timing" label="Minimum Reaction"><__Slider disabled={disabled || !config.randomized_reaction_time} label={label + " minimum reaction"} max={2000} min={0} on_change={(min_reaction_time_ms) => save({ min_reaction_time_ms }, true)} suffix=" ms" value={config.min_reaction_time_ms} /></__Row>
          <__Row description="Highest delay used by randomized reaction timing" label="Maximum Reaction"><__Slider disabled={disabled || !config.randomized_reaction_time} label={label + " maximum reaction"} max={2000} min={0} on_change={(max_reaction_time_ms) => save({ max_reaction_time_ms }, true)} suffix=" ms" value={config.max_reaction_time_ms} /></__Row>
          <__Row description="Require the ball to pass the configured speed before a trigger is accepted" label="No Click on Spawn"><__Toggle checked={config.no_click_on_spawn} disabled={disabled} label={label + " no click on spawn"} on_change={(no_click_on_spawn) => save({ no_click_on_spawn })} /></__Row>
          <__Row description="Applied only while No Click on Spawn is enabled" label="Minimum Speed"><__Slider disabled={disabled || !config.no_click_on_spawn} label={label + " minimum speed"} max={5000} min={0} on_change={(minimum_speed) => save({ minimum_speed }, true)} step={1} suffix="" value={config.minimum_speed} /></__Row>
          {!ability && <__Row description="Disable Auto Parry on activation and restore only the state owned by Triggerbot" label="Auto Turn Off Auto Parry"><__Toggle checked={(config as bladeball_trigger_settings).auto_turn_off_auto_parry} disabled={disabled} label="Triggerbot Auto Parry ownership" on_change={(auto_turn_off_auto_parry) => save({ auto_turn_off_auto_parry })} /></__Row>}
          <__Row description="Always enforced by the runtime latch: one action per selected ball and target edge" label="No Double Click"><__Toggle checked disabled label="No Double Click is always enforced" on_change={() => undefined} /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Detection">
        <__Card>
          <__BladeBallBoundControl binding={config.singularity_detection} description="Suppress this trigger while the verified singularity gate is active" disabled={disabled} label="Singularity Detection" on_change={(singularity_detection) => save({ singularity_detection })} />
          {!ability && <__Row description="Unavailable: the current reader does not prove the active Dribble bounce state" label="Dribble Detection"><__Toggle checked={false} disabled label="Dribble Detection unavailable" on_change={() => undefined} /></__Row>}
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
