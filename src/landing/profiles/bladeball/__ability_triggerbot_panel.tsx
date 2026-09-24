import { __CombatFeaturePanel } from "../../../components/settings/__combat_feature_panel";
import { __FeatureControl } from "../../../components/settings/__feature_control";
import { __RangeSlider } from "../../../components/controls/__range_slider";
import { __Slider } from "../../../components/controls/__slider";
import { __Toggle } from "../../../components/controls/__toggle";
import type { ability_triggerbot_settings, settings_patch } from "../../../lib/__types";

interface __ability_triggerbot_panel_props {
  patch: (patch: settings_patch) => void;
  settings: ability_triggerbot_settings;
}

/**begin __ability_triggerbot_panel */
export function __AbilityTriggerbotPanel({ patch, settings }: __ability_triggerbot_panel_props) {

  const reaction_range = [settings.min_reaction_time_ms, settings.max_reaction_time_ms] as const;

  return (

    <__CombatFeaturePanel
      ability_detections={(
        <__FeatureControl
          checked={settings.singularity_detection.enabled}
          keybind={settings.singularity_detection.keybind}
          label="Singularity Detection"
          mode={settings.singularity_detection.mode}
          notify={settings.singularity_detection.notify}
          on_change={(enabled) => patch({ ability_triggerbot: { singularity_detection: { enabled } } })}
          on_keybind_change={(keybind) => patch({ ability_triggerbot: { singularity_detection: { keybind } } })}
          on_mode_change={(mode) => patch({ ability_triggerbot: { singularity_detection: { mode } } })}
          on_notify_change={(notify) => patch({ ability_triggerbot: { singularity_detection: { notify } } })}
        />
      )}
      common_configuration={(
        <div className="flex min-h-[62px] items-center justify-between gap-4 px-4">
          <span className="grid gap-[3px]">
            <span className="text-[13px] font-medium text-[#dededf]">Ability Input</span>
            <span className="text-[11px] leading-[1.45] text-[#89898b]">Always dispatches Q, matching the recovered worker.</span>
          </span>
          <span className="rounded-[9px] border border-white/[0.075] bg-[#2c2c2e] px-3 py-2 text-[11px] font-semibold text-[#e7e7e8]">Q</span>
        </div>
      )}
      configuration={(
        <>
          <__Slider label="Reaction Time" max={1000} min={0} on_change={(reaction_time_ms) => patch({ ability_triggerbot: { reaction_time_ms } })} suffix=" ms" value={settings.reaction_time_ms} />
          <__Toggle checked={settings.no_click_on_spawn} label="No Trigger on Spawn" on_change={(no_click_on_spawn) => patch({ ability_triggerbot: { no_click_on_spawn } })} />
          <__Slider label="Minimum Speed" max={500} min={0} on_change={(minimum_speed) => patch({ ability_triggerbot: { minimum_speed } })} value={settings.minimum_speed} />
          <__Toggle checked={settings.randomized_reaction_time} label="Randomized Reaction Time" on_change={(randomized_reaction_time) => patch({ ability_triggerbot: { randomized_reaction_time } })} />
          <__RangeSlider label="Reaction Time Range" max={1000} min={0} on_change={([min_reaction_time_ms, max_reaction_time_ms]) => patch({ ability_triggerbot: { max_reaction_time_ms, min_reaction_time_ms } })} suffix=" ms" value={reaction_range} />
        </>
      )}
      description="Trigger the equipped ability once when a new RealBall targets the local player."
      enabled={settings.enabled}
      heading="Ability Triggerbot"
      keybind={settings.keybind}
      label="Ability Triggerbot"
      mode={settings.mode}
      notify={settings.notify}
      on_enabled_change={(enabled) => patch({ ability_triggerbot: { enabled } })}
      on_keybind_change={(keybind) => patch({ ability_triggerbot: { keybind } })}
      on_mode_change={(mode) => patch({ ability_triggerbot: { mode } })}
      on_notify_change={(notify) => patch({ ability_triggerbot: { notify } })}
    />

  );

}
