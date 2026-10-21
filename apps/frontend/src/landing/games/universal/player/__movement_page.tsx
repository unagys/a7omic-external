import {
  __settings_button as __Button,
  __settings_collapsible_controls as __BindingControls,
  __settings_keybind as __Keybind,
  __settings_notify as __Notify,
  __settings_slider as __Slider
} from "../../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../../../components/layout/__settings_frame";
import { get_runtime_mode } from "../../../../lib/bridge/__bridge";
import type { player_mods_state } from "../../../../lib/settings/__store";
import {
  __universal_defaults,
  type bound_feature_settings,
  type universal_click_tp_settings,
  type universal_player_mods_settings,
  type universal_state
} from "../../../../lib/__universal";
import {
  __binding_rows,
  applied_status,
  type movement_mod_key,
  type valued_movement_mod_key
} from "./__player_controls";

function __click_tp_row({
  description,
  on_change,
  on_keybind,
  settings
}: {
  description: string;
  on_change: (patch: Partial<universal_click_tp_settings>) => void;
  on_keybind: (keybind: number) => void;
  settings: universal_click_tp_settings;
}) {

  return (

    <__Row
      description = {description}
      label       = "Click TP"
      tooltip     = "Press the assigned key to teleport to the first world surface under the current cursor or captured crosshair."
    >
      <__BindingControls checked={settings.enabled} label="Click TP" on_change={(enabled) => on_change({ enabled })}>
        <__Notify
          checked   = {settings.notify}
          label     = "Click TP notifications"
          on_change = {(notify) => on_change({ notify })}
        />
        <__Keybind label="Click TP keybind" on_change={on_keybind} value={settings.keybind} />
      </__BindingControls>
    </__Row>

  );

}

/**begin movement_page */
export function __movement_page({
  available,
  feature_runtime,
  on_binding,
  on_click_tp,
  on_click_tp_keybind,
  on_keybind,
  on_restore,
  on_value,
  runtime,
  settings
}: {
  available: boolean;
  feature_runtime: universal_state | null;
  on_binding: (key: movement_mod_key, binding: Partial<bound_feature_settings>) => void;
  on_click_tp: (patch: Partial<universal_click_tp_settings>) => void;
  on_click_tp_keybind: (keybind: number) => void;
  on_keybind: (key: movement_mod_key, keybind: number) => void;
  on_restore: () => void;
  on_value: (key: valued_movement_mod_key, value: number) => void;
  runtime: player_mods_state | undefined;
  settings: universal_player_mods_settings;
}) {

  const __BindingRows = __binding_rows;
  const __ClickTpRow  = __click_tp_row;

  const __mode              = get_runtime_mode();
  const __click_tp          = settings.click_tp ?? __universal_defaults.player_mods.click_tp;
  const __restore_available =
    settings.walkspeed.binding.enabled ||
    settings.jump_power.binding.enabled ||
    settings.infinite_jump.enabled ||
    __click_tp.enabled;

  return (

    <fieldset aria-label="Universal movement controls" className="contents" disabled={!available}>
      <__SettingsGroup label="Movement">
        <__Card>
          <__BindingRows
            binding={settings.walkspeed.binding}
            description={
              __mode === "template"
                ? ""
                : applied_status(settings.walkspeed.binding.enabled, runtime?.walkspeed_applied ?? false, runtime)
            }
            feature    = "Speed"
            on_change  = {(binding) => on_binding("walkspeed", binding)}
            on_keybind = {(keybind) => on_keybind("walkspeed", keybind)}
          />
          <__Row label="Speed Amount">
            <__Slider
              label     = "Speed value"
              max       = {500}
              min       = {0}
              on_change = {(value) => on_value("walkspeed", value)}
              step      = {1}
              suffix    = " studs/s"
              value     = {settings.walkspeed.value}
            />
          </__Row>
          <__BindingRows
            binding={settings.jump_power.binding}
            description={
              __mode === "template"
                ? ""
                : applied_status(settings.jump_power.binding.enabled, runtime?.jump_power_applied ?? false, runtime)
            }
            feature    = "Jump Power"
            on_change  = {(binding) => on_binding("jump_power", binding)}
            on_keybind = {(keybind) => on_keybind("jump_power", keybind)}
          />
          <__Row label="Jump Amount">
            <__Slider
              label     = "Jump Power value"
              max       = {500}
              min       = {0}
              on_change = {(value) => on_value("jump_power", value)}
              step      = {1}
              suffix    = ""
              value     = {settings.jump_power.value}
            />
          </__Row>
          <__BindingRows
            binding={settings.infinite_jump}
            description={
              __mode === "template"
                ? ""
                : runtime?.last_error ||
                  (!settings.infinite_jump.enabled
                    ? "Off"
                    : runtime?.infinite_jump_pulsed
                      ? "Jump pulse observed"
                      : runtime?.infinite_jump_ready
                        ? "Ready for the next jump press"
                        : "Waiting for the active character")
            }
            feature    = "Infinite Jump"
            on_change  = {(binding) => on_binding("infinite_jump", binding)}
            on_keybind = {(keybind) => on_keybind("infinite_jump", keybind)}
          />
          <__ClickTpRow
            description={
              __mode === "template"
                ? ""
                : feature_runtime?.click_tp?.error ||
                  (__click_tp.enabled
                    ? __click_tp.keybind === 0
                      ? "Assign a key to arm cursor teleport."
                      : feature_runtime?.click_tp?.status === "applied"
                        ? "Last teleport applied and verified."
                        : "Armed for the next verified key press."
                    : "Off")
            }
            on_change  = {on_click_tp}
            on_keybind = {on_click_tp_keybind}
            settings   = {__click_tp}
          />
          <__Row label="Click TP Range">
            <__Slider
              label     = "Click TP maximum distance"
              max       = {10000}
              min       = {25}
              on_change = {(max_distance) => on_click_tp({ max_distance })}
              step      = {25}
              suffix    = " studs"
              value     = {__click_tp.max_distance}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Recovery">
        <__Card>
          <__Row tooltip="Disable Speed, Jump Power, Infinite Jump, and Click TP together." label="Restore Movement">
            <__Button disabled={!__restore_available} label="Restore Movement" on_click={on_restore} />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </fieldset>

  );

}
