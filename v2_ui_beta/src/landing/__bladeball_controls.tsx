import { __SettingsKeybind, __SettingsNotify, __SettingsSelect, __SettingsToggle } from "../components/__settings_controls";
import { __SettingsRow } from "../components/__settings_frame";
import type { bound_feature_settings } from "../lib/__universal";

/**begin blade ball binding */
export function __BladeBallBoundControl({ binding, description, disabled = false, label, on_change }: {

  binding: bound_feature_settings;
  description: string;
  disabled?: boolean;
  label: string;
  on_change: (patch: Partial<bound_feature_settings>) => void;

}) {

  return (

    <__SettingsRow description={description} label={label}>
      <div aria-label={`${label} binding controls`} className="flex items-center justify-end gap-2">
        <__SettingsNotify checked={binding.notify} disabled={disabled} label={`${label} notifications`} on_change={(notify) => on_change({ notify })} />
        <__SettingsSelect disabled={disabled} label={`${label} activation mode`} on_change={(value) => on_change({ mode: value === "Hold" ? "hold" : "toggle" })} options={["Hold", "Toggle"]} value={binding.mode === "hold" ? "Hold" : "Toggle"} />
        <__SettingsKeybind disabled={disabled} label={`${label} keybind`} on_change={(keybind) => on_change({ keybind })} value={binding.keybind} />
        <__SettingsToggle checked={binding.enabled} disabled={disabled} label={`${label} enabled`} on_change={(enabled) => on_change({ enabled })} />
      </div>
    </__SettingsRow>

  );

}
