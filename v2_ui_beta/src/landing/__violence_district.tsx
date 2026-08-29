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
import type { settings_store } from "../lib/__settings_state";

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
  box_mode: "Full",
  box_thickness: 1.5,
  config: "Default",
  distance_culling: 1500,
  downed_indicator: true,
  downed_survivor_color: "#E5AC55",
  entity_update_rate: 60,
  esp: false,
  esp_opacity: 100,
  esp_update_rate: 120,
  exit_gate_color: "#478AF7",
  exit_gate_range: 15,
  exit_gates: true,
  exit_gates_powered: true,
  fade_by_distance: false,
  fov: 70,
  full_bright: false,
  generator_color: "#E5AC55",
  generator_completed: true,
  generator_progress: true,
  generator_range: 12,
  generators: true,
  hatch: true,
  hatch_color: "#A77BFF",
  heal_range: 10,
  health_bar: true,
  hook_color: "#E66B61",
  hooks: true,
  ignore_downed: true,
  jump_height: 50,
  jump_power: false,
  killer_color: "#E66B61",
  killer_esp: true,
  killer_nearby: true,
  lunge_assist: false,
  lunge_distance: 18,
  menu_key: "Insert",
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
  pallets: true,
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
  survivor_downed: true,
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
  windows: true,
  world_distance: true,

};

type violence_district_settings = typeof __defaults;
type violence_district_visual_key = "full_bright" | "no_blur" | "no_fog";

const __empty_subscribe = () => () => undefined;
const __empty_snapshot  = () => null;

type toggle_row_props = {

  checked: boolean;
  label: string;
  on_change: (checked: boolean) => void;

};

