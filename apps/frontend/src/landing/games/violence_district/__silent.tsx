import {
  __settings_color_picker as __SettingsColorPicker,
  __settings_keybind as __SettingsKeybind,
  __settings_notify as __SettingsNotify,
  __settings_select as __SettingsSelect,
  __settings_slider as __SettingsSlider,
  __settings_toggle as __SettingsToggle
} from "../../../components/controls/settings/__controls";
import {
  __settings_card as __SettingsCard,
  __settings_group as __SettingsGroup,
  __settings_row as __SettingsRow
} from "../../../components/layout/__settings_frame";
import type { universal_settings } from "../../../lib/__universal";
import type { settings_patch, violence_district_settings } from "../../../lib/settings/__store";

type silent_patch = NonNullable<NonNullable<settings_patch["violence_district"]>["silent_aim"]>;
type props = {
  value: universal_settings["combat_v2"]["silent"];
  ready: boolean;
  on_change: (patch: silent_patch) => void;
  visuals?: Pick<violence_district_settings["visuals"], "silent_target_esp" | "silent_target_color">;
  on_visual_change?: (patch: NonNullable<NonNullable<settings_patch["violence_district"]>["visuals"]>) => void;
};

const __parts = { head: "Head", upper_torso: "Upper Torso", humanoid_root_part: "Humanoid Root Part" } as const;
/**begin vd silent aim */
export function __vd_silent({ value, on_change, visuals, on_visual_change }: props) {

  const __target = value.targeting;

  return (

    <__SettingsGroup label="Silent Aim">
      <__SettingsCard>
        <__SettingsRow label="Silent Aim">
          <div aria-label="VD Silent Aim binding controls" className="flex items-center justify-end gap-2">
            <__SettingsNotify
              checked   = {value.binding.notify}
              label     = "VD Silent Aim notifications"
              on_change = {(notify) => on_change({ binding: { notify } })}
            />
            <__SettingsSelect
              label     = "VD Silent Aim activation"
              on_change = {(mode) => on_change({ binding: { mode: mode === "Hold" ? "hold" : "toggle" } })}
              options   = {["Hold", "Toggle"]}
              value     = {value.binding.mode === "hold" ? "Hold" : "Toggle"}
            />
            <__SettingsKeybind
              label     = "VD Silent Aim keybind"
              on_change = {(keybind) => on_change({ binding: { keybind } })}
              value     = {value.binding.keybind}
            />
            <__SettingsToggle
              checked   = {value.binding.enabled}
              label     = "VD Silent Aim enabled"
              on_change = {(enabled) => on_change({ binding: { enabled } })}
            />
          </div>
        </__SettingsRow>
        <__SettingsRow label="Target Part">
          <__SettingsSelect
            label="VD Silent Aim target part"
            on_change={(label) => {

              const part = (Object.keys(__parts) as (keyof typeof __parts)[]).find((key) => __parts[key] === label);
              if (part) on_change({ targeting: { fixed_part: part, hit_part_mode: "fixed", air_part_enabled: false } });

            }}
            options = {Object.values(__parts)}
            value   = {__parts[__target.fixed_part as keyof typeof __parts] ?? "Head"}
          />
        </__SettingsRow>
        <__SettingsRow label="Team Check">
          <__SettingsToggle
            checked   = {__target.team_check}
            label     = "VD Silent Aim team check"
            on_change = {(team_check) => on_change({ targeting: { team_check } })}
          />
        </__SettingsRow>
        <__SettingsRow label="Visible Check">
          <__SettingsToggle
            checked   = {__target.wallcheck}
            label     = "VD Silent Aim visible check"
            on_change = {(wallcheck) => on_change({ targeting: { wallcheck } })}
          />
        </__SettingsRow>
        <__SettingsRow label="Prediction">
          <__SettingsToggle
            checked   = {__target.prediction.enabled}
            label     = "VD Silent Aim prediction"
            on_change = {(enabled) => on_change({ targeting: { prediction: { enabled } } })}
          />
        </__SettingsRow>
        <__SettingsRow label="Range">
          <__SettingsSlider
            label     = "VD Silent Aim range"
            max       = {1000}
            min       = {1}
            on_change = {(range) => on_change({ targeting: { range } })}
            suffix    = " studs"
            value     = {__target.range}
          />
        </__SettingsRow>
        <__SettingsRow label="Show FOV">
          <__SettingsToggle
            checked   = {__target.fov.circle_visible}
            label     = "VD Silent Aim show FOV"
            on_change = {(circle_visible) => on_change({ targeting: { fov: { circle_visible } } })}
          />
        </__SettingsRow>
        <__SettingsRow label="Target FOV">
          <__SettingsSlider
            label     = "VD Silent Aim FOV radius"
            max       = {2000}
            min       = {1}
            on_change = {(radius) => on_change({ targeting: { fov: { radius, unit: "pixels" } } })}
            suffix    = " px"
            value     = {__target.fov.radius}
          />
        </__SettingsRow>
        <__SettingsRow label="Target ESP">
          <__SettingsToggle
            checked   = {visuals?.silent_target_esp ?? true}
            label     = "VD Silent Aim target ESP"
            on_change = {(silent_target_esp) => on_visual_change?.({ silent_target_esp })}
          />
        </__SettingsRow>
        <__SettingsRow label="Target Color">
          <__SettingsColorPicker
            label     = "VD Silent Aim target color"
            on_change = {(silent_target_color) => on_visual_change?.({ silent_target_color })}
            value     = {visuals?.silent_target_color ?? "#89CFFF"}
          />
        </__SettingsRow>
      </__SettingsCard>
    </__SettingsGroup>

  );

}
