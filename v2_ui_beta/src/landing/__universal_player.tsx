import { use_settings } from "../lib/__use_settings";
import { select_security } from "../lib/__privacy";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect, useMemo, useRef, useState } from "react";

import {
  __SettingsButton as __Button,
  __SettingsCollapsibleControls as __BindingControls,
  __SettingsColorPicker as __ColorPicker,
  __SettingsKeybind as __Keybind,
  __SettingsNotice as __Notice,
  __SettingsNotify as __Notify,
  __SettingsSelect as __Select,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __Row,
} from "../components/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../lib/__bridge";
import type { player_mods_state, settings_patch, settings_snapshot, settings_store } from "../lib/__settings_state";
import {
  __universal_defaults,
  type bound_feature_settings,
  type feature_mode,
  type universal_backtrack_settings,
  type universal_click_tp_settings,
  type universal_desync_settings,
  type universal_hitbox_settings,
  type universal_player_mods_settings,
  type universal_state,
  type universal_target_hovering_settings,
  type universal_timer_settings,
} from "../lib/__universal";
import { __UniversalCustomTeams, type universal_custom_team } from "./__universal_custom_teams";

export type universal_player_page =
  | "universal_movement"
  | "universal_character"
  | "universal_player_list";

type movement_mod_key = "anti_fling" | "backtrack" | "desync" | "fly" | "float" | "infinite_jump" | "jump_power" | "noclip" | "target_hovering" | "timer" | "walkspeed";
type valued_movement_mod_key = "fly" | "float" | "jump_power" | "walkspeed";
type player_sort = "Distance" | "Health" | "Name" | "Team";
type player_filter = "All" | "Enemy" | "Friends" | "Team";
type player_action = "fling" | "spectate" | "teleport" | "track";

type player_action_state = {

  fling?: string | null;
  fling_error?: string | null;
  fling_sequence?: number;
  fling_status?: "" | "cancelled" | "cleanup_pending" | "failed" | "running" | "succeeded";
  spectate: string | null;
  track: string | null;

};

type server_player_state = {

  avatar_url: string | null;
  distance?: number | null;
  display_name: string;
  friend?: boolean;
  health?: number | null;
  life_state?: string;
  max_health?: number | null;
  name: string;
  player_generation?: string;
  team_name?: string | null;
  teammate?: boolean;
  user_id: number | null;

};

type character_state = {

  health: number | null;
  humanoid: boolean;
  max_health: number | null;
  rig: string | null;
  root_part: boolean;
  state: string;

};

type player_roster_state = {

  error: string | null;
  generation: number;
  players: readonly server_player_state[];
  status: "empty" | "error" | "loading" | "ready" | "stale" | "unavailable";
  updated_at_ms: number | null;

};

type player_home_state = {

  auth_active?: boolean;
  character?: character_state;
  custom_teams?: universal_custom_team[];
  player_actions?: player_action_state;
  player_roster?: player_roster_state;
  target_generation?: string | null;

};

const __mode_labels: Record<feature_mode, string> = {

  hold: "Hold",
  toggle: "Toggle",

};

const __sort_options: readonly player_sort[] = [

  "Name",
  "Distance",
  "Health",
  "Team",

];

const __filter_options: readonly player_filter[] = [

  "All",
  "Enemy",
  "Team",
  "Friends",

];

const __hitbox_parts: Record<universal_hitbox_settings["part"], string> = {

  all: "All Parts",
  head: "Head",
  humanoid_root_part: "Root Part",

};

const __empty_actions: player_action_state = {

  fling: null,
  fling_error: null,
  fling_sequence: 0,
  fling_status: "",
  spectate: null,
  track: null,

};

const __loading_roster: player_roster_state = {

  error: null,
  generation: 0,
  players: [],
  status: "loading",
  updated_at_ms: null,

};

function same_panel(left: settings_snapshot, right: settings_snapshot) {

  return Boolean(left.state) === Boolean(right.state)
    && left.state?.state_epoch === right.state?.state_epoch
    && left.error === right.error
    && left.loading === right.loading
    && left.state?.connection === right.state?.connection
    && left.state?.selected_game === right.state?.selected_game
    && left.state?.profile_status === right.state?.profile_status
    && left.state?.profile_error === right.state?.profile_error
    && left.state?.target_generation === right.state?.target_generation
    && left.state?.settings.universal.player_mods === right.state?.settings.universal.player_mods
    && left.state?.player_mods_state === right.state?.player_mods_state;

}

function option_value(label: string) {

  return (Object.entries(__mode_labels).find(([, value]) => value === label)?.[0] ?? "hold") as feature_mode;

}

function applied_status(enabled: boolean, applied: boolean, state: player_mods_state | undefined) {

  if (state?.last_error) return state.last_error;
  if (enabled) return applied ? "Applied and verified" : "Waiting for Roblox focus and a verified write";
  if (applied) return "Waiting for a verified restore";

  return "Restored";

}

function get_player_key(player: server_player_state) {

  return player.user_id === null ? player.name : String(player.user_id);

}

function roster_message(roster: player_roster_state, load_error: string) {

  if (load_error) return load_error;

  switch (roster.status) {

    case "loading": return "Loading the verified player roster.";
    case "unavailable": return roster.error || "Player list unavailable.";
    case "error": return roster.error || "Player list failed.";
    case "stale": return roster.error || "The last player roster is stale.";
    default: return "No players match the current search.";

  }

}

function __Value({ children, muted = false }: { children: string; muted?: boolean }) {

  return <span className={`max-w-80 text-right text-[13px] ${muted ? "text-settings-text-tertiary" : "text-settings-text-secondary"}`}>{children}</span>;

}

