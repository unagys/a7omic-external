import { AnimatePresence } from "motion/react";
import { useEffect, useState, useSyncExternalStore } from "react";

import {
  __SettingsKeybind as __Keybind,
  __SettingsNotice as __Notice,
  __SettingsSelect as __Select,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __SettingRow,
} from "../components/__settings_frame";
import type { settings_snapshot, settings_store } from "../lib/__settings_state";
import type { bound_feature_settings, feature_mode } from "../lib/__universal";

export type bladeball_combat_page =
  | "blade_ability_detection"
  | "blade_ability_triggerbot"
  | "blade_auto_curve"
  | "blade_auto_parry"
  | "blade_triggerbot";

type feature_control_props = {

  description: string;
  disabled?: boolean;
  enabled: boolean;
  keybind: string;
  label: string;
  mode: string;
  mode_options?: readonly string[];
  on_enabled_change: (value: boolean) => void;
  on_keybind_change: (value: string) => void;
  on_mode_change: (value: string) => void;

};

type detection_key =
  | "aerodynamic_slash"
  | "bounty"
  | "cooldown"
  | "dribble"
  | "singularity";

const __detection_items: readonly { description: string; key: detection_key; label: string }[] = [

  { description: "Pause the detector when the ball enters a singularity state", key: "singularity", label: "Singularity Check" },
  { description: "Protect the input window while the block cooldown is active", key: "cooldown", label: "Cooldown Protection" },
  { description: "Recognize a dribble before committing to the input", key: "dribble", label: "Dribble Detection" },
  { description: "Recognize the bounty ability timing state", key: "bounty", label: "Bounty Detection" },
  { description: "Recognize the aerodynamic slash timing state", key: "aerodynamic_slash", label: "Aerodynamic Slash Detection" },

] as const;

type bladeball_parry_type = "keyboard" | "mouse";
type bladeball_auto_curve_mode = "accelerated" | "backwards" | "randomized";
type bladeball_anti_phantom_protection = "teleport" | "use_ability";

type bladeball_anti_phantom_settings = {

  binding: bound_feature_settings;
  protection_type: bladeball_anti_phantom_protection;

};

type bladeball_auto_curve_settings = {

  accelerated_y: number;
  backwards_y: number;
  binding: bound_feature_settings;
  camera_sensitivity: number;
  customize_angle: boolean;
  mode: bladeball_auto_curve_mode;

};

type bladeball_auto_parry_settings = {

  anti_phantom: bladeball_anti_phantom_settings;
  auto_curve: bladeball_auto_curve_settings;
  cooldown_protection: bound_feature_settings;
  curve_multiplier: number;
  dot_protection: boolean;
  enabled: boolean;
  keybind: number;
  max_curve_multiplier: number;
  min_curve_multiplier: number;
  mode: feature_mode;
  notify: boolean;
  parry_key: number;
  parry_type: bladeball_parry_type;
  randomized_curve_multiplier: bound_feature_settings;
  singularity_check: bound_feature_settings;
  stationary_ball_protection: boolean;

};

type bladeball_auto_curve_patch = Partial<Omit<bladeball_auto_curve_settings, "binding">> & {

  binding?: Partial<bound_feature_settings>;

};

type bladeball_auto_parry_patch = Partial<Omit<bladeball_auto_parry_settings, "anti_phantom" | "auto_curve" | "cooldown_protection" | "randomized_curve_multiplier" | "singularity_check">> & {

  anti_phantom?: Partial<Omit<bladeball_anti_phantom_settings, "binding">> & { binding?: Partial<bound_feature_settings> };
  auto_curve?: bladeball_auto_curve_patch;
  cooldown_protection?: Partial<bound_feature_settings>;
  randomized_curve_multiplier?: Partial<bound_feature_settings>;
  singularity_check?: Partial<bound_feature_settings>;

};

type notice_state = {

  description: string;
  title: string;

};

const __mode_labels: Record<feature_mode, string> = {

  hold: "Hold",
  toggle: "Toggle",

};

