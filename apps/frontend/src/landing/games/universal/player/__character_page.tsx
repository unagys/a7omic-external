import {
  __settings_button as __Button,
  __settings_color_picker as __ColorPicker,
  __settings_select as __Select,
  __settings_slider as __Slider,
  __settings_toggle as __Toggle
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
  type universal_backtrack_settings,
  type universal_desync_settings,
  type universal_hitbox_settings,
  type universal_player_mods_settings,
  type universal_state,
  type universal_target_hovering_settings,
  type universal_timer_settings
} from "../../../../lib/__universal";
import {
  __binding_rows,
  applied_status,
  type movement_mod_key,
  type valued_movement_mod_key
} from "./__player_controls";

const __hitbox_parts: Record<universal_hitbox_settings["part"], string> = {

  all: "All Parts",
  head: "Head",
  humanoid_root_part: "Root Part"

};

/**begin character_page */
export function __character_page({
  available,
  feature_runtime,
  on_backtrack,
  on_binding,
  on_desync,
  on_hitbox,
  on_keybind,
  on_restore,
  on_target_hovering,
  on_timer,
  on_value,
  runtime,
  settings
}: {
  available: boolean;
  feature_runtime: universal_state | null;
  on_backtrack: (patch: Partial<universal_backtrack_settings>) => void;
  on_binding: (key: movement_mod_key, binding: Partial<bound_feature_settings>) => void;
  on_desync: (patch: Partial<universal_desync_settings>) => void;
  on_hitbox: (patch: Partial<universal_hitbox_settings>) => void;
  on_keybind: (key: movement_mod_key, keybind: number) => void;
  on_restore: () => void;
  on_target_hovering: (patch: Partial<universal_target_hovering_settings>) => void;
  on_timer: (patch: Partial<universal_timer_settings>) => void;
  on_value: (key: valued_movement_mod_key, value: number) => void;
  runtime: player_mods_state | undefined;
  settings: universal_player_mods_settings;
}) {

  const __BindingRows = __binding_rows;

  const __mode            = get_runtime_mode();
  const __backtrack       = settings.backtrack ?? __universal_defaults.player_mods.backtrack;
  const __desync          = settings.desync ?? __universal_defaults.player_mods.desync;
  const __float           = settings.float ?? __universal_defaults.player_mods.float;
  const __hitbox          = settings.hitbox_extender ?? __universal_defaults.player_mods.hitbox_extender;
  const __target_hovering = settings.target_hovering ?? __universal_defaults.player_mods.target_hovering;
  const __timer           = settings.timer ?? __universal_defaults.player_mods.timer;

  const __restore_available =
    settings.fly.binding.enabled ||
    __float.binding.enabled ||
    settings.noclip.enabled ||
    settings.anti_fling.enabled ||
    __backtrack.binding.enabled ||
    __desync.binding.enabled ||
    __target_hovering.binding.enabled ||
    __timer.binding.enabled ||
    __hitbox.enabled;

  return (

    <fieldset aria-label="Universal character controls" className="contents" disabled={!available}>
      <__SettingsGroup label="Character">
        <__Card>
          <__BindingRows
            binding={settings.fly.binding}
            description={
              __mode === "template"
                ? ""
                : applied_status(settings.fly.binding.enabled, runtime?.fly_applied ?? false, runtime)
            }
            feature    = "Fly"
            on_change  = {(binding) => on_binding("fly", binding)}
            on_keybind = {(keybind) => on_keybind("fly", keybind)}
          />
          <__Row label="Fly Speed">
            <__Slider
              label     = "Fly speed"
              max       = {500}
              min       = {1}
              on_change = {(value) => on_value("fly", value)}
              step      = {1}
              suffix    = " studs/s"
              value     = {settings.fly.value}
            />
          </__Row>
          <fieldset className="contents" disabled={__mode !== "template" && runtime?.float_applied === undefined}>
            <__BindingRows
              binding={__float.binding}
              description={
                __mode === "template"
                  ? ""
                  : settings.fly.binding.enabled
                    ? "Paused while Fly is active"
                    : runtime?.float_applied === undefined
                      ? "Unavailable in the connected runtime"
                      : applied_status(__float.binding.enabled, runtime.float_applied, runtime)
              }
              feature    = "Float"
              on_change  = {(binding) => on_binding("float", binding)}
              on_keybind = {(keybind) => on_keybind("float", keybind)}
            />
            <__Row
              label   = "Float Height"
              tooltip = "Hold this many studs above the height where Float starts. Horizontal movement stays under game control."
            >
              <__Slider
                label     = "Float height"
                max       = {100}
                min       = {-100}
                on_change = {(value) => on_value("float", value)}
                step      = {0.5}
                suffix    = " studs"
                value     = {__float.value}
              />
            </__Row>
          </fieldset>
          <__BindingRows
            binding={settings.noclip}
            description={
              __mode === "template"
                ? ""
                : applied_status(settings.noclip.enabled, runtime?.noclip_applied ?? false, runtime)
            }
            feature    = "Noclip"
            on_change  = {(binding) => on_binding("noclip", binding)}
            on_keybind = {(keybind) => on_keybind("noclip", keybind)}
          />
          <__BindingRows
            binding={settings.anti_fling}
            description={
              __mode === "template"
                ? ""
                : runtime?.last_error ||
                  (!settings.anti_fling.enabled
                    ? "Off"
                    : runtime?.anti_fling_applied
                      ? "Excess velocity cleared"
                      : runtime?.anti_fling_ready
                        ? "Monitoring character velocity"
                        : "Waiting for the active character")
            }
            feature    = "Anti-Fling"
            on_change  = {(binding) => on_binding("anti_fling", binding)}
            on_keybind = {(keybind) => on_keybind("anti_fling", keybind)}
          />
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Hitbox Extender">
        <__Card>
          <__Row
            description={
              __mode === "template"
                ? ""
                : feature_runtime?.hitbox_extender?.error ||
                  (!__hitbox.enabled
                    ? "Off"
                    : feature_runtime?.hitbox_extender?.status === "applied"
                      ? `${feature_runtime.hitbox_extender.applied_parts} parts verified across ${feature_runtime.hitbox_extender.eligible_players} players`
                      : "Waiting for eligible player parts")
            }
            label="Hitbox Extender"
          >
            <__Toggle
              checked   = {__hitbox.enabled}
              label     = "Hitbox Extender enabled"
              on_change = {(enabled) => on_hitbox({ enabled })}
            />
          </__Row>
          <__Row label="Visualize">
            <div className="flex items-center gap-2">
              <__Toggle
                checked   = {__hitbox.visualize}
                disabled  = {!__hitbox.enabled}
                label     = "Visualize extended hitboxes"
                on_change = {(visualize) => on_hitbox({ visualize })}
              />
              <__ColorPicker
                disabled  = {!__hitbox.enabled || !__hitbox.visualize}
                label     = "Hitbox visualization color"
                on_change = {(color) => on_hitbox({ color })}
                swatch_only
                value={__hitbox.color}
              />
            </div>
          </__Row>
          <__Row label="Team Check">
            <__Toggle
              checked   = {__hitbox.team_check}
              disabled  = {!__hitbox.enabled}
              label     = "Hitbox team check"
              on_change = {(team_check) => on_hitbox({ team_check })}
            />
          </__Row>
          <__Row label="Health Check">
            <__Toggle
              checked   = {__hitbox.health_check}
              disabled  = {!__hitbox.enabled}
              label     = "Hitbox health check"
              on_change = {(health_check) => on_hitbox({ health_check })}
            />
          </__Row>
          <__Row label="Hitbox Part">
            <__Select
              disabled = {!__hitbox.enabled}
              label    = "Hitbox part"
              on_change={(value) =>
                on_hitbox({
                  part: (Object.entries(__hitbox_parts).find(([, label]) => label === value)?.[0] ??
                    "all") as universal_hitbox_settings["part"]
                })
              }
              options = {Object.values(__hitbox_parts)}
              value   = {__hitbox_parts[__hitbox.part]}
            />
          </__Row>
          <__Row label="Hitbox Size">
            <__Slider
              disabled  = {!__hitbox.enabled}
              label     = "Hitbox size"
              max       = {50}
              min       = {1}
              on_change = {(size) => on_hitbox({ size })}
              step      = {0.5}
              suffix    = " studs"
              value     = {__hitbox.size}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Exploit">
        <__Card>
          <__BindingRows
            binding={__backtrack.binding}
            description={
              __mode === "template"
                ? ""
                : !__backtrack.binding.enabled
                  ? "Off"
                  : feature_runtime?.backtrack?.status === "active"
                    ? `${feature_runtime.backtrack.historical_players} historical players at ${feature_runtime.backtrack.selected_age_ms ?? __backtrack.interval_ms} ms`
                    : feature_runtime?.backtrack?.status === "ready"
                      ? "History ready for activation"
                      : "Collecting verified player poses"
            }
            feature    = "Backtrack"
            on_change  = {(binding) => on_binding("backtrack", binding)}
            on_keybind = {(keybind) => on_keybind("backtrack", keybind)}
          />
          <__Row label="Visualize">
            <div className="flex items-center gap-2">
              <__Toggle
                checked   = {__backtrack.visualize}
                disabled  = {!__backtrack.binding.enabled}
                label     = "Visualize backtrack pose"
                on_change = {(visualize) => on_backtrack({ visualize })}
              />
              <__ColorPicker
                disabled  = {!__backtrack.binding.enabled || !__backtrack.visualize}
                label     = "Backtrack visualization color"
                on_change = {(color) => on_backtrack({ color })}
                swatch_only
                value={__backtrack.color}
              />
            </div>
          </__Row>
          <__Row
            label   = "Use Tick"
            tooltip = "Latch one historical generation per interval while active instead of refreshing the selected pose every control frame."
          >
            <__Toggle
              checked   = {__backtrack.use_tick}
              disabled  = {!__backtrack.binding.enabled}
              label     = "Backtrack tick latching"
              on_change = {(use_tick) => on_backtrack({ use_tick })}
            />
          </__Row>
          <__Row label="Interval">
            <__Slider
              disabled  = {!__backtrack.binding.enabled}
              label     = "Backtrack history interval"
              max       = {1000}
              min       = {25}
              on_change = {(interval_ms) => on_backtrack({ interval_ms })}
              step      = {5}
              suffix    = " ms"
              value     = {__backtrack.interval_ms}
            />
          </__Row>
          <__BindingRows
            binding={__timer.binding}
            description={
              __mode === "template"
                ? ""
                : feature_runtime?.timer?.error ||
                  (!__timer.binding.enabled
                    ? "Off"
                    : feature_runtime?.timer?.applied
                      ? `${feature_runtime.timer.applied_world_steps ?? __timer.multiply}x simulation step applied and verified`
                      : "Ready for activation while Roblox is focused")
            }
            feature    = "Timer Manipulation"
            on_change  = {(binding) => on_binding("timer", binding)}
            on_keybind = {(keybind) => on_keybind("timer", keybind)}
          />
          <__Row
            label   = "Multiply"
            tooltip = "Set the Roblox world step override. This speeds local movement, action clocks, and cooldown progression driven by the simulation step."
          >
            <__Slider
              disabled  = {!__timer.binding.enabled}
              label     = "Timer multiplication"
              max       = {8}
              min       = {1}
              on_change = {(multiply) => on_timer({ multiply })}
              step      = {1}
              suffix    = "x"
              value     = {__timer.multiply}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Target Hovering">
        <__Card>
          <__BindingRows
            binding={__target_hovering.binding}
            description={
              __mode === "template"
                ? ""
                : !__target_hovering.binding.enabled
                  ? "Off"
                  : feature_runtime?.target_hovering?.error ||
                    (feature_runtime?.target_hovering?.applied
                      ? `Orbiting ${feature_runtime.target_hovering.target ?? "target"}`
                      : feature_runtime?.target_hovering?.status === "no_target"
                        ? "No eligible on-screen target"
                        : "Ready for activation")
            }
            feature    = "Target Hovering"
            on_change  = {(binding) => on_binding("target_hovering", binding)}
            on_keybind = {(keybind) => on_keybind("target_hovering", keybind)}
          />
          <__Row label="Display Circle">
            <div className="flex items-center gap-2">
              <__Toggle
                checked   = {__target_hovering.display_circle}
                disabled  = {!__target_hovering.binding.enabled}
                label     = "Display target hovering circle"
                on_change = {(display_circle) => on_target_hovering({ display_circle })}
              />
              <__ColorPicker
                disabled  = {!__target_hovering.binding.enabled || !__target_hovering.display_circle}
                label     = "Target hovering circle color"
                on_change = {(color) => on_target_hovering({ color })}
                swatch_only
                value={__target_hovering.color}
              />
            </div>
          </__Row>
          <__Row label="Team Check">
            <__Toggle
              checked   = {__target_hovering.team_check}
              disabled  = {!__target_hovering.binding.enabled}
              label     = "Target hovering team check"
              on_change = {(team_check) => on_target_hovering({ team_check })}
            />
          </__Row>
          <__Row label="Health Check">
            <__Toggle
              checked   = {__target_hovering.health_check}
              disabled  = {!__target_hovering.binding.enabled}
              label     = "Target hovering health check"
              on_change = {(health_check) => on_target_hovering({ health_check })}
            />
          </__Row>
          <__Row label="Radius">
            <__Slider
              disabled  = {!__target_hovering.binding.enabled}
              label     = "Target hovering radius"
              max       = {100}
              min       = {2}
              on_change = {(radius) => on_target_hovering({ radius })}
              step      = {0.5}
              suffix    = " studs"
              value     = {__target_hovering.radius}
            />
          </__Row>
          <__Row label="Speed">
            <__Slider
              disabled  = {!__target_hovering.binding.enabled}
              label     = "Target hovering speed"
              max       = {720}
              min       = {1}
              on_change = {(speed) => on_target_hovering({ speed })}
              step      = {1}
              suffix    = " deg/s"
              value     = {__target_hovering.speed}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Desync">
        <__Card>
          <__BindingRows
            binding={__desync.binding}
            description={
              __mode === "template"
                ? ""
                : feature_runtime?.desync?.error ||
                  (!__desync.binding.enabled
                    ? "Off"
                    : feature_runtime?.desync?.applied
                      ? `Server-Sided / ${feature_runtime.desync.phase}`
                      : "Ready for activation while Roblox is focused")
            }
            feature    = "Desync"
            on_change  = {(binding) => on_binding("desync", binding)}
            on_keybind = {(keybind) => on_keybind("desync", keybind)}
          />
          <__Row label="Remove Walk Animation">
            <__Toggle
              checked   = {__desync.remove_walk_animation}
              disabled  = {!__desync.binding.enabled}
              label     = "Remove walk animation during desync"
              on_change = {(remove_walk_animation) => on_desync({ remove_walk_animation })}
            />
          </__Row>
          <__Row label="Display Server Position">
            <__Toggle
              checked   = {__desync.display_server_position}
              disabled  = {!__desync.binding.enabled}
              label     = "Display desync server position"
              on_change = {(display_server_position) => on_desync({ display_server_position })}
            />
          </__Row>
          <__Row label="Reset on Desync Off">
            <__Toggle
              checked   = {__desync.reset_on_desync_off}
              disabled  = {!__desync.binding.enabled}
              label     = "Reset position when desync turns off"
              on_change = {(reset_on_desync_off) => on_desync({ reset_on_desync_off })}
            />
          </__Row>
          <__Row
            label   = "Use Tick"
            tooltip = "Open one short verified sender window at each interval, then gate the sender again."
          >
            <__Toggle
              checked   = {__desync.use_tick}
              disabled  = {!__desync.binding.enabled}
              label     = "Desync tick timing"
              on_change = {(use_tick) => on_desync({ use_tick })}
            />
          </__Row>
          <__Row label="Desync Interval">
            <__Slider
              disabled  = {!__desync.binding.enabled || !__desync.use_tick}
              label     = "Desync interval"
              max       = {1000}
              min       = {25}
              on_change = {(interval_ms) => on_desync({ interval_ms })}
              step      = {5}
              suffix    = " ms"
              value     = {__desync.interval_ms}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Recovery">
        <__Card>
          <__Row tooltip="Disable every active Character and Exploit override together." label="Restore Character">
            <__Button disabled={!__restore_available} label="Restore Character" on_click={on_restore} />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </fieldset>

  );

}