function __BindingRows({ binding, description, feature, on_change, on_keybind }: {

  binding: bound_feature_settings;
  description: string;
  feature: string;
  on_change: (patch: Partial<bound_feature_settings>) => void;
  on_keybind: (keybind: number) => void;

}) {

  return (

    <__Row description={description} label={feature}>
      <__BindingControls checked={binding.enabled} label={feature} on_change={(enabled) => on_change({ enabled })}>
        <__Notify checked={binding.notify} label={`${feature} notifications`} on_change={(notify) => on_change({ notify })} />
        <__Select label={`${feature} activation`} on_change={(value) => on_change({ mode: option_value(value) })} options={Object.values(__mode_labels)} value={__mode_labels[binding.mode]} />
        <__Keybind label={`${feature} keybind`} on_change={on_keybind} value={binding.keybind} />
      </__BindingControls>
    </__Row>

  );

}

function __ClickTpRow({ description, on_change, on_keybind, settings }: {

  description: string;
  on_change: (patch: Partial<universal_click_tp_settings>) => void;
  on_keybind: (keybind: number) => void;
  settings: universal_click_tp_settings;

}) {

  return (

    <__Row description={description} label="Click TP" tooltip="Press the assigned key to teleport to the first world surface under the current cursor or captured crosshair.">
      <__BindingControls checked={settings.enabled} label="Click TP" on_change={(enabled) => on_change({ enabled })}>
        <__Notify checked={settings.notify} label="Click TP notifications" on_change={(notify) => on_change({ notify })} />
        <__Keybind label="Click TP keybind" on_change={on_keybind} value={settings.keybind} />
      </__BindingControls>
    </__Row>

  );

}