const __parry_type_labels: Record<bladeball_parry_type, string> = {

  keyboard: "Keyboard",
  mouse: "Mouse",

};

const __curve_mode_labels: Record<bladeball_auto_curve_mode, string> = {

  accelerated: "Accelerated",
  backwards: "Backwards",
  randomized: "Randomized",

};

const __anti_phantom_labels: Record<bladeball_anti_phantom_protection, string> = {

  teleport: "Teleport",
  use_ability: "Use Ability",

};

const __bound_defaults: bound_feature_settings = {

  enabled: false,
  keybind: 0,
  mode: "hold",
  notify: false,

};

const __auto_parry_defaults: bladeball_auto_parry_settings = {

  anti_phantom: {

    binding: { ...__bound_defaults },
    protection_type: "teleport",

  },
  auto_curve: {

    accelerated_y: 450,
    backwards_y: 350,
    binding: { ...__bound_defaults, mode: "hold" },
    camera_sensitivity: 0.2,
    customize_angle: false,
    mode: "backwards",

  },
  cooldown_protection: { ...__bound_defaults },
  curve_multiplier: 1,
  dot_protection: false,
  enabled: false,
  keybind: 0,
  max_curve_multiplier: 1,
  min_curve_multiplier: 0.65,
  mode: "hold",
  notify: false,
  parry_key: 0x46,
  parry_type: "keyboard",
  randomized_curve_multiplier: { ...__bound_defaults },
  singularity_check: { ...__bound_defaults, enabled: true },
  stationary_ball_protection: false,

};

const __empty_snapshot: settings_snapshot = {

  error: null,
  loading: false,
  pending_fields: [],
  revision: 0,
  save_state: "idle",
  state: null,

};

function __subscribe() {

  return () => undefined;

}

function __snapshot() {

  return __empty_snapshot;

}

function read_auto_parry(snapshot: settings_snapshot) {

  const __blade = snapshot.state?.settings.blade_ball as { auto_parry?: bladeball_auto_parry_settings } | undefined;

  return __blade?.auto_parry ?? null;

}

function option_value<value_type extends string>(labels: Record<value_type, string>, label: string, fallback: value_type) {

  return (Object.entries(labels).find(([, value]) => value === label)?.[0] ?? fallback) as value_type;

}

function __BladeBallBoundControl({ binding, description, disabled = false, label, on_change }: {

  binding: bound_feature_settings;
  description: string;
  disabled?: boolean;
  label: string;
  on_change: (patch: Partial<bound_feature_settings>) => void;

}) {

  return (

    <__SettingRow description={description} label={label}>
      <div aria-label={`${label} binding controls`} className="flex items-center justify-end gap-2">
        <__Select disabled={disabled} label={`${label} activation mode`} on_change={(value) => on_change({ mode: option_value(__mode_labels, value, "toggle") })} options={Object.values(__mode_labels)} value={__mode_labels[binding.mode]} />
        <__Keybind disabled={disabled} label={`${label} keybind`} on_change={(keybind) => on_change({ keybind })} value={binding.keybind} />
        <__Toggle checked={binding.enabled} disabled={disabled} label={`${label} enabled`} on_change={(enabled) => on_change({ enabled })} />
      </div>
    </__SettingRow>

  );

}

