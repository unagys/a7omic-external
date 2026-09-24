import { __CombatFeaturePanel } from "../../../components/settings/__combat_feature_panel";
import { __FeatureControl } from "../../../components/settings/__feature_control";
import { __Select, type select_option } from "../../../components/controls/__select";
import { __Slider } from "../../../components/controls/__slider";
import type { auto_spam_settings, settings_patch } from "../../../lib/__types";

interface __auto_spam_panel_props {
  patch: (patch: settings_patch) => void;
  settings: auto_spam_settings;
}

const __parry_types: readonly select_option[] = [

  { label: "Keyboard", value: 0 },
  { label: "Mouse", value: 1 },

] as const;

/**begin __auto_spam_panel */
export function __AutoSpamPanel({ patch, settings }: __auto_spam_panel_props) {

  return (

    <__CombatFeaturePanel
      ability_detections={(
        <>
          <__FeatureControl
            checked={settings.singularity_check.enabled}
            keybind={settings.singularity_check.keybind}
            label="Singularity Check"
            mode={settings.singularity_check.mode}
            notify={settings.singularity_check.notify}
            on_change={(enabled) => patch({ auto_spam: { singularity_check: { enabled } } })}
            on_keybind_change={(keybind) => patch({ auto_spam: { singularity_check: { keybind } } })}
            on_mode_change={(mode) => patch({ auto_spam: { singularity_check: { mode } } })}
            on_notify_change={(notify) => patch({ auto_spam: { singularity_check: { notify } } })}
          />
          <__FeatureControl
            checked={settings.dribble_detection.enabled}
            keybind={settings.dribble_detection.keybind}
            label="Dribble Detection"
            mode={settings.dribble_detection.mode}
            notify={settings.dribble_detection.notify}
            on_change={(enabled) => patch({ auto_spam: { dribble_detection: { enabled } } })}
            on_keybind_change={(keybind) => patch({ auto_spam: { dribble_detection: { keybind } } })}
            on_mode_change={(mode) => patch({ auto_spam: { dribble_detection: { mode } } })}
            on_notify_change={(notify) => patch({ auto_spam: { dribble_detection: { notify } } })}
          />
          <__FeatureControl
            checked={settings.pulse_detection.enabled}
            keybind={settings.pulse_detection.keybind}
            label="Pulse Detection"
            mode={settings.pulse_detection.mode}
            notify={settings.pulse_detection.notify}
            on_change={(enabled) => patch({ auto_spam: { pulse_detection: { enabled } } })}
            on_keybind_change={(keybind) => patch({ auto_spam: { pulse_detection: { keybind } } })}
            on_mode_change={(mode) => patch({ auto_spam: { pulse_detection: { mode } } })}
            on_notify_change={(notify) => patch({ auto_spam: { pulse_detection: { notify } } })}
          />
        </>
      )}
      common_configuration={(
        <__Select
          label="Parry Type"
          note="Select the input method for parrying."
          on_change={(value) => patch({ auto_spam: { parry_type: value === 0 ? "keyboard" : "mouse" } })}
          options={__parry_types}
          value={settings.parry_type === "keyboard" ? 0 : 1}
        />
      )}
      configuration={(
        <__Slider
          label="Spam Threshold"
          max={3}
          min={0.5}
          note="The number of parries required to start auto spamming."
          on_change={(spam_threshold) => patch({ auto_spam: { spam_threshold } })}
          step={0.1}
          value={settings.spam_threshold}
        />
      )}
      description="Automatically spam parries the ball."
      enabled={settings.enabled}
      heading="Auto Spam"
      keybind={settings.keybind}
      label="Auto Spam"
      mode={settings.mode}
      notify={settings.notify}
      on_enabled_change={(enabled) => patch({ auto_spam: { enabled } })}
      on_keybind_change={(keybind) => patch({ auto_spam: { keybind } })}
      on_mode_change={(mode) => patch({ auto_spam: { mode } })}
      on_notify_change={(notify) => patch({ auto_spam: { notify } })}
    />

  );

}
