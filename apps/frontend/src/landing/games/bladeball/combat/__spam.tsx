import { AnimatePresence } from "motion/react";

import {
  __settings_notice as __Notice,
  __settings_slider as __Slider,
  __settings_toggle as __Toggle
} from "../../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../../../components/layout/__settings_frame";
import {
  __auto_spam_defaults,
  __manual_spam_defaults,
  type bladeball_auto_spam_settings,
  type bladeball_manual_spam_settings,
  type bladeball_patch
} from "../../../../lib/__bladeball";
import type { settings_store } from "../../../../lib/settings/__store";
import type { bound_feature_settings } from "../../../../lib/__universal";
import { __blade_ball_bound_control as __BladeBallBoundControl } from "../__controls";
import { use_bladeball } from "../__use_bladeball";

type spam_settings = bladeball_auto_spam_settings | bladeball_manual_spam_settings;
type spam_patch    = bladeball_patch<bladeball_auto_spam_settings> | bladeball_patch<bladeball_manual_spam_settings>;

function binding(settings: spam_settings): bound_feature_settings {

  return {
    enabled: settings.enabled,
    keybind: settings.keybind,
    mode: settings.mode,
    notify: settings.notify
  };

}

/**begin blade ball spam */
export function __blade_ball_spam({ manual, store }: { manual: boolean; store?: settings_store | undefined }) {

  const { settings, snapshot, notice, hide_notice } = use_bladeball(store);
  const value                                       = manual ? settings?.manual_spam : settings?.auto_spam;
  const auto_config                                 = settings?.auto_spam ?? __auto_spam_defaults;
  const manual_config                               = settings?.manual_spam ?? __manual_spam_defaults;
  const config                                      = manual ? manual_config : auto_config;
  const disabled                                    = snapshot.loading || !store || !value || settings?.assist.binding.enabled === true;
  const label                                       = manual ? "Manual Spam" : "Auto Spam";

  function save(patch: spam_patch, delayed = false) {

    if (disabled || !store) return;
    const update = manual ? { manual_spam: patch } : { auto_spam: patch };

    if (delayed) store.queue_slider(update);
    else void store.update(update);

  }

  return (

    <div
      className            = "flex w-full flex-col gap-6"
      data-blade-ball-page = {manual ? "manual-spam" : "auto-spam"}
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
      <__SettingsGroup label={label}>
        <__Card>
          <__BladeBallBoundControl
            binding={binding(config)}
            description={
              manual
                ? "Repeat the parry key at the configured KPS while activation is active"
                : "Press the parry key at the configured KPS when the real ball, local target, and close-clash gates are ready"
            }
            disabled  = {disabled}
            label     = {label}
            on_change = {save}
          />
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Spam Settings">
        <__Card>
          {manual ? (
            <__Row label="Target KPS">
              <__Slider
                disabled  = {disabled}
                label     = "Manual Spam KPS"
                max       = {1000}
                min       = {1}
                on_change = {(kps) => save({ kps }, true)}
                step      = {1}
                suffix    = " KPS"
                value     = {manual_config.kps}
              />
            </__Row>
          ) : (
            <>
              <__Row label="Target KPS">
                <__Slider
                  disabled  = {disabled}
                  label     = "Auto Spam KPS"
                  max       = {1000}
                  min       = {50}
                  on_change = {(kps) => save({ kps }, true)}
                  step      = {1}
                  suffix    = " KPS"
                  value     = {auto_config.kps}
                />
              </__Row>
              <__Row label="Spam Threshold">
                <__Slider
                  disabled  = {disabled}
                  label     = "Spam threshold"
                  max       = {10}
                  min       = {0.1}
                  on_change = {(spam_threshold) => save({ spam_threshold }, true)}
                  step      = {0.1}
                  suffix    = ""
                  value     = {auto_config.spam_threshold}
                />
              </__Row>
              <__Row label="Minimum Distance Speed Divisor">
                <__Slider
                  disabled  = {disabled}
                  label     = "Minimum distance speed divisor"
                  max       = {100}
                  min       = {0.1}
                  on_change = {(min_spam_distance_speed_divisor) => save({ min_spam_distance_speed_divisor }, true)}
                  step      = {0.1}
                  suffix    = ""
                  value     = {auto_config.min_spam_distance_speed_divisor}
                />
              </__Row>
              <__Row label="Minimum Spam Distance">
                <__Slider
                  disabled  = {disabled}
                  label     = "Minimum spam distance"
                  max       = {500}
                  min       = {0}
                  on_change = {(min_spam_distance) => save({ min_spam_distance }, true)}
                  step      = {1}
                  suffix    = " studs"
                  value     = {auto_config.min_spam_distance}
                />
              </__Row>
              <__Row label="Maximum Speed Divisor">
                <__Slider
                  disabled  = {disabled}
                  label     = "Maximum speed divisor"
                  max       = {100}
                  min       = {0.1}
                  on_change = {(max_speed_divisor) => save({ max_speed_divisor }, true)}
                  step      = {0.1}
                  suffix    = ""
                  value     = {auto_config.max_speed_divisor}
                />
              </__Row>
              <__Row label="Maximum Spam Distance">
                <__Slider
                  disabled  = {disabled}
                  label     = "Maximum spam distance"
                  max       = {500}
                  min       = {0}
                  on_change = {(max_spam_distance) => save({ max_spam_distance }, true)}
                  step      = {1}
                  suffix    = " studs"
                  value     = {auto_config.max_spam_distance}
                />
              </__Row>
            </>
          )}
        </__Card>
      </__SettingsGroup>
      {!manual && (
        <__SettingsGroup label="Ability Spam">
          <__Card>
            <__Row label="Slashes of Fury">
              <__Toggle
                checked   = {auto_config.slashes_fury}
                disabled  = {disabled}
                label     = "Slashes of Fury enabled"
                on_change = {(slashes_fury) => save({ slashes_fury })}
              />
            </__Row>
            {auto_config.slashes_fury && (
              <__Row label="Fury KPS">
                <__Slider
                  disabled  = {disabled}
                  label     = "Slashes of Fury KPS"
                  max       = {500}
                  min       = {50}
                  on_change = {(slashes_fury_kps) => save({ slashes_fury_kps }, true)}
                  step      = {1}
                  suffix    = " KPS"
                  value     = {auto_config.slashes_fury_kps}
                />
              </__Row>
            )}
          </__Card>
        </__SettingsGroup>
      )}
      {!manual && (
        <__SettingsGroup label="Detection">
          <__Card>
            <__BladeBallBoundControl
              binding     = {auto_config.singularity_check}
              description = "Suppress Auto Spam while the verified Singularity state is active"
              disabled    = {disabled}
              label       = "Singularity Check"
              on_change   = {(singularity_check) => save({ singularity_check })}
            />
            <__BladeBallBoundControl
              binding     = {auto_config.pulse_detection}
              description = "Suppress Auto Spam while the nearest alive character is in a verified pulse state"
              disabled    = {disabled}
              label       = "Pulse Detection"
              on_change   = {(pulse_detection) => save({ pulse_detection })}
            />
          </__Card>
        </__SettingsGroup>
      )}
    </div>

  );

}