function __BladeBallAutoParryPage({ page, store }: { page: "blade_ability_detection" | "blade_auto_curve" | "blade_auto_parry"; store?: settings_store | undefined }) {

  const __state    = useSyncExternalStore(store?.subscribe ?? __subscribe, store?.get_snapshot ?? __snapshot, store?.get_snapshot ?? __snapshot);
  const __settings = read_auto_parry(__state);
  const __disabled = __settings === null || __state.loading;
  const settings   = __settings ?? __auto_parry_defaults;
  const [notice_hidden, set_notice_hidden] = useState(false);

  useEffect(() => {

    set_notice_hidden(false);

  }, [__state.error]);

  const notice: notice_state | null = __state.error && !notice_hidden ? {

    description: __state.error,
    title: "Auto Parry settings unavailable",

  } : null;

  function save(values: bladeball_auto_parry_patch, delayed = false) {

    if (!store || __disabled) return;
    const patch = { blade_ball: { auto_parry: values } };

    if (delayed) {

      store.queue_slider(patch);
      return;

    }

    void store.update(patch);

  }

  const __main_binding: bound_feature_settings = {

    enabled: settings.enabled,
    keybind: settings.keybind,
    mode: settings.mode,
    notify: settings.notify,

  };

  if (page === "blade_ability_detection") {

    return <__BladeBallOtherCombat anti_phantom={settings.anti_phantom} anti_phantom_notice={notice} disabled={__disabled} on_anti_phantom_change={(anti_phantom) => save({ anti_phantom })} on_anti_phantom_notice_close={() => set_notice_hidden(true)} on_stationary_ball_protection_change={(stationary_ball_protection) => save({ stationary_ball_protection })} page={page} stationary_ball_protection={settings.stationary_ball_protection} />;

  }

  if (page === "blade_auto_curve") {

    return (

      <div className="flex w-full flex-col gap-6" data-blade-ball-page="auto-curve" data-layout="grouped-rows">
        <AnimatePresence>
          {notice && <__Notice description={notice.description} key={notice.title} on_close={() => set_notice_hidden(true)} title={notice.title} tone="warning" />}
        </AnimatePresence>

        <__SettingsGroup label="Auto Curve">
          <__Card>
            <__BladeBallBoundControl binding={settings.auto_curve.binding} description="Curve the camera only when Auto Parry commits a valid input" disabled={__disabled} label="Auto Curve" on_change={(binding) => save({ auto_curve: { binding } })} />
          </__Card>
        </__SettingsGroup>

        <__SettingsGroup label="Curve Settings">
          <__Card>
            <__SettingRow description="Choose the movement pattern used around the parry" label="Curve Mode"><__Select disabled={__disabled} label="Curve mode" on_change={(value) => save({ auto_curve: { mode: option_value(__curve_mode_labels, value, "backwards") } })} options={Object.values(__curve_mode_labels)} value={__curve_mode_labels[settings.auto_curve.mode]} /></__SettingRow>
            <__SettingRow description="Use the configured raw vertical counts" label="Customize Angle"><__Toggle checked={settings.auto_curve.customize_angle} disabled={__disabled} label="Customize angle enabled" on_change={(customize_angle) => save({ auto_curve: { customize_angle } })} /></__SettingRow>
            <__SettingRow description="Raw vertical counts used by Backwards mode" label="Backwards Y"><__Slider disabled={__disabled || !settings.auto_curve.customize_angle} label="Backwards Y" max={2000} min={-2000} on_change={(backwards_y) => save({ auto_curve: { backwards_y } }, true)} step={1} suffix=" counts" value={settings.auto_curve.backwards_y} /></__SettingRow>
            <__SettingRow description="Raw vertical counts used by Accelerated mode" label="Accelerated Y"><__Slider disabled={__disabled || !settings.auto_curve.customize_angle} label="Accelerated Y" max={2000} min={-2000} on_change={(accelerated_y) => save({ auto_curve: { accelerated_y } }, true)} step={1} suffix=" counts" value={settings.auto_curve.accelerated_y} /></__SettingRow>
            <__SettingRow description="Scale movement against the Roblox camera sensitivity" label="Camera Sensitivity"><__Slider disabled={__disabled} label="Camera sensitivity" max={2} min={0.01} on_change={(camera_sensitivity) => save({ auto_curve: { camera_sensitivity } }, true)} step={0.01} suffix="x" value={settings.auto_curve.camera_sensitivity} /></__SettingRow>
          </__Card>
        </__SettingsGroup>
      </div>

    );

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="auto-parry" data-layout="grouped-rows">
      <AnimatePresence>
        {notice && <__Notice description={notice.description} key={notice.title} on_close={() => set_notice_hidden(true)} title={notice.title} tone="warning" />}
      </AnimatePresence>

      <__SettingsGroup label="Auto Parry">
        <__Card>
          <__BladeBallBoundControl binding={__main_binding} description="Parry the active real ball when its timing window reaches you" disabled={__disabled} label="Auto Parry" on_change={save} />
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Parry Settings">
        <__Card>
          <__SettingRow description="Choose the physical input sent when the parry window is confirmed" label="Parry Type"><__Select disabled={__disabled} label="Parry type" on_change={(value) => save({ parry_type: option_value(__parry_type_labels, value, "keyboard") })} options={Object.values(__parry_type_labels)} value={__parry_type_labels[settings.parry_type]} /></__SettingRow>
          <__SettingRow description="Scale the recovered speed, distance, and ping trigger window" label="Curve Multiplier"><__Slider disabled={__disabled} label="Curve multiplier" max={3} min={0.1} on_change={(curve_multiplier) => save({ curve_multiplier }, true)} step={0.01} suffix="x" value={settings.curve_multiplier} /></__SettingRow>
          <__SettingRow description="Reject unsafe directional changes before dispatching the parry" label="Dot Protection"><__Toggle checked={settings.dot_protection} disabled={__disabled} label="Dot protection enabled" on_change={(dot_protection) => save({ dot_protection })} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Protection">
        <__Card>
          <__BladeBallBoundControl binding={settings.singularity_check} description="Hold parry while a singularity or tornado state owns the ball" disabled={__disabled} label="Singularity Check" on_change={(singularity_check) => save({ singularity_check })} />
          <__BladeBallBoundControl binding={settings.cooldown_protection} description="Use the protected input path while the normal block is cooling down" disabled={__disabled} label="Cooldown Protection" on_change={(cooldown_protection) => save({ cooldown_protection })} />
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Curve Randomization">
        <__Card>
          <__BladeBallBoundControl binding={settings.randomized_curve_multiplier} description="Sample one multiplier per ball generation from the configured range" disabled={__disabled} label="Randomized Curve Multiplier" on_change={(randomized_curve_multiplier) => save({ randomized_curve_multiplier })} />
          <__SettingRow description="Lowest multiplier available to the randomized window" label="Minimum Multiplier"><__Slider disabled={__disabled || !settings.randomized_curve_multiplier.enabled} label="Minimum curve multiplier" max={settings.max_curve_multiplier} min={0.1} on_change={(min_curve_multiplier) => save({ min_curve_multiplier }, true)} step={0.01} suffix="x" value={settings.min_curve_multiplier} /></__SettingRow>
          <__SettingRow description="Highest multiplier available to the randomized window" label="Maximum Multiplier"><__Slider disabled={__disabled || !settings.randomized_curve_multiplier.enabled} label="Maximum curve multiplier" max={3} min={settings.min_curve_multiplier} on_change={(max_curve_multiplier) => save({ max_curve_multiplier }, true)} step={0.01} suffix="x" value={settings.max_curve_multiplier} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

export function __BladeBallFeatureControl({ description, disabled = false, enabled, keybind, label, mode, mode_options = ["Toggle", "Hold"], on_enabled_change, on_keybind_change, on_mode_change }: feature_control_props) {

  return (

    <__SettingRow description={description} label={label}>
      <div className="flex items-center gap-2">
        <__Select disabled={disabled} label={`${label} activation mode`} on_change={on_mode_change} options={mode_options} value={mode} />
        <__Keybind disabled={disabled} label={`${label} keybind`} on_change={on_keybind_change} value={keybind} />
        <__Toggle checked={disabled ? false : enabled} disabled={disabled} label={`${label} enabled`} on_change={on_enabled_change} />
      </div>
    </__SettingRow>

  );

}

export function __BladeBallDetectionRow({ checked, description, disabled = false, label, on_change }: { checked: boolean; description: string; disabled?: boolean; label: string; on_change: (value: boolean) => void }) {

  return (

    <__SettingRow description={description} label={label}>
      <__Toggle checked={disabled ? false : checked} disabled={disabled} label={`${label} enabled`} on_change={on_change} />
    </__SettingRow>

  );

}

/**begin blade ball combat */
export function __BladeBallCombat({ page, store }: { page: bladeball_combat_page; store?: settings_store | undefined }) {

  return page === "blade_auto_parry" || page === "blade_auto_curve" || page === "blade_ability_detection" ? <__BladeBallAutoParryPage page={page} store={store} /> : <__BladeBallOtherCombat page={page} />;

}

function __BladeBallOtherCombat({ anti_phantom, anti_phantom_notice, disabled = false, on_anti_phantom_change, on_anti_phantom_notice_close, on_stationary_ball_protection_change, page, stationary_ball_protection }: {

  anti_phantom?: bladeball_anti_phantom_settings;
  anti_phantom_notice?: notice_state | null;
  disabled?: boolean;
  on_anti_phantom_change?: (patch: NonNullable<bladeball_auto_parry_patch["anti_phantom"]>) => void;
  on_anti_phantom_notice_close?: () => void;
  on_stationary_ball_protection_change?: (value: boolean) => void;
  page: bladeball_combat_page;
  stationary_ball_protection?: boolean;

}) {

  const [ability_detection_enabled, set_ability_detection_enabled]     = useState(false);
  const [ability_detection_keybind, set_ability_detection_keybind]     = useState("Q");
  const [ability_detection_mode, set_ability_detection_mode]           = useState("Hold");
  const [detections, set_detections]                                   = useState<Record<detection_key, boolean>>({

    aerodynamic_slash: true,
    bounty: false,
    cooldown: true,
    dribble: true,
    singularity: true,

  });
  const [triggerbot_enabled, set_triggerbot_enabled]                   = useState(false);
  const [triggerbot_keybind, set_triggerbot_keybind]                   = useState("F8");
  const [triggerbot_mode, set_triggerbot_mode]                         = useState("Hold");
  const [triggerbot_type, set_triggerbot_type]                         = useState("Keyboard");
  const [reaction_time, set_reaction_time]                             = useState(35);
  const [randomized_reaction, set_randomized_reaction]                 = useState(false);
  const [minimum_reaction, set_minimum_reaction]                       = useState(25);
  const [maximum_reaction, set_maximum_reaction]                       = useState(55);
  const [no_click_on_spawn, set_no_click_on_spawn]                     = useState(true);
  const [minimum_speed, set_minimum_speed]                             = useState(0);
  const [auto_turn_off_autoparry, set_auto_turn_off_autoparry]         = useState(false);
  const [ability_triggerbot_enabled, set_ability_triggerbot_enabled]   = useState(false);
  const [ability_triggerbot_keybind, set_ability_triggerbot_keybind]   = useState("Q");
  const [ability_triggerbot_mode, set_ability_triggerbot_mode]         = useState("Hold");
  const [ability_reaction_time, set_ability_reaction_time]             = useState(45);
  const [ability_randomized_reaction, set_ability_randomized_reaction] = useState(false);
  const [ability_minimum_reaction, set_ability_minimum_reaction]       = useState(35);
  const [ability_maximum_reaction, set_ability_maximum_reaction]       = useState(65);
  const [ability_no_click_on_spawn, set_ability_no_click_on_spawn]     = useState(true);
  const [ability_minimum_speed, set_ability_minimum_speed]             = useState(0);
  const [ability_auto_turn_off, set_ability_auto_turn_off]             = useState(false);

  function update_detection(key: detection_key, value: boolean) {

    set_detections((current) => ({ ...current, [key]: value }));

  }

  if (page === "blade_ability_detection") {

    const __anti_phantom = anti_phantom ?? __auto_parry_defaults.anti_phantom;
    const __stationary_ball_protection = stationary_ball_protection ?? __auto_parry_defaults.stationary_ball_protection;

    return (

      <div className="flex w-full flex-col gap-6" data-blade-ball-page="ability-detection" data-layout="grouped-rows">
        <AnimatePresence>
          {anti_phantom_notice && <__Notice description={anti_phantom_notice.description} key={anti_phantom_notice.title} on_close={() => on_anti_phantom_notice_close?.()} title={anti_phantom_notice.title} tone="warning" />}
        </AnimatePresence>
        <__SettingsGroup label="Ability Detection">
          <__Card>
            <__BladeBallFeatureControl description="Watch for ability-related timing states around the active ball" enabled={ability_detection_enabled} keybind={ability_detection_keybind} label="Ability Detection" mode={ability_detection_mode} on_enabled_change={set_ability_detection_enabled} on_keybind_change={set_ability_detection_keybind} on_mode_change={set_ability_detection_mode} />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Detectors">
          <__Card>
            {__detection_items.map(({ description, key, label }) => {

              const __unavailable = key === "dribble" || key === "bounty";

              return <__BladeBallDetectionRow checked={detections[key]} description={__unavailable ? `${label} is unavailable until its same-generation game signal is proven` : description} disabled={__unavailable} key={key} label={label} on_change={(value) => update_detection(key, value)} />;

            })}
            <__BladeBallDetectionRow checked={__stationary_ball_protection} description="Allow an exact-zero-speed local-target realBall past curve rejection" disabled={disabled} label="Stationary Ball Protection" on_change={(value) => on_stationary_ball_protection_change?.(value)} />
            <__BladeBallBoundControl binding={__anti_phantom.binding} description="Use the selected protection when Anti Phantom is recognized" disabled={disabled} label="Anti Phantom" on_change={(binding) => on_anti_phantom_change?.({ binding })} />
            <__SettingRow description="Action used by the Anti Phantom protection" label="Protection Type"><__Select disabled={disabled} label="Anti Phantom protection" on_change={(value) => on_anti_phantom_change?.({ protection_type: option_value(__anti_phantom_labels, value, "teleport") })} options={Object.values(__anti_phantom_labels)} value={__anti_phantom_labels[__anti_phantom.protection_type]} /></__SettingRow>
          </__Card>
        </__SettingsGroup>
      </div>

    );

  }

  if (page === "blade_triggerbot") {

    return (

      <div className="flex w-full flex-col gap-6" data-blade-ball-page="triggerbot" data-layout="grouped-rows">
        <__SettingsGroup label="Ball Trigger">
          <__Card>
            <__BladeBallFeatureControl description="React to an incoming ball after the configured timing delay" enabled={triggerbot_enabled} keybind={triggerbot_keybind} label="Triggerbot" mode={triggerbot_mode} on_enabled_change={set_triggerbot_enabled} on_keybind_change={set_triggerbot_keybind} on_mode_change={set_triggerbot_mode} />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Timing">
          <__Card>
            <__SettingRow description="Select the input used by Triggerbot" label="Parry Type"><__Select label="Triggerbot parry type" on_change={set_triggerbot_type} options={["Keyboard", "Mouse", "Use Ability"]} value={triggerbot_type} /></__SettingRow>
            <__SettingRow description="Set the default reaction delay" label="Reaction Time"><__Slider label="Reaction time" max={150} on_change={set_reaction_time} suffix=" ms" value={reaction_time} /></__SettingRow>
            <__SettingRow description="Randomize the reaction delay between two bounds" label="Randomized Reaction"><__Toggle checked={randomized_reaction} label="Randomized reaction enabled" on_change={set_randomized_reaction} /></__SettingRow>
            <__SettingRow description="Lower bound used by randomized reaction" label="Minimum Reaction"><__Slider disabled={!randomized_reaction} label="Minimum reaction" max={150} on_change={set_minimum_reaction} suffix=" ms" value={minimum_reaction} /></__SettingRow>
            <__SettingRow description="Upper bound used by randomized reaction" label="Maximum Reaction"><__Slider disabled={!randomized_reaction} label="Maximum reaction" max={150} on_change={set_maximum_reaction} suffix=" ms" value={maximum_reaction} /></__SettingRow>
            <__SettingRow description="Avoid clicking during the spawn protection window" label="No Click on Spawn"><__Toggle checked={no_click_on_spawn} label="No click on spawn enabled" on_change={set_no_click_on_spawn} /></__SettingRow>
            <__SettingRow description="Ignore balls below this speed" label="Minimum Speed"><__Slider label="Minimum speed" max={300} on_change={set_minimum_speed} suffix="" value={minimum_speed} /></__SettingRow>
            <__SettingRow description="Disable Auto Parry when Triggerbot becomes active" label="Auto Turn Off Auto Parry"><__Toggle checked={auto_turn_off_autoparry} label="Auto turn off Auto Parry enabled" on_change={set_auto_turn_off_autoparry} /></__SettingRow>
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Detection">
          <__Card>
            <__BladeBallDetectionRow checked={detections.singularity} description="Skip the trigger while a singularity state is active" label="Singularity Detection" on_change={(value) => update_detection("singularity", value)} />
            <__BladeBallDetectionRow checked={false} description="Triggerbot Dribble is unavailable until its same-generation timing signal is proven" disabled label="Dribble Detection" on_change={() => undefined} />
          </__Card>
        </__SettingsGroup>
      </div>

    );

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="ability-triggerbot" data-layout="grouped-rows">
      <__SettingsGroup label="Ability Trigger">
        <__Card>
          <__BladeBallFeatureControl description="React with the ability input using the configured activation mode" enabled={ability_triggerbot_enabled} keybind={ability_triggerbot_keybind} label="Ability Triggerbot" mode={ability_triggerbot_mode} on_enabled_change={set_ability_triggerbot_enabled} on_keybind_change={set_ability_triggerbot_keybind} on_mode_change={set_ability_triggerbot_mode} />
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Timing">
        <__Card>
          <__SettingRow description="Set the default ability reaction delay" label="Reaction Time"><__Slider label="Ability reaction time" max={150} on_change={set_ability_reaction_time} suffix=" ms" value={ability_reaction_time} /></__SettingRow>
          <__SettingRow description="Randomize the ability reaction delay between two bounds" label="Randomized Reaction"><__Toggle checked={ability_randomized_reaction} label="Ability randomized reaction enabled" on_change={set_ability_randomized_reaction} /></__SettingRow>
          <__SettingRow description="Lower bound used by randomized ability reaction" label="Minimum Reaction"><__Slider disabled={!ability_randomized_reaction} label="Minimum ability reaction" max={150} on_change={set_ability_minimum_reaction} suffix=" ms" value={ability_minimum_reaction} /></__SettingRow>
          <__SettingRow description="Upper bound used by randomized ability reaction" label="Maximum Reaction"><__Slider disabled={!ability_randomized_reaction} label="Maximum ability reaction" max={150} on_change={set_ability_maximum_reaction} suffix=" ms" value={ability_maximum_reaction} /></__SettingRow>
          <__SettingRow description="Avoid clicking during the spawn protection window" label="No Click on Spawn"><__Toggle checked={ability_no_click_on_spawn} label="Ability no click on spawn enabled" on_change={set_ability_no_click_on_spawn} /></__SettingRow>
          <__SettingRow description="Ignore balls below this speed" label="Minimum Speed"><__Slider label="Minimum ability speed" max={300} on_change={set_ability_minimum_speed} suffix="" value={ability_minimum_speed} /></__SettingRow>
          <__SettingRow description="Disable Auto Parry when Ability Triggerbot becomes active" label="Auto Turn Off Auto Parry"><__Toggle checked={ability_auto_turn_off} label="Ability auto turn off Auto Parry enabled" on_change={set_ability_auto_turn_off} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
