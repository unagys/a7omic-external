import { useState, useSyncExternalStore } from "react";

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
import { invoke_backend } from "../lib/__bridge";
import type { settings_store, violence_district_settings as persisted_violence_district_settings } from "../lib/__settings_state";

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
  attack_range: 12,
  attack_range_indicator: true,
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
  box: true,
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
  exit_gates_powered: true,
  fade_by_distance: false,
  fov: 70,
  full_bright: false,
  generator_color: "#E5AC55",
  generator_completed: false,
  generator_progress: false,
  generator_range: 12,
  generators: false,
  hatch: false,
  hatch_color: "#A77BFF",
  heal_range: 10,
  health_bar: true,
  hook_color: "#E66B61",
  hooks: false,
  ignore_downed: true,
  jump_height: 7.2,
  jump_mode: "disabled",
  jump_power: 50,
  killer_color: "#E66B61",
  killer_esp: true,
  killer_nearby: true,
  lunge_assist: false,
  lunge_distance: 18,
  menu_key: 45,
  menu_opacity: 96,
  name: true,
  no_blur: false,
  no_camera_shake: false,
  no_fall_damage: false,
  no_fog: false,
  no_slow: false,
  no_stun: false,
  pallet_color: "#35D7B3",
  pallet_range: 10,
  pallets: false,
  parry_cooldown: 650,
  parry_distance: 18,
  parry_key: "F",
  parry_mode: "Normal",
  perfect_skill_check: false,
  player_distance: true,
  player_max_distance: 1000,
  prediction: true,
  prediction_strength: 65,
  reaction_delay: 40,
  require_facing: true,
  role: true,
  skeleton: false,
  skeleton_thickness: 1.5,
  skill_check_delay: 40,
  speed: 32,
  start_minimized: false,
  survivor_color: "#57C786",
  survivor_downed: false,
  survivor_esp: true,
  target_fov: 120,
  target_indicator: true,
  target_max_distance: 150,
  target_mode: "Nearest",
  text_outline: true,
  text_size: 14,
  third_person: false,
  tracer: false,
  tracer_thickness: 1.5,
  ui_scale: 100,
  unhook_range: 10,
  vault_range: 8,
  walk_speed: false,
  window_color: "#F2F2F2",
  windows: false,
  world_distance: false,

};

type violence_district_settings = typeof __defaults;
type violence_district_alert_key = keyof persisted_violence_district_settings["alerts"];
type violence_district_player_key = keyof persisted_violence_district_settings["player"];
type violence_district_visual_key = keyof persisted_violence_district_settings["visuals"];
type violence_district_world_key = keyof persisted_violence_district_settings["world"];

const __empty_subscribe = () => () => undefined;
const __empty_snapshot  = () => null;

const __world_unavailable = {

  exit: "Unavailable: Exit binding and gate state receipt are not calibrated",
  generator: "Unavailable: GeneratorRepair binding and runtime receipt are not calibrated",
  generator_skill: "Unavailable: GeneratorRepair source and skill-check runtime receipt are not calibrated",
  heal: "Unavailable: PlayerHeal binding and target receipt are not calibrated",
  heal_skill: "Unavailable: SelfHeal/PlayerHeal source and skill-check runtime receipt are not calibrated",
  pallet: "Unavailable: PalletDropPromptGui binding and pallet receipt are not calibrated",
  self_heal: "Unavailable: SelfHeal binding and runtime receipt are not calibrated",
  self_unhook: "Unavailable: FreeYourself binding and runtime receipt are not integrated",
  unhook: "Unavailable: FreePlayer binding and target receipt are not calibrated",
  vault: "Unavailable: VaultPromptGui binding and crossing receipt are not calibrated",

} as const;

const __combat_unavailable = {

  killer: "Unavailable: killer action bindings and gameplay receipts are not calibrated",
  parry: "Unavailable: parry binding, attack threat, and gameplay receipt are not calibrated",
  targeting: "Unavailable: target selection and runtime receipt are not calibrated",

} as const;

const __visual_unavailable = {

  settings: "Unavailable: this ESP setting is not supported by the VD renderer",

} as const;

const __misc_unavailable = {

  alerts: "Unavailable: alert event sources and notification receipts are not connected",
  performance: "Unavailable: VD ESP and entity performance controls are not connected to runtime",

} as const;

const __player_unavailable = "Unavailable: VD player modifier runtime and rollback receipt are not connected";

const __settings_unavailable = {

  application: "Unavailable: VD application settings and lifecycle receipts are not connected",
  config: "Unavailable: VD config persistence and config receipts are not connected",
  menu: "Unavailable: VD menu settings persistence and application receipts are not connected",

} as const;

