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
  __auto_spam_defaults,
  __manual_spam_defaults,
  use_bladeball,
  type bladeball_auto_spam_settings,
  type bladeball_manual_spam_settings,
  type bladeball_patch,
} from "../lib/__bladeball";
import type { settings_store } from "../lib/__settings_state";
import type { bound_feature_settings } from "../lib/__universal";
import { __BladeBallBoundControl } from "./__bladeball_controls";

type spam_settings = bladeball_auto_spam_settings | bladeball_manual_spam_settings;
type spam_patch = bladeball_patch<bladeball_auto_spam_settings> | bladeball_patch<bladeball_manual_spam_settings>;

function binding(settings: spam_settings): bound_feature_settings {

  return {

    enabled: settings.enabled,
    keybind: settings.keybind,
    mode: settings.mode,
    notify: settings.notify,

  };

}

/**begin blade ball spam */
export function __BladeBallSpam({ manual, store }: { manual: boolean; store?: settings_store | undefined }) {

  const { settings, snapshot, notice, hide_notice } = use_bladeball(store);
  const value         = manual ? settings?.manual_spam : settings?.auto_spam;
  const auto_config   = settings?.auto_spam ?? __auto_spam_defaults;
  const manual_config = settings?.manual_spam ?? __manual_spam_defaults;
  const config        = manual ? manual_config : auto_config;
  const disabled      = snapshot.loading || !store || !value;
  const label         = manual ? "Manual Spam" : "Auto Spam";

  function save(patch: spam_patch, delayed = false) {

    if (disabled || !store) return;
    const update = manual ? { manual_spam: patch } : { auto_spam: patch };

    if (delayed) store.queue_slider(update);
    else void store.update(update);

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page={manual ? "manual-spam" : "auto-spam"} data-layout="grouped-rows">
      <AnimatePresence>
        {notice && <__Notice description={notice} on_close={hide_notice} title={label + " settings unavailable"} tone="warning" />}
      </AnimatePresence>
      <__SettingsGroup label={label}>
        <__Card>
          <__BladeBallBoundControl binding={binding(config)} description={manual ? "Repeat a complete parry input at the configured rate while activation is active" : "Use the selected real ball, local target, and close-clash gates"} disabled={disabled} label={label} on_change={save} />
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Spam Settings">
        <__Card>
          <__Row label="Parry Type"><__Select disabled={disabled} label={label + " parry type"} on_change={(parry_type) => save({ parry_type: parry_type === "Mouse" ? "mouse" : "keyboard" })} options={["Keyboard", "Mouse"]} value={config.parry_type === "mouse" ? "Mouse" : "Keyboard"} /></__Row>
          {manual ? (

            <__Row label="Target CPS"><__Slider disabled={disabled} label="Target CPS" max={1000} min={1} on_change={(target_cps) => save({ target_cps }, true)} step={1} suffix=" CPS" value={manual_config.target_cps} /></__Row>

          ) : (

            <>
              <__Row label="RPS"><__Slider disabled={disabled} label="Auto Spam RPS" max={1000} min={50} on_change={(rps) => save({ rps }, true)} step={1} suffix=" RPS" value={auto_config.rps} /></__Row>
              <__Row label="Spam Threshold"><__Slider disabled={disabled} label="Spam threshold" max={10} min={0.1} on_change={(spam_threshold) => save({ spam_threshold }, true)} step={0.1} suffix="" value={auto_config.spam_threshold} /></__Row>
              <__Row label="Minimum Distance Speed Divisor"><__Slider disabled={disabled} label="Minimum distance speed divisor" max={100} min={0.1} on_change={(min_spam_distance_speed_divisor) => save({ min_spam_distance_speed_divisor }, true)} step={0.1} suffix="" value={auto_config.min_spam_distance_speed_divisor} /></__Row>
              <__Row label="Minimum Spam Distance"><__Slider disabled={disabled} label="Minimum spam distance" max={500} min={0} on_change={(min_spam_distance) => save({ min_spam_distance }, true)} step={1} suffix=" studs" value={auto_config.min_spam_distance} /></__Row>
              <__Row label="Maximum Speed Divisor"><__Slider disabled={disabled} label="Maximum speed divisor" max={100} min={0.1} on_change={(max_speed_divisor) => save({ max_speed_divisor }, true)} step={0.1} suffix="" value={auto_config.max_speed_divisor} /></__Row>
              <__Row label="Maximum Spam Distance"><__Slider disabled={disabled} label="Maximum spam distance" max={500} min={0} on_change={(max_spam_distance) => save({ max_spam_distance }, true)} step={1} suffix=" studs" value={auto_config.max_spam_distance} /></__Row>
            </>

          )}
        </__Card>
      </__SettingsGroup>
      {!manual && (

        <__SettingsGroup label="Ability Spam">
          <__Card>
            <__Row label="Slashes of Fury"><__Toggle checked={auto_config.slashes_fury} disabled={disabled} label="Slashes of Fury enabled" on_change={(slashes_fury) => save({ slashes_fury })} /></__Row>
            {auto_config.slashes_fury && <__Row label="Fury RPS"><__Slider disabled={disabled} label="Slashes of Fury RPS" max={500} min={50} on_change={(slashes_fury_rps) => save({ slashes_fury_rps }, true)} step={1} suffix=" RPS" value={auto_config.slashes_fury_rps} /></__Row>}
          </__Card>
        </__SettingsGroup>

      )}
      {!manual && (

        <__SettingsGroup label="Detection">
          <__Card>
            <__BladeBallBoundControl binding={auto_config.singularity_check} description="Suppress Auto Spam while the verified Singularity state is active" disabled={disabled} label="Singularity Check" on_change={(singularity_check) => save({ singularity_check })} />
            <__BladeBallBoundControl binding={auto_config.pulse_detection} description="Suppress Auto Spam while the nearest alive character is in a verified pulse state" disabled={disabled} label="Pulse Detection" on_change={(pulse_detection) => save({ pulse_detection })} />
          </__Card>
        </__SettingsGroup>

      )}
    </div>

  );

}
