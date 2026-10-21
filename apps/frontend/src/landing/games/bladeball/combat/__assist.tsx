import { AnimatePresence } from "motion/react";

import {
  __settings_notice as __Notice,
  __settings_select as __SettingsSelect,
  __settings_slider as __SettingsSlider,
  __settings_toggle as __SettingsToggle
} from "../../../../components/controls/settings/__controls";
import {
  __settings_card as __SettingsCard,
  __settings_group as __SettingsGroup,
  __settings_row as __SettingsRow
} from "../../../../components/layout/__settings_frame";
import { __assist_defaults, type bladeball_assist_settings } from "../../../../lib/__bladeball";
import type { settings_store } from "../../../../lib/settings/__store";
import { __blade_ball_bound_control as __BladeBallBoundControl } from "../__controls";
import { use_bladeball } from "../__use_bladeball";

const __cue_labels = {

  off: "Off",
  visual: "Visual",
  sound: "Sound",
  both: "Visual + Sound"

} as const;

const __singularity_labels = {

  sound: "Sound",
  white_flash: "White Flash (0.3s)",
  auto_parry: "Auto Parry"

} as const;

/**begin blade ball assist */
export function __blade_ball_assist({ store }: { store?: settings_store | undefined }) {

  const { settings, snapshot, notice, hide_notice } = use_bladeball(store);
  const values                                      = settings?.assist ?? __assist_defaults;
  const disabled                                    = snapshot.loading || !store || !settings;

  function save(patch: Partial<bladeball_assist_settings>, slider = false) {

    if (disabled || !store) return;
    if (slider) store.queue_slider({ assist: patch });
    else void store.update({ assist: patch });

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="assist" data-layout="grouped-rows">
      <AnimatePresence>
        {notice && (
          <__Notice description={notice} on_close={hide_notice} title="Assist settings unavailable" tone="warning" />
        )}
      </AnimatePresence>
      <__SettingsGroup label="Manual Parry">
        <__SettingsCard>
          <__BladeBallBoundControl
            binding     = {values.binding}
            description = "Keep parry manual, with an optional one-shot response after Singularity releases the ball. Other automatic input features stay off."
            disabled    = {disabled}
            label       = "Assist"
            on_change   = {(binding) => save({ binding: { ...values.binding, ...binding } })}
          />
          <__SettingsRow
            description = "Use your equipped ability when the parry cooldown cannot finish before the ball arrives. Its effect depends on your chosen ability."
            label       = "Cooldown Protection"
          >
            <__SettingsToggle
              checked   = {values.cooldown_protection}
              disabled  = {disabled}
              label     = "Assist Cooldown Protection enabled"
              on_change = {(cooldown_protection) => save({ cooldown_protection })}
            />
          </__SettingsRow>
          <__SettingsRow
            description = "How early to activate the equipped ability before estimated contact."
            label       = "Rescue Lead"
          >
            <__SettingsSlider
              disabled  = {disabled}
              label     = "Assist Rescue Lead"
              max       = {500}
              min       = {0}
              on_change = {(rescue_lead_ms) => save({ rescue_lead_ms }, true)}
              step      = {5}
              suffix    = "ms"
              value     = {values.rescue_lead_ms}
            />
          </__SettingsRow>
        </__SettingsCard>
      </__SettingsGroup>
      <__SettingsGroup label="Ability Detection">
        <__SettingsCard>
          <__SettingsRow description="Detect active Singularity on other players." label="Singularity Detection">
            <__SettingsToggle
              checked   = {values.singularity_detection}
              disabled  = {disabled}
              label     = "Assist Singularity Detection enabled"
              on_change = {(singularity_detection) => save({ singularity_detection })}
            />
          </__SettingsRow>
          <__SettingsRow
            description = "Play a sound, flash the game area white for 0.3 seconds, or parry once when the released ball reaches you."
            label       = "Singularity Response"
          >
            <__SettingsSelect
              disabled = {disabled || !values.singularity_detection}
              label    = "Assist Singularity Response"
              on_change={(label) =>
                save({
                  singularity_response:
                    (Object.keys(__singularity_labels) as Array<keyof typeof __singularity_labels>).find(
                      (key) => __singularity_labels[key] === label
                    ) ?? "sound"
                })
              }
              options = {Object.values(__singularity_labels)}
              value   = {__singularity_labels[values.singularity_response]}
            />
          </__SettingsRow>
          <__SettingsRow description="Highlight the caster red only while Dribble is active." label="Dribble Detection">
            <__SettingsToggle
              checked   = {values.dribble_detection}
              disabled  = {disabled}
              label     = "Assist Dribble Detection enabled"
              on_change = {(dribble_detection) => save({ dribble_detection })}
            />
          </__SettingsRow>
        </__SettingsCard>
      </__SettingsGroup>
      <__SettingsGroup label="Timing Cue">
        <__SettingsCard>
          <__SettingsRow
            description = "Estimated timing for your manual parry. Uncertain observations do not produce a parry cue."
            label       = "Timing Cue"
          >
            <__SettingsSelect
              disabled = {disabled}
              label    = "Assist Timing Cue"
              on_change={(label) =>
                save({
                  cue_mode:
                    (Object.keys(__cue_labels) as Array<keyof typeof __cue_labels>).find(
                      (key) => __cue_labels[key] === label
                    ) ?? "off"
                })
              }
              options = {Object.values(__cue_labels)}
              value   = {__cue_labels[values.cue_mode]}
            />
          </__SettingsRow>
          <__SettingsRow description="Advance the manual cue within the estimated parry window." label="Cue Advance">
            <__SettingsSlider
              disabled  = {disabled}
              label     = "Assist Cue Advance"
              max       = {200}
              min       = {0}
              on_change = {(cue_advance_ms) => save({ cue_advance_ms }, true)}
              step      = {5}
              suffix    = "ms"
              value     = {values.cue_advance_ms}
            />
          </__SettingsRow>
          <__SettingsRow label="Sound Volume">
            <__SettingsSlider
              disabled={
                disabled ||
                (!["sound", "both"].includes(values.cue_mode) &&
                  !(values.singularity_detection && values.singularity_response === "sound"))
              }
              label     = "Assist Sound Volume"
              max       = {100}
              min       = {0}
              on_change = {(sound_volume) => save({ sound_volume }, true)}
              step      = {1}
              suffix    = "%"
              value     = {values.sound_volume}
            />
          </__SettingsRow>
        </__SettingsCard>
      </__SettingsGroup>
    </div>

  );

}
