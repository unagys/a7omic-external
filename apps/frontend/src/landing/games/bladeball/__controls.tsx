import {
  __settings_collapsible_controls as __SettingsCollapsibleControls,
  __settings_keybind as __SettingsKeybind,
  __settings_notify as __SettingsNotify,
  __settings_select as __SettingsSelect
} from "../../../components/controls/settings/__controls";
import { __settings_row as __SettingsRow } from "../../../components/layout/__settings_frame";
import type { bound_feature_settings } from "../../../lib/__universal";

/**begin blade ball binding */
export function __blade_ball_bound_control({
  binding,
  description,
  disabled = false,
  label,
  on_change
}: {
  binding: bound_feature_settings;
  description?: string;
  disabled?: boolean;
  label: string;
  on_change: (patch: Partial<bound_feature_settings>) => void;
}) {

  return (

    <__SettingsRow {...(description ? { description } : {})} label={label}>
      <__SettingsCollapsibleControls
        checked   = {binding.enabled}
        disabled  = {disabled}
        label     = {label}
        on_change = {(enabled) => on_change({ enabled })}
      >
        <__SettingsNotify
          checked   = {binding.notify}
          disabled  = {disabled}
          label     = {`${label} notifications`}
          on_change = {(notify) => on_change({ notify })}
        />
        <__SettingsSelect
          disabled  = {disabled}
          label     = {`${label} activation mode`}
          on_change = {(value) => on_change({ mode: value === "Hold" ? "hold" : "toggle" })}
          options   = {["Hold", "Toggle"]}
          value     = {binding.mode === "hold" ? "Hold" : "Toggle"}
        />
        <__SettingsKeybind
          disabled  = {disabled}
          label     = {`${label} keybind`}
          on_change = {(keybind) => on_change({ keybind })}
          value     = {binding.keybind}
        />
      </__SettingsCollapsibleControls>
    </__SettingsRow>

  );

}
