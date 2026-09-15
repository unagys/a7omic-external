import { AnimatePresence } from "motion/react";

import {
  __SettingsKeybind as __Keybind,
  __SettingsNotice as __Notice,
  __SettingsRangeSlider as __RangeSlider,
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
  __auto_parry_defaults,
  use_bladeball,
  type bladeball_anti_phantom_mode,
  type bladeball_auto_parry_settings,
  type bladeball_curve_mode,
  type bladeball_patch,
  type bladeball_parry_type,
} from "../lib/__bladeball";
import type { settings_store } from "../lib/__settings_state";
import type { bound_feature_settings } from "../lib/__universal";
import { __BladeBallBoundControl } from "./__bladeball_controls";
import { __BladeBallTrigger } from "./__bladeball_trigger";

export type bladeball_combat_page =
  | "blade_ability_detection"
  | "blade_ability_triggerbot"
  | "blade_auto_curve"
  | "blade_auto_parry"
  | "blade_triggerbot";

const __parry_labels: Record<bladeball_parry_type, string> = {

  keyboard: "Keyboard",
  mouse: "Mouse",

};

const __curve_labels: Record<bladeball_curve_mode, string> = {

  accelerated: "Accelerated",
  backwards: "Backwards",
  high: "High",
  random: "Random",

};

const __anti_phantom_labels: Record<bladeball_anti_phantom_mode, string> = {

  teleport: "Teleport",
  use_ability: "Use Ability",

};

function option_value<value_type extends string>(labels: Record<value_type, string>, label: string, fallback: value_type) {

  return (Object.entries(labels).find(([, value]) => value === label)?.[0] ?? fallback) as value_type;

}

function flat_binding(settings: bladeball_auto_parry_settings, prefix: "auto_curve" | "humanizer"): bound_feature_settings {

  if (prefix === "auto_curve") {

    return {

      enabled: settings.auto_curve_enabled,
      keybind: settings.auto_curve_keybind,
      mode: settings.auto_curve_mode,
      notify: settings.auto_curve_notify,

    };

  }

  return {

    enabled: settings.humanizer_enabled,
    keybind: settings.humanizer_keybind,
    mode: settings.humanizer_mode,
    notify: settings.humanizer_notify,

  };

}

function binding_patch(prefix: "auto_curve" | "humanizer", patch: Partial<bound_feature_settings>): bladeball_patch<bladeball_auto_parry_settings> {

  if (prefix === "auto_curve") {

    return {

      ...(patch.enabled === undefined ? {} : { auto_curve_enabled: patch.enabled }),
      ...(patch.keybind === undefined ? {} : { auto_curve_keybind: patch.keybind }),
      ...(patch.mode === undefined ? {} : { auto_curve_mode: patch.mode }),
      ...(patch.notify === undefined ? {} : { auto_curve_notify: patch.notify }),

    };

  }

  return {

    ...(patch.enabled === undefined ? {} : { humanizer_enabled: patch.enabled }),
    ...(patch.keybind === undefined ? {} : { humanizer_keybind: patch.keybind }),
    ...(patch.mode === undefined ? {} : { humanizer_mode: patch.mode }),
    ...(patch.notify === undefined ? {} : { humanizer_notify: patch.notify }),

  };

}

function main_binding(settings: bladeball_auto_parry_settings): bound_feature_settings {

  return {

    enabled: settings.enabled,
    keybind: settings.keybind,
    mode: settings.mode,
    notify: settings.notify,

  };

}

function __UnavailableDetection({ label, description }: { label: string; description: string }) {

  return (

    <__Row description={"Unavailable: " + description} label={label}>
      <__Toggle checked={false} disabled label={label + " unavailable"} on_change={() => undefined} />
    </__Row>

  );

}

