import { __SettingsToggle as __Toggle } from "../components/__settings_controls";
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

/**begin universal indicators */
export function __UniversalIndicators({ save, settings }: props) {

  return (

    <div className="flex min-w-0 flex-col gap-6" data-visual-page="indicators">
      <__SettingsGroup label="Indicators">
        <__Card>
          <__SettingRow label="Head Dot"><__Toggle checked={settings.head_dot} label="Indicator head dot" on_change={(head_dot) => save({ head_dot })} /></__SettingRow>
          <__SettingRow label="Look Direction"><__Toggle checked={settings.look_direction} label="Indicator look direction" on_change={(look_direction) => save({ look_direction })} /></__SettingRow>
          <__SettingRow label="Target Indicator"><__Toggle checked={settings.target_highlight} label="Target indicator" on_change={(target_highlight) => save({ target_highlight })} /></__SettingRow>
          <__SettingRow label="Target Line"><__Toggle checked={settings.target_line} label="Target line indicator" on_change={(target_line) => save({ target_line })} /></__SettingRow>
          <__SettingRow label="Target Part Indicator"><__Toggle checked={settings.target_part_dot} label="Target part indicator" on_change={(target_part_dot) => save({ target_part_dot })} /></__SettingRow>
          <__SettingRow label="Distance Indicator"><__Toggle checked={settings.distance} label="Distance indicator" on_change={(distance) => save({ distance })} /></__SettingRow>
          <__SettingRow description="Player snapshots do not retain frame-to-frame trail history yet." label="Player Trails"><__Toggle checked={false} disabled label="Player trails unavailable" on_change={() => undefined} /></__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