function __MovementPage({ available, feature_runtime, on_binding, on_click_tp, on_click_tp_keybind, on_keybind, on_restore, on_value, runtime, settings }: {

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

  const __mode              = get_runtime_mode();
  const __click_tp          = settings.click_tp ?? __universal_defaults.player_mods.click_tp;
  const __restore_available = settings.walkspeed.binding.enabled
    || settings.jump_power.binding.enabled
    || settings.infinite_jump.enabled
    || __click_tp.enabled;

  return (

    <fieldset aria-label="Universal movement controls" className="contents" disabled={!available}>
      <__SettingsGroup label="Movement">
        <__Card>
          <__BindingRows binding={settings.walkspeed.binding} description={__mode === "template" ? "" : applied_status(settings.walkspeed.binding.enabled, runtime?.walkspeed_applied ?? false, runtime)} feature="Speed" on_change={(binding) => on_binding("walkspeed", binding)} on_keybind={(keybind) => on_keybind("walkspeed", keybind)} />
          <__Row label="Speed Amount"><__Slider label="Speed value" max={500} min={0} on_change={(value) => on_value("walkspeed", value)} step={1} suffix=" studs/s" value={settings.walkspeed.value} /></__Row>
          <__BindingRows binding={settings.jump_power.binding} description={__mode === "template" ? "" : applied_status(settings.jump_power.binding.enabled, runtime?.jump_power_applied ?? false, runtime)} feature="Jump Power" on_change={(binding) => on_binding("jump_power", binding)} on_keybind={(keybind) => on_keybind("jump_power", keybind)} />
          <__Row label="Jump Amount"><__Slider label="Jump Power value" max={500} min={0} on_change={(value) => on_value("jump_power", value)} step={1} suffix="" value={settings.jump_power.value} /></__Row>
          <__BindingRows binding={settings.infinite_jump} description={__mode === "template" ? "" : runtime?.last_error || (!settings.infinite_jump.enabled ? "Off" : runtime?.infinite_jump_pulsed ? "Jump pulse observed" : runtime?.infinite_jump_ready ? "Ready for the next jump press" : "Waiting for the active character")} feature="Infinite Jump" on_change={(binding) => on_binding("infinite_jump", binding)} on_keybind={(keybind) => on_keybind("infinite_jump", keybind)} />
          <__ClickTpRow description={__mode === "template" ? "" : feature_runtime?.click_tp?.error || (__click_tp.enabled ? __click_tp.keybind === 0 ? "Assign a key to arm cursor teleport." : feature_runtime?.click_tp?.status === "applied" ? "Last teleport applied and verified." : "Armed for the next verified key press." : "Off")} on_change={on_click_tp} on_keybind={on_click_tp_keybind} settings={__click_tp} />
          <__Row label="Click TP Range"><__Slider label="Click TP maximum distance" max={10000} min={25} on_change={(max_distance) => on_click_tp({ max_distance })} step={25} suffix=" studs" value={__click_tp.max_distance} /></__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Recovery">
        <__Card>
          <__Row tooltip="Disable Speed, Jump Power, Infinite Jump, and Click TP together." label="Restore Movement"><__Button disabled={!__restore_available} label="Restore Movement" on_click={on_restore} /></__Row>
        </__Card>
      </__SettingsGroup>
    </fieldset>

  );

}

function __CharacterPage({ available, feature_runtime, on_backtrack, on_binding, on_desync, on_hitbox, on_keybind, on_restore, on_target_hovering, on_timer, on_value, runtime, settings }: {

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

  const __mode              = get_runtime_mode();
  const __backtrack         = settings.backtrack ?? __universal_defaults.player_mods.backtrack;
  const __desync            = settings.desync ?? __universal_defaults.player_mods.desync;
  const __float             = settings.float ?? __universal_defaults.player_mods.float;
  const __hitbox            = settings.hitbox_extender ?? __universal_defaults.player_mods.hitbox_extender;
  const __target_hovering   = settings.target_hovering ?? __universal_defaults.player_mods.target_hovering;
  const __timer             = settings.timer ?? __universal_defaults.player_mods.timer;
  const __restore_available = settings.fly.binding.enabled
    || __float.binding.enabled
    || settings.noclip.enabled
    || settings.anti_fling.enabled
    || __backtrack.binding.enabled
    || __desync.binding.enabled
    || __target_hovering.binding.enabled
    || __timer.binding.enabled
    || __hitbox.enabled;

  return (

    <fieldset aria-label="Universal character controls" className="contents" disabled={!available}>
      <__SettingsGroup label="Character">
        <__Card>
          <__BindingRows binding={settings.fly.binding} description={__mode === "template" ? "" : applied_status(settings.fly.binding.enabled, runtime?.fly_applied ?? false, runtime)} feature="Fly" on_change={(binding) => on_binding("fly", binding)} on_keybind={(keybind) => on_keybind("fly", keybind)} />
          <__Row label="Fly Speed"><__Slider label="Fly speed" max={500} min={1} on_change={(value) => on_value("fly", value)} step={1} suffix=" studs/s" value={settings.fly.value} /></__Row>
          <fieldset className="contents" disabled={__mode !== "template" && runtime?.float_applied === undefined}>
            <__BindingRows binding={__float.binding} description={__mode === "template" ? "" : settings.fly.binding.enabled ? "Paused while Fly is active" : runtime?.float_applied === undefined ? "Unavailable in the connected runtime" : applied_status(__float.binding.enabled, runtime.float_applied, runtime)} feature="Float" on_change={(binding) => on_binding("float", binding)} on_keybind={(keybind) => on_keybind("float", keybind)} />
            <__Row label="Float Height" tooltip="Hold this many studs above the height where Float starts. Horizontal movement stays under game control."><__Slider label="Float height" max={100} min={-100} on_change={(value) => on_value("float", value)} step={0.5} suffix=" studs" value={__float.value} /></__Row>
          </fieldset>
          <__BindingRows binding={settings.noclip} description={__mode === "template" ? "" : applied_status(settings.noclip.enabled, runtime?.noclip_applied ?? false, runtime)} feature="Noclip" on_change={(binding) => on_binding("noclip", binding)} on_keybind={(keybind) => on_keybind("noclip", keybind)} />
          <__BindingRows binding={settings.anti_fling} description={__mode === "template" ? "" : runtime?.last_error || (!settings.anti_fling.enabled ? "Off" : runtime?.anti_fling_applied ? "Excess velocity cleared" : runtime?.anti_fling_ready ? "Monitoring character velocity" : "Waiting for the active character")} feature="Anti-Fling" on_change={(binding) => on_binding("anti_fling", binding)} on_keybind={(keybind) => on_keybind("anti_fling", keybind)} />
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Hitbox Extender">
        <__Card>
          <__Row description={__mode === "template" ? "" : feature_runtime?.hitbox_extender?.error || (!__hitbox.enabled ? "Off" : feature_runtime?.hitbox_extender?.status === "applied" ? `${feature_runtime.hitbox_extender.applied_parts} parts verified across ${feature_runtime.hitbox_extender.eligible_players} players` : "Waiting for eligible player parts")} label="Hitbox Extender"><__Toggle checked={__hitbox.enabled} label="Hitbox Extender enabled" on_change={(enabled) => on_hitbox({ enabled })} /></__Row>
          <__Row label="Visualize"><div className="flex items-center gap-2"><__Toggle checked={__hitbox.visualize} disabled={!__hitbox.enabled} label="Visualize extended hitboxes" on_change={(visualize) => on_hitbox({ visualize })} /><__ColorPicker disabled={!__hitbox.enabled || !__hitbox.visualize} label="Hitbox visualization color" on_change={(color) => on_hitbox({ color })} swatch_only value={__hitbox.color} /></div></__Row>
          <__Row label="Team Check"><__Toggle checked={__hitbox.team_check} disabled={!__hitbox.enabled} label="Hitbox team check" on_change={(team_check) => on_hitbox({ team_check })} /></__Row>
          <__Row label="Health Check"><__Toggle checked={__hitbox.health_check} disabled={!__hitbox.enabled} label="Hitbox health check" on_change={(health_check) => on_hitbox({ health_check })} /></__Row>
          <__Row label="Hitbox Part"><__Select disabled={!__hitbox.enabled} label="Hitbox part" on_change={(value) => on_hitbox({ part: (Object.entries(__hitbox_parts).find(([, label]) => label === value)?.[0] ?? "all") as universal_hitbox_settings["part"] })} options={Object.values(__hitbox_parts)} value={__hitbox_parts[__hitbox.part]} /></__Row>
          <__Row label="Hitbox Size"><__Slider disabled={!__hitbox.enabled} label="Hitbox size" max={50} min={1} on_change={(size) => on_hitbox({ size })} step={0.5} suffix=" studs" value={__hitbox.size} /></__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Exploit">
        <__Card>
          <__BindingRows binding={__backtrack.binding} description={__mode === "template" ? "" : !__backtrack.binding.enabled ? "Off" : feature_runtime?.backtrack?.status === "active" ? `${feature_runtime.backtrack.historical_players} historical players at ${feature_runtime.backtrack.selected_age_ms ?? __backtrack.interval_ms} ms` : feature_runtime?.backtrack?.status === "ready" ? "History ready for activation" : "Collecting verified player poses"} feature="Backtrack" on_change={(binding) => on_binding("backtrack", binding)} on_keybind={(keybind) => on_keybind("backtrack", keybind)} />
          <__Row label="Visualize"><div className="flex items-center gap-2"><__Toggle checked={__backtrack.visualize} disabled={!__backtrack.binding.enabled} label="Visualize backtrack pose" on_change={(visualize) => on_backtrack({ visualize })} /><__ColorPicker disabled={!__backtrack.binding.enabled || !__backtrack.visualize} label="Backtrack visualization color" on_change={(color) => on_backtrack({ color })} swatch_only value={__backtrack.color} /></div></__Row>
          <__Row label="Use Tick" tooltip="Latch one historical generation per interval while active instead of refreshing the selected pose every control frame."><__Toggle checked={__backtrack.use_tick} disabled={!__backtrack.binding.enabled} label="Backtrack tick latching" on_change={(use_tick) => on_backtrack({ use_tick })} /></__Row>
          <__Row label="Interval"><__Slider disabled={!__backtrack.binding.enabled} label="Backtrack history interval" max={1000} min={25} on_change={(interval_ms) => on_backtrack({ interval_ms })} step={5} suffix=" ms" value={__backtrack.interval_ms} /></__Row>
          <__BindingRows binding={__timer.binding} description={__mode === "template" ? "" : feature_runtime?.timer?.error || (!__timer.binding.enabled ? "Off" : feature_runtime?.timer?.applied ? `${feature_runtime.timer.applied_world_steps ?? __timer.multiply}x simulation step applied and verified` : "Ready for activation while Roblox is focused")} feature="Timer Manipulation" on_change={(binding) => on_binding("timer", binding)} on_keybind={(keybind) => on_keybind("timer", keybind)} />
          <__Row label="Multiply" tooltip="Set the Roblox world step override. This speeds local movement, action clocks, and cooldown progression driven by the simulation step."><__Slider disabled={!__timer.binding.enabled} label="Timer multiplication" max={8} min={1} on_change={(multiply) => on_timer({ multiply })} step={1} suffix="x" value={__timer.multiply} /></__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Target Hovering">
        <__Card>
          <__BindingRows binding={__target_hovering.binding} description={__mode === "template" ? "" : !__target_hovering.binding.enabled ? "Off" : feature_runtime?.target_hovering?.error || (feature_runtime?.target_hovering?.applied ? `Orbiting ${feature_runtime.target_hovering.target ?? "target"}` : feature_runtime?.target_hovering?.status === "no_target" ? "No eligible on-screen target" : "Ready for activation")} feature="Target Hovering" on_change={(binding) => on_binding("target_hovering", binding)} on_keybind={(keybind) => on_keybind("target_hovering", keybind)} />
          <__Row label="Display Circle"><div className="flex items-center gap-2"><__Toggle checked={__target_hovering.display_circle} disabled={!__target_hovering.binding.enabled} label="Display target hovering circle" on_change={(display_circle) => on_target_hovering({ display_circle })} /><__ColorPicker disabled={!__target_hovering.binding.enabled || !__target_hovering.display_circle} label="Target hovering circle color" on_change={(color) => on_target_hovering({ color })} swatch_only value={__target_hovering.color} /></div></__Row>
          <__Row label="Team Check"><__Toggle checked={__target_hovering.team_check} disabled={!__target_hovering.binding.enabled} label="Target hovering team check" on_change={(team_check) => on_target_hovering({ team_check })} /></__Row>
          <__Row label="Health Check"><__Toggle checked={__target_hovering.health_check} disabled={!__target_hovering.binding.enabled} label="Target hovering health check" on_change={(health_check) => on_target_hovering({ health_check })} /></__Row>
          <__Row label="Radius"><__Slider disabled={!__target_hovering.binding.enabled} label="Target hovering radius" max={100} min={2} on_change={(radius) => on_target_hovering({ radius })} step={0.5} suffix=" studs" value={__target_hovering.radius} /></__Row>
          <__Row label="Speed"><__Slider disabled={!__target_hovering.binding.enabled} label="Target hovering speed" max={720} min={1} on_change={(speed) => on_target_hovering({ speed })} step={1} suffix=" deg/s" value={__target_hovering.speed} /></__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Desync">
        <__Card>
          <__BindingRows binding={__desync.binding} description={__mode === "template" ? "" : feature_runtime?.desync?.error || (!__desync.binding.enabled ? "Off" : feature_runtime?.desync?.applied ? `Server-Sided / ${feature_runtime.desync.phase}` : "Ready for activation while Roblox is focused")} feature="Desync" on_change={(binding) => on_binding("desync", binding)} on_keybind={(keybind) => on_keybind("desync", keybind)} />
          <__Row label="Remove Walk Animation"><__Toggle checked={__desync.remove_walk_animation} disabled={!__desync.binding.enabled} label="Remove walk animation during desync" on_change={(remove_walk_animation) => on_desync({ remove_walk_animation })} /></__Row>
          <__Row label="Display Server Position"><__Toggle checked={__desync.display_server_position} disabled={!__desync.binding.enabled} label="Display desync server position" on_change={(display_server_position) => on_desync({ display_server_position })} /></__Row>
          <__Row label="Reset on Desync Off"><__Toggle checked={__desync.reset_on_desync_off} disabled={!__desync.binding.enabled} label="Reset position when desync turns off" on_change={(reset_on_desync_off) => on_desync({ reset_on_desync_off })} /></__Row>
          <__Row label="Use Tick" tooltip="Open one short verified sender window at each interval, then gate the sender again."><__Toggle checked={__desync.use_tick} disabled={!__desync.binding.enabled} label="Desync tick timing" on_change={(use_tick) => on_desync({ use_tick })} /></__Row>
          <__Row label="Desync Interval"><__Slider disabled={!__desync.binding.enabled || !__desync.use_tick} label="Desync interval" max={1000} min={25} on_change={(interval_ms) => on_desync({ interval_ms })} step={5} suffix=" ms" value={__desync.interval_ms} /></__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Recovery">
        <__Card>
          <__Row tooltip="Disable every active Character and Exploit override together." label="Restore Character"><__Button disabled={!__restore_available} label="Restore Character" on_click={on_restore} /></__Row>
        </__Card>
      </__SettingsGroup>
    </fieldset>

  );

}

function __PlayerEntry({ player, selected, select }: { player: server_player_state; selected: boolean; select: () => void }) {

  const __initial = player.display_name.trim().charAt(0).toUpperCase() || "?";
  const __health  = player.health === null || player.health === undefined ? "Waiting" : `${Math.round(player.health)}`;
  const __distance = player.distance === null || player.distance === undefined ? "Waiting" : `${Math.round(player.distance)} st`;
  const __team = player.friend ? "Friend" : player.team_name?.trim() || (player.teammate ? "Team" : "Enemy");

  return (

    <button
      aria-label={`Select ${player.display_name}`}
      aria-pressed={selected}
      className={`grid min-h-[66px] w-full cursor-pointer grid-cols-[38px_minmax(0,1fr)_auto] items-center gap-2.5 border-0 border-b border-settings-separator py-2.5 pr-2.5 text-left outline-none last:border-b-0 focus-visible:ring-2 focus-visible:ring-[#478af7] ${selected ? "bg-settings-primary-hover text-settings-text-primary" : "bg-transparent text-settings-text-primary"}`}
      onClick={select}
      type="button"
    >
      <span className="grid size-[38px] shrink-0 place-items-center overflow-hidden rounded-full border border-settings-border bg-settings-tertiary text-[15px] font-medium text-settings-text-primary">
        {player.avatar_url ? <img alt="" className="size-full object-cover" src={player.avatar_url} /> : __initial}
      </span>
      <span className="min-w-0">
        <span className="block truncate text-[14px] leading-5 font-medium">{player.display_name}</span>
        <span className="block truncate text-[12px] leading-4 text-settings-text-secondary">@{player.name}</span>
      </span>
      <span className="grid grid-cols-3 gap-1 text-right text-[10px] leading-4 text-settings-text-secondary">
        <span>Health<br />{__health}</span>
        <span>Distance<br />{__distance}</span>
        <span>Team<br />{__team}</span>
      </span>
    </button>

  );

}

function __PlayerListPage({ action_failed, action_message, busy, copy, filter, home, load_error, on_filter, on_search, on_sort, on_teams_change, roster, run_action, search, selected, select, sort, target_generation }: {

  action_failed: boolean;
  action_message: string;
  busy: boolean;
  copy: (value: string, label: string) => void;
  filter: player_filter;
  home: player_home_state | null;
  load_error: string;
  on_filter: (filter: player_filter) => void;
  on_search: (search: string) => void;
  on_sort: (sort: player_sort) => void;
  on_teams_change: (teams: universal_custom_team[]) => void;
  roster: player_roster_state;
  run_action: (player: server_player_state, action: player_action) => void;
  search: string;
  selected: server_player_state | null;
  select: (key: string) => void;
  sort: player_sort;
  target_generation: string | null;

}) {

  const __players = useMemo(() => {

    const __query = search.trim().toLocaleLowerCase();

    return [...roster.players]
      .filter((player) => !__query || player.name.toLocaleLowerCase().includes(__query) || player.display_name.toLocaleLowerCase().includes(__query))
      .filter((player) => filter === "All"
        || (filter === "Enemy" && !player.teammate)
        || (filter === "Team" && Boolean(player.teammate))
        || (filter === "Friends" && Boolean(player.friend)))
      .sort((left, right) => {

        if (sort === "Distance") return (left.distance ?? Number.POSITIVE_INFINITY) - (right.distance ?? Number.POSITIVE_INFINITY);
        if (sort === "Health") return (left.health ?? Number.POSITIVE_INFINITY) - (right.health ?? Number.POSITIVE_INFINITY);
        if (sort === "Team") return (left.team_name ?? (left.teammate ? "Team" : "Enemy")).localeCompare(right.team_name ?? (right.teammate ? "Team" : "Enemy"));
        return left.display_name.localeCompare(right.display_name) || left.name.localeCompare(right.name);

      });

  }, [filter, roster.players, search, sort]);
  const __actions            = home?.player_actions ?? __empty_actions;
  const __selected_key       = selected ? get_player_key(selected) : null;
  const __spectating         = __selected_key !== null && __actions.spectate === __selected_key;
  const __tracking           = __selected_key !== null && __actions.track === __selected_key;
  const __action_ready       = !load_error && roster.status === "ready" && Boolean(home?.auth_active && home.target_generation && home.target_generation === target_generation && selected?.player_generation) && !busy;
  const __fling_busy         = __actions.fling_status === "running" || __actions.fling_status === "cleanup_pending";

  return (

    <>
      <__SettingsGroup label="Browse">
        <__Card>
          <__Row label="Search">
            <input
              aria-label="Search players"
              className="h-8 w-[218px] rounded-lg border border-settings-border bg-settings-primary px-2.5 text-[13px] text-settings-text-primary outline-none placeholder:text-settings-text-secondary focus-visible:ring-2 focus-visible:ring-[#478af7]"
              onChange={(event) => on_search(event.target.value)}
              placeholder="Name or display name"
              type="search"
              value={search}
            />
          </__Row>
          <__Row label="Sort">
            <__Select
              label="Player sort"
              on_change={(value) => on_sort(value as player_sort)}
              options={__sort_options}
              value={sort}
            />
          </__Row>
          <__Row label="Filter">
            <__Select
              label="Player filter"
              on_change={(value) => on_filter(value as player_filter)}
              options={__filter_options}
              value={filter}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label={`Players (${__players.length})`}>
        <__Card>
          {__players.length > 0 && (load_error || roster.status === "stale") ? <div className="border-b border-settings-separator py-2 pr-3 text-[12px] leading-4 text-v2-warning" role="status">{roster_message(roster, load_error)}</div> : null}
          {__players.length > 0 ? __players.map((player) => {

            const __key = get_player_key(player);

            return <__PlayerEntry key={`${player.player_generation ?? "unknown"}:${__key}`} player={player} selected={__selected_key === __key} select={() => select(__key)} />;

          }) : <div className="grid min-h-[88px] place-items-center pr-3 text-center text-[13px] text-settings-text-secondary" role="status">{roster_message(roster, load_error)}</div>}
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Selected Player">
        <__Card>
          <__Row label="Display Name"><__Value muted={!selected}>{selected?.display_name ?? "Select a player"}</__Value></__Row>
          <__Row label="Username"><__Value muted={!selected}>{selected ? `@${selected.name}` : "Select a player"}</__Value></__Row>
          <__Row label="User ID"><__Value muted={!selected?.user_id}>{selected?.user_id === null || selected?.user_id === undefined ? "Not reported" : String(selected.user_id)}</__Value></__Row>
          <__Row label="Health"><__Value muted={selected?.health === null || selected?.health === undefined}>{selected?.health === null || selected?.health === undefined ? "Waiting" : `${selected.health.toFixed(1)} / ${selected.max_health?.toFixed(1) ?? "?"}`}</__Value></__Row>
          <__Row label="Distance"><__Value muted={selected?.distance === null || selected?.distance === undefined}>{selected?.distance === null || selected?.distance === undefined ? "Waiting" : `${selected.distance.toFixed(1)} studs`}</__Value></__Row>
          <__Row label="Team"><__Value muted={!selected}>{selected ? selected.friend ? "Friend" : selected.team_name?.trim() || (selected.teammate ? "Team" : "Enemy") : "Select a player"}</__Value></__Row>
          <__Row label="State"><__Value muted={!selected}>{selected?.life_state ? selected.life_state.charAt(0).toUpperCase() + selected.life_state.slice(1) : "Select a player"}</__Value></__Row>
        </__Card>
        <__Card>
          <__Row description={__action_ready ? "Use the selected player." : "Select an available player first."} label="Spectate">
            <__Toggle checked={__spectating} disabled={!__action_ready} label="Spectate selected player" on_change={() => selected && run_action(selected, "spectate")} />
          </__Row>
          <__Row description={__action_ready ? "Use the selected player." : "Select an available player first."} label="Highlight">
            <__Toggle checked={__tracking} disabled={!__action_ready} label="Highlight selected player" on_change={() => selected && run_action(selected, "track")} />
          </__Row>
          <__Row description={__action_ready ? "Move your current character to the selected player." : "Select an available player first."} label="Teleport">
            <__Button disabled={!__action_ready} label="Teleport to player" on_click={() => selected && run_action(selected, "teleport")} />
          </__Row>
          <__Row description={__fling_busy ? "The active fling is restoring your exact local position and velocities before another run." : __action_ready ? "Use your locally owned root for a bounded per-frame contact fling, then restore its exact prior state." : "Select an available player first."} label="Fling">
            <__Button disabled={!__action_ready || __fling_busy} label="Fling player" on_click={() => selected && run_action(selected, "fling")} tone="danger" />
          </__Row>
        </__Card>
        <__Card>
          <__Row description={selected ? "Copies the exact roster username." : "Select a player first."} label="Copy Username"><__Button disabled={!selected} label="Copy Username" on_click={() => selected && copy(selected.name, "Username")} /></__Row>
          <__Row description={selected?.user_id === null || selected?.user_id === undefined ? "Select a roster entry with a Roblox user ID." : "Copies the exact roster user ID."} label="Copy User ID"><__Button disabled={selected?.user_id === null || selected?.user_id === undefined} label="Copy User ID" on_click={() => selected?.user_id !== null && selected?.user_id !== undefined && copy(String(selected.user_id), "User ID")} /></__Row>
        </__Card>
        {action_message ? <p className={`m-0 px-3 text-[13px] leading-[18px] ${action_failed ? "text-v2-danger" : "text-settings-text-secondary"}`} role={action_failed ? "alert" : "status"}>{action_message}</p> : null}
      </__SettingsGroup>
      <__UniversalCustomTeams actions_ready={__action_ready} on_change={on_teams_change} selected={selected} target_generation={target_generation} teams={home?.custom_teams ?? []} />
    </>

  );

}

/**begin universal player */
export function __UniversalPlayer({ on_hotkey_change, page = "universal_movement", store }: {

  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  page?: universal_player_page;
  store?: settings_store | undefined;

}) {

  const __mode                                = get_runtime_mode();
  const __snapshot                            = use_settings(store, (snapshot) => snapshot, same_panel);
  const __state                               = __snapshot.state;
  const __security                            = use_settings(store, select_security);
  const __hide_identity                       = Boolean(__security?.streamer_mode || __security?.hide_player_identity);
  const settings                              = __state?.settings.universal.player_mods ?? __universal_defaults.player_mods;
  const runtime                               = __state?.player_mods_state;
  const [notice_hidden, set_notice_hidden]     = useState(false);
  const [home, set_home]                       = useState<player_home_state | null>(null);
  const [load_error, set_load_error]           = useState("");
  const [action_message, set_action_message]   = useState("");
  const [action_failed, set_action_failed]     = useState(false);
  const [action_busy, set_action_busy]         = useState(false);
  const [search, set_search]                   = useState("");
  const [sort, set_sort]                       = useState<player_sort>("Name");
  const [filter, set_filter]                   = useState<player_filter>("All");
  const [selected_key, set_selected_key]       = useState<string | null>(null);
  const [feature_runtime, set_feature_runtime] = useState<universal_state | null>(null);
  const __control_version                      = useRef(0);
  const __action_event                         = useRef<{ actions: player_action_state; generation: string | null; version: number } | null>(null);
  const __fling_event                          = useRef("");
  const __available                           = Boolean(store && __state?.settings.universal.player_mods && !__snapshot.loading) && (
    __mode === "template" || (
      __state?.connection === "attached"
      && (__state.selected_game === "universal" || __state.selected_game === "hypershot")
      && __state.profile_status === "active"
    )
  );
  const __target_generation                   = __state?.target_generation ?? null;
  const __roster                              = home?.player_roster ?? __loading_roster;
  const __selected                            = __roster.players.find((player) => get_player_key(player) === selected_key) ?? null;

  useEffect(() => {

    set_notice_hidden(false);

  }, [__snapshot.error, __snapshot.loading, __state?.connection, __state?.profile_error, __state?.profile_status, runtime?.last_error]);

  useEffect(() => () => {

    void store?.flush_slider();

  }, [store]);

  useEffect(() => {

    set_feature_runtime(null);
    if (__mode !== "native" || (page !== "universal_movement" && page !== "universal_character")) return;
    let __active = true;
    let __unlisten: UnlistenFn | null = null;

    void listen<universal_state>("app://universal-state", ({ payload }) => {

      if (__active) set_feature_runtime(payload);

    }).then((stop) => {

      if (__active) __unlisten = stop;
      else stop();

    }).catch(() => undefined);

    return () => {

      __active = false;
      __unlisten?.();

    };

  }, [__mode, __target_generation, page]);

  useEffect(() => {

    __control_version.current += 1;
    __action_event.current = null;
    __fling_event.current = "";
    set_action_busy(false);
    if (page !== "universal_player_list") return;

    set_home(null);
    set_load_error("");
    set_action_message("");
    set_action_failed(false);
    set_selected_key(null);
    if (__mode === "template") return;

    let __active  = true;
    let __syncing = false;
    let __resync  = false;
    const __unlisten: UnlistenFn[] = [];

    function keep_listener(stop: UnlistenFn) {

      if (__active) __unlisten.push(stop);
      else stop();

    }

    async function sync_roster() {

      if (__syncing) {

        __resync = true;
        return;

      }
      __syncing = true;
      const __version = __control_version.current;

      try {

        const __next = await invoke_backend<player_home_state>("get_v2_home_state");

        if (!__active) return;
        if ((__next.target_generation ?? null) !== __target_generation) {

          set_load_error("Player list response did not match the current target generation.");
          return;

        }
        set_home((current) => {

          const __event = __action_event.current;

          if (__event && __event.generation === __next.target_generation && __event.version > __version) {

            return { ...__next, player_actions: __event.actions };

          }
          if (!current || !current.player_actions || current.target_generation !== __next.target_generation || __version === __control_version.current) return __next;

          return { ...__next, player_actions: current.player_actions };

        });
        set_load_error("");

      } catch (error) {

        if (__active) set_load_error(String(error));

      } finally {

        __syncing = false;
        if (__active && __resync) {

          __resync = false;
          void sync_roster();

        }

      }

    }

    if (__mode === "native") {

      void listen<[string | null, player_action_state]>("app://player-actions", ({ payload }) => {

        const [generation, actions] = payload;

        if (!__active || generation !== __target_generation) return;
        const __version = ++__control_version.current;

        __action_event.current = { actions, generation, version: __version };
        set_action_busy(false);
        set_home((current) => current?.target_generation === generation ? { ...current, player_actions: actions } : current);
        const __fling_key = `${actions.fling_sequence ?? 0}:${actions.fling_status ?? ""}:${actions.fling_error ?? ""}`;
        if (__fling_key !== __fling_event.current && actions.fling_status) {

          __fling_event.current = __fling_key;
          if (actions.fling_status === "running") set_action_message("Fling started with bounded local-root contact.");
          else if (actions.fling_status === "succeeded") set_action_message("Fling completed and restored the local position and velocities.");
          else if (actions.fling_status === "cancelled") set_action_message("Fling cancelled and restored the local position and velocities.");
          else set_action_message(actions.fling_error || "Fling cleanup failed.");
          set_action_failed(actions.fling_status === "failed" || actions.fling_status === "cleanup_pending");

        }

      }).then(keep_listener).catch(() => undefined);

    }
    void sync_roster();
    const __timer = window.setInterval(sync_roster, __mode === "native" ? 10_000 : 2_000);

    return () => {

      __active = false;
      window.clearInterval(__timer);
      __unlisten.forEach((stop) => stop());

    };

  }, [__mode, __target_generation, page]);

  function save_binding(key: movement_mod_key, binding: Partial<bound_feature_settings>) {

    if (!__available || !store) return;

    const player_mods = key === "noclip" || key === "infinite_jump" || key === "anti_fling" ? { [key]: binding } : { [key]: { binding } };

    void store.update({ universal: { player_mods } } as settings_patch);

  }

  function save_keybind(key: movement_mod_key, keybind: number) {

    if (on_hotkey_change) on_hotkey_change(key, keybind);
    else save_binding(key, { keybind });

  }

  function save_click_tp(patch: Partial<universal_click_tp_settings>) {

    if (!__available || !store) return;
    if (patch.max_distance === undefined) void store.update({ universal: { player_mods: { click_tp: patch } } } as settings_patch);
    else store.queue_slider({ universal: { player_mods: { click_tp: patch } } } as settings_patch);

  }

  function save_click_tp_keybind(keybind: number) {

    if (on_hotkey_change) on_hotkey_change("click_tp", keybind);
    else save_click_tp({ keybind });

  }

  function save_hitbox(patch: Partial<universal_hitbox_settings>) {

    if (!__available || !store) return;
    if (patch.size === undefined) void store.update({ universal: { player_mods: { hitbox_extender: patch } } } as settings_patch);
    else store.queue_slider({ universal: { player_mods: { hitbox_extender: patch } } } as settings_patch);

  }

  function save_backtrack(patch: Partial<universal_backtrack_settings>) {

    if (!__available || !store) return;
    if (patch.interval_ms === undefined) void store.update({ universal: { player_mods: { backtrack: patch } } } as settings_patch);
    else store.queue_slider({ universal: { player_mods: { backtrack: patch } } } as settings_patch);

  }

  function save_target_hovering(patch: Partial<universal_target_hovering_settings>) {

    if (!__available || !store) return;
    if (patch.radius === undefined && patch.speed === undefined) void store.update({ universal: { player_mods: { target_hovering: patch } } } as settings_patch);
    else store.queue_slider({ universal: { player_mods: { target_hovering: patch } } } as settings_patch);

  }

  function save_desync(patch: Partial<universal_desync_settings>) {

    if (!__available || !store) return;
    if (patch.interval_ms === undefined) void store.update({ universal: { player_mods: { desync: patch } } } as settings_patch);
    else store.queue_slider({ universal: { player_mods: { desync: patch } } } as settings_patch);

  }

  function save_timer(patch: Partial<universal_timer_settings>) {

    if (!__available || !store) return;
    if (patch.multiply === undefined) void store.update({ universal: { player_mods: { timer: patch } } } as settings_patch);
    else store.queue_slider({ universal: { player_mods: { timer: patch } } } as settings_patch);

  }

  function save_value(key: valued_movement_mod_key, value: number) {

    if (!__available || !store) return;

    store.queue_slider({ universal: { player_mods: { [key]: { value } } } } as settings_patch);

  }

  function restore_movement() {

    if (!__available || !store) return;

    void store.update({

      universal: {

        player_mods: {

          jump_power: { binding: { enabled: false } },
          infinite_jump: { enabled: false },
          click_tp: { enabled: false },
          walkspeed: { binding: { enabled: false } },

        },

      },

    });

  }

  function restore_character() {

    if (!__available || !store) return;

    void store.update({

      universal: {

        player_mods: {

          anti_fling: { enabled: false },
          backtrack: { binding: { enabled: false } },
          desync: { binding: { enabled: false } },
          fly: { binding: { enabled: false } },
          float: { binding: { enabled: false } },
          hitbox_extender: { enabled: false },
          noclip: { enabled: false },
          target_hovering: { binding: { enabled: false } },
          timer: { binding: { enabled: false } },

        },

      },

    });

  }

  async function run_player_action(player: server_player_state, action: player_action) {

    const __generation         = home?.target_generation;
    const __current_generation = store?.get_snapshot().state?.target_generation ?? null;
    const __player_generation  = player.player_generation;

    if (action_busy || __roster.status !== "ready" || !home?.auth_active || !__generation || __generation !== __current_generation || !__player_generation) {

      set_action_message("Player actions require an authenticated, ready, generation-verified player roster.");
      set_action_failed(true);
      return;

    }

    const __toggle  = action === "spectate" || action === "track";
    const __enabled = __toggle ? home.player_actions?.[action] !== get_player_key(player) : true;
    const __version = ++__control_version.current;
    set_action_busy(true);
    set_action_message("");
    set_action_failed(false);

    try {

      const __actions = await invoke_backend<player_action_state>("set_v2_player_action", {

        action,
        enabled: __enabled,
        player: {

          name: player.name,
          player_generation: __player_generation,
          target_generation: __generation,
          user_id: player.user_id,

        },

      });

      if (__version === __control_version.current) {

        set_home((current) => current?.target_generation === __generation ? { ...current, player_actions: __actions } : current);
        const __label = action === "track" ? "Highlight" : action === "spectate" ? "Spectate" : action === "teleport" ? "Teleport" : "Fling";

        set_action_message(__toggle ? `${__label} ${__enabled ? "enabled" : "disabled"}.` : action === "fling" ? `Fling started for @${player.name}.` : `${__label} requested for @${player.name}.`);

      }

    } catch (error) {

      if (__version === __control_version.current) {

        set_action_message(String(error));
        set_action_failed(true);

      }

    } finally {

      if (__version === __control_version.current) set_action_busy(false);

    }

  }

  async function copy_value(value: string, label: string) {

    try {

      const security = store?.get_snapshot().state?.settings.application?.security;

      if (security?.clipboard_protection || security?.streamer_mode || security?.hide_player_identity) throw new Error("Clipboard protection blocks copying player identities. Change Settings > Security to allow it.");
      if (!navigator.clipboard?.writeText) throw new Error("Clipboard access is unavailable.");
      await navigator.clipboard.writeText(value);
      set_action_message(`${label} copied.`);
      set_action_failed(false);

    } catch (error) {

      set_action_message(String(error));
      set_action_failed(true);

    }

  }

  const __unavailable_reason = __available
    ? null
    : !store
      ? "The shared settings owner is unavailable."
      : __snapshot.loading
        ? "Loading player modifier settings."
        : __state?.profile_status === "error"
          ? __state.profile_error ?? "Universal player modifiers stopped after a runtime error."
          : __snapshot.error
            ?? (__state?.connection !== "attached"
              ? "Attach the verified Roblox target before changing player modifiers."
              : "Run the Universal profile before changing player modifiers.");
  const __notice_description = __snapshot.error ?? runtime?.last_error ?? __unavailable_reason;
  const __notice_title       = __snapshot.error
    ? "Player modifier settings were not saved"
    : runtime?.last_error
      ? "Player modifier write failed"
      : "Player modifiers unavailable";

  return (

    <div className="flex min-w-0 flex-col gap-6" data-layout="grouped-rows">
      {(page === "universal_movement" || page === "universal_character") && !notice_hidden && __notice_description ? <__Notice description={__notice_description} on_close={() => set_notice_hidden(true)} title={__notice_title} tone="warning" /> : null}
      {page === "universal_movement" ? <__MovementPage available={__available} feature_runtime={feature_runtime} on_binding={save_binding} on_click_tp={save_click_tp} on_click_tp_keybind={save_click_tp_keybind} on_keybind={save_keybind} on_restore={restore_movement} on_value={save_value} runtime={runtime} settings={settings} /> : null}
      {page === "universal_character" ? <__CharacterPage available={__available} feature_runtime={feature_runtime} on_backtrack={save_backtrack} on_binding={save_binding} on_desync={save_desync} on_hitbox={save_hitbox} on_keybind={save_keybind} on_restore={restore_character} on_target_hovering={save_target_hovering} on_timer={save_timer} on_value={save_value} runtime={runtime} settings={settings} /> : null}
      {page === "universal_player_list" ? (

        <__PlayerListPage
          action_failed={action_failed}
          action_message={__hide_identity ? "" : action_message}
          busy={action_busy}
          copy={(value, label) => void copy_value(value, label)}
          filter={filter}
          home={__hide_identity ? null : home}
          load_error={__hide_identity ? "Player identities are hidden by your privacy settings." : __mode === "template" ? "Player list unavailable in template mode." : load_error}
          on_filter={set_filter}
          on_search={set_search}
          on_sort={set_sort}
          on_teams_change={(custom_teams) => set_home((current) => current ? { ...current, custom_teams } : current)}
          roster={__hide_identity || __mode === "template" ? { ...__loading_roster, status: "unavailable" } : __roster}
          run_action={(player, action) => void run_player_action(player, action)}
          search={search}
          selected={__hide_identity ? null : __selected}
          select={set_selected_key}
          sort={sort}
          target_generation={__target_generation}
        />

      ) : null}
    </div>

  );

}
