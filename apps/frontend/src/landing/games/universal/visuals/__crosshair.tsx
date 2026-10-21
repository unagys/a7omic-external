import { useState } from "react";

import {
  __settings_color_picker as __ColorPicker,
  __settings_select as __Select,
  __settings_slider as __Slider,
  __settings_toggle as __Toggle
} from "../../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __SettingRow
} from "../../../../components/layout/__settings_frame";
import type { universal_crosshair_settings } from "../../../../lib/__universal";

type props = {
  save: (values: Partial<universal_crosshair_settings>, delayed?: boolean) => void;
  settings: universal_crosshair_settings;
};

const __presets = ["Custom", "Classic", "Precision", "Dot", "Cross"] as const;

function preset_values(preset: (typeof __presets)[number]): Partial<universal_crosshair_settings> | null {

  if (preset === "Classic")
    return {
      dot: false,
      dot_scale: 1,
      gap: 3,
      lines: true,
      outline: true,
      outline_thickness: 1,
      rotation: 0,
      segments: 4,
      size: 7,
      spin_enabled: false,
      thickness: 1.5
    };
  if (preset === "Precision")
    return {
      dot: true,
      dot_scale: 0.75,
      gap: 4,
      lines: true,
      outline: true,
      outline_thickness: 1,
      rotation: 0,
      segments: 4,
      size: 5,
      spin_enabled: false,
      thickness: 1
    };
  if (preset === "Dot")
    return {
      dot: true,
      dot_scale: 2.5,
      gap: 0,
      lines: false,
      outline: true,
      outline_thickness: 1,
      rotation: 0,
      segments: 4,
      spin_enabled: false
    };
  if (preset === "Cross")
    return {
      dot: false,
      dot_scale: 1,
      gap: 0,
      lines: true,
      outline: false,
      outline_thickness: 1,
      rotation: 0,
      segments: 4,
      size: 7,
      spin_enabled: false,
      thickness: 1.5
    };
  return null;

}

/**begin universal crosshair */
export function __universal_crosshair({ save, settings }: props) {

  const [preset, set_preset] = useState<(typeof __presets)[number]>("Custom");

  function select_preset(value: string) {

    const __preset = __presets.find((candidate) => candidate === value) ?? "Custom";

    set_preset(__preset);
    const __values = preset_values(__preset);
    if (__values) save(__values);

  }

  return (

    <div className="flex min-w-0 flex-col gap-6" data-visual-page="crosshair">
      <__SettingsGroup label="General">
        <__Card>
          <__SettingRow label="Enabled">
            <__Toggle
              checked   = {settings.enabled}
              label     = "Universal crosshair"
              on_change = {(enabled) => save({ enabled })}
            />
          </__SettingRow>
          <__SettingRow label="Preset">
            <__Select label="Crosshair preset" on_change={select_preset} options={[...__presets]} value={preset} />
          </__SettingRow>
          <__SettingRow label="Style">
            <__Select
              label     = "Crosshair style"
              on_change = {(value) => save({ spin_enabled: value === "Spin" })}
              options   = {["Static", "Spin"]}
              value     = {settings.spin_enabled ? "Spin" : "Static"}
            />
          </__SettingRow>
          <__SettingRow label="Follow Target">
            <__Toggle
              checked   = {settings.follow_target}
              label     = "Crosshair follow target"
              on_change = {(follow_target) => save({ follow_target })}
            />
          </__SettingRow>
          <__SettingRow label="Color">
            <__ColorPicker label="Crosshair color" on_change={(color) => save({ color })} value={settings.color} />
          </__SettingRow>
          <__SettingRow tooltip="Change color while aiming at a current target." label="Target Color">
            <div className="flex items-center gap-2">
              <__ColorPicker
                label     = "Crosshair target color picker"
                on_change = {(target_color) => save({ target_color })}
                value     = {settings.target_color}
              />
              <__Toggle
                checked   = {settings.target_color_enabled}
                label     = "Crosshair target color"
                on_change = {(target_color_enabled) => save({ target_color_enabled })}
              />
            </div>
          </__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Elements">
        <__Card>
          <__SettingRow label="Dot">
            <__Toggle checked={settings.dot} label="Crosshair dot" on_change={(dot) => save({ dot })} />
          </__SettingRow>
          <__SettingRow label="Lines">
            <__Toggle checked={settings.lines} label="Crosshair lines" on_change={(lines) => save({ lines })} />
          </__SettingRow>
          <__SettingRow label="Outline">
            <div className="flex items-center gap-2">
              <__ColorPicker
                label     = "Crosshair outline color"
                on_change = {(outline_color) => save({ outline_color })}
                value     = {settings.outline_color}
              />
              <__Toggle
                checked   = {settings.outline}
                label     = "Crosshair outline"
                on_change = {(outline) => save({ outline })}
              />
            </div>
          </__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Shape">
        <__Card>
          <__SettingRow label="Gap">
            <__Slider
              label     = "Crosshair gap"
              max       = {20}
              min       = {0}
              on_change = {(gap) => save({ gap }, true)}
              step      = {0.5}
              suffix    = " px"
              value     = {settings.gap}
            />
          </__SettingRow>
          <__SettingRow label="Length">
            <__Slider
              label     = "Crosshair length"
              max       = {30}
              min       = {2}
              on_change = {(size) => save({ size }, true)}
              step      = {0.5}
              suffix    = " px"
              value     = {settings.size}
            />
          </__SettingRow>
          <__SettingRow label="Thickness">
            <__Slider
              label     = "Crosshair thickness"
              max       = {5}
              min       = {1}
              on_change = {(thickness) => save({ thickness }, true)}
              step      = {0.25}
              suffix    = " px"
              value     = {settings.thickness}
            />
          </__SettingRow>
          <__SettingRow label="Dot Size">
            <__Slider
              label     = "Crosshair dot size"
              max       = {5}
              min       = {0.5}
              on_change = {(dot_scale) => save({ dot_scale }, true)}
              step      = {0.25}
              suffix    = "×"
              value     = {settings.dot_scale}
            />
          </__SettingRow>
          <__SettingRow label="Outline Size">
            <__Slider
              label     = "Crosshair outline thickness"
              max       = {5}
              min       = {0.5}
              on_change = {(outline_thickness) => save({ outline_thickness }, true)}
              step      = {0.25}
              suffix    = " px"
              value     = {settings.outline_thickness}
            />
          </__SettingRow>
          <__SettingRow label="Opacity">
            <__Slider
              label     = "Crosshair opacity"
              min       = {5}
              on_change = {(opacity) => save({ opacity: opacity / 100 }, true)}
              value     = {Math.round(settings.opacity * 100)}
            />
          </__SettingRow>
          <__SettingRow label="Rotation">
            <__Slider
              label     = "Crosshair rotation"
              max       = {180}
              min       = {-180}
              on_change = {(rotation) => save({ rotation }, true)}
              step      = {1}
              suffix    = "°"
              value     = {settings.rotation}
            />
          </__SettingRow>
          <__SettingRow label="Segments">
            <__Slider
              label     = "Crosshair segments"
              max       = {12}
              min       = {2}
              on_change = {(segments) => save({ segments }, true)}
              step      = {1}
              suffix    = ""
              value     = {settings.segments}
            />
          </__SettingRow>
          <__SettingRow label="Rotation Speed">
            <__Slider
              disabled  = {!settings.spin_enabled}
              label     = "Crosshair rotation speed"
              max       = {720}
              min       = {1}
              on_change = {(spin_speed) => save({ spin_speed }, true)}
              step      = {1}
              suffix    = "°/s"
              value     = {settings.spin_speed}
            />
          </__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
