import {
  __settings_collapsible_controls as __BindingControls,
  __settings_keybind as __Keybind,
  __settings_notify as __Notify,
  __settings_select as __Select
} from "../../../../components/controls/settings/__controls";
import { __settings_row as __Row } from "../../../../components/layout/__settings_frame";
import type { player_mods_state } from "../../../../lib/settings/__store";
import type { bound_feature_settings, feature_mode } from "../../../../lib/__universal";

export type movement_mod_key =
  | "anti_fling"
  | "backtrack"
  | "desync"
  | "fly"
  | "float"
  | "infinite_jump"
  | "jump_power"
  | "noclip"
  | "target_hovering"
  | "timer"
  | "walkspeed";
export type valued_movement_mod_key = "fly" | "float" | "jump_power" | "walkspeed";
const __mode_labels: Record<feature_mode, string> = {

  hold: "Hold",
  toggle: "Toggle"

};

function option_value(label: string) {

  return (Object.entries(__mode_labels).find(([, value]) => value === label)?.[0] ?? "hold") as feature_mode;

}

/**begin applied_status */
export function applied_status(enabled: boolean, applied: boolean, state: player_mods_state | undefined) {

  if (state?.last_error) return state.last_error;
  if (enabled) return applied ? "Applied and verified" : "Waiting for Roblox focus and a verified write";
  if (applied) return "Waiting for a verified restore";

  return "Restored";

}

/**begin binding_rows */
export function __binding_rows({
  binding,
  description,
  feature,
  on_change,
  on_keybind
}: {
  binding: bound_feature_settings;
  description: string;
  feature: string;
  on_change: (patch: Partial<bound_feature_settings>) => void;
  on_keybind: (keybind: number) => void;
}) {

  return (

    <__Row description={description} label={feature}>
      <__BindingControls checked={binding.enabled} label={feature} on_change={(enabled) => on_change({ enabled })}>
        <__Notify
          checked   = {binding.notify}
          label     = {`${feature} notifications`}
          on_change = {(notify) => on_change({ notify })}
        />
        <__Select
          label     = {`${feature} activation`}
          on_change = {(value) => on_change({ mode: option_value(value) })}
          options   = {Object.values(__mode_labels)}
          value     = {__mode_labels[binding.mode]}
        />
        <__Keybind label={`${feature} keybind`} on_change={on_keybind} value={binding.keybind} />
      </__BindingControls>
    </__Row>

  );

}
