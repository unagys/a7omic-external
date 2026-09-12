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
import type { universal_crosshair_settings } from "../lib/__universal";

type props = {

  save: (values: Partial<universal_crosshair_settings>, delayed?: boolean) => void;
  settings: universal_crosshair_settings;

};

/**begin universal crosshair */
export function __UniversalCrosshair({ save, settings }: props) {

  return (

    <div className="flex min-w-0 flex-col gap-6" data-visual-page="crosshair">
      <__SettingsGroup label="General">
        <__Card>
          <__SettingRow label="Crosshair"><__Toggle checked={settings.enabled} label="Universal crosshair" on_change={(enabled) => save({ enabled })} /></__SettingRow>
          <__SettingRow label="Dot"><__Toggle checked={settings.dot} label="Crosshair dot" on_change={(dot) => save({ dot })} /></__SettingRow>
          <__SettingRow label="Lines"><__Toggle checked={settings.lines} label="Crosshair lines" on_change={(lines) => save({ lines })} /></__SettingRow>
          <__SettingRow label="Outline"><__Toggle checked={settings.outline} label="Crosshair outline" on_change={(outline) => save({ outline })} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Shape">
        <__Card>
          <__SettingRow label="Gap"><__Slider label="Crosshair gap" max={20} min={0} on_change={(gap) => save({ gap }, true)} step={0.5} suffix=" px" value={settings.gap} /></__SettingRow>
          <__SettingRow label="Length"><__Slider label="Crosshair length" max={30} min={2} on_change={(size) => save({ size }, true)} step={0.5} suffix=" px" value={settings.size} /></__SettingRow>
          <__SettingRow label="Thickness"><__Slider label="Crosshair thickness" max={5} min={1} on_change={(thickness) => save({ thickness }, true)} step={0.25} suffix=" px" value={settings.thickness} /></__SettingRow>
          <__SettingRow label="Opacity"><__Slider label="Crosshair opacity" max={1} min={0.05} on_change={(opacity) => save({ opacity }, true)} step={0.01} value={settings.opacity} /></__SettingRow>
          <__SettingRow label="Rotation"><__Slider label="Crosshair rotation" max={180} min={-180} on_change={(rotation) => save({ rotation }, true)} step={1} suffix="°" value={settings.rotation} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Dynamic">
        <__Card>
          <__SettingRow description="Available while the V2 combat runtime publishes a current target." label="Target Color"><__Toggle checked={settings.target_color_enabled} label="Crosshair target color" on_change={(target_color_enabled) => save({ target_color_enabled })} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Colors">
        <__Card>
          <__SettingRow label="Crosshair Color"><__ColorPicker label="Crosshair color" on_change={(color) => save({ color })} value={settings.color} /></__SettingRow>
          <__SettingRow label="Target Color"><__ColorPicker label="Crosshair target color picker" on_change={(target_color) => save({ target_color })} value={settings.target_color} /></__SettingRow>
          <__SettingRow label="Outline Color"><__ColorPicker label="Crosshair outline color" on_change={(outline_color) => save({ outline_color })} value={settings.outline_color} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
