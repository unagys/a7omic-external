import { AnimatePresence } from "motion/react";

import { __SettingsNotice as __Notice, __SettingsSelect as __Select, __SettingsSlider as __Slider, __SettingsToggle as __Toggle } from "../components/__settings_controls";
import { __SettingsCard as __Card, __SettingsGroup, __SettingsRow as __Row } from "../components/__settings_frame";
import { __trigger_defaults, use_bladeball, type bladeball_feature_patch, type bladeball_trigger_settings } from "../lib/__bladeball";
import type { settings_store } from "../lib/__settings_state";
import { __BladeBallBoundControl } from "./__bladeball_controls";

/**begin blade ball trigger */
export function __BladeBallTrigger({ ability, store }: { ability: boolean; store?: settings_store | undefined }) {

  const { settings, snapshot, notice, hide_notice } = use_bladeball(store);
  const key      = ability ? "ability_triggerbot" : "triggerbot";
  const config   = settings?.[key] ?? __trigger_defaults;
  const disabled = snapshot.loading || !store || !settings?.[key];
  const label    = ability ? "Ability Triggerbot" : "Triggerbot";

  function save(patch: bladeball_feature_patch<bladeball_trigger_settings>) {

    if (disabled || !store) return;
    void store.update({ blade_ball: { [key]: patch } });

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page={ability ? "ability-triggerbot" : "triggerbot"} data-layout="grouped-rows">
      <AnimatePresence>
        {notice && <__Notice description={notice} on_close={hide_notice} title={`${label} settings unavailable`} tone="warning" />}
      </AnimatePresence>
      <__SettingsGroup label={ability ? "Ability Trigger" : "Ball Trigger"}>
        <__Card>
          <__BladeBallBoundControl binding={config.binding} description={ability ? "Send a Q pulse using the recovered independent trigger latch" : "React once per selected local-target real ball using the configured delay"} disabled={disabled} label={label} on_change={(binding) => save({ binding })} />
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Timing">
        <__Card>
          {!ability && <__Row description="Select F or a left mouse pulse" label="Parry Type"><__Select disabled={disabled} label="Triggerbot parry type" on_change={(value) => save({ parry_type: value === "Mouse" ? "mouse" : "keyboard" })} options={["Keyboard", "Mouse"]} value={config.parry_type === "mouse" ? "Mouse" : "Keyboard"} /></__Row>}
          <__Row description="Fixed delay in whole milliseconds" label="Reaction Time"><__Slider disabled={disabled || config.randomized_reaction} label={ability ? "Ability reaction time" : "Reaction time"} max={1000} min={0} on_change={(reaction_ms) => save({ reaction_ms })} suffix=" ms" value={config.reaction_ms} /></__Row>
          <__Row description="Use the recovered floating-point random range, then truncate milliseconds" label="Randomized Reaction"><__Toggle checked={config.randomized_reaction} disabled={disabled} label={ability ? "Ability randomized reaction enabled" : "Randomized reaction enabled"} on_change={(randomized_reaction) => save({ randomized_reaction })} /></__Row>
          <__Row description="Either endpoint may be entered first" label="Minimum Reaction"><__Slider disabled={disabled || !config.randomized_reaction} label={ability ? "Minimum ability reaction" : "Minimum reaction"} max={1000} min={0} on_change={(min_reaction_ms) => save({ min_reaction_ms })} suffix=" ms" value={config.min_reaction_ms} /></__Row>
          <__Row description="Reversed endpoints are ordered by the source formula" label="Maximum Reaction"><__Slider disabled={disabled || !config.randomized_reaction} label={ability ? "Maximum ability reaction" : "Maximum reaction"} max={1000} min={0} on_change={(max_reaction_ms) => save({ max_reaction_ms })} suffix=" ms" value={config.max_reaction_ms} /></__Row>
          <__Row description="Gate on minimum ball speed. This is not a spawn-age timer" label="No Click on Spawn"><__Toggle checked={config.no_click_on_spawn} disabled={disabled} label={ability ? "Ability no click on spawn enabled" : "No click on spawn enabled"} on_change={(no_click_on_spawn) => save({ no_click_on_spawn })} /></__Row>
          <__Row description="Used only when No Click on Spawn is enabled" label="Minimum Speed"><__Slider disabled={disabled || !config.no_click_on_spawn} label={ability ? "Minimum ability speed" : "Minimum speed"} max={100} min={0} on_change={(minimum_speed) => save({ minimum_speed })} step={0.1} suffix="" value={config.minimum_speed} /></__Row>
          <__Row description="Disable Auto Parry on activation and restore only the change owned by this trigger" label="Auto Turn Off Auto Parry"><__Toggle checked={config.auto_turn_off_autoparry} disabled={disabled} label={ability ? "Ability auto turn off Auto Parry enabled" : "Auto turn off Auto Parry enabled"} on_change={(auto_turn_off_autoparry) => save({ auto_turn_off_autoparry })} /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Detection">
        <__Card>
          <__Row description="This one source setting gates both Triggerbot and Ability Triggerbot" label="Singularity Detection"><__Toggle checked={settings?.trigger_singularity_check ?? true} disabled={disabled} label="Singularity Detection enabled" on_change={(trigger_singularity_check) => { if (store && !disabled) void store.update({ blade_ball: { trigger_singularity_check } }); }} /></__Row>
          <__Row description="Unavailable: no gameplay consumer was recovered from the reference binary" label="Dribble Detection"><__Toggle checked={false} disabled label="Dribble Detection enabled" on_change={() => undefined} /></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
