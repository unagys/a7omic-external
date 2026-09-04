import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { motion, useReducedMotion } from "motion/react";

import {
  __SettingsButton as __Button,
  __SettingsColorPicker as __ColorPicker,
  __SettingsKeybind as __Keybind,
  __SettingsSelect as __Select,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __Row,
} from "../components/__settings_frame";
import { __Icon } from "../components/__icon";
import { get_runtime_mode, invoke_backend } from "../lib/__bridge";
import { get_icon } from "../lib/__icon_services";
import { __violence_district_defaults, type settings_store, type violence_district_settings as persisted_violence_district_settings } from "../lib/__settings_state";
import { __vd_binding_defaults, type vd_action, type vd_binding } from "../lib/__vd_bindings";
import { __VdBindings } from "./__vd_bindings";
import { __VdConfigs } from "./__vd_configs";
import { __VdRuntimeStatus } from "./__vd_runtime_status";

export type violence_district_page =
  | "vd_combat"
  | "vd_misc"
  | "vd_player"
  | "vd_settings"
  | "vd_visuals"
  | "vd_world";

const __defaults = {

  accent_color: "#478AF7",
  always_on_top: false,
  attack_interval_ms: 2000,
  attack_range: 12,
  attack_range_indicator: false,
  auto_attack: false,
  auto_attach: true,
  auto_carry: false,
  auto_generator: false,
  auto_heal_skill_check: false,
  auto_heal_teammates: false,
  auto_hook: false,
  auto_open_exit_gate: false,
  auto_pallet: false,
  auto_parry: false,
  auto_reattach: true,
  auto_self_heal: false,
  auto_self_unhook: false,
  auto_skill_check: false,
  auto_sprint: false,
  auto_unhook: false,
  auto_vault: false,
  auto_wiggle: false,
  box: false,
  box_mode: "full",
  box_thickness: 1.5,
  config: "Default",
  distance_culling: 1500,
  downed_indicator: false,
  downed_survivor_color: "#E5AC55",
  entity_update_rate: 60,
  esp: false,
  esp_opacity: 100,
  esp_update_rate: 120,
  exit_gate_color: "#478AF7",
  exit_gate_range: 15,
  exit_gates: false,
  exit_gates_powered: false,
  facing_direction: true,
  fade_by_distance: false,
  fov: 70,
  fov_override: false,
  full_bright: false,
  generator_color: "#478AF7",
  generator_completed: false,
  generator_progress: false,
  generator_range: 12,
  generators: false,
  hatch: false,
  hatch_color: "#A77BFF",
  heal_range: 10,
  health_bar: true,
  hook_color: "#9867E8",
  hooks: false,
  ignore_downed: true,
  jump_height: 7.2,
  jump_mode: "disabled",
  jump_power: 50,
  killer_color: "#E66B61",
  killer_esp: true,
  killer_avatar: true,
  killer_display_name: true,
  killer_nearby: false,
  killer_nearby_range: 50,
  killer_nearby_rearm_range: 60,
  lunge_assist: false,
  lunge_distance: 18,
  menu_key: 186,
  menu_opacity: 100,
  name: true,
  no_blur: false,
  no_camera_shake: false,
  no_fall_damage: false,
  no_fog: false,
  no_slow: false,
  no_stun: false,
  pallet_color: "#57C786",
  pallet_range: 10,
  pallets: false,
  parry_cooldown: 650,
  parry_distance: 18,
  parry_key: 0x02,
  parry_mode: "normal",
  perfect_skill_check: false,
  player_distance: true,
  player_max_distance: 1000,
  prediction: true,
  prediction_strength: 65,
  reaction_delay: 40,
  require_facing: true,
  role: false,
  skeleton: false,
  skeleton_thickness: 1.5,
  skill_check_delay: 40,
  speed: 32,
  start_minimized: false,
  survivor_color: "#55E6EA",
  survivor_downed: false,
  survivor_esp: true,
  survivor_avatar: true,
  survivor_display_name: true,
  target_fov: 120,
  target_indicator: false,
  target_max_distance: 150,
  target_mode: "nearest",
  text_outline: true,
  text_size: 14,
  third_person: false,
  tracer: false,
  tracer_thickness: 1.5,
  ui_scale: 100,
  unhook_range: 10,
  vault_range: 8,
  walk_speed: false,
  window_color: "#35D4FF",
  windows: false,
  world_distance: false,

};

const __revert_icon = get_icon("arrow-rotate-counter-clockwise");

type violence_district_settings = typeof __defaults;
type violence_district_alert_key = keyof persisted_violence_district_settings["alerts"];
type violence_district_combat_key = keyof persisted_violence_district_settings["combat"];
type violence_district_player_key = keyof persisted_violence_district_settings["player"];
type violence_district_visual_key = keyof persisted_violence_district_settings["visuals"];
type violence_district_world_key = keyof persisted_violence_district_settings["world"];

const __empty_subscribe = () => () => undefined;
const __empty_snapshot  = () => null;

function matches_setting(actual: unknown, expected: unknown): boolean {

  if (typeof expected === "number") return actual === expected || actual === Math.fround(expected);
  if (expected && typeof expected === "object") {
    return !!actual && typeof actual === "object" && Object.entries(expected).every(([key, value]) =>
      matches_setting((actual as Record<string, unknown>)[key], value));
  }
  return actual === expected;

}

type toggle_row_props = {

  checked: boolean;
  disabled?: boolean;
  label: string;
  note?: string;
  on_change: (checked: boolean) => void;
  runtime_required?: boolean;
  runtime_ready?: boolean;

};

type slider_row_props = {

  disabled?: boolean;
  label: string;
  max: number;
  min: number;
  note?: string;
  on_change: (value: number) => void;
  on_revert?: () => void;
  step?: number;
  suffix: string;
  value: number;

};

type color_toggle_row_props = toggle_row_props & {

  color_label: string;
  color_value: string;
  on_color_change: (value: string) => void;

};

type select_row_props = {

  disabled?: boolean;
  label: string;
  note?: string;
  on_change: (value: string) => void;
  options: readonly string[];
  value: string;

};

type color_row_props = {

  disabled?: boolean;
  label: string;
  note?: string;
  on_change: (value: string) => void;
  value: string;

};

type keybind_row_props<value_type extends number | string> = {

  disabled?: boolean;
  label: string;
  note?: string;
  on_change: (value: value_type) => void;
  value: value_type;

};

