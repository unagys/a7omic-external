import { AnimatePresence } from "motion/react";

import { __SettingsNotice as __Notice, __SettingsSelect as __Select, __SettingsSlider as __Slider, __SettingsToggle as __Toggle } from "../components/__settings_controls";
import { __SettingsCard as __Card, __SettingsGroup, __SettingsRow as __Row } from "../components/__settings_frame";
import { __auto_spam_defaults, __manual_spam_defaults, use_bladeball, type bladeball_auto_spam_settings, type bladeball_feature_patch, type bladeball_manual_spam_settings } from "../lib/__bladeball";
import type { settings_store } from "../lib/__settings_state";
import { __BladeBallBoundControl } from "./__bladeball_controls";

/**begin blade ball spam */
export function __BladeBallSpam({ manual, store }: { manual: boolean; store?: settings_store | undefined }) {

  const { settings, snapshot, notice, hide_notice } = use_bladeball(store);
  const auto_config   = settings?.auto_spam ?? __auto_spam_defaults;
  const manual_config = settings?.manual_spam ?? __manual_spam_defaults;
  const config        = manual ? manual_config : auto_config;
  const disabled      = snapshot.loading || !store || !(manual ? settings?.manual_spam : settings?.auto_spam);
  const label         = manual ? "Manual Spam" : "Auto Spam";

  function save(patch: bladeball_feature_patch<bladeball_auto_spam_settings> | bladeball_feature_patch<bladeball_manual_spam_settings>) {

    if (disabled || !store) return;
    void store.update({ blade_ball: { [manual ? "manual_spam" : "auto_spam"]: patch } });

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page={manual ? "manual-spam" : "auto-spam"} data-layout="grouped-rows">
      <AnimatePresence>
        {notice && <__Notice description={notice} on_close={hide_notice} title={`${label} settings unavailable`} tone="warning" />}
      </AnimatePresence>
      <__SettingsGroup label={label}>
        <__Card>
          <__BladeBallBoundControl binding={config.binding} description={manual ? "Repeat F or left mouse at the configured rate while activation is active" : "Use the recovered ball, nearest Alive player, and shared target counter gates"} disabled={disabled} label={label} on_change={(binding) => save({ binding })} />
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Spam Settings">
        <__Card>
          <__Row description="Each input is a complete down/up pulse" label="Parry Type"><__Select disabled={disabled} label={`${label} parry type`} on_change={(value) => save({ parry_type: value === "Mouse" ? "mouse" : "keyboard" })} options={["Keyboard", "Mouse"]} value={config.parry_type === "mouse" ? "Mouse" : "Keyboard"} /></__Row>
          {manual ? (
            <__Row description="CPS is truncated before the microsecond interval is calculated" label="Target CPS"><__Slider disabled={disabled} label="Target CPS" max={1000} min={20} on_change={(target_cps) => save({ target_cps })} step={1} suffix=" CPS" value={manual_config.target_cps} /></__Row>
          ) : (
            <>
              <__Row description="The source compares the integer part of this shared counter threshold" label="Spam Threshold"><__Slider disabled={disabled} label="Spam threshold" max={3} min={1} on_change={(spam_threshold) => save({ spam_threshold })} step={0.1} suffix="" value={auto_config.spam_threshold} /></__Row>
              <__Row description="Divide ball speed before applying the minimum-distance cap" label="Minimum Distance Speed Divisor"><__Slider disabled={disabled} label="Minimum distance speed divisor" max={100} min={0} on_change={(min_spam_distance_speed_divisor) => save({ min_spam_distance_speed_divisor })} step={0.1} suffix="" value={auto_config.min_spam_distance_speed_divisor} /></__Row>
              <__Row description="Cap the speed-derived base distance before ping is added" label="Minimum Spam Distance"><__Slider disabled={disabled} label="Minimum spam distance" max={500} min={0} on_change={(min_spam_distance) => save({ min_spam_distance })} step={1} suffix=" studs" value={auto_config.min_spam_distance} /></__Row>
              <__Row description="Scale the negative-dot distance adjustment from current ball speed" label="Maximum Speed Divisor"><__Slider disabled={disabled} label="Maximum speed divisor" max={100} min={0} on_change={(max_speed_divisor) => save({ max_speed_divisor })} step={0.1} suffix="" value={auto_config.max_speed_divisor} /></__Row>
              <__Row description="Keep a local-target clash tracking until both distances pass this value" label="Maximum Spam Distance"><__Slider disabled={disabled} label="Maximum spam distance" max={200} min={0} on_change={(max_spam_distance) => save({ max_spam_distance })} step={1} suffix=" studs" value={auto_config.max_spam_distance} /></__Row>
              <__Row description="Enable the early singularity gate. The final source gate always rejects singularity" label="Singularity Check"><__Toggle checked={auto_config.singularity_check} disabled={disabled} label="Auto Spam singularity check enabled" on_change={(singularity_check) => save({ singularity_check })} /></__Row>
              <__Row description="Unavailable: no gameplay consumer was recovered from the reference binary" label="Dribble Detection"><__Toggle checked={false} disabled label="Auto Spam dribble detection enabled" on_change={() => undefined} /></__Row>
              <__Row description="Always required by the source: the nearest Alive character must not be Pulsed" label="Pulse Detection"><__Toggle checked disabled label="Auto Spam pulse detection enabled" on_change={() => undefined} /></__Row>
            </>
          )}
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
