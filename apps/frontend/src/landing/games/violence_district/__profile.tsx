import { Suspense, useEffect, useState } from "react";
import { shallow_equal, use_settings } from "../../../lib/settings/__use_settings";
import { createPortal } from "react-dom";

import {
  __settings_button as __Button,
  __settings_keybind as __Keybind,
  __settings_select as __Select,
  __settings_toggle as __Toggle
} from "../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../../components/layout/__settings_frame";
import { get_runtime_mode } from "../../../lib/bridge/__bridge";
import {
  __violence_district_defaults,
  type settings_snapshot,
  type settings_store,
  type violence_district_settings as persisted_violence_district_settings
} from "../../../lib/settings/__store";
import { __vd_binding_defaults, type vd_action, type vd_binding } from "../../../lib/settings/__vd_bindings";
import { __vd_bindings as __VdBindings } from "./__bindings";
import {
  __button_row as __ButtonRow,
  __color_toggle_row as __ColorToggleRow,
  __select_row as __SelectRow,
  __slider_row as __SliderRow,
  __toggle_row as __ToggleRow
} from "./__profile_rows";
import { __preview as __Preview } from "./__profile_preview";
import { __defaults } from "./__profile_defaults";
import { __vd_external_features as __VdExternalFeatures } from "./__external_features";
import { __vd_silent as __VdSilent } from "./__silent";
import { __vd_aim as __VdAim } from "./__aim";
import { __vd_mouse_free as __VdMouseFree } from "./__mouse_free";

export type violence_district_page = "vd_combat" | "vd_misc" | "vd_player" | "vd_settings" | "vd_visuals" | "vd_world";

type violence_district_settings   = typeof __defaults;
type violence_district_alert_key  = keyof persisted_violence_district_settings["alerts"];
type violence_district_combat_key = keyof persisted_violence_district_settings["combat"];
type violence_district_player_key = keyof persisted_violence_district_settings["player"];
type violence_district_visual_key = keyof persisted_violence_district_settings["visuals"];
type violence_district_world_key  = keyof persisted_violence_district_settings["world"];

function select_snapshot(snapshot: settings_snapshot) {

  return snapshot;

}

function same_panel(left: settings_snapshot, right: settings_snapshot) {

  const previous = left.state;
  const next     = right.state;

  return (

    left.loading === right.loading &&
    left.error === right.error &&
    Boolean(previous) === Boolean(next) &&
    previous?.settings.violence_district === next?.settings.violence_district &&
    previous?.connection === next?.connection &&
    previous?.selected_game === next?.selected_game &&
    previous?.profile_status === next?.profile_status &&
    previous?.profile_error === next?.profile_error &&
    previous?.target_generation === next?.target_generation &&
    previous?.target_identity_verified === next?.target_identity_verified &&
    Boolean(previous?.player_mods_state) === Boolean(next?.player_mods_state) &&
    previous?.player_mods_state?.last_error === next?.player_mods_state?.last_error &&
    previous?.player_mods_state?.requested_jump === next?.player_mods_state?.requested_jump &&
    previous?.player_mods_state?.jump_applied === next?.player_mods_state?.jump_applied &&
    shallow_equal(previous?.notification_receipt, next?.notification_receipt)

  );

}

