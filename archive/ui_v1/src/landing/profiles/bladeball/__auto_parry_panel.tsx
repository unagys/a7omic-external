import { __CombatFeaturePanel } from "../../../components/settings/__combat_feature_panel";
import { __FeatureControl } from "../../../components/settings/__feature_control";
import { __RangeSlider } from "../../../components/controls/__range_slider";
import { __Select, type select_option } from "../../../components/controls/__select";
import { __Slider } from "../../../components/controls/__slider";
import { __Toggle } from "../../../components/controls/__toggle";
import type { auto_parry_settings, curve_mode, settings_patch } from "../../../lib/__types";

interface __auto_parry_panel_props {
  patch: (patch: settings_patch) => void;
  settings: auto_parry_settings;
}

const __parry_types: readonly select_option[] = [

  { label: "Keyboard", value: 0 },
  { label: "Mouse", value: 1 },

] as const;

const __curve_modes: readonly select_option[] = [

  { label: "Random", value: 0 },
  { label: "Accelerated", value: 1 },
  { label: "Backwards", value: 2 },
  { label: "High", value: 3 },

] as const;

const __anti_phantom_modes: readonly select_option[] = [

  { label: "Delay", value: 0 },
  { label: "Suppress", value: 1 },

] as const;

/**begin __auto_parry_panel */
export function __AutoParryPanel({ patch, settings }: __auto_parry_panel_props) {

  const curve_mode            = ["random", "accelerated", "backwards", "high"].indexOf(settings.curve_mode);
  const curve_multiplier_range = [settings.min_curve_multiplier, settings.max_curve_multiplier] as const;

  return (

    <__CombatFeaturePanel
      ability_detections={(
        <>
          <__FeatureControl
            checked={settings.dribble_detection.enabled}
            keybind={settings.dribble_detection.keybind}
            label="Dribble Detection"
            mode={settings.dribble_detection.mode}
            notify={settings.dribble_detection.notify}
            on_change={(enabled) => patch({ auto_parry: { dribble_detection: { enabled } } })}
            on_keybind_change={(keybind) => patch({ auto_parry: { dribble_detection: { keybind } } })}
            on_mode_change={(mode) => patch({ auto_parry: { dribble_detection: { mode } } })}
            on_notify_change={(notify) => patch({ auto_parry: { dribble_detection: { notify } } })}
          />
          <__FeatureControl
            checked={settings.bounty_detection.enabled}
            keybind={settings.bounty_detection.keybind}
            label="Bounty Detection"
            mode={settings.bounty_detection.mode}
            notify={settings.bounty_detection.notify}
            on_change={(enabled) => patch({ auto_parry: { bounty_detection: { enabled } } })}
            on_keybind_change={(keybind) => patch({ auto_parry: { bounty_detection: { keybind } } })}
            on_mode_change={(mode) => patch({ auto_parry: { bounty_detection: { mode } } })}
            on_notify_change={(notify) => patch({ auto_parry: { bounty_detection: { notify } } })}
          />
          <__FeatureControl
            checked={settings.aerodynamic_slash_detection.enabled}
            keybind={settings.aerodynamic_slash_detection.keybind}
            label="Aerodynamic Slash Detection"
            mode={settings.aerodynamic_slash_detection.mode}
            notify={settings.aerodynamic_slash_detection.notify}
            on_change={(enabled) => patch({ auto_parry: { aerodynamic_slash_detection: { enabled } } })}
            on_keybind_change={(keybind) => patch({ auto_parry: { aerodynamic_slash_detection: { keybind } } })}
            on_mode_change={(mode) => patch({ auto_parry: { aerodynamic_slash_detection: { mode } } })}
            on_notify_change={(notify) => patch({ auto_parry: { aerodynamic_slash_detection: { notify } } })}
          />
          <__FeatureControl
            checked={settings.telekinesis_detection.enabled}
            keybind={settings.telekinesis_detection.keybind}
            label="Telekinesis Detection"
            mode={settings.telekinesis_detection.mode}
            notify={settings.telekinesis_detection.notify}
            on_change={(enabled) => patch({ auto_parry: { telekinesis_detection: { enabled } } })}
            on_keybind_change={(keybind) => patch({ auto_parry: { telekinesis_detection: { keybind } } })}
            on_mode_change={(mode) => patch({ auto_parry: { telekinesis_detection: { mode } } })}
            on_notify_change={(notify) => patch({ auto_parry: { telekinesis_detection: { notify } } })}
          />
          <__FeatureControl
            checked={settings.freeze_detection.enabled}
            keybind={settings.freeze_detection.keybind}
            label="Freeze Detection"
            mode={settings.freeze_detection.mode}
            notify={settings.freeze_detection.notify}
            on_change={(enabled) => patch({ auto_parry: { freeze_detection: { enabled } } })}
            on_keybind_change={(keybind) => patch({ auto_parry: { freeze_detection: { keybind } } })}
            on_mode_change={(mode) => patch({ auto_parry: { freeze_detection: { mode } } })}
            on_notify_change={(notify) => patch({ auto_parry: { freeze_detection: { notify } } })}
          />
          <__FeatureControl
            checked={settings.martyrdom_detection.enabled}
            keybind={settings.martyrdom_detection.keybind}
            label="Martyrdom Detection"
            mode={settings.martyrdom_detection.mode}
            notify={settings.martyrdom_detection.notify}
            on_change={(enabled) => patch({ auto_parry: { martyrdom_detection: { enabled } } })}
            on_keybind_change={(keybind) => patch({ auto_parry: { martyrdom_detection: { keybind } } })}
            on_mode_change={(mode) => patch({ auto_parry: { martyrdom_detection: { mode } } })}
            on_notify_change={(notify) => patch({ auto_parry: { martyrdom_detection: { notify } } })}
          />
          <__FeatureControl
            checked={settings.anti_phantom.enabled}
            keybind={settings.anti_phantom.keybind}
            label="Anti Phantom"
            mode={settings.anti_phantom.mode}
            notify={settings.anti_phantom.notify}
            on_change={(enabled) => patch({ auto_parry: { anti_phantom: { enabled } } })}
            on_keybind_change={(keybind) => patch({ auto_parry: { anti_phantom: { keybind } } })}
            on_mode_change={(mode) => patch({ auto_parry: { anti_phantom: { mode } } })}
            on_notify_change={(notify) => patch({ auto_parry: { anti_phantom: { notify } } })}
          />
          <__Select
            label="Protection Type"
            on_change={(value) => patch({ auto_parry: { anti_phantom_mode: value === 0 ? "delay" : "suppress" } })}
            options={__anti_phantom_modes}
            value={settings.anti_phantom_mode === "delay" ? 0 : 1}
          />
        </>
      )}
      common_configuration={(
        <__Select
          label="Parry Type"
          note="Select the input method for parrying."
          on_change={(value) => patch({ auto_parry: { parry_type: value === 0 ? "keyboard" : "mouse" } })}
          options={__parry_types}
          value={settings.parry_type === "keyboard" ? 0 : 1}
        />
      )}
      configuration={(
        <>
          <__Toggle checked={settings.dot_protection} label="Dot Protection" on_change={(dot_protection) => patch({ auto_parry: { dot_protection } })} />
          <__FeatureControl
            checked={settings.singularity_check.enabled}
            keybind={settings.singularity_check.keybind}
            label="Singularity Check"
            mode={settings.singularity_check.mode}
            notify={settings.singularity_check.notify}
            on_change={(enabled) => patch({ auto_parry: { singularity_check: { enabled } } })}
            on_keybind_change={(keybind) => patch({ auto_parry: { singularity_check: { keybind } } })}
            on_mode_change={(mode) => patch({ auto_parry: { singularity_check: { mode } } })}
            on_notify_change={(notify) => patch({ auto_parry: { singularity_check: { notify } } })}
          />
          <__Slider label="Curve Multiplier" max={3} min={0.1} on_change={(curve_multiplier) => patch({ auto_parry: { curve_multiplier } })} step={0.01} value={settings.curve_multiplier} />
          <__FeatureControl
            checked={settings.cooldown_protection.enabled}
            keybind={settings.cooldown_protection.keybind}
            label="Cooldown Protection"
            mode={settings.cooldown_protection.mode}
            notify={settings.cooldown_protection.notify}
            on_change={(enabled) => patch({ auto_parry: { cooldown_protection: { enabled } } })}
            on_keybind_change={(keybind) => patch({ auto_parry: { cooldown_protection: { keybind } } })}
            on_mode_change={(mode) => patch({ auto_parry: { cooldown_protection: { mode } } })}
            on_notify_change={(notify) => patch({ auto_parry: { cooldown_protection: { notify } } })}
          />
          <__FeatureControl
            checked={settings.randomized_curve_multiplier.enabled}
            keybind={settings.randomized_curve_multiplier.keybind}
            label="Randomized Curve Multiplier"
            mode={settings.randomized_curve_multiplier.mode}
            notify={settings.randomized_curve_multiplier.notify}
            on_change={(enabled) => patch({ auto_parry: { randomized_curve_multiplier: { enabled } } })}
            on_keybind_change={(keybind) => patch({ auto_parry: { randomized_curve_multiplier: { keybind } } })}
            on_mode_change={(mode) => patch({ auto_parry: { randomized_curve_multiplier: { mode } } })}
            on_notify_change={(notify) => patch({ auto_parry: { randomized_curve_multiplier: { notify } } })}
          />
          <__RangeSlider label="Curve Multiplier Range" max={3} min={0.1} on_change={([min_curve_multiplier, max_curve_multiplier]) => patch({ auto_parry: { max_curve_multiplier, min_curve_multiplier } })} step={0.01} value={curve_multiplier_range} />
          <__FeatureControl
            checked={settings.auto_curve_enabled}
            keybind={settings.auto_curve_keybind}
            label="Auto Curve"
            mode={settings.auto_curve_mode}
            notify={settings.auto_curve_notify}
            on_change={(auto_curve_enabled) => patch({ auto_parry: { auto_curve_enabled } })}
            on_keybind_change={(auto_curve_keybind) => patch({ auto_parry: { auto_curve_keybind } })}
            on_mode_change={(auto_curve_mode) => patch({ auto_parry: { auto_curve_mode } })}
            on_notify_change={(auto_curve_notify) => patch({ auto_parry: { auto_curve_notify } })}
          />
          <__Select label="Mode" on_change={(value) => patch({ auto_parry: { curve_mode: __curve_modes[value]!.label.toLowerCase() as curve_mode } })} options={__curve_modes} value={curve_mode} />
          <__Toggle checked={settings.hotkey_mode} label="Hotkey Mode" on_change={(hotkey_mode) => patch({ auto_parry: { hotkey_mode } })} />
          <__Slider label="Customize Curve Angle" max={180} min={-180} on_change={(curve_angle) => patch({ auto_parry: { curve_angle } })} value={settings.curve_angle} />
          <__Slider label="Backwards Curve Y Level" max={100} min={-100} on_change={(backwards_y) => patch({ auto_parry: { backwards_y } })} value={settings.backwards_y} />
          <__Slider label="Accelerated Curve Y Level" max={100} min={-100} on_change={(accelerated_y) => patch({ auto_parry: { accelerated_y } })} value={settings.accelerated_y} />
          <__Slider label="Roblox Camera Sensitivity" max={10} min={0.1} on_change={(camera_sensitivity) => patch({ auto_parry: { camera_sensitivity } })} step={0.1} value={settings.camera_sensitivity} />
        </>
      )}
      description="Automatically parries the ball."
      enabled={settings.enabled}
      heading="Auto Parry"
      keybind={settings.keybind}
      label="Auto Parry"
      mode={settings.mode}
      notify={settings.notify}
      on_enabled_change={(enabled) => patch({ auto_parry: { enabled } })}
      on_keybind_change={(keybind) => patch({ auto_parry: { keybind } })}
      on_mode_change={(mode) => patch({ auto_parry: { mode } })}
      on_notify_change={(notify) => patch({ auto_parry: { notify } })}
    />

  );

}
