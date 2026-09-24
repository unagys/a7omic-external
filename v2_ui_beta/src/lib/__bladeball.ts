import { useEffect, useState } from "react";

import type { settings_snapshot, settings_store } from "./__settings_state";
import type { bound_feature_settings, feature_mode } from "./__universal";
import { shallow_equal, use_settings } from "./__use_settings";

export type bladeball_parry_type = "keyboard" | "mouse";
export type bladeball_curve_mode = "accelerated" | "backwards" | "high" | "random";
export type bladeball_anti_phantom_mode = "teleport" | "use_ability";
export type bladeball_dribble_mode = "disabled" | "shadow" | "heuristic_only" | "validated_binding";
export type bladeball_esp_layout = "combined" | "external_2";

export type bladeball_patch<value> = {

  [key in keyof value]?: value[key] extends readonly unknown[]
    ? value[key]
    : value[key] extends object
      ? bladeball_patch<value[key]>
      : value[key];

};

export type bladeball_auto_parry_settings = {

  accuracy: number;
  accelerated_y: number;
  aerodynamic_slash_detection: bound_feature_settings;
  anti_phantom: bound_feature_settings;
  anti_phantom_mode: bladeball_anti_phantom_mode;
  auto_curve_enabled: boolean;
  auto_curve_keybind: number;
  auto_curve_mode: feature_mode;
  auto_curve_notify: boolean;
  backwards_y: number;
  bounty_detection: bound_feature_settings;
  camera_sensitivity: number;
  cooldown_protection: bound_feature_settings;
  curve_angle: number;
  curve_mode: bladeball_curve_mode;
  curve_multiplier: number;
  dot_protection: boolean;
  dribble_detection: bound_feature_settings;
  dribble_mode: bladeball_dribble_mode;
  enabled: boolean;
  freeze_detection: bound_feature_settings;
  game_parry_key: number;
  hotkey_mode: boolean;
  humanizer_distance_max: number;
  humanizer_distance_min: number;
  humanizer_enabled: boolean;
  humanizer_keybind: number;
  humanizer_mode: feature_mode;
  humanizer_notify: boolean;
  keybind: number;
  preparry_enabled: boolean;
  kill_pre_parry: boolean;
  kill_pre_parry_minimum_speed: number;
  martyrdom_detection: bound_feature_settings;
  max_curve_multiplier: number;
  min_curve_multiplier: number;
  mode: feature_mode;
  notify: boolean;
  parry_type: bladeball_parry_type;
  randomized_curve_multiplier: bound_feature_settings;
  singularity_check: bound_feature_settings;
  telekinesis_detection: bound_feature_settings;

};

export type bladeball_trigger_settings = {

  auto_turn_off_auto_parry: boolean;
  dribble_detection: bound_feature_settings;
  enabled: boolean;
  keybind: number;
  max_reaction_time_ms: number;
  min_reaction_time_ms: number;
  minimum_speed: number;
  mode: feature_mode;
  no_click_on_spawn: boolean;
  notify: boolean;
  parry_type: bladeball_parry_type;
  randomized_reaction_time: boolean;
  reaction_time_ms: number;
  singularity_detection: bound_feature_settings;

};

export type bladeball_ability_trigger_settings = Omit<bladeball_trigger_settings, "auto_turn_off_auto_parry" | "dribble_detection" | "parry_type">;

export type bladeball_auto_spam_settings = {

  dribble_detection: bound_feature_settings;
  enabled: boolean;
  keybind: number;
  max_spam_distance: number;
  max_speed_divisor: number;
  min_spam_distance: number;
  min_spam_distance_speed_divisor: number;
  mode: feature_mode;
  notify: boolean;
  parry_type: bladeball_parry_type;
  pulse_detection: bound_feature_settings;
  rps: number;
  singularity_check: bound_feature_settings;
  slashes_fury: boolean;
  slashes_fury_rps: number;
  spam_threshold: number;

};

export type bladeball_manual_spam_settings = {

  enabled: boolean;
  keybind: number;
  mode: feature_mode;
  notify: boolean;
  parry_type: bladeball_parry_type;
  target_cps: number;

};

export type bladeball_ball_stats_settings = {

  debug_target: boolean;
  parry_visualizer: boolean;
  curve_check: boolean;
  curve_check_color: string;
  distance: boolean;
  distance_color: string;
  dot: boolean;
  dot_color: string;
  peak_speed: boolean;
  peak_speed_color: string;
  speed: boolean;
  speed_color: string;
  targeting: boolean;
  targeting_color: string;

};

export type bladeball_esp_settings = {

  ability_esp: boolean;
  ability_esp_color: string;
  ability_esp_keybind: number;
  ability_esp_mode: feature_mode;
  ability_esp_notify: boolean;
  distance: boolean;
  distance_color: string;
  enabled: boolean;
  layout: bladeball_esp_layout;
  names: boolean;
  names_color: string;

};

