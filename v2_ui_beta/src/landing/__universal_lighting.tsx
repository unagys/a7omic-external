import {
  __SettingsColorPicker as __ColorPicker,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __Row,
} from "../components/__settings_frame";
import type { universal_settings } from "../lib/__universal";

type lighting_settings = universal_settings["world"];

type props = {

  save: (patch: Record<string, unknown>, next: lighting_settings, delayed?: boolean) => void;
  settings: lighting_settings;

};

/**begin universal lighting */
export function __UniversalLighting({ save, settings }: props) {

  return (

    <div className="flex min-w-0 flex-col gap-6" data-world-page="lighting">
      <__SettingsGroup label="Lighting">
        <__Card>
          <__Row description="Restores the original Lighting.Ambient value when disabled or detached." label="Ambient Override">
            <div className="flex items-center gap-2">
              <__ColorPicker disabled={!settings.ambient.enabled} label="Ambient override color" on_change={(color) => save(
                { ambient: { color } },
                { ...settings, ambient: { ...settings.ambient, color } },
              )} value={settings.ambient.color} />
              <__Toggle checked={settings.ambient.enabled} label="Ambient override enabled" on_change={(enabled) => save(
                { ambient: { enabled } },
                { ...settings, ambient: { ...settings.ambient, enabled } },
              )} />
            </div>
          </__Row>
          <__Row description="Restores the original Lighting.Brightness value when disabled or detached." label="Brightness">
            <div className="flex items-center gap-2">
              <__Slider disabled={!settings.brightness.enabled} label="World brightness" max={10} min={0} on_change={(value) => save(
                { brightness: { value } },
                { ...settings, brightness: { ...settings.brightness, value } },
                true,
              )} step={0.1} suffix="" value={settings.brightness.value} />
              <__Toggle checked={settings.brightness.enabled} label="Brightness override enabled" on_change={(enabled) => save(
                { brightness: { enabled } },
                { ...settings, brightness: { ...settings.brightness, enabled } },
              )} />
            </div>
          </__Row>
          <__Row description="Owns and restores the current Lighting fog range." label="Fog Override">
            <__Toggle checked={settings.fog.enabled} label="Fog override enabled" on_change={(enabled) => save(
              { fog: { enabled } },
              { ...settings, fog: { ...settings.fog, enabled } },
            )} />
          </__Row>
          <__Row description="Sets Lighting.FogStart while Fog Override is active." label="Fog Start">
            <__Slider disabled={!settings.fog.enabled || settings.fog.end <= 0} label="Fog start" max={Math.max(1, settings.fog.end)} min={0} on_change={(start) => save(
              { fog: { start } },
              { ...settings, fog: { ...settings.fog, start } },
              true,
            )} suffix=" studs" value={settings.fog.start} />
          </__Row>
          <__Row description="Sets Lighting.FogEnd while Fog Override is active." label="Fog Distance">
            <__Slider disabled={!settings.fog.enabled} label="Fog distance" max={100000} min={Math.max(0, settings.fog.start)} on_change={(end) => save(
              { fog: { end } },
              { ...settings, fog: { ...settings.fog, end } },
              true,
            )} step={25} suffix=" studs" value={settings.fog.end} />
          </__Row>
          <__Row description="Restores the original Lighting.ClockTime value when disabled or detached." label="Time Override">
            <__Toggle checked={settings.time.enabled} label="Time override enabled" on_change={(enabled) => save(
              { time: { enabled } },
              { ...settings, time: { ...settings.time, enabled } },
            )} />
          </__Row>
          <__Row label="Time Of Day">
            <__Slider disabled={!settings.time.enabled} label="Time of day" max={24} min={0} on_change={(value) => save(
              { time: { value } },
              { ...settings, time: { ...settings.time, value } },
              true,
            )} step={0.25} suffix=" h" value={settings.time.value} />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
