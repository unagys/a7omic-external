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
          <__SettingRow label="Chams"><__Toggle checked={settings.chams_enabled} label="Player chams" on_change={(chams_enabled) => save({ chams_enabled, wallcheck: chams_enabled && settings.chams_through_walls })} /></__SettingRow>
          <__SettingRow label="Fill"><__Toggle checked={settings.chams_fill} label="Chams fill" on_change={(chams_fill) => save({ chams_fill })} /></__SettingRow>
          <__SettingRow label="Outline"><__Toggle checked={settings.chams_outline} label="Chams outline" on_change={(chams_outline) => save({ chams_outline })} /></__SettingRow>
          <__SettingRow label="Through Walls"><__Toggle checked={settings.chams_through_walls} label="Chams through walls" on_change={(chams_through_walls) => save({ chams_through_walls, wallcheck: settings.chams_enabled && chams_through_walls })} /></__SettingRow>
          <__SettingRow label="Fill Opacity"><__Slider label="Chams fill opacity" max={1} min={0.05} on_change={(chams_fill_opacity) => save({ chams_fill_opacity }, true)} step={0.01} value={settings.chams_fill_opacity} /></__SettingRow>
          <__SettingRow label="Outline Opacity"><__Slider label="Chams outline opacity" max={1} min={0.05} on_change={(chams_outline_opacity) => save({ chams_outline_opacity }, true)} step={0.01} value={settings.chams_outline_opacity} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Colors">
        <__Card>
          <__SettingRow label="Visible Fill"><__ColorPicker label="Visible chams fill" on_change={(chams_visible_fill_color) => save({ chams_visible_fill_color })} value={settings.chams_visible_fill_color} /></__SettingRow>
          <__SettingRow label="Hidden Fill"><__ColorPicker label="Hidden chams fill" on_change={(chams_hidden_fill_color) => save({ chams_hidden_fill_color, not_visible_color: chams_hidden_fill_color })} value={settings.chams_hidden_fill_color} /></__SettingRow>
          <__SettingRow label="Visible Outline"><__ColorPicker label="Visible chams outline" on_change={(chams_visible_outline_color) => save({ chams_visible_outline_color })} value={settings.chams_visible_outline_color} /></__SettingRow>
          <__SettingRow label="Hidden Outline"><__ColorPicker label="Hidden chams outline" on_change={(chams_hidden_outline_color) => save({ chams_hidden_outline_color })} value={settings.chams_hidden_outline_color} /></__SettingRow>
          <__SettingRow label="Team Fill"><__ColorPicker label="Team chams fill" on_change={(chams_team_fill_color) => save({ chams_team_fill_color })} value={settings.chams_team_fill_color} /></__SettingRow>
          <__SettingRow description="Roblox friend relations are not exposed by the current player snapshot." label="Friend Fill"><__ColorPicker disabled label="Friend chams fill unavailable" on_change={() => undefined} value="#35D7B3" /></__SettingRow>
          <__SettingRow label="Target Fill"><__ColorPicker label="Target chams fill" on_change={(chams_target_fill_color) => save({ chams_target_fill_color })} value={settings.chams_target_fill_color} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