function __BladeBallAbilityDetection({ disabled, settings, save }: {

  disabled: boolean;
  settings: bladeball_auto_parry_settings;
  save: (patch: bladeball_patch<bladeball_auto_parry_settings>, delayed?: boolean) => void;

}) {

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="ability-detection" data-layout="grouped-rows">
      <__SettingsGroup label="Supported Protection">
        <__Card>
          <__BladeBallBoundControl binding={settings.singularity_check} description="Suppress normal parry decisions while the verified singularity gate is active" disabled={disabled} label="Singularity Check" on_change={(singularity_check) => save({ singularity_check })} />
          <__BladeBallBoundControl binding={settings.cooldown_protection} description="Use the protected Q input path while the normal block is cooling down" disabled={disabled} label="Cooldown Protection" on_change={(cooldown_protection) => save({ cooldown_protection })} />
          <__BladeBallBoundControl binding={settings.aerodynamic_slash_detection} description="Hold normal parry during the recovered Tornado and AeroDynamicSlashVFX protection window" disabled={disabled} label="Aerodynamic Slash Detection" on_change={(aerodynamic_slash_detection) => save({ aerodynamic_slash_detection })} />
          <__BladeBallBoundControl binding={settings.anti_phantom} description="React once when an exact Runtime transmission marker owns a WeldConstraint" disabled={disabled} label="Anti Phantom" on_change={(anti_phantom) => save({ anti_phantom })} />
          <__Row description="Choose the bounded response used for the recovered Phantom marker" label="Protection Type"><__Select disabled={disabled || !settings.anti_phantom.enabled} label="Anti Phantom protection" on_change={(value) => save({ anti_phantom_mode: option_value(__anti_phantom_labels, value, "teleport") })} options={Object.values(__anti_phantom_labels)} value={__anti_phantom_labels[settings.anti_phantom_mode]} /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Awaiting Game Evidence">
        <__Card>
          <__UnavailableDetection description="the exact reference build has no Dribble gameplay consumer" label="Dribble Detection" />
          <__UnavailableDetection description="the exact reference build has no Bounty gameplay consumer" label="Bounty Detection" />
          <__UnavailableDetection description="the exact reference build merges Telekinesis into a zero-speed curve branch instead of detecting the ability" label="Telekinesis Detection" />
          <__UnavailableDetection description="the exact reference build merges Freeze into a zero-speed curve branch instead of detecting the ability" label="Freeze Detection" />
          <__UnavailableDetection description="the exact reference build merges Martyrdom into a zero-speed curve branch instead of detecting the ability" label="Martyrdom Detection" />
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __BladeBallAutoCurve({ disabled, settings, save }: {

  disabled: boolean;
  settings: bladeball_auto_parry_settings;
  save: (patch: bladeball_patch<bladeball_auto_parry_settings>, delayed?: boolean) => void;

}) {

  const binding = flat_binding(settings, "auto_curve");

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="auto-curve" data-layout="grouped-rows">
      <__SettingsGroup label="Auto Curve">
        <__Card>
          <__BladeBallBoundControl binding={binding} description="Curve the camera only after Auto Parry commits a valid input" disabled={disabled} label="Auto Curve" on_change={(patch) => save(binding_patch("auto_curve", patch))} />
          <__Row description="Require the Auto Curve keybind instead of keeping the selected curve active" label="Hotkey Mode"><__Toggle checked={settings.hotkey_mode} disabled={disabled} label="Auto Curve hotkey mode" on_change={(hotkey_mode) => save({ hotkey_mode })} /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Curve Settings">
        <__Card>
          <__Row description="Choose the camera movement pattern used by the current runtime" label="Curve Mode"><__Select disabled={disabled} label="Curve mode" on_change={(value) => save({ curve_mode: option_value(__curve_labels, value, "random") })} options={Object.values(__curve_labels)} value={__curve_labels[settings.curve_mode]} /></__Row>
          <__Row description="Horizontal angle used by the curve generator" label="Curve Angle"><__Slider disabled={disabled} label="Curve angle" max={180} min={-180} on_change={(curve_angle) => save({ curve_angle }, true)} step={1} suffix="°" value={settings.curve_angle} /></__Row>
          <__Row description="Vertical mouse delta used by Backwards mode" label="Backwards Y"><__Slider disabled={disabled} label="Backwards Y" max={100} min={-100} on_change={(backwards_y) => save({ backwards_y }, true)} step={1} suffix="" value={settings.backwards_y} /></__Row>
          <__Row description="Vertical mouse delta used by Accelerated mode" label="Accelerated Y"><__Slider disabled={disabled} label="Accelerated Y" max={100} min={-100} on_change={(accelerated_y) => save({ accelerated_y }, true)} step={1} suffix="" value={settings.accelerated_y} /></__Row>
          <__Row description="Scale camera movement against the Roblox camera sensitivity" label="Camera Sensitivity"><__Slider disabled={disabled} label="Camera sensitivity" max={10} min={0.1} on_change={(camera_sensitivity) => save({ camera_sensitivity }, true)} step={0.1} suffix="x" value={settings.camera_sensitivity} /></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __BladeBallAutoParry({ disabled, settings, save }: {

  disabled: boolean;
  settings: bladeball_auto_parry_settings;
  save: (patch: bladeball_patch<bladeball_auto_parry_settings>, delayed?: boolean) => void;

}) {

  const humanizer = flat_binding(settings, "humanizer");

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="auto-parry" data-layout="grouped-rows">
      <__SettingsGroup label="Auto Parry">
        <__Card>
          <__BladeBallBoundControl binding={main_binding(settings)} description="Anticipate a confirmed local-target ball approach and send one bounded parry input" disabled={disabled} label="Auto Parry" on_change={save} />
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Parry Settings">
        <__Card>
          <__Row description="Choose the physical input sent when the parry window is confirmed" label="Parry Type"><__Select disabled={disabled} label="Parry type" on_change={(value) => save({ parry_type: option_value(__parry_labels, value, "keyboard") })} options={Object.values(__parry_labels)} value={__parry_labels[settings.parry_type]} /></__Row>
          <__Row description="Keyboard key sent when Parry Type is Keyboard" label="Game Parry Key"><__Keybind disabled={disabled || settings.parry_type !== "keyboard"} label="Game parry key" on_change={(game_parry_key) => save({ game_parry_key })} value={settings.game_parry_key} /></__Row>
          <__Row description="Scale the accepted timing window without bypassing target and trajectory gates" label="Accuracy"><__Slider disabled={disabled} label="Parry accuracy" max={100} min={0} on_change={(accuracy) => save({ accuracy }, true)} step={1} suffix="%" value={settings.accuracy} /></__Row>
          <__Row description="Scale recovered speed, distance, and ping timing" label="Curve Multiplier"><__Slider disabled={disabled} label="Curve multiplier" max={5} min={0.1} on_change={(curve_multiplier) => save({ curve_multiplier }, true)} step={0.01} suffix="x" value={settings.curve_multiplier} /></__Row>
          <__Row description="Reject unsafe directional changes before dispatching the parry" label="Dot Protection"><__Toggle checked={settings.dot_protection} disabled={disabled} label="Dot protection enabled" on_change={(dot_protection) => save({ dot_protection })} /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Humanizer">
        <__Card>
          <__BladeBallBoundControl binding={humanizer} description="Apply a bounded per-pass distance offset to the timing decision" disabled={disabled} label="Humanized Timing" on_change={(patch) => save(binding_patch("humanizer", patch))} />
          <__Row description="Minimum and maximum distance offsets applied by the humanizer" label="Distance Range"><__RangeSlider disabled={disabled || !settings.humanizer_enabled} label="Humanizer distance range" max={30} min={-20} on_change={([humanizer_distance_min, humanizer_distance_max]) => save({ humanizer_distance_min, humanizer_distance_max }, true)} step={1} suffix=" studs" value={[settings.humanizer_distance_min, settings.humanizer_distance_max]} /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Protection">
        <__Card>
          <__BladeBallBoundControl binding={settings.singularity_check} description="Suppress normal parry decisions while the verified singularity gate is active" disabled={disabled} label="Singularity Check" on_change={(singularity_check) => save({ singularity_check })} />
          <__BladeBallBoundControl binding={settings.cooldown_protection} description="Use the protected Q input path while the normal block is cooling down" disabled={disabled} label="Cooldown Protection" on_change={(cooldown_protection) => save({ cooldown_protection })} />
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Curve Randomization">
        <__Card>
          <__BladeBallBoundControl binding={settings.randomized_curve_multiplier} description="Choose one timing multiplier per ball pass and keep it stable until rearm" disabled={disabled} label="Randomized Curve Multiplier" on_change={(randomized_curve_multiplier) => save({ randomized_curve_multiplier })} />
          <__Row description="Lowest and highest timing multipliers available to the randomizer" label="Multiplier Range"><__RangeSlider disabled={disabled || !settings.randomized_curve_multiplier.enabled} label="Curve multiplier range" max={5} min={0.1} on_change={([min_curve_multiplier, max_curve_multiplier]) => save({ min_curve_multiplier, max_curve_multiplier }, true)} step={0.01} suffix="x" value={[settings.min_curve_multiplier, settings.max_curve_multiplier]} /></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __BladeBallAutoParryPage({ page, store }: { page: "blade_ability_detection" | "blade_auto_curve" | "blade_auto_parry"; store?: settings_store | undefined }) {

  const { settings: blade, snapshot, notice, hide_notice } = use_bladeball(store);
  const settings = blade?.auto_parry ?? __auto_parry_defaults;
  const disabled = snapshot.loading || !store || !blade?.auto_parry;

  function save(patch: bladeball_patch<bladeball_auto_parry_settings>, delayed = false) {

    if (disabled || !store) return;
    const update = { auto_parry: patch };

    if (delayed) store.queue_slider(update);
    else void store.update(update);

  }

  const content = page === "blade_ability_detection"
    ? <__BladeBallAbilityDetection disabled={disabled} save={save} settings={settings} />
    : page === "blade_auto_curve"
      ? <__BladeBallAutoCurve disabled={disabled} save={save} settings={settings} />
      : <__BladeBallAutoParry disabled={disabled} save={save} settings={settings} />;

  return (

    <div className="flex w-full flex-col gap-6">
      <AnimatePresence>
        {notice && <__Notice description={notice} on_close={hide_notice} title="Auto Parry settings unavailable" tone="warning" />}
      </AnimatePresence>
      {content}
    </div>

  );

}

/**begin blade ball combat */
export function __BladeBallCombat({ page, store }: { page: bladeball_combat_page; store?: settings_store | undefined }) {

  return page === "blade_auto_parry" || page === "blade_auto_curve" || page === "blade_ability_detection"
    ? <__BladeBallAutoParryPage page={page} store={store} />
    : <__BladeBallTrigger ability={page === "blade_ability_triggerbot"} store={store} />;

}