export type bladeball_player_mods_settings = {

  camera_fov_degrees: number;
  camera_fov_enabled: boolean;
  fly_enabled: boolean;
  fly_speed: number;
  jump_power: number;
  jump_power_enabled: boolean;
  noclip_enabled: boolean;
  spinbot_enabled: boolean;
  spinbot_speed: number;
  walkspeed: number;
  walkspeed_enabled: boolean;

};

export type bladeball_feature_binding_settings = Omit<bound_feature_settings, "enabled">;

export type bladeball_player_bindings_settings = {

  camera_fov: bladeball_feature_binding_settings;
  fly: bladeball_feature_binding_settings;
  jump_power: bladeball_feature_binding_settings;
  noclip: bladeball_feature_binding_settings;
  spinbot: bladeball_feature_binding_settings;
  walkspeed: bladeball_feature_binding_settings;

};

export type bladeball_fastflag_settings = {

  continuously_set_fastflags: boolean;
  disable_shadows: boolean;
  disable_shadows_value: number;
  display_roblox_fps: boolean;
  force_region: boolean;
  fps_boost: boolean;
  fps_ping_boost_streamable: boolean;
  gray_sky: boolean;
  hide_gui: boolean;
  lag_ball: boolean;
  low_quality: boolean;
  low_quality_value: number;
  ping_boost: boolean;

};

export type bladeball_ranked_tracker_settings = {

  enabled: boolean;
  webhook_url: string;

};

export type bladeball_settings = {

  ability_triggerbot: bladeball_ability_trigger_settings;
  auto_parry: bladeball_auto_parry_settings;
  auto_spam: bladeball_auto_spam_settings;
  ball_stats: bladeball_ball_stats_settings;
  esp: bladeball_esp_settings;
  fastflags: bladeball_fastflag_settings;
  manual_spam: bladeball_manual_spam_settings;
  player_bindings: bladeball_player_bindings_settings;
  player_mods: bladeball_player_mods_settings;
  ranked_tracker: bladeball_ranked_tracker_settings;
  triggerbot: bladeball_trigger_settings;

};

const __binding: bound_feature_settings = {

  enabled: false,
  keybind: 0,
  mode: "toggle",
  notify: false,

};

const __player_binding: bladeball_feature_binding_settings = {

  keybind: 0,
  mode: "toggle",
  notify: false,

};

export const __auto_parry_defaults: bladeball_auto_parry_settings = {

  accuracy: 0.98,
  accelerated_y: 35,
  aerodynamic_slash_detection: { ...__binding },
  anti_phantom: { ...__binding },
  anti_phantom_mode: "teleport",
  auto_curve_enabled: false,
  auto_curve_keybind: 67,
  auto_curve_mode: "hold",
  auto_curve_notify: true,
  backwards_y: -25,
  bounty_detection: { ...__binding },
  camera_sensitivity: 1,
  cooldown_protection: { ...__binding },
  curve_angle: 45,
  curve_mode: "random",
  curve_multiplier: 1,
  dot_protection: true,
  dribble_detection: { ...__binding },
  dribble_mode: "shadow",
  enabled: false,
  freeze_detection: { ...__binding },
  game_parry_key: 70,
  hotkey_mode: false,
  humanizer_distance_max: 2,
  humanizer_distance_min: -2,
  humanizer_enabled: false,
  humanizer_keybind: 118,
  humanizer_mode: "toggle",
  humanizer_notify: true,
  keybind: 117,
  preparry_enabled: false,
  kill_pre_parry: false,
  kill_pre_parry_minimum_speed: 150,
  martyrdom_detection: { ...__binding },
  max_curve_multiplier: 1.46,
  min_curve_multiplier: 0.61,
  mode: "toggle",
  notify: true,
  parry_type: "keyboard",
  randomized_curve_multiplier: { ...__binding },
  singularity_check: { ...__binding },
  telekinesis_detection: { ...__binding },

};

export const __trigger_defaults: bladeball_trigger_settings = {

  auto_turn_off_auto_parry: true,
  dribble_detection: { ...__binding },
  enabled: false,
  keybind: 86,
  max_reaction_time_ms: 100,
  min_reaction_time_ms: 0,
  minimum_speed: 10,
  mode: "hold",
  no_click_on_spawn: false,
  notify: false,
  parry_type: "keyboard",
  randomized_reaction_time: false,
  reaction_time_ms: 0,
  singularity_detection: { ...__binding },

};

export const __ability_trigger_defaults: bladeball_ability_trigger_settings = {

  enabled: false,
  keybind: 66,
  max_reaction_time_ms: 100,
  min_reaction_time_ms: 0,
  minimum_speed: 10,
  mode: "hold",
  no_click_on_spawn: false,
  notify: false,
  randomized_reaction_time: false,
  reaction_time_ms: 0,
  singularity_detection: { ...__binding },

};