type toggle_row_props = {

  checked: boolean;
  disabled?: boolean;
  label: string;
  note?: string;
  on_change: (checked: boolean) => void;

};

type slider_row_props = {

  disabled?: boolean;
  label: string;
  max: number;
  min: number;
  note?: string;
  on_change: (value: number) => void;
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

function __ToggleRow({ checked, disabled = false, label, note, on_change }: toggle_row_props) {

  return (

    <__Row {...(note ? { description: note } : {})} label={label}>
      <div className="flex items-center gap-3">
        <__Toggle checked={checked} disabled={disabled} label={`Violence District ${label}`} on_change={disabled ? () => undefined : on_change} />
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

function __SliderRow({ disabled = false, label, max, min, note, on_change, step = 1, suffix, value }: slider_row_props) {

  return (

    <__Row {...(note ? { description: note } : {})} label={label}>
      <div className="flex items-center gap-3">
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
  const __snapshot               = useSyncExternalStore(
    store?.subscribe ?? __empty_subscribe,
    store?.get_snapshot ?? __empty_snapshot,
    store?.get_snapshot ?? __empty_snapshot,
  );
  const __visuals                = __snapshot?.state?.settings.violence_district.visuals;
  const __alerts                 = __snapshot?.state?.settings.violence_district.alerts;
  const __player                 = __snapshot?.state?.settings.violence_district.player;
  const __world                  = __snapshot?.state?.settings.violence_district.world;
  const __application            = __snapshot?.state?.settings.application;
  const __auto_sprint            = __player?.auto_sprint ?? settings.auto_sprint;
  const __no_fall_damage         = __player?.no_fall_damage ?? settings.no_fall_damage;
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

  function update_value<key extends keyof violence_district_settings>(key: key, value: violence_district_settings[key]) {

    set_settings((current) => ({ ...current, [key]: value }));

  }

  function update_visual<key extends violence_district_visual_key>(key: key, value: persisted_violence_district_settings["visuals"][key]) {

    set_settings((current) => ({ ...current, [key]: value }));
    if (store) void store.update({ violence_district: { visuals: { [key]: value } } });

  }

  function update_alert<key extends violence_district_alert_key>(key: key, value: persisted_violence_district_settings["alerts"][key]) {

    set_settings((current) => ({ ...current, [key]: value }));
    if (store) void store.update({ violence_district: { alerts: { [key]: value } } });

  }

  function update_player<key extends violence_district_player_key>(key: key, value: persisted_violence_district_settings["player"][key]) {

    set_settings((current) => ({ ...current, [key]: value }));
    if (store) void store.update({ violence_district: { player: { [key]: value } } });

  }

  function update_world<key extends violence_district_world_key>(key: key, value: persisted_violence_district_settings["world"][key]) {

    set_settings((current) => ({ ...current, [key === "skill_check_delay_ms" ? "skill_check_delay" : key]: value }));
    if (store) void store.update({ violence_district: { world: { [key]: value } } });

  }

  if (page === "vd_combat") {

    return (

      <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="combat">
        <__SettingsGroup label="Auto Parry">
          <__Card>
            <__ToggleRow checked={false} disabled label="Auto Parry" note={__combat_unavailable.parry} on_change={(value) => update_value("auto_parry", value)} />
            <__SelectRow disabled label="Parry Mode" note={__combat_unavailable.parry} on_change={(value) => update_value("parry_mode", value)} options={["Legit", "Normal", "Aggressive"]} value={settings.parry_mode} />
            <__SliderRow disabled label="Parry Distance" max={50} min={1} note={__combat_unavailable.parry} on_change={(value) => update_value("parry_distance", value)} suffix=" studs" value={settings.parry_distance} />
            <__SliderRow disabled label="Reaction Delay" max={500} min={0} note={__combat_unavailable.parry} on_change={(value) => update_value("reaction_delay", value)} step={5} suffix=" ms" value={settings.reaction_delay} />
            <__ToggleRow checked={false} disabled label="Require Facing" note={__combat_unavailable.parry} on_change={(value) => update_value("require_facing", value)} />
            <__ToggleRow checked={false} disabled label="Prediction" note={__combat_unavailable.parry} on_change={(value) => update_value("prediction", value)} />
            <__SliderRow disabled label="Prediction Strength" max={100} min={0} note={__combat_unavailable.parry} on_change={(value) => update_value("prediction_strength", value)} suffix="%" value={settings.prediction_strength} />
            <__SliderRow disabled label="Parry Cooldown" max={2500} min={0} note={__combat_unavailable.parry} on_change={(value) => update_value("parry_cooldown", value)} step={25} suffix=" ms" value={settings.parry_cooldown} />
            <__KeybindRow disabled label="Parry Key" note={__combat_unavailable.parry} on_change={(value) => update_value("parry_key", value)} value={settings.parry_key} />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Targeting">
          <__Card>
            <__SelectRow disabled label="Target Mode" note={__combat_unavailable.targeting} on_change={(value) => update_value("target_mode", value)} options={["Nearest", "Closest to Crosshair"]} value={settings.target_mode} />
            <__SliderRow disabled label="Max Distance" max={1000} min={10} note={__combat_unavailable.targeting} on_change={(value) => update_value("target_max_distance", value)} step={10} suffix=" studs" value={settings.target_max_distance} />
            <__SliderRow disabled label="Target FOV" max={360} min={10} note={__combat_unavailable.targeting} on_change={(value) => update_value("target_fov", value)} step={5} suffix="°" value={settings.target_fov} />
            <__ToggleRow checked={false} disabled label="Ignore Downed" note={__combat_unavailable.targeting} on_change={(value) => update_value("ignore_downed", value)} />
            <__ToggleRow checked={false} disabled label="Target Indicator" note={__combat_unavailable.targeting} on_change={(value) => update_value("target_indicator", value)} />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Killer">
          <__Card>
            <__ToggleRow checked={false} disabled label="Auto Attack" note={__combat_unavailable.killer} on_change={(value) => update_value("auto_attack", value)} />
            <__SliderRow disabled label="Attack Range" max={50} min={1} note={__combat_unavailable.killer} on_change={(value) => update_value("attack_range", value)} suffix=" studs" value={settings.attack_range} />
            <__ToggleRow checked={false} disabled label="Attack Range Indicator" note={__combat_unavailable.killer} on_change={(value) => update_value("attack_range_indicator", value)} />
            <__ToggleRow checked={false} disabled label="Lunge Assist" note={__combat_unavailable.killer} on_change={(value) => update_value("lunge_assist", value)} />
            <__SliderRow disabled label="Lunge Distance" max={50} min={1} note={__combat_unavailable.killer} on_change={(value) => update_value("lunge_distance", value)} suffix=" studs" value={settings.lunge_distance} />
            <__ToggleRow checked={false} disabled label="Auto Carry" note={__combat_unavailable.killer} on_change={(value) => update_value("auto_carry", value)} />
            <__ToggleRow checked={false} disabled label="Auto Hook" note={__combat_unavailable.killer} on_change={(value) => update_value("auto_hook", value)} />
          </__Card>
        </__SettingsGroup>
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
            <__ColorToggleRow checked={__visuals?.killer_esp ?? false} color_label="Killer Color" color_value={__visuals?.killer_color ?? settings.killer_color} label="Killer ESP" on_change={(value) => update_visual("killer_esp", value)} on_color_change={(value) => update_visual("killer_color", value)} />
            <__Row label="Box">
              <div className="flex items-center gap-3">
                <div className="flex items-center gap-2">
                  <__Select label="Violence District Box Mode" on_change={(value) => update_visual("box_mode", value === "Corner" ? "corner" : "full")} options={["Full", "Corner"]} value={(__visuals?.box_mode ?? settings.box_mode) === "corner" ? "Corner" : "Full"} />
                  <__Toggle checked={__visuals?.box_enabled ?? false} label="Violence District Box" on_change={(value) => update_visual("box_enabled", value)} />
                </div>
              </div>
            </__Row>
            <__ToggleRow checked={__visuals?.name ?? false} label="Name" on_change={(value) => update_visual("name", value)} />
            <__ToggleRow checked={__visuals?.player_distance ?? false} label="Distance" on_change={(value) => update_visual("player_distance", value)} />
            <__ToggleRow checked={__visuals?.health_bar ?? false} label="Health Bar" on_change={(value) => update_visual("health_bar", value)} />
            <__ToggleRow checked={__visuals?.skeleton ?? false} label="Skeleton" on_change={(value) => update_visual("skeleton", value)} />
            <__ToggleRow checked={__visuals?.tracer ?? false} label="Tracer" on_change={(value) => update_visual("tracer", value)} />
            <__ToggleRow checked={__visuals?.role ?? false} label="Role" on_change={(value) => update_visual("role", value)} />
            <__ColorToggleRow checked={__visuals?.downed_indicator ?? settings.downed_indicator} color_label="Downed Survivor Color" color_value={__visuals?.downed_survivor_color ?? settings.downed_survivor_color} label="Downed Indicator" on_change={(value) => update_visual("downed_indicator", value)} on_color_change={(value) => update_visual("downed_survivor_color", value)} />
            <__SliderRow label="Max Distance" max={5000} min={50} on_change={(value) => update_visual("player_max_distance", value)} step={50} suffix=" studs" value={__visuals?.player_max_distance ?? settings.player_max_distance} />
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
            <__ToggleRow checked={false} disabled label="Fade by Distance" note={__visual_unavailable.settings} on_change={(value) => update_value("fade_by_distance", value)} />
          </__Card>
        </__SettingsGroup>
      </div>

    );

  }

  if (page === "vd_world") {

    return (

      <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="world">
        <__SettingsGroup label="Generator"><__Card>
          <__ToggleRow checked={false} disabled label="Auto Generator" note={__world_unavailable.generator} on_change={(value) => update_world("auto_generator", value)} />
          <__ToggleRow checked={false} disabled label="Auto Skill Check" note={__world_unavailable.generator_skill} on_change={(value) => update_world("auto_skill_check", value)} />
          <__SliderRow disabled label="Skill Check Delay" max={500} min={0} note={__world_unavailable.generator_skill} on_change={(value) => update_world("skill_check_delay_ms", value)} step={5} suffix=" ms" value={__world?.skill_check_delay_ms ?? settings.skill_check_delay} />
          <__ToggleRow checked={false} disabled label="Perfect Skill Check" note={__world_unavailable.generator_skill} on_change={(value) => update_world("perfect_skill_check", value)} />
          <__SliderRow disabled label="Generator Range" max={50} min={1} note={__world_unavailable.generator} on_change={(value) => update_world("generator_range", value)} suffix=" studs" value={__world?.generator_range ?? settings.generator_range} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Healing"><__Card>
          <__ToggleRow checked={false} disabled label="Auto Self Heal" note={__world_unavailable.self_heal} on_change={(value) => update_world("auto_self_heal", value)} />
          <__ToggleRow checked={false} disabled label="Auto Heal Teammates" note={__world_unavailable.heal} on_change={(value) => update_world("auto_heal_teammates", value)} />
          <__SliderRow disabled label="Heal Range" max={50} min={1} note={__world_unavailable.heal} on_change={(value) => update_world("heal_range", value)} suffix=" studs" value={__world?.heal_range ?? settings.heal_range} />
          <__ToggleRow checked={false} disabled label="Auto Heal Skill Check" note={__world_unavailable.heal_skill} on_change={(value) => update_world("auto_heal_skill_check", value)} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Rescue"><__Card>
          <__ToggleRow checked={false} disabled label="Auto Unhook" note={__world_unavailable.unhook} on_change={(value) => update_world("auto_unhook", value)} />
          <__ToggleRow checked={false} disabled label="Auto Self Unhook" note={__world_unavailable.self_unhook} on_change={(value) => update_world("auto_self_unhook", value)} />
          <__SliderRow disabled label="Unhook Range" max={50} min={1} note={__world_unavailable.unhook} on_change={(value) => update_world("unhook_range", value)} suffix=" studs" value={__world?.unhook_range ?? settings.unhook_range} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Pallets"><__Card>
          <__ToggleRow checked={false} disabled label="Auto Pallet" note={__world_unavailable.pallet} on_change={(value) => update_world("auto_pallet", value)} />
          <__SliderRow disabled label="Pallet Range" max={50} min={1} note={__world_unavailable.pallet} on_change={(value) => update_world("pallet_range", value)} suffix=" studs" value={__world?.pallet_range ?? settings.pallet_range} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Windows"><__Card>
          <__ToggleRow checked={false} disabled label="Auto Vault" note={__world_unavailable.vault} on_change={(value) => update_world("auto_vault", value)} />
          <__SliderRow disabled label="Vault Range" max={50} min={1} note={__world_unavailable.vault} on_change={(value) => update_world("vault_range", value)} suffix=" studs" value={__world?.vault_range ?? settings.vault_range} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Exit"><__Card>
          <__ToggleRow checked={false} disabled label="Auto Open Exit Gate" note={__world_unavailable.exit} on_change={(value) => update_world("auto_open_exit_gate", value)} />
          <__SliderRow disabled label="Exit Gate Range" max={50} min={1} note={__world_unavailable.exit} on_change={(value) => update_world("exit_gate_range", value)} suffix=" studs" value={__world?.exit_gate_range ?? settings.exit_gate_range} />
        </__Card></__SettingsGroup>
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
          <__ToggleRow checked={__auto_sprint} label="Auto Sprint" note={__walkspeed_note(__auto_sprint)} on_change={(value) => update_player("auto_sprint", value)} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Hooked"><__Card>
          <__ToggleRow checked={false} disabled label="Auto Wiggle" note="Unavailable: exact Carried binding is not calibrated" on_change={(value) => update_player("auto_wiggle", value)} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Camera"><__Card>
          <__SliderRow label="FOV" max={120} min={50} on_change={(value) => update_player("fov", value)} suffix="°" value={__player?.fov ?? settings.fov} />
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
          <__ToggleRow checked={false} disabled label="Killer Nearby" note={__misc_unavailable.alerts} on_change={(value) => update_value("killer_nearby", value)} />
          <__ToggleRow checked={__alerts?.generator_completed ?? settings.generator_completed} label="Generator Completed" note={__notification_note} on_change={(value) => update_alert("generator_completed", value)} />
          <__ToggleRow checked={false} disabled label="Exit Gates Powered" note={__misc_unavailable.alerts} on_change={(value) => update_value("exit_gates_powered", value)} />
          <__ToggleRow checked={__alerts?.survivor_downed ?? settings.survivor_downed} label="Survivor Downed" note={__notification_note} on_change={(value) => update_alert("survivor_downed", value)} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Performance"><__Card>
          <__SliderRow disabled label="ESP Update Rate" max={360} min={30} note={__misc_unavailable.performance} on_change={(value) => update_value("esp_update_rate", value)} step={10} suffix=" Hz" value={settings.esp_update_rate} />
          <__SliderRow disabled label="Entity Update Rate" max={240} min={10} note={__misc_unavailable.performance} on_change={(value) => update_value("entity_update_rate", value)} step={10} suffix=" Hz" value={settings.entity_update_rate} />
          <__SliderRow disabled label="Distance Culling" max={5000} min={100} note={__misc_unavailable.performance} on_change={(value) => update_value("distance_culling", value)} step={100} suffix=" studs" value={settings.distance_culling} />
        </__Card></__SettingsGroup>
      </div>

    );

  }

  return (

    <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="settings">
      <__SettingsGroup label="Menu"><__Card>
        <__KeybindRow label="Menu Key" on_change={(value) => { if (store) void store.update({ application: { preferences: { keybinds: { menu_keybind: value } } } }); }} value={__application?.preferences.keybinds.menu_keybind ?? settings.menu_key} />
        <__SliderRow label="UI Scale" max={150} min={75} on_change={(value) => { if (store) void store.update({ application: { preferences: { interface: { scale: value / 100 } } } }); }} step={5} suffix="%" value={Math.round((__application?.preferences.interface.scale ?? 1) * 100)} />
        <__SliderRow disabled label="Menu Opacity" max={100} min={20} note={__settings_unavailable.menu} on_change={(value) => update_value("menu_opacity", value)} suffix="%" value={settings.menu_opacity} />
        <__ColorRow label="Accent Color" on_change={(value) => { if (store) void store.update({ application: { preferences: { interface: { accent_color: value } } } }); }} value={__application?.preferences.interface.accent_color ?? settings.accent_color} />
      </__Card></__SettingsGroup>
      <__SettingsGroup label="Config"><__Card>
        <__SelectRow disabled label="Config" note={__settings_unavailable.config} on_change={(value) => update_value("config", value)} options={["Default"]} value={settings.config} />
        <__ButtonRow label="Save Config" note={__settings_unavailable.config} />
        <__ButtonRow label="Load Config" note={__settings_unavailable.config} />
        <__ButtonRow label="Delete Config" note={__settings_unavailable.config} tone="danger" />
        <__ButtonRow label="Reset Config" note={__settings_unavailable.config} />
      </__Card></__SettingsGroup>
      <__SettingsGroup label="Application"><__Card>
        <__ToggleRow checked={__application?.launch.auto_attach ?? settings.auto_attach} label="Auto Attach" on_change={(value) => { if (store) void store.update({ application: { launch: { auto_attach: value } } }); }} />
        <__ToggleRow checked={__application?.preferences.behavior.auto_reconnect ?? settings.auto_reattach} label="Auto Reattach" on_change={(value) => { if (store) void store.update({ application: { preferences: { behavior: { auto_reconnect: value } } } }); }} />
        <__ToggleRow checked={false} disabled label="Start Minimized" note={__settings_unavailable.application} on_change={(value) => update_value("start_minimized", value)} />
        <__ToggleRow checked={false} disabled label="Always On Top" note={__settings_unavailable.application} on_change={(value) => update_value("always_on_top", value)} />
        <__ButtonRow disabled label="Unload" note={__settings_unavailable.application} on_click={() => { void invoke_backend("shutdown"); }} tone="danger" />
      </__Card></__SettingsGroup>
    </div>

  );

}
