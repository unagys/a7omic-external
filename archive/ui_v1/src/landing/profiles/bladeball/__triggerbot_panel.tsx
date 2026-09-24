import { __CombatFeaturePanel } from "../../../components/settings/__combat_feature_panel";
import { __FeatureControl } from "../../../components/settings/__feature_control";
import { __RangeSlider } from "../../../components/controls/__range_slider";
import { __Select, type select_option } from "../../../components/controls/__select";
import { __Slider } from "../../../components/controls/__slider";
import { __Toggle } from "../../../components/controls/__toggle";
import type { settings_patch, triggerbot_settings } from "../../../lib/__types";

interface __triggerbot_panel_props {
  patch: (patch: settings_patch) => void;
  settings: triggerbot_settings;
}

const __parry_types: readonly select_option[] = [

  { label: "Keyboard", value: 0 },
  { label: "Mouse", value: 1 },

] as const;

/**begin __triggerbot_panel */
export function __TriggerbotPanel({ patch, settings }: __triggerbot_panel_props) {

  const reaction_range = [settings.min_reaction_time_ms, settings.max_reaction_time_ms] as const;

  return (

    <__CombatFeaturePanel
      ability_detections={(
        <>
          <__FeatureControl
            checked={settings.singularity_detection.enabled}
            keybind={settings.singularity_detection.keybind}
            label="Singularity Detection"
            mode={settings.singularity_detection.mode}
            notify={settings.singularity_detection.notify}
            on_change={(enabled) => patch({ triggerbot: { singularity_detection: { enabled } } })}
            on_keybind_change={(keybind) => patch({ triggerbot: { singularity_detection: { keybind } } })}
            on_mode_change={(mode) => patch({ triggerbot: { singularity_detection: { mode } } })}
            on_notify_change={(notify) => patch({ triggerbot: { singularity_detection: { notify } } })}
          />
          <__FeatureControl
            checked={settings.dribble_detection.enabled}
            keybind={settings.dribble_detection.keybind}
            label="Dribble Detection"
            mode={settings.dribble_detection.mode}
            notify={settings.dribble_detection.notify}
            on_change={(enabled) => patch({ triggerbot: { dribble_detection: { enabled } } })}
            on_keybind_change={(keybind) => patch({ triggerbot: { dribble_detection: { keybind } } })}
            on_mode_change={(mode) => patch({ triggerbot: { dribble_detection: { mode } } })}
            on_notify_change={(notify) => patch({ triggerbot: { dribble_detection: { notify } } })}
          />
        </>
      )}
      common_configuration={(
        <__Select
          label="Parry Type"
          note="Select the input method for parrying."
          on_change={(value) => patch({ triggerbot: { parry_type: value === 0 ? "keyboard" : "mouse" } })}
          options={__parry_types}
          value={settings.parry_type === "keyboard" ? 0 : 1}
        />
      )}
      configuration={(
        <>
          <__Slider label="Reaction Time" max={1000} min={0} on_change={(reaction_time_ms) => patch({ triggerbot: { reaction_time_ms } })} suffix=" ms" value={settings.reaction_time_ms} />
          <__Toggle checked={settings.no_click_on_spawn} label="No Click on Spawn" on_change={(no_click_on_spawn) => patch({ triggerbot: { no_click_on_spawn } })} />
          <__Slider label="Minimum Speed" max={500} min={0} on_change={(minimum_speed) => patch({ triggerbot: { minimum_speed } })} value={settings.minimum_speed} />
          <__Toggle checked={settings.auto_turn_off_auto_parry} label="Auto Turn Off Auto Parry" on_change={(auto_turn_off_auto_parry) => patch({ triggerbot: { auto_turn_off_auto_parry } })} />
          <__Toggle checked={settings.randomized_reaction_time} label="Randomized Reaction Time" on_change={(randomized_reaction_time) => patch({ triggerbot: { randomized_reaction_time } })} />
          <__RangeSlider label="Reaction Time Range" max={1000} min={0} on_change={([min_reaction_time_ms, max_reaction_time_ms]) => patch({ triggerbot: { max_reaction_time_ms, min_reaction_time_ms } })} suffix=" ms" value={reaction_range} />
        </>
      )}
      description="Automatically parry when the ball targets the local player."
      enabled={settings.enabled}
      heading="Triggerbot"
      keybind={settings.keybind}
      label="Triggerbot"
      mode={settings.mode}
      notify={settings.notify}
      on_enabled_change={(enabled) => patch({ triggerbot: { enabled } })}
      on_keybind_change={(keybind) => patch({ triggerbot: { keybind } })}
      on_mode_change={(mode) => patch({ triggerbot: { mode } })}
      on_notify_change={(notify) => patch({ triggerbot: { notify } })}
    />

  );

}
