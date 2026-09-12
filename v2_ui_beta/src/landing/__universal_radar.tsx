import {
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __SettingRow,
} from "../components/__settings_frame";
import type { vd_radar_settings } from "../lib/__vd_radar";

type radar_patch = Partial<vd_radar_settings>;

type props = {

  save: (values: radar_patch, delayed?: boolean) => void;
  settings: vd_radar_settings;

};

/**begin universal radar */
export function __UniversalRadar({ save, settings }: props) {

  const __diameter = Math.min(settings.width - 98, settings.height - 10);

  return (

    <div className="flex min-w-0 flex-col gap-6" data-visual-page="radar">
      <__SettingsGroup label="General">
        <__Card>
          <__SettingRow label="Radar"><__Toggle checked={settings.enabled} label="Universal radar" on_change={(enabled) => save({ enabled })} /></__SettingRow>
          <__SettingRow label="Radar Size"><__Slider label="Universal radar size" max={1102} min={142} on_change={(diameter) => save({ height: Math.max(280, diameter + 10), width: diameter + 98 }, true)} step={1} suffix=" px" value={Math.max(142, __diameter)} /></__SettingRow>
          <__SettingRow label="Radar Range"><__Slider label="Universal radar range" max={1000} min={20} on_change={(range) => save({ range }, true)} step={10} suffix=" studs" value={settings.range} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Behavior">
        <__Card>
          <__SettingRow label="Rotate With Camera"><__Toggle checked={settings.orientation === "camera"} label="Radar rotate with camera" on_change={(enabled) => save({ orientation: enabled ? "camera" : "north" })} /></__SettingRow>
          <__SettingRow label="Fixed North"><__Toggle checked={settings.orientation === "north"} label="Radar fixed north" on_change={(enabled) => save({ orientation: enabled ? "north" : "camera" })} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Players">
        <__Card>
          <__SettingRow label="Enemies"><__Toggle checked={settings.players} label="Radar enemies" on_change={(players) => save({ players })} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
