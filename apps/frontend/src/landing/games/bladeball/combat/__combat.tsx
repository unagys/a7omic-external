import { AnimatePresence } from "motion/react";

import {
  __settings_collapsible_controls as __BindingControls,
  __settings_keybind as __Keybind,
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
  __auto_parry_defaults,
  type bladeball_anti_phantom_mode,
  type bladeball_auto_parry_settings,
  type bladeball_curve_mode,
  type bladeball_patch,
  type bladeball_parry_type
} from "../../../../lib/__bladeball";
import type { settings_store } from "../../../../lib/settings/__store";
import type { bound_feature_settings } from "../../../../lib/__universal";
import { __blade_ball_bound_control as __BladeBallBoundControl } from "../__controls";
import { __blade_ball_trigger as __BladeBallTrigger } from "./__trigger";
import { use_bladeball } from "../__use_bladeball";

export type bladeball_combat_page =
  "blade_ability_detection" | "blade_ability_triggerbot" | "blade_auto_curve" | "blade_auto_parry" | "blade_triggerbot";

const __parry_labels: Record<bladeball_parry_type, string> = {

  keyboard: "Keyboard",
  mouse: "Mouse"

};

const __curve_labels: Record<bladeball_curve_mode, string> = {

  accelerated: "Accelerated",
  backwards: "Backwards",
  high: "High",
  random: "Random"

};

const __anti_phantom_labels: Record<bladeball_anti_phantom_mode, string> = {

  teleport: "Teleport",
  use_ability: "Use Ability"

};

function option_value<value_type extends string>(
  labels: Record<value_type, string>,
  label: string,
  fallback: value_type
) {

  return (Object.entries(labels).find(([, value]) => value === label)?.[0] ?? fallback) as value_type;

}

function flat_binding(
  settings: bladeball_auto_parry_settings,
  prefix: "auto_curve" | "humanizer"
): bound_feature_settings {

  if (prefix === "auto_curve") {
    return {
      enabled: settings.auto_curve_enabled,
      keybind: settings.auto_curve_keybind,
      mode: settings.auto_curve_mode,
      notify: settings.auto_curve_notify
    };
  }

  return {
    enabled: settings.humanizer_enabled,
    keybind: settings.humanizer_keybind,
    mode: settings.humanizer_mode,
    notify: settings.humanizer_notify
  };

}

function binding_patch(
  prefix: "auto_curve" | "humanizer",
  patch: Partial<bound_feature_settings>
): bladeball_patch<bladeball_auto_parry_settings> {

  if (prefix === "auto_curve") {
    return {
      ...(patch.enabled === undefined ? {} : { auto_curve_enabled: patch.enabled }),
      ...(patch.keybind === undefined ? {} : { auto_curve_keybind: patch.keybind }),
      ...(patch.mode === undefined ? {} : { auto_curve_mode: patch.mode }),
      ...(patch.notify === undefined ? {} : { auto_curve_notify: patch.notify })
    };
  }

  return {
    ...(patch.enabled === undefined ? {} : { humanizer_enabled: patch.enabled }),
    ...(patch.keybind === undefined ? {} : { humanizer_keybind: patch.keybind }),
    ...(patch.mode === undefined ? {} : { humanizer_mode: patch.mode }),
    ...(patch.notify === undefined ? {} : { humanizer_notify: patch.notify })
  };

}

function main_binding(settings: bladeball_auto_parry_settings): bound_feature_settings {

  return {
    enabled: settings.enabled,
    keybind: settings.keybind,
    mode: settings.mode,
    notify: settings.notify
  };

}

function humanizer_randomness(settings: bladeball_auto_parry_settings) {

  const distance = Math.max(Math.abs(settings.humanizer_distance_min), Math.abs(settings.humanizer_distance_max));

  return Math.min(100, Math.round(distance * 5));

}