/**begin violence district */
export function __violence_district({
  on_preview_change,
  on_unselect_game,
  page,
  preview_active = false,
  preview_host_id,
  preview_open = false,
  store,
  unselect_error,
  unselecting = false
}: {
  on_preview_change?: ((open: boolean) => void) | undefined;
  on_unselect_game?: (() => void) | undefined;
  page: violence_district_page;
  preview_active?: boolean;
  preview_host_id?: string | undefined;
  preview_open?: boolean;
  store?: settings_store | undefined;
  unselect_error?: string | null | undefined;
  unselecting?: boolean;
}) {

  const [settings, set_settings]         = useState<violence_district_settings>(__defaults);
  const [preview_host, set_preview_host] = useState<HTMLElement | null>(null);
  useEffect(() => {

    set_preview_host(
      preview_host_id && preview_open && preview_active && page === "vd_visuals"
        ? document.getElementById(preview_host_id)
        : null
    );

  }, [page, preview_active, preview_host_id, preview_open]);
  const [binding_settings, set_binding_settings] = useState(() => structuredClone(__vd_binding_defaults));
  const __snapshot                               = use_settings(store, select_snapshot, same_panel);
  const __runtime_ready                          =
    get_runtime_mode() === "template" ||
    Boolean(
      __snapshot?.state &&
      __snapshot.state.connection === "attached" &&
      __snapshot.state.profile_status === "active" &&
      __snapshot.state.selected_game === "violence_district" &&
      __snapshot.state.target_identity_verified &&
      !__snapshot.state.profile_error
    );
  const __visuals                                = __snapshot?.state?.settings.violence_district.visuals ?? {
    ...__violence_district_defaults.visuals,
    ...settings
  };
  const __alerts                                 = __snapshot?.state?.settings.violence_district.alerts;
  const __combat                                 = __snapshot?.state?.settings.violence_district.combat;
  const __external                               = __snapshot?.state?.settings.violence_district.external ?? {
    ability_hazard_esp: settings.ability_hazard_esp,
    round_status: settings.round_status,
    scp_esp: settings.scp_esp,
    chase_assist: settings.chase_assist,
    cure_predictor: settings.cure_predictor,
    hidden_assist: settings.hidden_assist,
    hidden_key: settings.hidden_key,
    stalker_assist: settings.stalker_assist,
    stalker_key: settings.stalker_key
  };
  const __player                                 = __snapshot?.state?.settings.violence_district.player;
  const __world                                  = __snapshot?.state?.settings.violence_district.world;
  const __bindings                               = __snapshot?.state?.settings.violence_district.bindings ?? binding_settings;
  const __auto_sprint                            = __player?.auto_sprint ?? settings.auto_sprint;
  const __fov_override                           = __player?.fov_override ?? settings.fov_override;
  const __jump_mode                              = __player?.jump_mode ?? settings.jump_mode;
  const __no_slow                                = __player?.no_slow ?? settings.no_slow;
  const __no_stun                                = __player?.no_stun ?? settings.no_stun;
  const __jump_receipt                           = __snapshot?.state?.player_mods_state;
  const __jump_note                              = !__jump_receipt
    ? "Runtime state unavailable"
    : __jump_receipt.last_error !== null
      ? __jump_receipt.last_error
      : __jump_mode === "disabled"
        ? "Disabled"
        : __jump_receipt.requested_jump === __jump_mode && __jump_receipt.jump_applied
          ? "Applied"
          : "Not applied";
  const __notification                           = __snapshot?.state?.notification_receipt;
  const __notification_note                      = __notification
    ? [
        `Latest backend notification receipt: ${__notification.status}`,
        __notification.notification_id === null ? null : `id ${__notification.notification_id}`,
        __notification.reason === null ? null : `reason ${__notification.reason}`,
        __notification.source_key === null ? null : `source ${__notification.source_key}`,
        __notification.source_sequence === null ? null : `sequence ${__notification.source_sequence}`,
        __notification.observed_at_ms === null ? null : `observed ${__notification.observed_at_ms} ms`,
        `visible ${__notification.visible}`,
        `focused ${__notification.focused}`
      ]
        .filter((value) => value !== null)
        .join(" · ")
    : "Latest backend notification receipt: app state unavailable";
  function update_visual<key extends violence_district_visual_key>(
    key: key,
    value: persisted_violence_district_settings["visuals"][key]
  ) {

    set_settings((current) => ({ ...current, [key]: value }));
    if (store) void store.update({ violence_district: { visuals: { [key]: value } } });

  }

  function update_alert<key extends violence_district_alert_key>(
    key: key,
    value: persisted_violence_district_settings["alerts"][key]
  ) {

    set_settings((current) => ({ ...current, [key]: value }));
    if (store) void store.update({ violence_district: { alerts: { [key]: value } } });

  }

  function update_combat<key extends violence_district_combat_key>(
    key: key,
    value: persisted_violence_district_settings["combat"][key]
  ) {

    const __local_key =
      (
        {
          parry_cooldown_ms: "parry_cooldown",
          reaction_delay_ms: "reaction_delay"
        } as const
      )[key as "parry_cooldown_ms" | "reaction_delay_ms"] ?? key;
    set_settings((current) => ({ ...current, [__local_key]: value }));
    if (store) void store.update({ violence_district: { combat: { [key]: value } } });

  }

  function update_nearby_range(value: number) {

    const __rearm = Math.max(value, __alerts?.killer_nearby_rearm_range ?? settings.killer_nearby_rearm_range);
    set_settings((current) => ({ ...current, killer_nearby_range: value, killer_nearby_rearm_range: __rearm }));
    if (store)
      void store.update({
        violence_district: { alerts: { killer_nearby_range: value, killer_nearby_rearm_range: __rearm } }
      });

  }

  function update_player<key extends violence_district_player_key>(
    key: key,
    value: persisted_violence_district_settings["player"][key]
  ) {

    set_settings((current) => ({ ...current, [key]: value }));
    if (store) void store.update({ violence_district: { player: { [key]: value } } });

  }

  function update_external(patch: Partial<persisted_violence_district_settings["external"]>) {

    set_settings((current) => ({ ...current, ...patch }));
    if (store) void store.update({ violence_district: { external: patch } });

  }

  function update_fov(value: number) {

    set_settings((current) => ({ ...current, fov: value, fov_override: true }));
    if (store) void store.update({ violence_district: { player: { fov: value, fov_override: true } } });

  }

  function revert_fov() {

    set_settings((current) => ({ ...current, fov_override: false }));
    if (store) void store.update({ violence_district: { player: { fov_override: false } } });

  }

  function update_world<key extends violence_district_world_key>(
    key: key,
    value: persisted_violence_district_settings["world"][key]
  ) {

    set_settings((current) => ({ ...current, [key === "skill_check_delay_ms" ? "skill_check_delay" : key]: value }));
    if (store) void store.update({ violence_district: { world: { [key]: value } } });

  }

  function update_binding(action: vd_action, patch: Partial<vd_binding>) {

    set_binding_settings((current) => ({ ...current, [action]: { ...current[action], ...patch } }));
    if (store) void store.update({ violence_district: { bindings: { [action]: patch } } });

  }

  if (page === "vd_combat") {
    return (

      <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="combat">
        <__VdAim
          value = {__snapshot?.state?.settings.violence_district.aim ?? __violence_district_defaults.aim}
          ready = {__runtime_ready}
          on_change={(patch) => {

            if (store) void store.update({ violence_district: patch });

          }}
        />
        <__VdSilent
          value   = {__snapshot?.state?.settings.violence_district.silent_aim ?? __violence_district_defaults.silent_aim}
          visuals = {__visuals ?? __violence_district_defaults.visuals}
          ready   = {__runtime_ready}
          on_change={(silent_aim) => {

            if (store)
              void store.update({
                violence_district: {
                  silent_aim,
                  ...(silent_aim.binding?.enabled ? { aim: { mode: "off" as const } } : {})
                }
              });

          }}
          on_visual_change={(visuals) => {

            if (store) void store.update({ violence_district: { visuals } });

          }}
        />
        <__VdExternalFeatures on_change={update_external} ready={__runtime_ready} section="combat" value={__external} />
        <__SettingsGroup label="Flashlight Save">
          <__Card>
            <__ToggleRow
              checked       = {__combat?.flashlight_assist ?? settings.flashlight_assist}
              label         = "Flashlight Save"
              on_change     = {(value) => update_combat("flashlight_assist", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            >
              <__Keybind
                label     = "Violence District Flashlight Activation"
                on_change = {(value) => update_combat("flashlight_key", value)}
                value     = {__combat?.flashlight_key ?? settings.flashlight_key}
              />
            </__ToggleRow>
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Auto Parry">
          <__Card>
            <__ToggleRow
              checked       = {__combat?.auto_parry ?? settings.auto_parry}
              label         = "Auto Parry"
              on_change     = {(value) => update_combat("auto_parry", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            >
              <__Keybind
                label     = "Violence District Auto Parry Toggle"
                on_change = {(value) => update_combat("parry_key", value)}
                value     = {__combat?.parry_key ?? settings.parry_key}
              />
            </__ToggleRow>
            <__SelectRow
              label="Parry Mode"
              on_change={(value) =>
                update_combat(
                  "parry_mode",
                  value.toLowerCase() as persisted_violence_district_settings["combat"]["parry_mode"]
                )
              }
              options = {["Legit", "Normal", "Aggressive"]}
              value   = {`${(__combat?.parry_mode ?? settings.parry_mode).slice(0, 1).toUpperCase()}${(__combat?.parry_mode ?? settings.parry_mode).slice(1)}`}
            />
            <__SliderRow
              label     = "Parry Distance"
              max       = {50}
              min       = {1}
              on_change = {(value) => update_combat("parry_distance", value)}
              suffix    = " studs"
              value     = {__combat?.parry_distance ?? settings.parry_distance}
            />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Targeting">
          <__Card>
            <__SelectRow
              label="Target Mode"
              on_change={(value) =>
                update_combat("target_mode", value === "Nearest" ? "nearest" : "closest_to_crosshair")
              }
              options = {["Nearest", "Closest to Crosshair"]}
              value   = {(__combat?.target_mode ?? settings.target_mode) === "nearest" ? "Nearest" : "Closest to Crosshair"}
            />
            <__SliderRow
              label     = "Max Distance"
              max       = {1000}
              min       = {10}
              on_change = {(value) => update_combat("target_max_distance", value)}
              step      = {10}
              suffix    = " studs"
              value     = {__combat?.target_max_distance ?? settings.target_max_distance}
            />
            <__SliderRow
              label     = "Target FOV"
              max       = {360}
              min       = {10}
              on_change = {(value) => update_combat("target_fov", value)}
              step      = {5}
              suffix    = "°"
              value     = {__combat?.target_fov ?? settings.target_fov}
            />
            <__ToggleRow
              checked   = {__combat?.ignore_downed ?? settings.ignore_downed}
              label     = "Ignore Downed"
              on_change = {(value) => update_combat("ignore_downed", value)}
            />
            <__ToggleRow
              checked   = {__combat?.target_indicator ?? settings.target_indicator}
              label     = "Target Indicator"
              on_change = {(value) => update_combat("target_indicator", value)}
            />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Killer">
          <__Card>
            <__ToggleRow
              checked       = {__combat?.auto_attack ?? settings.auto_attack}
              label         = "Auto Attack"
              on_change     = {(value) => update_combat("auto_attack", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
            <__SliderRow
              label     = "Attack Range"
              max       = {50}
              min       = {1}
              on_change = {(value) => update_combat("attack_range", value)}
              suffix    = " studs"
              value     = {__combat?.attack_range ?? settings.attack_range}
            />
            <__VdBindings
              action        = "lunge"
              value         = {__bindings}
              on_binding    = {update_binding}
              checked       = {__combat?.lunge_assist ?? settings.lunge_assist}
              label         = "Lunge Assist"
              on_change     = {(value) => update_combat("lunge_assist", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
            <__VdBindings
              action        = "carry"
              value         = {__bindings}
              on_binding    = {update_binding}
              checked       = {__combat?.auto_carry ?? settings.auto_carry}
              label         = "Auto Carry"
              on_change     = {(value) => update_combat("auto_carry", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
            <__VdBindings
              action        = "hook"
              value         = {__bindings}
              on_binding    = {update_binding}
              checked       = {__combat?.auto_hook ?? settings.auto_hook}
              label         = "Auto Hook"
              on_change     = {(value) => update_combat("auto_hook", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
            <__VdBindings
              action        = "kick"
              value         = {__bindings}
              on_binding    = {update_binding}
              checked       = {__combat?.auto_kick ?? settings.auto_kick}
              label         = "Auto Generator Kick"
              on_change     = {(value) => update_combat("auto_kick", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
            <__VdBindings
              action        = "break_pallet"
              value         = {__bindings}
              on_binding    = {update_binding}
              checked       = {__combat?.auto_break ?? settings.auto_break}
              label         = "Auto Pallet Break"
              on_change     = {(value) => update_combat("auto_break", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
          </__Card>
        </__SettingsGroup>
      </div>

    );
  }

  if (page === "vd_visuals") {
    return (

      <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="visuals">
        <__Card>
          <__SelectRow
            label="ESP Presets"
            on_change={(value) =>
              update_visual(
                "esp_preset",
                value.toLowerCase() as persisted_violence_district_settings["visuals"]["esp_preset"]
              )
            }
            options={["Minimal", "Contextual", "Focus", "Detailed"]}
            value={(() => {

              const value = __visuals?.esp_preset ?? settings.esp_preset;
              return value[0]!.toUpperCase() + value.slice(1);

            })()}
          />
          <__Row label="Preview">
            <__Button
              label    = {preview_open ? "Close Preview" : "Open Preview"}
              on_click = {() => on_preview_change?.(!preview_open)}
            />
          </__Row>
        </__Card>
        {preview_host && preview_open && preview_active
          ? createPortal(
              <Suspense fallback={null}>
                <__Preview settings={__visuals} />
              </Suspense>,
              preview_host
            )
          : null}
        <__SettingsGroup label="Players">
          <__Card>
            <__ToggleRow
              checked   = {__visuals?.esp ?? false}
              label     = "ESP"
              on_change = {(value) => update_visual("esp", value)}
            />
            <__ColorToggleRow
              checked         = {__visuals?.survivor_esp ?? false}
              color_label     = "Survivor Color"
              color_value     = {__visuals?.survivor_color ?? settings.survivor_color}
              label           = "Survivor ESP"
              on_change       = {(value) => update_visual("survivor_esp", value)}
              on_color_change = {(value) => update_visual("survivor_color", value)}
            />
            <__ToggleRow
              checked   = {__visuals?.survivor_avatar ?? settings.survivor_avatar}
              label     = "Show Avatar"
              on_change = {(value) => update_visual("survivor_avatar", value)}
            />
            <__ToggleRow
              checked   = {__visuals?.survivor_display_name ?? settings.survivor_display_name}
              label     = "Show Display Name"
              on_change = {(value) => update_visual("survivor_display_name", value)}
            />
            <__Row label="Box">
              <div className="flex items-center gap-3">
                <div className="flex items-center gap-2">
                  <__Select
                    label     = "Violence District Box Mode"
                    on_change = {(value) => update_visual("box_mode", value === "Corner" ? "corner" : "full")}
                    options   = {["Full", "Corner"]}
                    value     = {(__visuals?.box_mode ?? settings.box_mode) === "corner" ? "Corner" : "Full"}
                  />
                  <__Toggle
                    checked   = {__visuals?.box_enabled ?? false}
                    label     = "Violence District Box"
                    on_change = {(value) => update_visual("box_enabled", value)}
                  />
                </div>
              </div>
            </__Row>
            <__ToggleRow
              checked   = {__visuals?.name ?? false}
              label     = "Name"
              on_change = {(value) => update_visual("name", value)}
            />
            <__ToggleRow
              checked   = {__visuals?.player_distance ?? false}
              label     = "Distance"
              on_change = {(value) => update_visual("player_distance", value)}
            />
            <__ToggleRow
              checked   = {__visuals?.health_bar ?? false}
              label     = "Health Bar"
              on_change = {(value) => update_visual("health_bar", value)}
            />
            <__ToggleRow
              checked   = {__visuals?.skeleton ?? false}
              label     = "Skeleton"
              on_change = {(value) => update_visual("skeleton", value)}
            />
            <__ToggleRow
              checked   = {__visuals?.tracer ?? false}
              label     = "Tracer"
              on_change = {(value) => update_visual("tracer", value)}
            />
            <__ToggleRow
              checked   = {__visuals?.role ?? false}
              label     = "Role"
              on_change = {(value) => update_visual("role", value)}
            />
            <__ToggleRow
              checked   = {__visuals?.equipped_item ?? false}
              label     = "Equipped Item"
              on_change = {(value) => update_visual("equipped_item", value)}
            />
            <__ToggleRow
              checked   = {__visuals?.item_readiness ?? false}
              label     = "Item Readiness"
              note      = "Observed spear count and passive state; other items remain unknown."
              on_change = {(value) => update_visual("item_readiness", value)}
            />
            <__ColorToggleRow
              checked         = {__visuals?.downed_indicator ?? settings.downed_indicator}
              color_label     = "Downed Survivor Color"
              color_value     = {__visuals?.downed_survivor_color ?? settings.downed_survivor_color}
              label           = "Survivor Status"
              on_change       = {(value) => update_visual("downed_indicator", value)}
              on_color_change = {(value) => update_visual("downed_survivor_color", value)}
            />
            <__SliderRow
              label     = "Max Distance"
              max       = {5000}
              min       = {50}
              on_change = {(value) => update_visual("player_max_distance", value)}
              step      = {50}
              suffix    = " studs"
              value     = {__visuals?.player_max_distance ?? settings.player_max_distance}
            />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Killer">
          <__Card>
            <__ColorToggleRow
              checked         = {__visuals?.killer_esp ?? false}
              color_label     = "Killer Color"
              color_value     = {__visuals?.killer_color ?? settings.killer_color}
              label           = "Killer ESP"
              on_change       = {(value) => update_visual("killer_esp", value)}
              on_color_change = {(value) => update_visual("killer_color", value)}
            />
            <__ToggleRow
              checked   = {__visuals?.killer_avatar ?? settings.killer_avatar}
              label     = "Show Killer Avatar"
              on_change = {(value) => update_visual("killer_avatar", value)}
            />
            <__ToggleRow
              checked   = {__visuals?.killer_display_name ?? settings.killer_display_name}
              label     = "Show Killer Display Name"
              on_change = {(value) => update_visual("killer_display_name", value)}
            />
            <__ToggleRow
              checked   = {__visuals?.facing_direction ?? settings.facing_direction}
              label     = "Facing Direction"
              on_change = {(value) => update_visual("facing_direction", value)}
            />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="World">
          <__Card>
            <__ColorToggleRow
              checked         = {__visuals?.generators ?? settings.generators}
              color_label     = "Generator Color"
              color_value     = {__visuals?.generator_color ?? settings.generator_color}
              label           = "Generators"
              on_change       = {(value) => update_visual("generators", value)}
              on_color_change = {(value) => update_visual("generator_color", value)}
            />
            <__ColorToggleRow
              checked         = {__visuals?.pallets ?? settings.pallets}
              color_label     = "Pallet Color"
              color_value     = {__visuals?.pallet_color ?? settings.pallet_color}
              label           = "Pallets"
              on_change       = {(value) => update_visual("pallets", value)}
              on_color_change = {(value) => update_visual("pallet_color", value)}
            />
            <__ColorToggleRow
              checked         = {__visuals?.windows ?? settings.windows}
              color_label     = "Window Color"
              color_value     = {__visuals?.window_color ?? settings.window_color}
              label           = "Windows"
              on_change       = {(value) => update_visual("windows", value)}
              on_color_change = {(value) => update_visual("window_color", value)}
            />
            <__ColorToggleRow
              checked         = {__visuals?.exit_gates ?? settings.exit_gates}
              color_label     = "Exit Gate Color"
              color_value     = {__visuals?.exit_gate_color ?? settings.exit_gate_color}
              label           = "Exit Gates"
              on_change       = {(value) => update_visual("exit_gates", value)}
              on_color_change = {(value) => update_visual("exit_gate_color", value)}
            />
            <__ColorToggleRow
              checked         = {__visuals?.hooks ?? settings.hooks}
              color_label     = "Hook Color"
              color_value     = {__visuals?.hook_color ?? settings.hook_color}
              label           = "Hooks"
              on_change       = {(value) => update_visual("hooks", value)}
              on_color_change = {(value) => update_visual("hook_color", value)}
            />
            <__ColorToggleRow
              checked         = {__visuals?.hatch ?? settings.hatch}
              color_label     = "Hatch Color"
              color_value     = {__visuals?.hatch_color ?? settings.hatch_color}
              label           = "Hatch"
              on_change       = {(value) => update_visual("hatch", value)}
              on_color_change = {(value) => update_visual("hatch_color", value)}
            />
            <__ToggleRow
              checked   = {__visuals?.world_distance ?? settings.world_distance}
              label     = "Distance"
              on_change = {(value) => update_visual("world_distance", value)}
            />
            <__ToggleRow
              checked   = {__visuals?.generator_progress ?? settings.generator_progress}
              label     = "Generator Progress"
              note      = "Shows progress, repairing players and kick count when available"
              on_change = {(value) => update_visual("generator_progress", value)}
            />
          </__Card>
        </__SettingsGroup>
        <__VdExternalFeatures
          on_change = {update_external}
          ready     = {__runtime_ready}
          section   = "visuals"
          value     = {__external}
        />
        <__SettingsGroup label="ESP Settings">
          <__Card>
            <__ToggleRow
              checked   = {__visuals?.character_wallcheck ?? settings.character_wallcheck}
              label     = "Occluded Fill"
              on_change = {(value) => update_visual("character_wallcheck", value)}
              tooltip   = "Fill objects when hidden behind walls."
            />
            <__ToggleRow
              checked   = {__visuals?.fade_during_interactions ?? settings.fade_during_interactions}
              label     = "Fade During Interactions"
              on_change = {(value) => update_visual("fade_during_interactions", value)}
            />
            <__SliderRow
              label     = "Box Thickness"
              max       = {5}
              min       = {0.5}
              on_change = {(value) => update_visual("box_thickness", value)}
              step      = {0.5}
              suffix    = " px"
              value     = {__visuals?.box_thickness ?? settings.box_thickness}
            />
            <__SliderRow
              label     = "Skeleton Thickness"
              max       = {5}
              min       = {0.5}
              on_change = {(value) => update_visual("skeleton_thickness", value)}
              step      = {0.5}
              suffix    = " px"
              value     = {__visuals?.skeleton_thickness ?? settings.skeleton_thickness}
            />
            <__SliderRow
              label     = "Tracer Thickness"
              max       = {5}
              min       = {0.5}
              on_change = {(value) => update_visual("tracer_thickness", value)}
              step      = {0.5}
              suffix    = " px"
              value     = {__visuals?.tracer_thickness ?? settings.tracer_thickness}
            />
            <__SliderRow
              label     = "Text Size"
              max       = {24}
              min       = {10}
              on_change = {(value) => update_visual("text_size", value)}
              suffix    = " px"
              value     = {__visuals?.text_size ?? settings.text_size}
            />
            <__ToggleRow
              checked   = {__visuals?.text_outline ?? settings.text_outline}
              label     = "Text Outline"
              on_change = {(value) => update_visual("text_outline", value)}
            />
            <__SliderRow
              label     = "ESP Opacity"
              max       = {100}
              min       = {10}
              on_change = {(value) => update_visual("esp_opacity", value)}
              suffix    = "%"
              value     = {__visuals?.esp_opacity ?? settings.esp_opacity}
            />
            <__ToggleRow
              checked   = {__visuals?.fade_by_distance ?? settings.fade_by_distance}
              label     = "Fade by Distance"
              on_change = {(value) => update_visual("fade_by_distance", value)}
            />
          </__Card>
        </__SettingsGroup>
      </div>

    );
  }

  if (page === "vd_world") {
    return (

      <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="world">
        <__VdExternalFeatures on_change={update_external} ready={__runtime_ready} section="world" value={__external} />
        <__SettingsGroup label="Generator">
          <__Card>
            <__VdBindings
              action        = "repair"
              value         = {__bindings}
              on_binding    = {update_binding}
              checked       = {__world?.auto_generator ?? settings.auto_generator}
              label         = "Auto Generator"
              note          = "Starts or maintains offered generator repair and responds to repair checks"
              on_change     = {(value) => update_world("auto_generator", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
            <__ToggleRow
              checked       = {__world?.auto_skill_check ?? settings.auto_skill_check}
              label         = "Auto Skill Check"
              note          = "Shared Space responder for repair and healing checks, independent of generator range"
              on_change     = {(value) => update_world("auto_skill_check", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
            <__SliderRow
              label     = "Skill Check Delay"
              max       = {500}
              min       = {0}
              note      = "Target dwell, shortened when the observed window is about to close"
              on_change = {(value) => update_world("skill_check_delay_ms", value)}
              step      = {5}
              suffix    = " ms"
              value     = {__world?.skill_check_delay_ms ?? settings.skill_check_delay}
            />
            <__SelectRow
              label = "Skill Check Mode"
              note  = "Perfect targets Great, Legit targets Good, Randomize picks a new safe position inside Good for every check"
              on_change={(value) =>
                update_world(
                  "skill_check_mode",
                  value.toLowerCase() as NonNullable<persisted_violence_district_settings["world"]["skill_check_mode"]>
                )
              }
              options = {["Perfect", "Legit", "Randomize"]}
              value   = {`${(__world?.skill_check_mode ?? settings.skill_check_mode).slice(0, 1).toUpperCase()}${(__world?.skill_check_mode ?? settings.skill_check_mode).slice(1)}`}
            />
            <__SliderRow
              label     = "Generator Range"
              max       = {50}
              min       = {1}
              note      = "Only assists while a generator is within this distance"
              on_change = {(value) => update_world("generator_range", value)}
              suffix    = " studs"
              value     = {__world?.generator_range ?? settings.generator_range}
            />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Healing">
          <__Card>
            <__VdBindings
              action        = "self_heal"
              value         = {__bindings}
              on_binding    = {update_binding}
              checked       = {__world?.auto_self_heal ?? settings.auto_self_heal}
              label         = "Auto Self Heal"
              note          = "Uses a visible self-heal or recovery prompt first, then one configured input attempt per current recovery cycle"
              on_change     = {(value) => update_world("auto_self_heal", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
            <__VdBindings
              action        = "heal"
              value         = {__bindings}
              on_binding    = {update_binding}
              checked       = {__world?.auto_heal_teammates ?? settings.auto_heal_teammates}
              label         = "Auto Heal Teammates"
              note          = "Attempts the offered heal near an injured or unknown-state teammate; keeps the current candidate during the action"
              on_change     = {(value) => update_world("auto_heal_teammates", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
            <__SliderRow
              label     = "Heal Range"
              max       = {50}
              min       = {1}
              note      = "Maximum teammate interaction distance"
              on_change = {(value) => update_world("heal_range", value)}
              suffix    = " studs"
              value     = {__world?.heal_range ?? settings.heal_range}
            />
            <__ToggleRow
              checked       = {__world?.auto_heal_skill_check ?? settings.auto_heal_skill_check}
              label         = "Auto Heal Skill Check"
              note          = "Space responder during a healing progress prompt or a current offered healing attempt"
              on_change     = {(value) => update_world("auto_heal_skill_check", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Rescue">
          <__Card>
            <__VdBindings
              action        = "rescue"
              value         = {__bindings}
              on_binding    = {update_binding}
              checked       = {__world?.auto_unhook ?? settings.auto_unhook}
              label         = "Auto Unhook"
              note          = "Uses the offered rescue action for one nearby hooked teammate"
              on_change     = {(value) => update_world("auto_unhook", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
            <__VdBindings
              action        = "self_rescue"
              value         = {__bindings}
              on_binding    = {update_binding}
              checked       = {__world?.auto_self_unhook ?? settings.auto_self_unhook}
              label         = "Auto Self Unhook"
              note          = "Attempts only an offered self-rescue; does not guarantee escape"
              on_change     = {(value) => update_world("auto_self_unhook", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
            <__SliderRow
              label     = "Unhook Range"
              max       = {50}
              min       = {1}
              note      = "Maximum rescue, carry, and hook interaction distance"
              on_change = {(value) => update_world("unhook_range", value)}
              suffix    = " studs"
              value     = {__world?.unhook_range ?? settings.unhook_range}
            />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Pallets">
          <__Card>
            <__VdBindings
              action        = "pallet"
              value         = {__bindings}
              on_binding    = {update_binding}
              checked       = {__world?.auto_pallet ?? settings.auto_pallet}
              label         = "Auto Pallet"
              note          = "Drops an offered available pallet when the Killer is within the threat range"
              on_change     = {(value) => update_world("auto_pallet", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
            <__SliderRow
              label     = "Pallet Range"
              max       = {50}
              min       = {1}
              note      = "Targets the exact pallet anchor; direct Space fallback follows this range up to 20 studs and requires the Killer within 16"
              on_change = {(value) => update_world("pallet_range", value)}
              suffix    = " studs"
              value     = {__world?.pallet_range ?? settings.pallet_range}
            />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Windows">
          <__Card>
            <__VdBindings
              action        = "vault"
              value         = {__bindings}
              on_binding    = {update_binding}
              checked       = {__world?.auto_vault ?? settings.auto_vault}
              label         = "Auto Vault"
              note          = "Uses the offered window vault or dropped-pallet slide"
              on_change     = {(value) => update_world("auto_vault", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
            <__SliderRow
              label     = "Vault Range"
              max       = {50}
              min       = {1}
              note      = "Maximum traversal distance"
              on_change = {(value) => update_world("vault_range", value)}
              suffix    = " studs"
              value     = {__world?.vault_range ?? settings.vault_range}
            />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Exit">
          <__Card>
            <__VdBindings
              action        = "gate"
              value         = {__bindings}
              on_binding    = {update_binding}
              checked       = {__world?.auto_open_exit_gate ?? settings.auto_open_exit_gate}
              label         = "Auto Open Exit Gate"
              note          = "Starts or maintains the offered exit-lever action"
              on_change     = {(value) => update_world("auto_open_exit_gate", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
            <__SliderRow
              label     = "Exit Gate Range"
              max       = {50}
              min       = {1}
              note      = "Maximum offered exit-lever distance"
              on_change = {(value) => update_world("exit_gate_range", value)}
              suffix    = " studs"
              value     = {__world?.exit_gate_range ?? settings.exit_gate_range}
            />
          </__Card>
        </__SettingsGroup>
      </div>

    );
  }

  if (page === "vd_player") {
    return (

      <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="player">
        <__SettingsGroup label="Movement">
          <__Card>
            <__ToggleRow
              checked   = {__player?.walk_speed ?? settings.walk_speed}
              label     = "Walk Speed"
              on_change = {(value) => update_player("walk_speed", value)}
            />
            <__SliderRow
              label     = "Speed"
              max       = {150}
              min       = {10}
              on_change = {(value) => update_player("speed", value)}
              suffix    = " studs/s"
              value     = {__player?.speed ?? settings.speed}
            />
            <__SelectRow
              label = "Jump Mode"
              note  = {__jump_note}
              on_change={(value) =>
                update_player("jump_mode", value === "Power" ? "power" : value === "Height" ? "height" : "disabled")
              }
              options = {["Disabled", "Power", "Height"]}
              value   = {__jump_mode === "power" ? "Power" : __jump_mode === "height" ? "Height" : "Disabled"}
            />
            <__SliderRow
              disabled  = {__jump_mode !== "power"}
              label     = "Jump Power"
              max       = {1000}
              min       = {0}
              on_change = {(value) => update_player("jump_power", value)}
              step      = {1}
              suffix    = ""
              value     = {__player?.jump_power ?? settings.jump_power}
            />
            <__SliderRow
              disabled  = {__jump_mode !== "height"}
              label     = "Jump Height"
              max       = {200}
              min       = {0}
              on_change = {(value) => update_player("jump_height", value)}
              step      = {0.1}
              suffix    = " studs"
              value     = {__player?.jump_height ?? settings.jump_height}
            />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Movement Assist">
          <__Card>
            <__ToggleRow checked={__no_slow} label="No Slow" on_change={(value) => update_player("no_slow", value)} />
            <__ToggleRow checked={__no_stun} label="No Stun" on_change={(value) => update_player("no_stun", value)} />
            <__ToggleRow
              checked       = {__auto_sprint}
              label         = "Auto Sprint"
              on_change     = {(value) => update_player("auto_sprint", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            >
              <__Keybind
                label     = "Violence District Sprint Key"
                on_change = {(value) => update_player("sprint_key", value)}
                value     = {__player?.sprint_key ?? 0xA0}
              />
            </__ToggleRow>
            <__ToggleRow
              checked       = {__player?.auto_crouch ?? settings.auto_crouch}
              label         = "Auto Crouch"
              on_change     = {(value) => update_player("auto_crouch", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            >
              <__Keybind
                label     = "Violence District Crouch Key"
                on_change = {(value) => update_player("crouch_key", value)}
                value     = {__player?.crouch_key ?? settings.crouch_key}
              />
            </__ToggleRow>
            <__SliderRow
              label     = "Crouch Detection"
              max       = {50}
              min       = {1}
              on_change = {(value) => update_player("crouch_distance", value)}
              suffix    = " studs"
              value     = {__player?.crouch_distance ?? settings.crouch_distance}
            />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Carried">
          <__Card>
            <__VdBindings
              action        = "wiggle"
              value         = {__bindings}
              on_binding    = {update_binding}
              checked       = {__player?.auto_wiggle ?? settings.auto_wiggle}
              label         = "Auto Wiggle"
              note          = "Attempts the offered input and its skill check. Known Carried state can identify an otherwise unlabeled check; unknown state is not a confirmed carry."
              on_change     = {(value) => update_player("auto_wiggle", value)}
              runtime_ready = {__runtime_ready}
              runtime_required
            />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Camera">
          <__Card>
            <__VdMouseFree
              value={
                __snapshot?.state?.settings.violence_district.mouse_free ?? __violence_district_defaults.mouse_free
              }
              ready={__runtime_ready}
              on_change={(mouse_free) => {

                if (store) void store.update({ violence_district: { mouse_free } });

              }}
            />
            <__SliderRow
              label     = "FOV"
              max       = {120}
              min       = {50}
              note      = {__fov_override ? "Custom override" : "Game default"}
              on_change = {update_fov}
              on_revert = {revert_fov}
              suffix    = "°"
              value     = {__player?.fov ?? settings.fov}
            />
            <__ToggleRow
              checked   = {__player?.no_camera_shake ?? false}
              label     = "No Camera Shake"
              note      = "Humanoid CameraOffset only. Also removes intentional offsets such as camera bob. Does not cancel VD scripted camera rotation or recoil. Restores the owned offset on disable."
              on_change = {(value) => update_player("no_camera_shake", value)}
            />
            <__ToggleRow
              checked   = {__player?.third_person ?? false}
              label     = "Third Person"
              on_change = {(value) => update_player("third_person", value)}
            />
          </__Card>
        </__SettingsGroup>
      </div>

    );
  }

  if (page === "vd_misc") {
    return (

      <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="misc">
        <__SettingsGroup label="Visual">
          <__Card>
            <__ToggleRow
              checked   = {__visuals?.full_bright ?? settings.full_bright}
              label     = "Full Bright"
              on_change = {(value) => update_visual("full_bright", value)}
            />
            <__ToggleRow
              checked   = {__visuals?.no_fog ?? settings.no_fog}
              label     = "No Fog"
              on_change = {(value) => update_visual("no_fog", value)}
            />
            <__ToggleRow
              checked   = {__visuals?.no_blur ?? settings.no_blur}
              label     = "No Blur"
              on_change = {(value) => update_visual("no_blur", value)}
            />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Alerts">
          <__Card>
            <__ToggleRow
              checked   = {__alerts?.killer_nearby ?? settings.killer_nearby}
              label     = "Killer Nearby"
              note      = "Alerts when a killer enters your range; no alert for an already nearby killer when enabled"
              on_change = {(value) => update_alert("killer_nearby", value)}
            />
            <__SliderRow
              label     = "Nearby Range"
              min       = {1}
              max       = {1000}
              suffix    = " studs"
              on_change = {update_nearby_range}
              value     = {__alerts?.killer_nearby_range ?? settings.killer_nearby_range}
            />
            <__SliderRow
              label     = "Rearm Distance"
              min       = {__alerts?.killer_nearby_range ?? settings.killer_nearby_range}
              max       = {1000}
              suffix    = " studs"
              note      = "The killer must leave this distance before another entry alert"
              on_change = {(value) => update_alert("killer_nearby_rearm_range", value)}
              value     = {__alerts?.killer_nearby_rearm_range ?? settings.killer_nearby_rearm_range}
            />
            <__ToggleRow
              checked   = {__alerts?.generator_completed ?? settings.generator_completed}
              label     = "Generator Completed"
              note      = {__notification_note}
              on_change = {(value) => update_alert("generator_completed", value)}
            />
            <__ToggleRow
              checked   = {__alerts?.exit_gates_powered ?? settings.exit_gates_powered}
              label     = "Exit Gates Powered"
              note      = "Reads explicit Powered/IsPowered booleans on a gate. Missing, conflicting, or changing signals stay unknown. These fields are not confirmed on current VD gates, so this alert remains unverified. Generator count and OPEN EXIT prompts are not power evidence."
              on_change = {(value) => update_alert("exit_gates_powered", value)}
            />
            <__ToggleRow
              checked   = {__alerts?.survivor_downed ?? settings.survivor_downed}
              label     = "Survivor Downed"
              note      = {__notification_note}
              on_change = {(value) => update_alert("survivor_downed", value)}
            />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Performance">
          <__Card>
            <__Row description="Uses the display's native refresh rate." label="Presentation Cadence">
              <span className="text-[13px] text-settings-text-secondary">Display Refresh</span>
            </__Row>
            <__Row description="Publishes only the latest completed snapshot." label="Entity Sampling">
              <span className="text-[13px] text-settings-text-secondary">Latest State</span>
            </__Row>
            <__SliderRow
              label     = "Distance Culling"
              max       = {5000}
              min       = {100}
              note      = "Maximum draw distance for player and world ESP; does not change action ranges"
              on_change = {(value) => update_visual("distance_culling", value)}
              step      = {100}
              suffix    = " studs"
              value     = {__visuals?.distance_culling ?? settings.distance_culling}
            />
          </__Card>
        </__SettingsGroup>
      </div>

    );
  }

  return (

    <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="settings">
      {unselect_error ? (
        <p className="m-0 text-[13px] text-v2-danger" role="alert">
          {unselect_error}
        </p>
      ) : null}
      <__SettingsGroup label="Game">
        <__Card>
          <__ButtonRow
            {...(on_unselect_game ? { on_click: on_unselect_game } : {})}
            disabled = {!on_unselect_game || unselecting}
            label    = {unselecting ? "Unselecting..." : "Unselect Game"}
          />
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