type button_row_props = {

  disabled?: boolean;
  label: string;
  note?: string;
  on_click?: () => void;
  tone?: "danger" | "default";

};

function __ToggleRow({ checked, disabled = false, label, note, on_change, runtime_ready = true, runtime_required = false }: toggle_row_props) {

  const __runtime_unavailable = runtime_required && !runtime_ready;
  const __disabled           = disabled || __runtime_unavailable;

  return (

    <__Row {...(note ? { description: note } : {})} label={label}>
      <div className="flex items-center gap-3">
        <__Toggle checked={checked} disabled={__disabled} label={`Violence District ${label}`} on_change={__disabled ? () => undefined : on_change} />
      </div>
    </__Row>

  );

}

function __ColorToggleRow({ checked, color_label, color_value, disabled = false, label, note, on_change, on_color_change }: color_toggle_row_props) {

  return (

    <__Row {...(note ? { description: note } : {})} label={label}>
      <div className="flex items-center gap-3">
        <div className="flex items-center gap-2">
          <__ColorPicker disabled={disabled} label={`Violence District ${color_label}`} on_change={disabled ? () => undefined : on_color_change} swatch_only value={color_value} />
          <__Toggle checked={checked} disabled={disabled} label={`Violence District ${label}`} on_change={disabled ? () => undefined : on_change} />
        </div>
      </div>
    </__Row>

  );

}

function __SliderRow({ disabled = false, label, max, min, note, on_change, on_revert, step = 1, suffix, value }: slider_row_props) {

  const __reduced_motion = useReducedMotion();

  return (

    <__Row {...(note ? { description: note } : {})} label={label}>
      <div className="flex items-center gap-3">
        {on_revert ? (

          <motion.button
            aria-label={`Revert ${label} to default`}
            className="grid size-8 shrink-0 cursor-pointer place-items-center rounded-lg border border-settings-border bg-settings-primary text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]"
            disabled={disabled}
            onClick={on_revert}
            title="Revert"
            transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
            type="button"
            whileHover={{ backgroundColor: "lab(27.036% 0 0)", borderColor: "lab(48.496% 0 0)", color: "lab(98.26% 0 0)" }}
            whileTap={{ scale: __reduced_motion ? 1 : 0.94 }}
          >
            <__Icon class_name="size-4" src={__revert_icon} />
          </motion.button>

        ) : null}
        <__Slider disabled={disabled} label={`Violence District ${label}`} max={max} min={min} on_change={disabled ? () => undefined : on_change} step={step} suffix={suffix} value={value} />
      </div>
    </__Row>

  );

}

function __SelectRow({ disabled = false, label, note, on_change, options, value }: select_row_props) {

  return (

    <__Row {...(note ? { description: note } : {})} label={label}>
      <div className="flex items-center gap-3">
        <__Select disabled={disabled} label={`Violence District ${label}`} on_change={disabled ? () => undefined : on_change} options={options} value={value} />
      </div>
    </__Row>

  );

}

function __ColorRow({ disabled = false, label, note, on_change, value }: color_row_props) {

  return (

    <__Row {...(note ? { description: note } : {})} label={label}>
      <div className="flex items-center gap-3">
        <__ColorPicker disabled={disabled} label={`Violence District ${label}`} on_change={disabled ? () => undefined : on_change} value={value} />
      </div>
    </__Row>

  );

}

function __KeybindRow<value_type extends number | string>({ disabled = false, label, note, on_change, value }: keybind_row_props<value_type>) {

  return (

    <__Row {...(note ? { description: note } : {})} label={label}>
      <div className="flex items-center gap-3">
        <__Keybind disabled={disabled} label={`Violence District ${label}`} on_change={disabled ? () => undefined : on_change} value={value} />
      </div>
    </__Row>

  );

}

function __ButtonRow({ disabled = true, label, note, on_click, tone = "default" }: button_row_props) {

  return (

    <__Row {...(note ? { description: note } : {})} label={label}>
      <div className="flex items-center gap-3">
        <__Button {...(!disabled && on_click ? { on_click } : {})} disabled={disabled} label={label} tone={tone} />
      </div>
    </__Row>

  );

}