function parry_accuracy_multiplier(value: number) {

  if (Number.isFinite(value) && value > 2 && value <= 100) {
    return 0.7 + (value - 0.8) * (0.35 / 99);
  }

  return value;

}

function humanizer_range_patch(randomness: number): bladeball_patch<bladeball_auto_parry_settings> {

  const distance = Math.round(Math.max(0, Math.min(100, randomness)) / 5);

  return {
    humanizer_distance_max: distance,
    humanizer_distance_min: -distance
  };

}

function __blade_ball_ability_detection({
  disabled,
  settings,
  save
}: {
  disabled: boolean;
  settings: bladeball_auto_parry_settings;
  save: (patch: bladeball_patch<bladeball_auto_parry_settings>, delayed?: boolean) => void;
}) {

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="ability-detection" data-layout="grouped-rows">
      <__SettingsGroup label="Protection">
        <__Card>
          <__BladeBallBoundControl
            binding   = {settings.singularity_check}
            disabled  = {disabled}
            label     = "Singularity Check"
            on_change = {(singularity_check) => save({ singularity_check })}
          />
          <__BladeBallBoundControl
            binding   = {settings.cooldown_protection}
            disabled  = {disabled}
            label     = "Cooldown Protection"
            on_change = {(cooldown_protection) => save({ cooldown_protection })}
          />
          <__BladeBallBoundControl
            binding   = {settings.aerodynamic_slash_detection}
            disabled  = {disabled}
            label     = "Aerodynamic Slash Detection"
            on_change = {(aerodynamic_slash_detection) => save({ aerodynamic_slash_detection })}
          />
          <__BladeBallBoundControl
            binding     = {settings.freeze_detection}
            description = "Pause Auto Parry while the ball is frozen"
            disabled    = {disabled}
            label       = "Freeze Detection"
            on_change   = {(freeze_detection) => save({ freeze_detection })}
          />
          <__BladeBallBoundControl
            binding     = {settings.telekinesis_detection}
            description = "Pause Auto Parry during active Telekinesis"
            disabled    = {disabled}
            label       = "Telekinesis Detection"
            on_change   = {(telekinesis_detection) => save({ telekinesis_detection })}
          />
          <__BladeBallBoundControl
            binding     = {settings.bounty_detection}
            description = "Use observed motion for marked Bounty returns. Gameplay validation pending"
            disabled    = {disabled}
            label       = "Bounty Detection"
            on_change   = {(bounty_detection) => save({ bounty_detection })}
          />
          <__BladeBallBoundControl
            binding     = {settings.martyrdom_detection}
            description = "Pause Auto Parry during the Martyrdom effect. Gameplay validation pending"
            disabled    = {disabled}
            label       = "Martyrdom Detection"
            on_change   = {(martyrdom_detection) => save({ martyrdom_detection })}
          />
          <__BladeBallBoundControl
            binding   = {settings.anti_phantom}
            disabled  = {disabled}
            label     = "Anti Phantom"
            on_change = {(anti_phantom) => save({ anti_phantom })}
          />
          <__Row label="Protection Type">
            <__Select
              disabled  = {disabled || !settings.anti_phantom.enabled}
              label     = "Anti Phantom protection"
              on_change = {(value) => save({ anti_phantom_mode: option_value(__anti_phantom_labels, value, "teleport") })}
              options   = {Object.values(__anti_phantom_labels)}
              value     = {__anti_phantom_labels[settings.anti_phantom_mode]}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __blade_ball_auto_curve({
  disabled,
  settings,
  save
}: {
  disabled: boolean;
  settings: bladeball_auto_parry_settings;
  save: (patch: bladeball_patch<bladeball_auto_parry_settings>, delayed?: boolean) => void;
}) {

  const binding = flat_binding(settings, "auto_curve");

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="auto-curve" data-layout="grouped-rows">
      <__SettingsGroup label="Auto Curve">
        <__Card>
          <__BladeBallBoundControl
            binding     = {binding}
            description = "Turn the camera as Auto Parry fires, then ease it back"
            disabled    = {disabled}
            label       = "Auto Curve"
            on_change   = {(patch) => save(binding_patch("auto_curve", patch))}
          />
          <__Row
            description = "Require the Auto Curve keybind instead of keeping the selected curve active"
            label       = "Hotkey Mode"
          >
            <__Toggle
              checked   = {settings.hotkey_mode}
              disabled  = {disabled}
              label     = "Auto Curve hotkey mode"
              on_change = {(hotkey_mode) => save({ hotkey_mode })}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Curve Settings">
        <__Card>
          <__Row label="Curve Mode">
            <__Select
              disabled  = {disabled}
              label     = "Curve mode"
              on_change = {(value) => save({ curve_mode: option_value(__curve_labels, value, "random") })}
              options   = {Object.values(__curve_labels)}
              value     = {__curve_labels[settings.curve_mode]}
            />
          </__Row>
          <__Row label="Curve Angle">
            <__Slider
              disabled  = {disabled}
              label     = "Curve angle"
              max       = {180}
              min       = {-180}
              on_change = {(curve_angle) => save({ curve_angle }, true)}
              step      = {1}
              suffix    = "°"
              value     = {settings.curve_angle}
            />
          </__Row>
          <__Row label="Backwards Y">
            <__Slider
              disabled  = {disabled}
              label     = "Backwards Y"
              max       = {100}
              min       = {-100}
              on_change = {(backwards_y) => save({ backwards_y }, true)}
              step      = {1}
              suffix    = ""
              value     = {settings.backwards_y}
            />
          </__Row>
          <__Row label="Accelerated Y">
            <__Slider
              disabled  = {disabled}
              label     = "Accelerated Y"
              max       = {100}
              min       = {-100}
              on_change = {(accelerated_y) => save({ accelerated_y }, true)}
              step      = {1}
              suffix    = ""
              value     = {settings.accelerated_y}
            />
          </__Row>
          <__Row label="Camera Sensitivity">
            <__Slider
              disabled  = {disabled}
              label     = "Camera sensitivity"
              max       = {10}
              min       = {0.1}
              on_change = {(camera_sensitivity) => save({ camera_sensitivity }, true)}
              step      = {0.1}
              suffix    = "x"
              value     = {settings.camera_sensitivity}
            />
          </__Row>
          <__Row label="Curve Multiplier">
            <__Slider
              disabled  = {disabled}
              label     = "Curve multiplier"
              max       = {5}
              min       = {0.1}
              on_change = {(curve_multiplier) => save({ curve_multiplier }, true)}
              step      = {0.01}
              suffix    = "x"
              value     = {settings.curve_multiplier}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Curve Randomization">
        <__Card>
          <__BladeBallBoundControl
            binding     = {settings.randomized_curve_multiplier}
            description = "Choose one multiplier per ball pass and keep it stable until rearm"
            disabled    = {disabled}
            label       = "Randomized Curve Multiplier"
            on_change   = {(randomized_curve_multiplier) => save({ randomized_curve_multiplier })}
          />
          <__Row label="Multiplier Range">
            <__RangeSlider
              disabled = {disabled || !settings.randomized_curve_multiplier.enabled}
              label    = "Curve multiplier range"
              max      = {5}
              min      = {0.1}
              on_change={([min_curve_multiplier, max_curve_multiplier]) =>
                save({ min_curve_multiplier, max_curve_multiplier }, true)
              }
              step   = {0.01}
              suffix = "x"
              value  = {[settings.min_curve_multiplier, settings.max_curve_multiplier]}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __blade_ball_auto_parry({
  disabled,
  settings,
  save
}: {
  disabled: boolean;
  settings: bladeball_auto_parry_settings;
  save: (patch: bladeball_patch<bladeball_auto_parry_settings>, delayed?: boolean) => void;
}) {

  const humanizer = flat_binding(settings, "humanizer");

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="auto-parry" data-layout="grouped-rows">
      <__SettingsGroup label="Auto Parry">
        <__Card>
          <__BladeBallBoundControl
            binding     = {main_binding(settings)}
            description = "Anticipate a confirmed local-target ball approach and send one bounded parry input"
            disabled    = {disabled}
            label       = "Auto Parry"
            on_change   = {save}
          />
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Parry Settings">
        <__Card>
          <__Row label="Parry Type">
            <__Select
              disabled  = {disabled}
              label     = "Parry type"
              on_change = {(value) => save({ parry_type: option_value(__parry_labels, value, "keyboard") })}
              options   = {Object.values(__parry_labels)}
              value     = {__parry_labels[settings.parry_type]}
            />
          </__Row>
          <__Row label="Game Parry Key">
            <__BindingControls disabled={disabled || settings.parry_type !== "keyboard"} label="Game Parry Key">
              <__Keybind
                disabled  = {disabled || settings.parry_type !== "keyboard"}
                label     = "Game parry key"
                on_change = {(game_parry_key) => save({ game_parry_key })}
                value     = {settings.game_parry_key}
              />
            </__BindingControls>
          </__Row>
          <__Row
            description = "Use a timing multiplier where higher values request an earlier parry."
            label       = "Multiplier Timing"
          >
            <__Toggle
              checked  = {settings.multiplier_timing}
              disabled = {disabled}
              label    = "Use multiplier timing"
              on_change={(multiplier_timing) =>
                save({ multiplier_timing, ...(multiplier_timing && settings.accuracy < 0.5 ? { accuracy: 1.5 } : {}) })
              }
            />
          </__Row>
          <__Row
            description={
              settings.multiplier_timing
                ? "Higher values request an earlier parry within the supported timing window."
                : "Legacy timing: 0 uses automatic timing and higher values may parry later."
            }
            label="Parry Accuracy Multiplier"
          >
            <__Slider
              disabled       = {disabled}
              fixed_decimals = {3}
              label          = "Parry accuracy multiplier"
              max            = {2}
              min            = {settings.multiplier_timing ? 0.5 : 0}
              on_change      = {(accuracy) => save({ accuracy }, true)}
              step           = {0.001}
              suffix         = ""
              value          = {parry_accuracy_multiplier(settings.accuracy)}
            />
          </__Row>
          <__Row description="Reject unsafe directional changes before dispatching the parry" label="Dot Protection">
            <__Toggle
              checked   = {settings.dot_protection}
              disabled  = {disabled}
              label     = "Dot protection enabled"
              on_change = {(dot_protection) => save({ dot_protection })}
            />
          </__Row>
          <__Row
            description = "Anticipate a fast return from the ball's nearby target. A predicted return can be wrong."
            label       = "Preparry"
          >
            <__Toggle
              checked   = {settings.preparry_enabled}
              disabled  = {disabled}
              label     = "Preparry enabled"
              on_change = {(preparry_enabled) => save({ preparry_enabled })}
            />
          </__Row>
          <__Row label="Kill Pre Parry">
            <__Toggle
              checked   = {settings.kill_pre_parry}
              disabled  = {disabled}
              label     = "Kill Pre Parry enabled"
              on_change = {(kill_pre_parry) => save({ kill_pre_parry })}
            />
          </__Row>
          {settings.kill_pre_parry && (
            <__Row label="Minimum Speed">
              <__Slider
                disabled  = {disabled}
                label     = "Kill Pre Parry minimum speed"
                max       = {5000}
                min       = {0}
                on_change = {(kill_pre_parry_minimum_speed) => save({ kill_pre_parry_minimum_speed }, true)}
                step      = {1}
                suffix    = ""
                value     = {settings.kill_pre_parry_minimum_speed}
              />
            </__Row>
          )}
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Humanizer">
        <__Card>
          <__BladeBallBoundControl
            binding={humanizer}
            description={
              settings.multiplier_timing
                ? "Sample one multiplier between the selected minimum and maximum for each ball pass"
                : "Use the saved legacy distance variation"
            }
            disabled  = {disabled}
            label     = {settings.multiplier_timing ? "Randomized Parry Accuracy Multiplier" : "Humanized Timing"}
            on_change = {(patch) => save(binding_patch("humanizer", patch))}
          />
          {settings.multiplier_timing ? (
            <__Row
              description = "Choose one accuracy multiplier per ball pass between these two values. Higher values parry earlier when the timing window allows."
              label       = "Randomized Parry Accuracy Multiplier"
            >
              <__RangeSlider
                disabled = {disabled || !settings.humanizer_enabled}
                label    = "Randomized parry accuracy multiplier"
                max      = {2}
                min      = {0.5}
                on_change={([randomized_accuracy_min, randomized_accuracy_max]) =>
                  save({ randomized_accuracy_min, randomized_accuracy_max }, true)
                }
                step   = {0.001}
                suffix = "x"
                value  = {[settings.randomized_accuracy_min ?? 1.5, settings.randomized_accuracy_max ?? 2]}
              />
            </__Row>
          ) : (
            <__Row
              description = "Legacy distance variation. Enable Multiplier Timing above to use an accuracy range."
              label       = "Legacy Randomness"
            >
              <__Slider
                disabled  = {disabled || !settings.humanizer_enabled}
                label     = "Legacy humanizer randomness"
                max       = {100}
                min       = {0}
                on_change = {(randomness) => save(humanizer_range_patch(randomness), true)}
                step      = {5}
                suffix    = "%"
                value     = {humanizer_randomness(settings)}
              />
            </__Row>
          )}
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __blade_ball_auto_parry_page({
  page,
  store
}: {
  page: "blade_ability_detection" | "blade_auto_curve" | "blade_auto_parry";
  store?: settings_store | undefined;
}) {

  const { settings: blade, snapshot, notice, hide_notice } = use_bladeball(store);
  const settings                                           = blade?.auto_parry ?? __auto_parry_defaults;
  const disabled                                           = snapshot.loading || !store || !blade?.auto_parry || blade.assist.binding.enabled;
  const __BladeBallAbilityDetection                        = __blade_ball_ability_detection;
  const __BladeBallAutoCurve                               = __blade_ball_auto_curve;
  const __BladeBallAutoParry                               = __blade_ball_auto_parry;

  function save(patch: bladeball_patch<bladeball_auto_parry_settings>, delayed = false) {

    if (disabled || !store) return;
    const update = { auto_parry: patch };

    if (delayed) store.queue_slider(update);
    else void store.update(update);

  }

  const content =
    page === "blade_ability_detection" ? (
      <__BladeBallAbilityDetection disabled={disabled} save={save} settings={settings} />
    ) : page === "blade_auto_curve" ? (
      <__BladeBallAutoCurve disabled={disabled} save={save} settings={settings} />
    ) : (
      <__BladeBallAutoParry disabled={disabled} save={save} settings={settings} />
    );

  return (

    <div className="flex w-full flex-col gap-6">
      <AnimatePresence>
        {notice && (
          <__Notice
            description = {notice}
            on_close    = {hide_notice}
            title       = "Auto Parry settings unavailable"
            tone        = "warning"
          />
        )}
      </AnimatePresence>
      {content}
    </div>

  );

}

/**begin blade ball combat */
export function __blade_ball_combat({
  page,
  store
}: {
  page: bladeball_combat_page;
  store?: settings_store | undefined;
}) {

  const __BladeBallAutoParryPage = __blade_ball_auto_parry_page;

  return page === "blade_auto_parry" || page === "blade_auto_curve" || page === "blade_ability_detection" ? (
    <__BladeBallAutoParryPage page={page} store={store} />
  ) : (
    <__BladeBallTrigger ability={page === "blade_ability_triggerbot"} store={store} />
  );

}
