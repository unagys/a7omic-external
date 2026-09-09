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
import { __BladeBallBoundControl } from "./__bladeball_controls";
import { __BladeBallTrigger } from "./__bladeball_trigger";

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

  aerodynamic_slash_detection: boolean;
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

  aerodynamic_slash_detection: true,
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

  function save(values: bladeball_auto_parry_patch) {

    if (!store || __disabled) return;
    void store.update({ blade_ball: { auto_parry: values } });

  }

  const __main_binding: bound_feature_settings = {

    enabled: settings.enabled,
    keybind: settings.keybind,
    mode: settings.mode,
    notify: settings.notify,

  };

  if (page === "blade_ability_detection") {

    return <__BladeBallAbilityDetection settings={settings} notice={notice} disabled={__disabled} on_close={() => set_notice_hidden(true)} save={save} />;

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
            <__SettingRow description="Raw vertical counts used by Backwards mode" label="Backwards Y"><__Slider disabled={__disabled || !settings.auto_curve.customize_angle} label="Backwards Y" max={2000} min={-2000} on_change={(backwards_y) => save({ auto_curve: { backwards_y } })} step={1} suffix=" counts" value={settings.auto_curve.backwards_y} /></__SettingRow>
            <__SettingRow description="Raw vertical counts used by Accelerated mode" label="Accelerated Y"><__Slider disabled={__disabled || !settings.auto_curve.customize_angle} label="Accelerated Y" max={2000} min={-2000} on_change={(accelerated_y) => save({ auto_curve: { accelerated_y } })} step={1} suffix=" counts" value={settings.auto_curve.accelerated_y} /></__SettingRow>
            <__SettingRow description="Scale movement against the Roblox camera sensitivity" label="Camera Sensitivity"><__Slider disabled={__disabled} label="Camera sensitivity" max={2} min={0.01} on_change={(camera_sensitivity) => save({ auto_curve: { camera_sensitivity } })} step={0.01} suffix="x" value={settings.auto_curve.camera_sensitivity} /></__SettingRow>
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
          <__BladeBallBoundControl binding={__main_binding} description="Anticipate a confirmed approach and rearm when the ball travels away and returns" disabled={__disabled} label="Auto Parry" on_change={save} />
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Parry Settings">
        <__Card>
          <__SettingRow description="Choose the physical input sent when the parry window is confirmed" label="Parry Type"><__Select disabled={__disabled} label="Parry type" on_change={(value) => save({ parry_type: option_value(__parry_type_labels, value, "keyboard") })} options={Object.values(__parry_type_labels)} value={__parry_type_labels[settings.parry_type]} /></__SettingRow>
          <__SettingRow description="Scale the recovered speed, distance, and ping trigger window" label="Curve Multiplier"><__Slider disabled={__disabled} label="Curve multiplier" max={3} min={0.1} on_change={(curve_multiplier) => save({ curve_multiplier })} step={0.01} suffix="x" value={settings.curve_multiplier} /></__SettingRow>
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
          <__BladeBallBoundControl binding={settings.randomized_curve_multiplier} description="Choose one timing multiplier per ball pass and keep it steady until the next return" disabled={__disabled} label="Randomized Curve Multiplier" on_change={(randomized_curve_multiplier) => save({ randomized_curve_multiplier })} />
          <__SettingRow description="Lowest multiplier available to the randomized window" label="Minimum Multiplier"><__Slider disabled={__disabled || !settings.randomized_curve_multiplier.enabled} label="Minimum curve multiplier" max={settings.max_curve_multiplier} min={0.1} on_change={(min_curve_multiplier) => save({ min_curve_multiplier })} step={0.01} suffix="x" value={settings.min_curve_multiplier} /></__SettingRow>
          <__SettingRow description="Highest multiplier available to the randomized window" label="Maximum Multiplier"><__Slider disabled={__disabled || !settings.randomized_curve_multiplier.enabled} label="Maximum curve multiplier" max={3} min={settings.min_curve_multiplier} on_change={(max_curve_multiplier) => save({ max_curve_multiplier })} step={0.01} suffix="x" value={settings.max_curve_multiplier} /></__SettingRow>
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

  return page === "blade_auto_parry" || page === "blade_auto_curve" || page === "blade_ability_detection" ? <__BladeBallAutoParryPage page={page} store={store} /> : <__BladeBallTrigger ability={page === "blade_ability_triggerbot"} store={store} />;

}

function __BladeBallAbilityDetection({ settings, notice, disabled, on_close, save }: {

  settings: bladeball_auto_parry_settings;
  notice: notice_state | null;
  disabled: boolean;
  on_close: () => void;
  save: (patch: bladeball_auto_parry_patch) => void;

}) {

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="ability-detection" data-layout="grouped-rows">
      <AnimatePresence>
        {notice && <__Notice description={notice.description} key={notice.title} on_close={on_close} title={notice.title} tone="warning" />}
      </AnimatePresence>
      <__SettingsGroup label="Detectors">
        <__Card>
          <__BladeBallBoundControl binding={settings.singularity_check} description="Use the same persisted singularity gate as Auto Parry" disabled={disabled} label="Singularity Check" on_change={(singularity_check) => save({ singularity_check })} />
          <__BladeBallBoundControl binding={settings.cooldown_protection} description="Use the same persisted cooldown Q protection as Auto Parry" disabled={disabled} label="Cooldown Protection" on_change={(cooldown_protection) => save({ cooldown_protection })} />
          <__BladeBallDetectionRow checked={false} description="Unavailable: no same-generation Dribble gameplay method was recovered" disabled label="Dribble Detection" on_change={() => undefined} />
          <__BladeBallDetectionRow checked={false} description="Unavailable: no same-generation Bounty gameplay method was recovered" disabled label="Bounty Detection" on_change={() => undefined} />
          <__BladeBallDetectionRow checked={settings.aerodynamic_slash_detection} description="Hold parry during the Aerodynamic Slash protection window" disabled={disabled} label="Aerodynamic Slash Detection" on_change={(aerodynamic_slash_detection) => save({ aerodynamic_slash_detection })} />
          <__BladeBallDetectionRow checked={settings.stationary_ball_protection} description="Allow an exact-zero-speed local-target realBall past curve rejection" disabled={disabled} label="Stationary Ball Protection" on_change={(stationary_ball_protection) => save({ stationary_ball_protection })} />
          <__BladeBallBoundControl binding={settings.anti_phantom.binding} description="Use the selected protection when Anti Phantom is recognized" disabled={disabled} label="Anti Phantom" on_change={(binding) => save({ anti_phantom: { binding } })} />
          <__SettingRow description="Action used by the Anti Phantom protection" label="Protection Type"><__Select disabled={disabled} label="Anti Phantom protection" on_change={(value) => save({ anti_phantom: { protection_type: option_value(__anti_phantom_labels, value, "teleport") } })} options={Object.values(__anti_phantom_labels)} value={__anti_phantom_labels[settings.anti_phantom.protection_type]} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