/**begin violence district */
export function __ViolenceDistrict({ page, store }: { page: violence_district_page; store?: settings_store | undefined }) {

  const [settings, set_settings] = useState<violence_district_settings>(__defaults);
  const [binding_settings, set_binding_settings] = useState(() => structuredClone(__vd_binding_defaults));
  const [action_busy, set_action_busy] = useState(false);
  const [action_result, set_action_result] = useState<{ error: boolean; text: string } | null>(null);
  const [confirm_action, set_confirm_action] = useState<"reset" | "unload" | null>(null);
  const action_running = useRef(false);
  const action_generation = useRef(0);
  const action_mounted = useRef(false);
  useEffect(() => {

    action_mounted.current = true;
    action_generation.current += 1;
    set_confirm_action(null);
    set_action_result(null);
    return () => { action_mounted.current = false; action_generation.current += 1; };

  }, [page, store]);
  const __snapshot               = useSyncExternalStore(
    store?.subscribe ?? __empty_subscribe,
    store?.get_snapshot ?? __empty_snapshot,
    store?.get_snapshot ?? __empty_snapshot,
  );
  const __runtime_ready          = get_runtime_mode() === "template" || Boolean(
    __snapshot?.state
      && __snapshot.state.connection === "attached"
      && __snapshot.state.profile_status === "active"
      && __snapshot.state.selected_game === "violence_district"
      && __snapshot.state.target_identity_verified
      && !__snapshot.state.profile_error,
  );
  const __visuals                = __snapshot?.state?.settings.violence_district.visuals;
  const __alerts                 = __snapshot?.state?.settings.violence_district.alerts;
  const __combat                 = __snapshot?.state?.settings.violence_district.combat;
  const __player                 = __snapshot?.state?.settings.violence_district.player;
  const __world                  = __snapshot?.state?.settings.violence_district.world;
  const __bindings               = __snapshot?.state?.settings.violence_district.bindings ?? binding_settings;
  const __profile_error          = __snapshot?.state?.profile_error;
  const __profile_note           = __snapshot?.state?.profile_note;
  const __action_note            = __snapshot?.state?.selected_game === "violence_district"
    ? __profile_error
      ? `Profile error: ${__profile_error}${__profile_note && __profile_note !== __profile_error ? ` | ${__profile_note}` : ""}`
      : __profile_note || "Waiting for native action status"
    : "Select Violence District to run these actions";
  const __action_status           = !__runtime_ready && get_runtime_mode() !== "template"
    ? `${__action_note} · Waiting for an attached, verified Violence District runtime`
    : __action_note;
  const __application            = __snapshot?.state?.settings.application;
  const __auto_sprint            = __player?.auto_sprint ?? settings.auto_sprint;
  const __no_fall_damage         = __player?.no_fall_damage ?? settings.no_fall_damage;
  const __fov_override           = __player?.fov_override ?? settings.fov_override;
  const __jump_mode              = __player?.jump_mode ?? settings.jump_mode;
  const __no_slow                = __player?.no_slow ?? settings.no_slow;
  const __no_stun                = __player?.no_stun ?? settings.no_stun;
  const __jump_receipt           = __snapshot?.state?.player_mods_state;
  const __jump_note              = !__jump_receipt
    ? "Runtime state unavailable"
    : __jump_receipt.last_error !== null
      ? __jump_receipt.last_error
      : __jump_mode === "disabled"
        ? "Disabled"
        : __jump_receipt.requested_jump === __jump_mode && __jump_receipt.jump_applied
          ? "Applied"
          : "Not applied";
  const __walkspeed_note         = (requested: boolean) => !requested
    ? "Disabled"
    : !__jump_receipt
      ? "Runtime state unavailable"
      : __jump_receipt.last_error !== null
        ? __jump_receipt.last_error
        : __jump_receipt.walkspeed_applied
          ? "Applied"
          : "Not applied";
  const __stun_note              = !__no_stun
    ? "Disabled"
    : !__jump_receipt
      ? "Runtime state unavailable"
      : __jump_receipt.last_error !== null
        ? __jump_receipt.last_error
        : __jump_receipt.stun_applied
          ? "Applied"
          : "Not applied";
  const __fall_guard_note        = !__no_fall_damage
    ? "Disabled"
    : !__jump_receipt
      ? "Runtime state unavailable"
      : __jump_receipt.last_error !== null
        ? __jump_receipt.last_error
        : __jump_receipt.fall_guard_ready
          ? "Ready"
          : "Runtime state unavailable";
  const __notification           = __snapshot?.state?.notification_receipt;
  const __notification_note      = __notification
    ? [

        `Latest backend notification receipt: ${__notification.status}`,
        __notification.notification_id === null ? null : `id ${__notification.notification_id}`,
        __notification.reason === null ? null : `reason ${__notification.reason}`,
        __notification.source_key === null ? null : `source ${__notification.source_key}`,
        __notification.source_sequence === null ? null : `sequence ${__notification.source_sequence}`,
        __notification.observed_at_ms === null ? null : `observed ${__notification.observed_at_ms} ms`,
        `visible ${__notification.visible}`,
        `focused ${__notification.focused}`,

      ].filter((value) => value !== null).join(" · ")
    : "Latest backend notification receipt: app state unavailable";
  function update_visual<key extends violence_district_visual_key>(key: key, value: persisted_violence_district_settings["visuals"][key]) {

    set_settings((current) => ({ ...current, [key]: value }));
    if (store) void store.update({ violence_district: { visuals: { [key]: value } } });

  }

  function update_alert<key extends violence_district_alert_key>(key: key, value: persisted_violence_district_settings["alerts"][key]) {

    set_settings((current) => ({ ...current, [key]: value }));
    if (store) void store.update({ violence_district: { alerts: { [key]: value } } });

  }

  function update_combat<key extends violence_district_combat_key>(key: key, value: persisted_violence_district_settings["combat"][key]) {

    const __local_key = ({

      parry_cooldown_ms: "parry_cooldown",
      reaction_delay_ms: "reaction_delay",

    } as const)[key as "parry_cooldown_ms" | "reaction_delay_ms"] ?? key;
    set_settings((current) => ({ ...current, [__local_key]: value }));
    if (store) void store.update({ violence_district: { combat: { [key]: value } } });

  }

  function update_nearby_range(value: number) {

    const __rearm = Math.max(value, __alerts?.killer_nearby_rearm_range ?? settings.killer_nearby_rearm_range);
    set_settings((current) => ({ ...current, killer_nearby_range: value, killer_nearby_rearm_range: __rearm }));
    if (store) void store.update({ violence_district: { alerts: { killer_nearby_range: value, killer_nearby_rearm_range: __rearm } } });

  }

  function update_player<key extends violence_district_player_key>(key: key, value: persisted_violence_district_settings["player"][key]) {

    set_settings((current) => ({ ...current, [key]: value }));
    if (store) void store.update({ violence_district: { player: { [key]: value } } });

  }

  function update_fov(value: number) {

    set_settings((current) => ({ ...current, fov: value, fov_override: true }));
    if (store) void store.update({ violence_district: { player: { fov: value, fov_override: true } } });

  }

  function revert_fov() {

    set_settings((current) => ({ ...current, fov_override: false }));
    if (store) void store.update({ violence_district: { player: { fov_override: false } } });

  }

  function update_world<key extends violence_district_world_key>(key: key, value: persisted_violence_district_settings["world"][key]) {

    set_settings((current) => ({ ...current, [key === "skill_check_delay_ms" ? "skill_check_delay" : key]: value }));
    if (store) void store.update({ violence_district: { world: { [key]: value } } });

  }

  function update_binding(action: vd_action, patch: Partial<vd_binding>) {

    set_binding_settings((current) => ({ ...current, [action]: { ...current[action], ...patch } }));
    if (store) void store.update({ violence_district: { bindings: { [action]: patch } } });

  }

  function update_opacity(value: number) {

    if (!store || !store.get_snapshot().state) return;
    void store.update({ application: { preferences: { interface: { menu_opacity: value } } } });

  }

  async function reset_config() {

    if (!store || !store.get_snapshot().state || action_running.current || get_runtime_mode() === "template") return;
    if (confirm_action !== "reset") return;
    const request = action_generation.current;
    set_confirm_action(null);
    action_running.current = true;
    set_action_busy(true);
    set_action_result(null);
    try {

      await store.flush_slider();
      if (!action_mounted.current || action_generation.current !== request) return;
      const before = store.get_snapshot();
      if (before.loading || !before.state || before.save_state === "saving" || before.save_state === "failed") {
        throw new Error(before.error ?? "Wait for settings to finish saving before resetting Violence District.");
      }
      await store.update({ violence_district: structuredClone(__violence_district_defaults) });
      if (!action_mounted.current || action_generation.current !== request) return;
      const receipt = store.get_snapshot();
      const current = receipt.state?.settings.violence_district;
      const matches = current && Object.entries(__violence_district_defaults).every(([section, values]) =>
        Object.entries(values).every(([key, value]) => {

          const actual = (current[section as keyof persisted_violence_district_settings] as Record<string, unknown>)[key];
          return matches_setting(actual, value);

        }));
      if (receipt.state?.state_epoch !== before.state.state_epoch || receipt.save_state !== "saved" || !matches) {
        throw new Error(receipt.error ?? "Reset could not be confirmed. Refresh settings and try again.");
      }
      set_settings(__defaults);
      set_binding_settings(structuredClone(__vd_binding_defaults));
      set_action_result({ error: false, text: "Violence District settings reset" });

    } catch (error) {

      if (action_mounted.current && action_generation.current === request) {
        set_action_result({ error: true, text: error instanceof Error ? error.message : String(error) });
      }

    } finally {

      action_running.current = false;
      if (action_mounted.current) set_action_busy(false);

    }

  }

  async function unload() {

    if (get_runtime_mode() !== "native" || action_running.current) return;
    if (confirm_action !== "unload") return;
    const request = action_generation.current;
    set_confirm_action(null);
    action_running.current = true;
    set_action_busy(true);
    set_action_result(null);
    try {

      await invoke_backend("shutdown");
      if (action_mounted.current && action_generation.current === request) {
        set_action_result({ error: false, text: "Shutdown requested" });
      }

    } catch (error) {

      if (action_mounted.current && action_generation.current === request) {
        set_action_result({ error: true, text: error instanceof Error ? error.message : String(error) });
      }
      action_running.current = false;
      if (action_mounted.current) set_action_busy(false);

    }

  }

  if (page === "vd_combat") {

    return (

      <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="combat">
        <__SettingsGroup label="Auto Parry">
          <__Card>
            <__ToggleRow checked={__combat?.auto_parry ?? settings.auto_parry} label="Auto Parry" note="One attempt per recorded swing or exact Attack-named track. Unknown contact timing uses Reaction Delay with your timing lead." on_change={(value) => update_combat("auto_parry", value)} runtime_ready={__runtime_ready} runtime_required />
            <__SelectRow label="Parry Mode" note="Timing lead preset, also applied to the Reaction Delay fallback when contact timing is unknown" on_change={(value) => update_combat("parry_mode", value.toLowerCase() as persisted_violence_district_settings["combat"]["parry_mode"])} options={["Legit", "Normal", "Aggressive"]} value={`${(__combat?.parry_mode ?? settings.parry_mode).slice(0, 1).toUpperCase()}${(__combat?.parry_mode ?? settings.parry_mode).slice(1)}`} />
            <__SliderRow label="Parry Distance" max={50} min={1} on_change={(value) => update_combat("parry_distance", value)} suffix=" studs" value={__combat?.parry_distance ?? settings.parry_distance} />
            <__SliderRow label="Reaction Delay" max={500} min={0} on_change={(value) => update_combat("reaction_delay_ms", value)} step={5} suffix=" ms" value={__combat?.reaction_delay_ms ?? settings.reaction_delay} />
            <__ToggleRow checked={__combat?.require_facing ?? settings.require_facing} label="Require Facing" on_change={(value) => update_combat("require_facing", value)} />
            <__ToggleRow checked={__combat?.prediction ?? settings.prediction} label="Prediction" note="Uses observed ping to advance input timing, including reaction-only swings" on_change={(value) => update_combat("prediction", value)} />
            <__SliderRow label="Prediction Strength" max={100} min={0} on_change={(value) => update_combat("prediction_strength", value)} suffix="%" value={__combat?.prediction_strength ?? settings.prediction_strength} />
            <__SliderRow label="Parry Cooldown" max={2500} min={0} note="Minimum time between submitted inputs, not the item's server cooldown" on_change={(value) => update_combat("parry_cooldown_ms", value)} step={25} suffix=" ms" value={__combat?.parry_cooldown_ms ?? settings.parry_cooldown} />
            <__KeybindRow label="Parry Key" note="Use your in-game parry binding. New configs default to Mouse2." on_change={(value) => update_combat("parry_key", value)} value={__combat?.parry_key ?? settings.parry_key} />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Targeting">
          <__Card>
            <__SelectRow label="Target Mode" on_change={(value) => update_combat("target_mode", value === "Nearest" ? "nearest" : "closest_to_crosshair")} options={["Nearest", "Closest to Crosshair"]} value={(__combat?.target_mode ?? settings.target_mode) === "nearest" ? "Nearest" : "Closest to Crosshair"} />
            <__SliderRow label="Max Distance" max={1000} min={10} on_change={(value) => update_combat("target_max_distance", value)} step={10} suffix=" studs" value={__combat?.target_max_distance ?? settings.target_max_distance} />
            <__SliderRow label="Target FOV" max={360} min={10} on_change={(value) => update_combat("target_fov", value)} step={5} suffix="°" value={__combat?.target_fov ?? settings.target_fov} />
            <__ToggleRow checked={__combat?.ignore_downed ?? settings.ignore_downed} label="Ignore Downed" on_change={(value) => update_combat("ignore_downed", value)} />
            <__ToggleRow checked={__combat?.target_indicator ?? settings.target_indicator} label="Target Indicator" on_change={(value) => update_combat("target_indicator", value)} />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Killer">
          <__Card>
            <__ToggleRow checked={__combat?.auto_attack ?? settings.auto_attack} label="Auto Attack" note="Killer only: clicks the nearest eligible survivor in front of you. Known incapacity, lost focus, or a held mouse button pauses clicks." on_change={(value) => update_combat("auto_attack", value)} runtime_ready={__runtime_ready} runtime_required />
            <__SliderRow label="Attack Range" max={50} min={1} note="Trigger distance only; does not extend the weapon's reach" on_change={(value) => update_combat("attack_range", value)} suffix=" studs" value={__combat?.attack_range ?? settings.attack_range} />
            <__SliderRow label="Click Interval" max={5000} min={500} step={50} note="Minimum time between submitted clicks, not the game's hit cooldown" on_change={(value) => update_combat("attack_interval_ms", value)} suffix=" ms" value={__combat?.attack_interval_ms ?? settings.attack_interval_ms} />
            <__ToggleRow checked={__combat?.attack_range_indicator ?? settings.attack_range_indicator} label="Attack Range Indicator" note="Ground-projected trigger radius; does not extend weapon reach" on_change={(value) => update_combat("attack_range_indicator", value)} />
            <__ToggleRow checked={__combat?.lunge_assist ?? settings.lunge_assist} label="Lunge Assist" note="Uses your configured lunge binding and hold duration beyond normal attack range" on_change={(value) => update_combat("lunge_assist", value)} runtime_ready={__runtime_ready} runtime_required />
            <__SliderRow label="Lunge Distance" max={50} min={1} note="Trigger distance only; does not extend weapon reach" on_change={(value) => update_combat("lunge_distance", value)} suffix=" studs" value={__combat?.lunge_distance ?? settings.lunge_distance} />
            <__ToggleRow checked={__combat?.auto_carry ?? settings.auto_carry} label="Auto Carry" note="Attempts the offered pickup near a downed or unknown-state survivor; the game selects the actual target" on_change={(value) => update_combat("auto_carry", value)} runtime_ready={__runtime_ready} runtime_required />
            <__ToggleRow checked={__combat?.auto_hook ?? settings.auto_hook} label="Auto Hook" note="Uses the offered hook interaction in range" on_change={(value) => update_combat("auto_hook", value)} runtime_ready={__runtime_ready} runtime_required />
          </__Card>
        </__SettingsGroup>
        <__VdBindings items={["lunge", "carry", "hook"]} on_change={update_binding} status={__action_status} value={__bindings} />
      </div>

    );

  }

  if (page === "vd_visuals") {

    return (

      <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="visuals">
        <__SettingsGroup label="Players">
          <__Card>
            <__ToggleRow checked={__visuals?.esp ?? false} label="ESP" on_change={(value) => update_visual("esp", value)} />
            <__ColorToggleRow checked={__visuals?.survivor_esp ?? false} color_label="Survivor Color" color_value={__visuals?.survivor_color ?? settings.survivor_color} label="Survivor ESP" on_change={(value) => update_visual("survivor_esp", value)} on_color_change={(value) => update_visual("survivor_color", value)} />
            <__ToggleRow checked={__visuals?.survivor_avatar ?? settings.survivor_avatar} label="Show Avatar" note="Survivor identity, independent of display name" on_change={(value) => update_visual("survivor_avatar", value)} />
            <__ToggleRow checked={__visuals?.survivor_display_name ?? settings.survivor_display_name} label="Show Display Name" note="Compact survivor label above the character" on_change={(value) => update_visual("survivor_display_name", value)} />
            <__Row label="Box">
              <div className="flex items-center gap-3">
                <div className="flex items-center gap-2">
                  <__Select label="Violence District Box Mode" on_change={(value) => update_visual("box_mode", value === "Corner" ? "corner" : "full")} options={["Full", "Corner"]} value={(__visuals?.box_mode ?? settings.box_mode) === "corner" ? "Corner" : "Full"} />
                  <__Toggle checked={__visuals?.box_enabled ?? false} label="Violence District Box" on_change={(value) => update_visual("box_enabled", value)} />
                </div>
              </div>
            </__Row>
            <__ToggleRow checked={__visuals?.name ?? false} label="Name" note="Unclassified players only. Survivor and Killer identity have separate switches." on_change={(value) => update_visual("name", value)} />
            <__ToggleRow checked={__visuals?.player_distance ?? false} label="Distance" on_change={(value) => update_visual("player_distance", value)} />
            <__ToggleRow checked={__visuals?.health_bar ?? false} label="Health Bar" note="Survivors and unclassified players only" on_change={(value) => update_visual("health_bar", value)} />
            <__ToggleRow checked={__visuals?.skeleton ?? false} label="Skeleton" on_change={(value) => update_visual("skeleton", value)} />
            <__ToggleRow checked={__visuals?.tracer ?? false} label="Tracer" on_change={(value) => update_visual("tracer", value)} />
            <__ToggleRow checked={__visuals?.role ?? false} label="Role" on_change={(value) => update_visual("role", value)} />
            <__ColorToggleRow checked={__visuals?.downed_indicator ?? settings.downed_indicator} color_label="Downed Survivor Color" color_value={__visuals?.downed_survivor_color ?? settings.downed_survivor_color} label="Downed Indicator" on_change={(value) => update_visual("downed_indicator", value)} on_color_change={(value) => update_visual("downed_survivor_color", value)} />
            <__SliderRow label="Max Distance" max={5000} min={50} on_change={(value) => update_visual("player_max_distance", value)} step={50} suffix=" studs" value={__visuals?.player_max_distance ?? settings.player_max_distance} />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Killer">
          <__Card>
            <__ColorToggleRow checked={__visuals?.killer_esp ?? false} color_label="Killer Color" color_value={__visuals?.killer_color ?? settings.killer_color} label="Killer ESP" on_change={(value) => update_visual("killer_esp", value)} on_color_change={(value) => update_visual("killer_color", value)} />
            <__ToggleRow checked={__visuals?.killer_avatar ?? settings.killer_avatar} label="Show Killer Avatar" note="Actual player avatar, independent of display name" on_change={(value) => update_visual("killer_avatar", value)} />
            <__ToggleRow checked={__visuals?.killer_display_name ?? settings.killer_display_name} label="Show Killer Display Name" note="Compact identity beside the head. Distance remains independent." on_change={(value) => update_visual("killer_display_name", value)} />
            <__ToggleRow checked={__visuals?.facing_direction ?? settings.facing_direction} label="Facing Direction" note="Ground-projected dashed cone that follows the Killer's facing direction" on_change={(value) => update_visual("facing_direction", value)} />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="World">
          <__Card>
            <__ColorToggleRow checked={__visuals?.generators ?? settings.generators} color_label="Generator Color" color_value={__visuals?.generator_color ?? settings.generator_color} label="Generators" on_change={(value) => update_visual("generators", value)} on_color_change={(value) => update_visual("generator_color", value)} />
            <__ColorToggleRow checked={__visuals?.pallets ?? settings.pallets} color_label="Pallet Color" color_value={__visuals?.pallet_color ?? settings.pallet_color} label="Pallets" on_change={(value) => update_visual("pallets", value)} on_color_change={(value) => update_visual("pallet_color", value)} />
            <__ColorToggleRow checked={__visuals?.windows ?? settings.windows} color_label="Window Color" color_value={__visuals?.window_color ?? settings.window_color} label="Windows" on_change={(value) => update_visual("windows", value)} on_color_change={(value) => update_visual("window_color", value)} />
            <__ColorToggleRow checked={__visuals?.exit_gates ?? settings.exit_gates} color_label="Exit Gate Color" color_value={__visuals?.exit_gate_color ?? settings.exit_gate_color} label="Exit Gates" on_change={(value) => update_visual("exit_gates", value)} on_color_change={(value) => update_visual("exit_gate_color", value)} />
            <__ColorToggleRow checked={__visuals?.hooks ?? settings.hooks} color_label="Hook Color" color_value={__visuals?.hook_color ?? settings.hook_color} label="Hooks" on_change={(value) => update_visual("hooks", value)} on_color_change={(value) => update_visual("hook_color", value)} />
            <__ColorToggleRow checked={__visuals?.hatch ?? settings.hatch} color_label="Hatch Color" color_value={__visuals?.hatch_color ?? settings.hatch_color} label="Hatch" on_change={(value) => update_visual("hatch", value)} on_color_change={(value) => update_visual("hatch_color", value)} />
            <__ToggleRow checked={__visuals?.world_distance ?? settings.world_distance} label="Distance" on_change={(value) => update_visual("world_distance", value)} />
            <__ToggleRow checked={__visuals?.generator_progress ?? settings.generator_progress} label="Generator Progress" on_change={(value) => update_visual("generator_progress", value)} />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="ESP Settings">
          <__Card>
            <__SliderRow label="Box Thickness" max={5} min={0.5} on_change={(value) => update_visual("box_thickness", value)} step={0.5} suffix=" px" value={__visuals?.box_thickness ?? settings.box_thickness} />
            <__SliderRow label="Skeleton Thickness" max={5} min={0.5} on_change={(value) => update_visual("skeleton_thickness", value)} step={0.5} suffix=" px" value={__visuals?.skeleton_thickness ?? settings.skeleton_thickness} />
            <__SliderRow label="Tracer Thickness" max={5} min={0.5} on_change={(value) => update_visual("tracer_thickness", value)} step={0.5} suffix=" px" value={__visuals?.tracer_thickness ?? settings.tracer_thickness} />
            <__SliderRow label="Text Size" max={24} min={10} on_change={(value) => update_visual("text_size", value)} suffix=" px" value={__visuals?.text_size ?? settings.text_size} />
            <__ToggleRow checked={__visuals?.text_outline ?? settings.text_outline} label="Text Outline" on_change={(value) => update_visual("text_outline", value)} />
            <__SliderRow label="ESP Opacity" max={100} min={10} on_change={(value) => update_visual("esp_opacity", value)} suffix="%" value={__visuals?.esp_opacity ?? settings.esp_opacity} />
            <__ToggleRow checked={__visuals?.fade_by_distance ?? settings.fade_by_distance} label="Fade by Distance" note="Fades players and world objects to transparent at their draw limit" on_change={(value) => update_visual("fade_by_distance", value)} />
          </__Card>
        </__SettingsGroup>
      </div>

    );

  }

  if (page === "vd_world") {

    return (

      <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="world">
        <__SettingsGroup label="Generator"><__Card>
          <__ToggleRow checked={__world?.auto_generator ?? settings.auto_generator} label="Auto Generator" note="Starts or maintains offered generator repair and responds to repair checks" on_change={(value) => update_world("auto_generator", value)} runtime_ready={__runtime_ready} runtime_required />
          <__ToggleRow checked={__world?.auto_skill_check ?? settings.auto_skill_check} label="Auto Skill Check" note="Shared Space responder for repair and healing checks, independent of generator range" on_change={(value) => update_world("auto_skill_check", value)} runtime_ready={__runtime_ready} runtime_required />
          <__SliderRow label="Skill Check Delay" max={500} min={0} note="Target dwell, shortened when the observed window is about to close" on_change={(value) => update_world("skill_check_delay_ms", value)} step={5} suffix=" ms" value={__world?.skill_check_delay_ms ?? settings.skill_check_delay} />
          <__ToggleRow checked={__world?.perfect_skill_check ?? settings.perfect_skill_check} label="Perfect Skill Check" note="Uses the narrower perfect target interval" on_change={(value) => update_world("perfect_skill_check", value)} />
          <__SliderRow label="Generator Range" max={50} min={1} note="Only assists while a generator is within this distance" on_change={(value) => update_world("generator_range", value)} suffix=" studs" value={__world?.generator_range ?? settings.generator_range} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Healing"><__Card>
          <__ToggleRow checked={__world?.auto_self_heal ?? settings.auto_self_heal} label="Auto Self Heal" note="Uses a visible self-heal or recovery prompt first, then one configured input attempt per current recovery cycle" on_change={(value) => update_world("auto_self_heal", value)} runtime_ready={__runtime_ready} runtime_required />
          <__ToggleRow checked={__world?.auto_heal_teammates ?? settings.auto_heal_teammates} label="Auto Heal Teammates" note="Attempts the offered heal near an injured or unknown-state teammate; keeps the current candidate during the action" on_change={(value) => update_world("auto_heal_teammates", value)} runtime_ready={__runtime_ready} runtime_required />
          <__SliderRow label="Heal Range" max={50} min={1} note="Maximum teammate interaction distance" on_change={(value) => update_world("heal_range", value)} suffix=" studs" value={__world?.heal_range ?? settings.heal_range} />
          <__ToggleRow checked={__world?.auto_heal_skill_check ?? settings.auto_heal_skill_check} label="Auto Heal Skill Check" note="Space responder during a healing progress prompt or a current offered healing attempt" on_change={(value) => update_world("auto_heal_skill_check", value)} runtime_ready={__runtime_ready} runtime_required />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Rescue"><__Card>
          <__ToggleRow checked={__world?.auto_unhook ?? settings.auto_unhook} label="Auto Unhook" note="Uses the offered rescue action for one nearby hooked teammate" on_change={(value) => update_world("auto_unhook", value)} runtime_ready={__runtime_ready} runtime_required />
          <__ToggleRow checked={__world?.auto_self_unhook ?? settings.auto_self_unhook} label="Auto Self Unhook" note="Attempts only an offered self-rescue; does not guarantee escape" on_change={(value) => update_world("auto_self_unhook", value)} runtime_ready={__runtime_ready} runtime_required />
          <__SliderRow label="Unhook Range" max={50} min={1} note="Maximum rescue, carry, and hook interaction distance" on_change={(value) => update_world("unhook_range", value)} suffix=" studs" value={__world?.unhook_range ?? settings.unhook_range} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Pallets"><__Card>
          <__ToggleRow checked={__world?.auto_pallet ?? settings.auto_pallet} label="Auto Pallet" note="Drops an offered available pallet when the Killer is within the threat range" on_change={(value) => update_world("auto_pallet", value)} runtime_ready={__runtime_ready} runtime_required />
          <__SliderRow label="Pallet Range" max={50} min={1} note="Targets the exact pallet anchor; direct Space fallback follows this range up to 20 studs and requires the Killer within 16" on_change={(value) => update_world("pallet_range", value)} suffix=" studs" value={__world?.pallet_range ?? settings.pallet_range} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Windows"><__Card>
          <__ToggleRow checked={__world?.auto_vault ?? settings.auto_vault} label="Auto Vault" note="Uses the offered window vault or dropped-pallet slide" on_change={(value) => update_world("auto_vault", value)} runtime_ready={__runtime_ready} runtime_required />
          <__SliderRow label="Vault Range" max={50} min={1} note="Maximum traversal distance" on_change={(value) => update_world("vault_range", value)} suffix=" studs" value={__world?.vault_range ?? settings.vault_range} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Exit"><__Card>
          <__ToggleRow checked={__world?.auto_open_exit_gate ?? settings.auto_open_exit_gate} label="Auto Open Exit Gate" note="Starts or maintains the offered exit-lever action" on_change={(value) => update_world("auto_open_exit_gate", value)} runtime_ready={__runtime_ready} runtime_required />
          <__SliderRow label="Exit Gate Range" max={50} min={1} note="Maximum offered exit-lever distance" on_change={(value) => update_world("exit_gate_range", value)} suffix=" studs" value={__world?.exit_gate_range ?? settings.exit_gate_range} />
        </__Card></__SettingsGroup>
        <__VdBindings items={["repair", "heal", "self_heal", "rescue", "self_rescue", "pallet", "vault", "gate"]} on_change={update_binding} status={__action_status} value={__bindings} />
      </div>

    );

  }

  if (page === "vd_player") {

    return (

      <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="player">
        <__SettingsGroup label="Movement"><__Card>
          <__ToggleRow checked={__player?.walk_speed ?? settings.walk_speed} label="Walk Speed" on_change={(value) => update_player("walk_speed", value)} />
          <__SliderRow label="Speed" max={150} min={10} on_change={(value) => update_player("speed", value)} suffix=" studs/s" value={__player?.speed ?? settings.speed} />
          <__SelectRow label="Jump Mode" note={__jump_note} on_change={(value) => update_player("jump_mode", value === "Power" ? "power" : value === "Height" ? "height" : "disabled")} options={["Disabled", "Power", "Height"]} value={__jump_mode === "power" ? "Power" : __jump_mode === "height" ? "Height" : "Disabled"} />
          <__SliderRow disabled={__jump_mode !== "power"} label="Jump Power" max={1000} min={0} on_change={(value) => update_player("jump_power", value)} step={1} suffix="" value={__player?.jump_power ?? settings.jump_power} />
          <__SliderRow disabled={__jump_mode !== "height"} label="Jump Height" max={200} min={0} on_change={(value) => update_player("jump_height", value)} step={0.1} suffix=" studs" value={__player?.jump_height ?? settings.jump_height} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Movement Assist"><__Card>
          <__ToggleRow checked={__no_slow} label="No Slow" note={__walkspeed_note(__no_slow)} on_change={(value) => update_player("no_slow", value)} />
          <__ToggleRow checked={__no_stun} label="No Stun" note={__stun_note} on_change={(value) => update_player("no_stun", value)} />
          <__ToggleRow checked={__no_fall_damage} label="No Fall Damage" note={__fall_guard_note} on_change={(value) => update_player("no_fall_damage", value)} />
          <__ToggleRow checked={__auto_sprint} label="Auto Sprint" note={__walkspeed_note(__auto_sprint)} on_change={(value) => update_player("auto_sprint", value)} runtime_ready={__runtime_ready} runtime_required />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Carried"><__Card>
          <__ToggleRow checked={__player?.auto_wiggle ?? settings.auto_wiggle} label="Auto Wiggle" note="Attempts the offered input and its skill check. Known Carried state can identify an otherwise unlabeled check; unknown state is not a confirmed carry." on_change={(value) => update_player("auto_wiggle", value)} runtime_ready={__runtime_ready} runtime_required />
        </__Card></__SettingsGroup>
        <__VdBindings items={["wiggle"]} on_change={update_binding} status={__action_status} value={__bindings} />
        <__SettingsGroup label="Camera"><__Card>
          <__SliderRow label="FOV" max={120} min={50} note={__fov_override ? "Custom override" : "Game default"} on_change={update_fov} on_revert={revert_fov} suffix="°" value={__player?.fov ?? settings.fov} />
          <__ToggleRow checked={__player?.no_camera_shake ?? false} label="No Camera Shake" on_change={(value) => update_player("no_camera_shake", value)} />
          <__ToggleRow checked={__player?.third_person ?? false} label="Third Person" on_change={(value) => update_player("third_person", value)} />
        </__Card></__SettingsGroup>
      </div>

    );

  }

  if (page === "vd_misc") {

    return (

      <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="misc">
        <__SettingsGroup label="Visual"><__Card>
          <__ToggleRow checked={__visuals?.full_bright ?? settings.full_bright} label="Full Bright" on_change={(value) => update_visual("full_bright", value)} />
          <__ToggleRow checked={__visuals?.no_fog ?? settings.no_fog} label="No Fog" on_change={(value) => update_visual("no_fog", value)} />
          <__ToggleRow checked={__visuals?.no_blur ?? settings.no_blur} label="No Blur" on_change={(value) => update_visual("no_blur", value)} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Alerts"><__Card>
          <__ToggleRow checked={__alerts?.killer_nearby ?? settings.killer_nearby} label="Killer Nearby" note="Alerts when a killer enters your range; no alert for an already nearby killer when enabled" on_change={(value) => update_alert("killer_nearby", value)} />
          <__SliderRow label="Nearby Range" min={1} max={1000} suffix=" studs" on_change={update_nearby_range} value={__alerts?.killer_nearby_range ?? settings.killer_nearby_range} />
          <__SliderRow label="Rearm Distance" min={__alerts?.killer_nearby_range ?? settings.killer_nearby_range} max={1000} suffix=" studs" note="The killer must leave this distance before another entry alert" on_change={(value) => update_alert("killer_nearby_rearm_range", value)} value={__alerts?.killer_nearby_rearm_range ?? settings.killer_nearby_rearm_range} />
          <__ToggleRow checked={__alerts?.generator_completed ?? settings.generator_completed} label="Generator Completed" note={__notification_note} on_change={(value) => update_alert("generator_completed", value)} />
          <__ToggleRow checked={__alerts?.exit_gates_powered ?? settings.exit_gates_powered} label="Exit Gates Powered" note="Alerts on a readable gate-power transition; missing values do not mean unpowered" on_change={(value) => update_alert("exit_gates_powered", value)} />
          <__ToggleRow checked={__alerts?.survivor_downed ?? settings.survivor_downed} label="Survivor Downed" note={__notification_note} on_change={(value) => update_alert("survivor_downed", value)} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Performance"><__Card>
          <__Row description="Presentation follows display refresh without a separate ESP frame cap; this is not a measured FPS receipt" label="Presentation Cadence"><span className="text-[13px] text-settings-text-secondary">Display Refresh</span></__Row>
          <__Row description="Background observers replace stale pending work and publish their latest completed snapshot" label="Entity Sampling"><span className="text-[13px] text-settings-text-secondary">Latest State</span></__Row>
          <__SliderRow label="Distance Culling" max={5000} min={100} note="Maximum draw distance for player and world ESP; does not change action ranges" on_change={(value) => update_visual("distance_culling", value)} step={100} suffix=" studs" value={__visuals?.distance_culling ?? settings.distance_culling} />
        </__Card></__SettingsGroup>
      </div>

    );

  }

  return (

    <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="settings">
      <__VdRuntimeStatus action_note={__action_status} state={__snapshot?.state ?? null} />
      {action_result ? <p className="m-0 text-[13px] text-settings-text-secondary" role={action_result.error ? "alert" : "status"}>{action_result.text}</p> : null}
      <__SettingsGroup label="Menu"><__Card>
        <__KeybindRow label="Menu Key" on_change={(value) => { if (store) void store.update({ application: { preferences: { keybinds: { menu_keybind: value } } } }); }} value={__application?.preferences.keybinds.menu_keybind ?? settings.menu_key} />
        <__SliderRow label="UI Scale" max={150} min={75} on_change={(value) => { if (store) void store.update({ application: { preferences: { interface: { scale: value / 100 } } } }); }} step={5} suffix="%" value={Math.round((__application?.preferences.interface.scale ?? 1) * 100)} />
        <__SliderRow disabled={!store || !__application} label="Menu Opacity" max={100} min={20} note="Applies to the control panel, not the game or ESP" on_change={update_opacity} on_revert={() => update_opacity(100)} suffix="%" value={__application?.preferences.interface.menu_opacity ?? 100} />
        <__ColorRow label="Accent Color" on_change={(value) => { if (store) void store.update({ application: { preferences: { interface: { accent_color: value } } } }); }} value={__application?.preferences.interface.accent_color ?? settings.accent_color} />
      </__Card></__SettingsGroup>
      <__SettingsGroup label="Config"><__Card>
        <__VdConfigs lock={action_running} on_busy={set_action_busy} pending={action_busy} store={store} />
        <__ButtonRow disabled={!store || !__snapshot?.state || get_runtime_mode() === "template" || action_busy || confirm_action !== null} label="Reset Config" note="Resets only Violence District after confirmation; saved configs and other profiles stay unchanged" on_click={() => set_confirm_action("reset")} />
        {confirm_action === "reset" ? (

          <__Row description="Saved configs, other profiles, and application settings stay unchanged" label="Reset only Violence District?">
            <div aria-label="Confirm Violence District reset" className="flex gap-2" role="group">
              <__Button label="Cancel" on_click={() => set_confirm_action(null)} />
              <__Button disabled={action_busy} label="Confirm Reset" on_click={() => void reset_config()} tone="danger" />
            </div>
          </__Row>

        ) : null}
      </__Card></__SettingsGroup>
      <__SettingsGroup label="Application"><__Card>
        <__ToggleRow checked={__application?.launch.auto_attach ?? settings.auto_attach} label="Auto Attach" on_change={(value) => { if (store) void store.update({ application: { launch: { auto_attach: value } } }); }} />
        <__ToggleRow checked={__application?.preferences.behavior.auto_reconnect ?? settings.auto_reattach} label="Auto Reattach" on_change={(value) => { if (store) void store.update({ application: { preferences: { behavior: { auto_reconnect: value } } } }); }} />
        <__ToggleRow checked={__application?.preferences.behavior.start_minimized ?? false} label="Start Minimized" note="Minimizes after startup completes on the next launch; the menu key restores it" on_change={(value) => { if (store) void store.update({ application: { preferences: { behavior: { start_minimized: value } } } }); }} />
        <__ToggleRow checked={__application?.preferences.interface.always_on_top ?? true} label="Always On Top" note="Applies to the control panel while visible; native ESP is unchanged" on_change={(value) => { if (store) void store.update({ application: { preferences: { interface: { always_on_top: value } } } }); }} />
        <__ButtonRow disabled={get_runtime_mode() !== "native" || action_busy || confirm_action !== null} label="Unload" note="Closes the native application through its normal runtime shutdown" on_click={() => set_confirm_action("unload")} tone="danger" />
        {confirm_action === "unload" ? (

          <__Row description="The runtime will stop and release its inputs before the application closes" label="Unload A7OMIC?">
            <div aria-label="Confirm application unload" className="flex gap-2" role="group">
              <__Button label="Cancel" on_click={() => set_confirm_action(null)} />
              <__Button disabled={action_busy} label="Confirm Unload" on_click={() => void unload()} tone="danger" />
            </div>
          </__Row>

        ) : null}
      </__Card></__SettingsGroup>
    </div>

  );

}
