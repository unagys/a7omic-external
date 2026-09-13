import {
  __SettingsColorPicker as __ColorPicker,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __SettingRow,
} from "../components/__settings_frame";
import type { universal_esp_settings } from "../lib/__universal";

type props = {

  save: (values: Partial<universal_esp_settings>, delayed?: boolean) => void;
  settings: universal_esp_settings;

};

/**begin universal chams */
export function __UniversalChams({ save, settings }: props) {

  return (

    <div className="flex min-w-0 flex-col gap-6" data-visual-page="chams">
      <__SettingsGroup label="General">
        <__Card>
          <__SettingRow label="Chams"><__Toggle checked={settings.chams_enabled} label="Player chams" on_change={(chams_enabled) => save({ chams_enabled })} /></__SettingRow>
          <__SettingRow label="Fill"><div className="flex items-center gap-2">
            <__Slider label="Chams fill opacity" min={5} on_change={(opacity) => save({ chams_fill_opacity: opacity / 100 }, true)} value={Math.round(settings.chams_fill_opacity * 100)} />
            <__Toggle checked={settings.chams_fill} label="Chams fill" on_change={(chams_fill) => save({ chams_fill })} />
          </div></__SettingRow>
          <__SettingRow label="Outline"><div className="flex items-center gap-2">
            <__Slider label="Chams outline opacity" min={5} on_change={(opacity) => save({ chams_outline_opacity: opacity / 100 }, true)} value={Math.round(settings.chams_outline_opacity * 100)} />
            <__Toggle checked={settings.chams_outline} label="Chams outline" on_change={(chams_outline) => save({ chams_outline })} />
          </div></__SettingRow>
          <__SettingRow description="Turning this off disables Chams." label="Through Walls"><__Toggle checked={settings.chams_through_walls} label="Chams through walls" on_change={(chams_through_walls) => save({ chams_through_walls })} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Colors">
        <__Card>
          <__SettingRow label="Hidden Fill"><__ColorPicker label="Hidden chams fill" on_change={(chams_hidden_fill_color) => save({ chams_hidden_fill_color })} value={settings.chams_hidden_fill_color} /></__SettingRow>
          <__SettingRow label="Team Fill"><__ColorPicker label="Team chams fill" on_change={(chams_team_fill_color) => save({ chams_team_fill_color })} value={settings.chams_team_fill_color} /></__SettingRow>
          <__SettingRow label="Target Fill"><__ColorPicker label="Target chams fill" on_change={(chams_target_fill_color) => save({ chams_target_fill_color })} value={settings.chams_target_fill_color} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