export const __auto_spam_defaults: bladeball_auto_spam_settings = {

  dribble_detection: { ...__binding },
  enabled: false,
  keybind: 121,
  max_spam_distance: 70,
  max_speed_divisor: 5,
  min_spam_distance: 26,
  min_spam_distance_speed_divisor: 5,
  mode: "toggle",
  notify: true,
  parry_type: "keyboard",
  pulse_detection: { ...__binding },
  rps: 300,
  singularity_check: { ...__binding },
  slashes_fury: true,
  slashes_fury_rps: 500,
  spam_threshold: 1.5,

};

export const __manual_spam_defaults: bladeball_manual_spam_settings = {

  enabled: false,
  keybind: 122,
  mode: "hold",
  notify: true,
  parry_type: "keyboard",
  target_cps: 300,

};

export const __ball_stats_defaults: bladeball_ball_stats_settings = {

  debug_target: false,
  parry_visualizer: false,
  curve_check: false,
  curve_check_color: "#FFFFFF",
  distance: false,
  distance_color: "#FFFFFF",
  dot: false,
  dot_color: "#FFFFFF",
  peak_speed: false,
  peak_speed_color: "#00FFFF",
  speed: false,
  speed_color: "#00F1FF",
  targeting: false,
  targeting_color: "#FFFFFF",

};

export const __esp_defaults: bladeball_esp_settings = {

  ability_esp: false,
  ability_esp_color: "#FFFFFF",
  ability_esp_keybind: 0,
  ability_esp_mode: "toggle",
  ability_esp_notify: false,
  distance: false,
  distance_color: "#2FD4B1",
  enabled: false,
  layout: "combined",
  names: false,
  names_color: "#FFFFFF",

};

export const __player_mods_defaults: bladeball_player_mods_settings = {

  camera_fov_degrees: 70,
  camera_fov_enabled: false,
  fly_enabled: false,
  fly_speed: 50,
  jump_power: 50,
  jump_power_enabled: false,
  noclip_enabled: false,
  spinbot_enabled: false,
  spinbot_speed: 1,
  walkspeed: 32,
  walkspeed_enabled: false,

};

export const __player_bindings_defaults: bladeball_player_bindings_settings = {

  camera_fov: { ...__player_binding },
  fly: { ...__player_binding },
  jump_power: { ...__player_binding },
  noclip: { ...__player_binding },
  spinbot: { ...__player_binding },
  walkspeed: { ...__player_binding },

};

export const __fastflag_defaults: bladeball_fastflag_settings = {

  continuously_set_fastflags: true,
  disable_shadows: false,
  disable_shadows_value: 1,
  display_roblox_fps: false,
  force_region: false,
  fps_boost: false,
  fps_ping_boost_streamable: false,
  gray_sky: false,
  hide_gui: false,
  lag_ball: false,
  low_quality: false,
  low_quality_value: 44,
  ping_boost: false,

};

export const __ranked_tracker_defaults: bladeball_ranked_tracker_settings = {

  enabled: false,
  webhook_url: "",

};

function is_object(value: unknown): value is Record<string, unknown> {

  return typeof value === "object" && value !== null && !Array.isArray(value);

}

function select_bladeball(snapshot: settings_snapshot) {

  const settings = read_bladeball_settings(snapshot);

  return {

    ability_triggerbot: settings?.ability_triggerbot,
    application: snapshot.state?.settings.application,
    auto_parry: settings?.auto_parry,
    auto_spam: settings?.auto_spam,
    ball_stats: settings?.ball_stats,
    error: snapshot.error,
    esp: settings?.esp,
    fastflags: settings?.fastflags,
    loading: snapshot.loading,
    manual_spam: settings?.manual_spam,
    player_bindings: settings?.player_bindings,
    player_mods: settings?.player_mods,
    ranked_tracker: settings?.ranked_tracker,
    triggerbot: settings?.triggerbot,

  };

}

/**begin read blade ball settings */
export function read_bladeball_settings(snapshot: settings_snapshot) {

  const settings = snapshot.state?.settings;

  return settings && is_object(settings.auto_parry) ? settings as unknown as bladeball_settings : null;

}

/**begin blade ball settings */
export function use_bladeball(store?: settings_store) {

  const snapshot = use_settings(store, select_bladeball, shallow_equal);
  const settings = snapshot.auto_parry ? {

    ability_triggerbot: snapshot.ability_triggerbot!,
    auto_parry: snapshot.auto_parry,
    auto_spam: snapshot.auto_spam!,
    ball_stats: snapshot.ball_stats!,
    esp: snapshot.esp!,
    fastflags: snapshot.fastflags!,
    manual_spam: snapshot.manual_spam!,
    player_bindings: snapshot.player_bindings!,
    player_mods: snapshot.player_mods!,
    ranked_tracker: snapshot.ranked_tracker!,
    triggerbot: snapshot.triggerbot!,

  } satisfies bladeball_settings : null;
  const [hidden, set_hidden] = useState(false);

  useEffect(() => {

    set_hidden(false);

  }, [snapshot.error]);

  useEffect(() => () => {

    void store?.flush_slider?.();

  }, [store]);

  return { application: snapshot.application, settings, snapshot, notice: hidden ? null : snapshot.error, hide_notice: () => set_hidden(true) };

}