type slider_row_props = {

  label: string;
  max: number;
  min: number;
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

function __ToggleRow({ checked, label, on_change }: toggle_row_props) {

  return <__Row label={label}><__Toggle checked={checked} label={`Violence District ${label}`} on_change={on_change} /></__Row>;

}

function __ColorToggleRow({ checked, color_label, color_value, label, on_change, on_color_change }: color_toggle_row_props) {

  return (

    <__Row label={label}>
      <div className="flex items-center gap-2">
        <__ColorPicker label={`Violence District ${color_label}`} on_change={on_color_change} swatch_only value={color_value} />
        <__Toggle checked={checked} label={`Violence District ${label}`} on_change={on_change} />
      </div>
    </__Row>

  );

}

function __SliderRow({ label, max, min, on_change, step = 1, suffix, value }: slider_row_props) {

  return <__Row label={label}><__Slider label={`Violence District ${label}`} max={max} min={min} on_change={on_change} step={step} suffix={suffix} value={value} /></__Row>;

}

function __SelectRow({ label, on_change, options, value }: { label: string; on_change: (value: string) => void; options: readonly string[]; value: string }) {

  return <__Row label={label}><__Select label={`Violence District ${label}`} on_change={on_change} options={options} value={value} /></__Row>;

}

function __ColorRow({ label, on_change, value }: { label: string; on_change: (value: string) => void; value: string }) {

  return <__Row label={label}><__ColorPicker label={`Violence District ${label}`} on_change={on_change} value={value} /></__Row>;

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

  function update_value<key extends keyof violence_district_settings>(key: key, value: violence_district_settings[key]) {

    set_settings((current) => ({ ...current, [key]: value }));

  }

  function update_visual(key: violence_district_visual_key, value: boolean) {

    update_value(key, value);
    if (store) void store.update({ violence_district: { visuals: { [key]: value } } });

  }

  if (page === "vd_combat") {

    return (

      <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="combat">
        <__SettingsGroup label="Auto Parry">
          <__Card>
            <__ToggleRow checked={settings.auto_parry} label="Auto Parry" on_change={(value) => update_value("auto_parry", value)} />
            <__SelectRow label="Parry Mode" on_change={(value) => update_value("parry_mode", value)} options={["Legit", "Normal", "Aggressive"]} value={settings.parry_mode} />
            <__SliderRow label="Parry Distance" max={50} min={1} on_change={(value) => update_value("parry_distance", value)} suffix=" studs" value={settings.parry_distance} />
            <__SliderRow label="Reaction Delay" max={500} min={0} on_change={(value) => update_value("reaction_delay", value)} step={5} suffix=" ms" value={settings.reaction_delay} />
            <__ToggleRow checked={settings.require_facing} label="Require Facing" on_change={(value) => update_value("require_facing", value)} />
            <__ToggleRow checked={settings.prediction} label="Prediction" on_change={(value) => update_value("prediction", value)} />
            <__SliderRow label="Prediction Strength" max={100} min={0} on_change={(value) => update_value("prediction_strength", value)} suffix="%" value={settings.prediction_strength} />
            <__SliderRow label="Parry Cooldown" max={2500} min={0} on_change={(value) => update_value("parry_cooldown", value)} step={25} suffix=" ms" value={settings.parry_cooldown} />
            <__Row label="Parry Key"><__Keybind label="Violence District Parry Key" on_change={(value) => update_value("parry_key", value)} value={settings.parry_key} /></__Row>
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Targeting">
          <__Card>
            <__SelectRow label="Target Mode" on_change={(value) => update_value("target_mode", value)} options={["Nearest", "Closest to Crosshair"]} value={settings.target_mode} />
            <__SliderRow label="Max Distance" max={1000} min={10} on_change={(value) => update_value("target_max_distance", value)} step={10} suffix=" studs" value={settings.target_max_distance} />
            <__SliderRow label="Target FOV" max={360} min={10} on_change={(value) => update_value("target_fov", value)} step={5} suffix="°" value={settings.target_fov} />
            <__ToggleRow checked={settings.ignore_downed} label="Ignore Downed" on_change={(value) => update_value("ignore_downed", value)} />
            <__ToggleRow checked={settings.target_indicator} label="Target Indicator" on_change={(value) => update_value("target_indicator", value)} />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="Killer">
          <__Card>
            <__ToggleRow checked={settings.auto_attack} label="Auto Attack" on_change={(value) => update_value("auto_attack", value)} />
            <__SliderRow label="Attack Range" max={50} min={1} on_change={(value) => update_value("attack_range", value)} suffix=" studs" value={settings.attack_range} />
            <__ToggleRow checked={settings.attack_range_indicator} label="Attack Range Indicator" on_change={(value) => update_value("attack_range_indicator", value)} />
            <__ToggleRow checked={settings.lunge_assist} label="Lunge Assist" on_change={(value) => update_value("lunge_assist", value)} />
            <__SliderRow label="Lunge Distance" max={50} min={1} on_change={(value) => update_value("lunge_distance", value)} suffix=" studs" value={settings.lunge_distance} />
            <__ToggleRow checked={settings.auto_carry} label="Auto Carry" on_change={(value) => update_value("auto_carry", value)} />
            <__ToggleRow checked={settings.auto_hook} label="Auto Hook" on_change={(value) => update_value("auto_hook", value)} />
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
            <__ToggleRow checked={settings.esp} label="ESP" on_change={(value) => update_value("esp", value)} />
            <__ColorToggleRow checked={settings.survivor_esp} color_label="Survivor Color" color_value={settings.survivor_color} label="Survivor ESP" on_change={(value) => update_value("survivor_esp", value)} on_color_change={(value) => update_value("survivor_color", value)} />
            <__ColorToggleRow checked={settings.killer_esp} color_label="Killer Color" color_value={settings.killer_color} label="Killer ESP" on_change={(value) => update_value("killer_esp", value)} on_color_change={(value) => update_value("killer_color", value)} />
            <__Row label="Box">
              <div className="flex items-center gap-2">
                <__Select label="Violence District Box Mode" on_change={(value) => update_value("box_mode", value)} options={["Full", "Corner"]} value={settings.box_mode} />
                <__Toggle checked={settings.box} label="Violence District Box" on_change={(value) => update_value("box", value)} />
              </div>
            </__Row>
            <__ToggleRow checked={settings.name} label="Name" on_change={(value) => update_value("name", value)} />
            <__ToggleRow checked={settings.player_distance} label="Distance" on_change={(value) => update_value("player_distance", value)} />
            <__ToggleRow checked={settings.health_bar} label="Health Bar" on_change={(value) => update_value("health_bar", value)} />
            <__ToggleRow checked={settings.skeleton} label="Skeleton" on_change={(value) => update_value("skeleton", value)} />
            <__ToggleRow checked={settings.tracer} label="Tracer" on_change={(value) => update_value("tracer", value)} />
            <__ToggleRow checked={settings.role} label="Role" on_change={(value) => update_value("role", value)} />
            <__ColorToggleRow checked={settings.downed_indicator} color_label="Downed Survivor Color" color_value={settings.downed_survivor_color} label="Downed Indicator" on_change={(value) => update_value("downed_indicator", value)} on_color_change={(value) => update_value("downed_survivor_color", value)} />
            <__SliderRow label="Max Distance" max={5000} min={50} on_change={(value) => update_value("player_max_distance", value)} step={50} suffix=" studs" value={settings.player_max_distance} />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="World">
          <__Card>
            <__ColorToggleRow checked={settings.generators} color_label="Generator Color" color_value={settings.generator_color} label="Generators" on_change={(value) => update_value("generators", value)} on_color_change={(value) => update_value("generator_color", value)} />
            <__ColorToggleRow checked={settings.pallets} color_label="Pallet Color" color_value={settings.pallet_color} label="Pallets" on_change={(value) => update_value("pallets", value)} on_color_change={(value) => update_value("pallet_color", value)} />
            <__ColorToggleRow checked={settings.windows} color_label="Window Color" color_value={settings.window_color} label="Windows" on_change={(value) => update_value("windows", value)} on_color_change={(value) => update_value("window_color", value)} />
            <__ColorToggleRow checked={settings.exit_gates} color_label="Exit Gate Color" color_value={settings.exit_gate_color} label="Exit Gates" on_change={(value) => update_value("exit_gates", value)} on_color_change={(value) => update_value("exit_gate_color", value)} />
            <__ColorToggleRow checked={settings.hooks} color_label="Hook Color" color_value={settings.hook_color} label="Hooks" on_change={(value) => update_value("hooks", value)} on_color_change={(value) => update_value("hook_color", value)} />
            <__ColorToggleRow checked={settings.hatch} color_label="Hatch Color" color_value={settings.hatch_color} label="Hatch" on_change={(value) => update_value("hatch", value)} on_color_change={(value) => update_value("hatch_color", value)} />
            <__ToggleRow checked={settings.world_distance} label="Distance" on_change={(value) => update_value("world_distance", value)} />
            <__ToggleRow checked={settings.generator_progress} label="Generator Progress" on_change={(value) => update_value("generator_progress", value)} />
          </__Card>
        </__SettingsGroup>
        <__SettingsGroup label="ESP Settings">
          <__Card>
            <__SliderRow label="Box Thickness" max={5} min={0.5} on_change={(value) => update_value("box_thickness", value)} step={0.5} suffix=" px" value={settings.box_thickness} />
            <__SliderRow label="Skeleton Thickness" max={5} min={0.5} on_change={(value) => update_value("skeleton_thickness", value)} step={0.5} suffix=" px" value={settings.skeleton_thickness} />
            <__SliderRow label="Tracer Thickness" max={5} min={0.5} on_change={(value) => update_value("tracer_thickness", value)} step={0.5} suffix=" px" value={settings.tracer_thickness} />
            <__SliderRow label="Text Size" max={24} min={10} on_change={(value) => update_value("text_size", value)} suffix=" px" value={settings.text_size} />
            <__ToggleRow checked={settings.text_outline} label="Text Outline" on_change={(value) => update_value("text_outline", value)} />
            <__SliderRow label="ESP Opacity" max={100} min={10} on_change={(value) => update_value("esp_opacity", value)} suffix="%" value={settings.esp_opacity} />
            <__ToggleRow checked={settings.fade_by_distance} label="Fade by Distance" on_change={(value) => update_value("fade_by_distance", value)} />
          </__Card>
        </__SettingsGroup>
      </div>

    );

  }

  if (page === "vd_world") {

    return (

      <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="world">
        <__SettingsGroup label="Generator"><__Card>
          <__ToggleRow checked={settings.auto_generator} label="Auto Generator" on_change={(value) => update_value("auto_generator", value)} />
          <__ToggleRow checked={settings.auto_skill_check} label="Auto Skill Check" on_change={(value) => update_value("auto_skill_check", value)} />
          <__SliderRow label="Skill Check Delay" max={500} min={0} on_change={(value) => update_value("skill_check_delay", value)} step={5} suffix=" ms" value={settings.skill_check_delay} />
          <__ToggleRow checked={settings.perfect_skill_check} label="Perfect Skill Check" on_change={(value) => update_value("perfect_skill_check", value)} />
          <__SliderRow label="Generator Range" max={50} min={1} on_change={(value) => update_value("generator_range", value)} suffix=" studs" value={settings.generator_range} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Healing"><__Card>
          <__ToggleRow checked={settings.auto_self_heal} label="Auto Self Heal" on_change={(value) => update_value("auto_self_heal", value)} />
          <__ToggleRow checked={settings.auto_heal_teammates} label="Auto Heal Teammates" on_change={(value) => update_value("auto_heal_teammates", value)} />
          <__SliderRow label="Heal Range" max={50} min={1} on_change={(value) => update_value("heal_range", value)} suffix=" studs" value={settings.heal_range} />
          <__ToggleRow checked={settings.auto_heal_skill_check} label="Auto Heal Skill Check" on_change={(value) => update_value("auto_heal_skill_check", value)} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Rescue"><__Card>
          <__ToggleRow checked={settings.auto_unhook} label="Auto Unhook" on_change={(value) => update_value("auto_unhook", value)} />
          <__ToggleRow checked={settings.auto_self_unhook} label="Auto Self Unhook" on_change={(value) => update_value("auto_self_unhook", value)} />
          <__SliderRow label="Unhook Range" max={50} min={1} on_change={(value) => update_value("unhook_range", value)} suffix=" studs" value={settings.unhook_range} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Pallets"><__Card>
          <__ToggleRow checked={settings.auto_pallet} label="Auto Pallet" on_change={(value) => update_value("auto_pallet", value)} />
          <__SliderRow label="Pallet Range" max={50} min={1} on_change={(value) => update_value("pallet_range", value)} suffix=" studs" value={settings.pallet_range} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Windows"><__Card>
          <__ToggleRow checked={settings.auto_vault} label="Auto Vault" on_change={(value) => update_value("auto_vault", value)} />
          <__SliderRow label="Vault Range" max={50} min={1} on_change={(value) => update_value("vault_range", value)} suffix=" studs" value={settings.vault_range} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Exit"><__Card>
          <__ToggleRow checked={settings.auto_open_exit_gate} label="Auto Open Exit Gate" on_change={(value) => update_value("auto_open_exit_gate", value)} />
          <__SliderRow label="Exit Gate Range" max={50} min={1} on_change={(value) => update_value("exit_gate_range", value)} suffix=" studs" value={settings.exit_gate_range} />
        </__Card></__SettingsGroup>
      </div>

    );

  }

  if (page === "vd_player") {

    return (

      <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="player">
        <__SettingsGroup label="Movement"><__Card>
          <__ToggleRow checked={settings.walk_speed} label="Walk Speed" on_change={(value) => update_value("walk_speed", value)} />
          <__SliderRow label="Speed" max={150} min={16} on_change={(value) => update_value("speed", value)} suffix=" studs/s" value={settings.speed} />
          <__ToggleRow checked={settings.jump_power} label="Jump Power" on_change={(value) => update_value("jump_power", value)} />
          <__SliderRow label="Jump Height" max={200} min={25} on_change={(value) => update_value("jump_height", value)} suffix=" studs" value={settings.jump_height} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Movement Assist"><__Card>
          <__ToggleRow checked={settings.no_slow} label="No Slow" on_change={(value) => update_value("no_slow", value)} />
          <__ToggleRow checked={settings.no_stun} label="No Stun" on_change={(value) => update_value("no_stun", value)} />
          <__ToggleRow checked={settings.no_fall_damage} label="No Fall Damage" on_change={(value) => update_value("no_fall_damage", value)} />
          <__ToggleRow checked={settings.auto_sprint} label="Auto Sprint" on_change={(value) => update_value("auto_sprint", value)} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Hooked"><__Card>
          <__ToggleRow checked={settings.auto_wiggle} label="Auto Wiggle" on_change={(value) => update_value("auto_wiggle", value)} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Camera"><__Card>
          <__SliderRow label="FOV" max={120} min={50} on_change={(value) => update_value("fov", value)} suffix="°" value={settings.fov} />
          <__ToggleRow checked={settings.no_camera_shake} label="No Camera Shake" on_change={(value) => update_value("no_camera_shake", value)} />
          <__ToggleRow checked={settings.third_person} label="Third Person" on_change={(value) => update_value("third_person", value)} />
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
          <__ToggleRow checked={settings.killer_nearby} label="Killer Nearby" on_change={(value) => update_value("killer_nearby", value)} />
          <__ToggleRow checked={settings.generator_completed} label="Generator Completed" on_change={(value) => update_value("generator_completed", value)} />
          <__ToggleRow checked={settings.exit_gates_powered} label="Exit Gates Powered" on_change={(value) => update_value("exit_gates_powered", value)} />
          <__ToggleRow checked={settings.survivor_downed} label="Survivor Downed" on_change={(value) => update_value("survivor_downed", value)} />
        </__Card></__SettingsGroup>
        <__SettingsGroup label="Performance"><__Card>
          <__SliderRow label="ESP Update Rate" max={360} min={30} on_change={(value) => update_value("esp_update_rate", value)} step={10} suffix=" Hz" value={settings.esp_update_rate} />
          <__SliderRow label="Entity Update Rate" max={240} min={10} on_change={(value) => update_value("entity_update_rate", value)} step={10} suffix=" Hz" value={settings.entity_update_rate} />
          <__SliderRow label="Distance Culling" max={5000} min={100} on_change={(value) => update_value("distance_culling", value)} step={100} suffix=" studs" value={settings.distance_culling} />
        </__Card></__SettingsGroup>
      </div>

    );

  }

  return (

    <div className="flex w-full flex-col gap-6" data-layout="grouped-rows" data-vd-page="settings">
      <__SettingsGroup label="Menu"><__Card>
        <__Row label="Menu Key"><__Keybind label="Violence District Menu Key" on_change={(value) => update_value("menu_key", value)} value={settings.menu_key} /></__Row>
        <__SliderRow label="UI Scale" max={150} min={75} on_change={(value) => update_value("ui_scale", value)} step={5} suffix="%" value={settings.ui_scale} />
        <__SliderRow label="Menu Opacity" max={100} min={20} on_change={(value) => update_value("menu_opacity", value)} suffix="%" value={settings.menu_opacity} />
        <__ColorRow label="Accent Color" on_change={(value) => update_value("accent_color", value)} value={settings.accent_color} />
      </__Card></__SettingsGroup>
      <__SettingsGroup label="Config"><__Card>
        <__SelectRow label="Config" on_change={(value) => update_value("config", value)} options={["Default"]} value={settings.config} />
        <__Row label="Save Config"><__Button disabled label="Save Config" /></__Row>
        <__Row label="Load Config"><__Button disabled label="Load Config" /></__Row>
        <__Row label="Delete Config"><__Button disabled label="Delete Config" tone="danger" /></__Row>
        <__Row label="Reset Config"><__Button label="Reset Config" on_click={() => set_settings(__defaults)} /></__Row>
      </__Card></__SettingsGroup>
      <__SettingsGroup label="Application"><__Card>
        <__ToggleRow checked={settings.auto_attach} label="Auto Attach" on_change={(value) => update_value("auto_attach", value)} />
        <__ToggleRow checked={settings.auto_reattach} label="Auto Reattach" on_change={(value) => update_value("auto_reattach", value)} />
        <__ToggleRow checked={settings.start_minimized} label="Start Minimized" on_change={(value) => update_value("start_minimized", value)} />
        <__ToggleRow checked={settings.always_on_top} label="Always On Top" on_change={(value) => update_value("always_on_top", value)} />
        <__Row label="Unload"><__Button disabled label="Unload" tone="danger" /></__Row>
      </__Card></__SettingsGroup>
    </div>

  );

}
