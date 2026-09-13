import { __radar_defaults, type vd_radar_settings } from "./__vd_radar";

export type feature_mode = "hold" | "toggle";
export type aim_part = "closest_part" | "head" | "humanoid_root_part" | "left_foot" | "left_hand" | "left_lower_arm" | "left_lower_leg" | "left_upper_arm" | "left_upper_leg" | "lower_torso" | "random" | "right_foot" | "right_hand" | "right_lower_arm" | "right_lower_leg" | "right_upper_arm" | "right_upper_leg" | "upper_torso";

export type combat_runtime_mode = "legacy" | "shadow" | "v2";
export type target_priority = "closest_distance" | "closest_to_crosshair" | "composite" | "lowest_health";
export type fov_unit = "degrees" | "pixels";
export type fov_anchor = "auto" | "crosshair" | "cursor";
export type hit_part_mode = "closest_part" | "closest_visible_part" | "fixed" | "random_locked";
export type motion_model = "constant_acceleration" | "constant_velocity" | "current" | "projectile";
export type lead_mode = "auto_latency" | "manual_time" | "snapshot_only";
export type network_model = "client_evaluated" | "manual" | "server_rewind" | "unknown";
export type motion_source = "auto_resolver" | "history" | "reported_velocity";
export type combat_output_mode = "camera_smooth" | "camera_snap" | "mouse_relative";
export type smoothing_method = "constant_rate" | "critical_spring" | "exponential" | "snap";
export type trigger_hit_test = "closest_part" | "selected_part" | "whole_avatar";
export type trigger_precision = "allow_approximate" | "precise_only";
export type trigger_delay_mode = "fixed" | "random_range";
export type silent_method = "primitive_click_redirect";
export type redirect_hold_mode = "auto" | "manual";
export type combat_drop_reason = "authentication_lost" | "focus_lost" | "frame_skew" | "inactive" | "input_blocked" | "invalid_prediction" | "invalid_process" | "invalid_viewport" | "menu_open" | "missing_capability" | "no_target" | "projectile_no_solution" | "projectile_unavailable" | "trajectory_unverified" | "viewport_stale" | "visibility_stale" | "world_stale";
export type combat_input_owner = "camera" | "emergency_restore" | "physical_replay" | "relative_mouse" | "silent" | "trigger";
export type combat_lock_event = "acquired" | "break_fov" | "break_invalid" | "break_occlusion" | "reacquire_blocked" | "switched";
export type combat_target_channel = "aimbot" | "silent" | "trigger";
export type trigger_phase = "armed" | "cooldown" | "dwelling" | "fired" | "idle" | "ready";
export type silent_dispatch_phase = "armed" | "blocked" | "click_replayed" | "emergency_restore" | "redirected" | "restored" | "restoring";
export type combat_shadow_reason = "both_idle" | "legacy_only" | "match" | "part_mismatch" | "target_mismatch" | "v2_dropped" | "v2_only";

export type vector_2 = {

  x: number;
  y: number;

};

export type vector_3 = vector_2 & {

  z: number;

};

export type combat_capabilities = {

  camera_read: boolean;
  camera_write: boolean;
  precise_parts: boolean;
  primitive_read: boolean;
  primitive_write: boolean;
  relative_mouse: boolean;
  trajectory: boolean;
  visibility: boolean;

};

export type targeting_telemetry = {

  acceleration: vector_3 | null;
  anchor_point: vector_2 | null;
  approximate_shape: boolean;
  capture_age_ms: number | null;
  challenger_dwell_ms: number | null;
  challenger_margin: number | null;
  channel: combat_target_channel | null;
  current_screen_point: vector_2 | null;
  current_world_point: vector_3 | null;
  dispatch_applied: boolean;
  dispatch_error: string | null;
  dispatch_ms: number | null;
  dispatch_owner: combat_input_owner | null;
  dispatched_output: combat_output_mode | null;
  drop_reason: combat_drop_reason | null;
  effective_lead_ms: number | null;
  fov_anchor: fov_anchor | null;
  fov_metric: number | null;
  fov_unit: fov_unit | null;
  frame_id: number;
  history_velocity: vector_3 | null;
  lock_age_ms: number | null;
  lock_event: combat_lock_event | null;
  motion_confidence: number | null;
  network_ms: number | null;
  predicted_screen_point: vector_2 | null;
  predicted_world_point: vector_3 | null;
  raw_velocity: vector_3 | null;
  raw_velocity_rejected: boolean;
  requested_output: combat_output_mode | null;
  score: {

    distance: number;
    fov: number;
    health: number;
    total: number;

  } | null;
  selected_shape_max: vector_2 | null;
  selected_shape_min: vector_2 | null;
  selected_shape_points: vector_2[];
  target_generation: number | null;
  target_part: aim_part | null;
  target_player_address: number | null;
  trajectory_screen_points: vector_2[];
  trigger_phase: trigger_phase | null;
  visibility: boolean | null;

};

export type combat_dispatch_receipt = {

  applied: boolean;
  blocked: boolean;
  dispatch_ms: number;
  error: string | null;
  mouse_pressed: boolean;
  owner: combat_input_owner | null;
  physical_replayed: boolean;
  silent_phase: silent_dispatch_phase;
  silent_redirected: boolean;
  silent_restored: boolean;

};

export type combat_shadow_diff = {

  aimbot: combat_shadow_reason;
  frame_id: number;
  silent: combat_shadow_reason;
  trigger: combat_shadow_reason;
  v2_drop_reason: combat_drop_reason | null;

};

export type bound_feature_settings = {

  enabled: boolean;
  keybind: number;
  mode: feature_mode;
  notify: boolean;

};

export type universal_fov_settings = {

  anchor: fov_anchor;
  break_scale: number;
  circle_visible: boolean;
  color: string;
  filled: boolean;
  gate_enabled: boolean;
  glow: boolean;
  glow_color: string;
  glow_thickness: number;
  opacity: number;
  radius: number;
  thickness: number;
  unit: fov_unit;

};

export type universal_prediction_settings = {

  debug_point: boolean;
  debug_point_color: string;
  enabled: boolean;
  lead_mode: lead_mode;
  manual_horizontal_ms: number;
  manual_vertical_ms: number;
  max_effective_ms: number;
  motion_model: motion_model;
  network_model: network_model;
  network_ratio: number;
  projectile: {

    available: boolean;
    gravity: number;
    launch_delay_ms: number;
    launch_speed: number;
    max_flight_ms: number;
    radius: number;

  };
  user_bias_ms: number;

};

export type universal_motion_settings = {

  acceleration_confidence: number;
  history_confidence: number;
  history_samples: number;
  history_window_ms: number;
  raw_fallback_confidence: number;
  recent_half_life_ms: number;
  residual_threshold_studs: number;
  source: motion_source;
  teleport_distance_studs: number;
  teleport_speed_studs_per_second: number;

};

export type universal_targeting_settings = {

  air_part: aim_part;
  air_part_enabled: boolean;
  break_dwell_ms: number;
  dont_reacquire: boolean;
  fixed_part: aim_part;
  forcefield_check: boolean;
  fov: universal_fov_settings;
  health_check: boolean;
  hit_part_mode: hit_part_mode;
  ignore_friends: boolean;
  motion: universal_motion_settings;
  occlusion_break_ms: number;
  prediction: universal_prediction_settings;
  priority: target_priority;
  range: number;
  render_bots: boolean;
  sticky: boolean;
  switch_dwell_ms: number;
  switch_margin: number;
  team_check: boolean;
  wallcheck: boolean;
  weights: {

    distance: number;
    fov: number;
    health: number;

  };

};

export type universal_combat_v2_settings = {

  aimbot: {

    binding: bound_feature_settings;
    output: {

      mode: combat_output_mode;
      sensitivity: number;
      shake_enabled: boolean;
      shake_speed: number;
      shake_x: number;
      shake_y: number;
      smoothing: {

        max_angular_acceleration_degrees_per_second_squared: number;
        max_angular_rate_degrees_per_second: number;
        method: smoothing_method;
        response_x_ms: number;
        response_y_ms: number;

      };

    };
    targeting: universal_targeting_settings;

  };
  migration_notice: "legacy_fall_model_removed" | "legacy_lead_out_of_range" | null;
  runtime_mode: combat_runtime_mode;
  schema_version: number;
  silent: {

    binding: bound_feature_settings;
    fire_chance: number;
    hold_mode: redirect_hold_mode;
    method: silent_method;
    redirect_hold_ms: number;
    targeting: universal_targeting_settings;

  };
  trigger: {

    binding: bound_feature_settings;
    cooldown_ms: number;
    delay_max_ms: number;
    delay_min_ms: number;
    delay_mode: trigger_delay_mode;
    fire_chance: number;
    hit_test: trigger_hit_test;
    precision: trigger_precision;
    release_ms: number;
    screen_padding_px: number;
    targeting: universal_targeting_settings;
    world_scale: number;

  };

};

export type universal_aimbot_settings = {

  aim_logic: "closest_player" | "closest_to_fov";
  aiming_method: "memory" | "mouse";
  air_target_bone: aim_part;
  airpart_enabled: boolean;
  dampen_fall: boolean;
  dampen_fall_multiplier: number;
  dont_reacquire: boolean;
  enabled: boolean;
  fall_multiplier_enabled: boolean;
  fall_multiplier_value: number;
  fov: number;
  fov_color: string;
  fov_filled: boolean;
  fov_glow: boolean;
  fov_glow_color: string;
  fov_glow_thickness: number;
  fov_style: "smooth";
  health_check: boolean;
  invert_fall: boolean;
  invert_fall_multiplier: number;
  keybind: number;
  mode: feature_mode;
  notify: boolean;
  prediction_enabled: boolean;
  prediction_math_mode: "divide" | "multiply";
  prediction_only_fov: boolean;
  prediction_point: boolean;
  prediction_point_color: string;
  prediction_time_x: number;
  prediction_time_y: number;
  prediction_type: "exponential" | "linear";
  rage_method: "camera_teleport";
  rage_method_enabled: boolean;
  range: number;
  render_bots: boolean;
  resolver: boolean;
  sensitivity: number;
  shake_enabled: boolean;
  shake_keybind: number;
  shake_mode: feature_mode;
  shake_notify: boolean;
  shake_smoothness: number;
  shake_speed: number;
  shake_x: number;
  shake_y: number;
  show_fov_circle: boolean;
  smoothing_enabled: boolean;
  smoothness: number;
  smoothness_multiplier: number;
  smoothness_y: number;
  sticky_aim: boolean;
  target_bone: aim_part;
  team_check: boolean;
  wallcheck: boolean;

};

export type universal_silent_settings = {

  enabled: boolean;
  fov: number;
  fov_color: string;
  fov_filled: boolean;
  fov_glow: boolean;
  fov_glow_color: string;
  fov_style: "smooth";
  health_check: boolean;
  keybind: number;
  method: "experimental";
  mode: feature_mode;
  notify: boolean;
  prediction_enabled: boolean;
  prediction_math_mode: "divide" | "multiply";
  prediction_time_x: number;
  prediction_time_y: number;
  prediction_type: "exponential" | "linear";
  range: number;
  redirect_hold_ms: number;
  render_bots: boolean;
  resolver: boolean;
  show_fov_circle: boolean;
  sticky_aim: boolean;
  target_bone: aim_part;
  team_check: boolean;
  wallcheck: boolean;

};

export type universal_trigger_settings = {

  delay_ms: number;
  enabled: boolean;
  forcefield_check: boolean;
  fov: number;
  fov_check: boolean;
  hitchance: number;
  hitbox_multiplier: number;
  keybind: number;
  mode: feature_mode;
  notify: boolean;
  prediction_enabled: boolean;
  prediction_math_mode: "divide" | "multiply";
  prediction_only_fov: boolean;
  prediction_point: boolean;
  prediction_point_color: string;
  prediction_time_x: number;
  prediction_time_y: number;
  prediction_type: "exponential" | "linear";
  release_ms: number;
  render_bots: boolean;
  target_bone: aim_part;
  team_check: boolean;
  threshold: number;
  wallcheck: boolean;

};

export type universal_esp_settings = {

  arrow_distance: number;
  arrow_opacity: number;
  arrow_size: number;
  box_enabled: boolean;
  box_fill_opacity: number;
  box_filled: boolean;
  box_outline: boolean;
  box_thickness: number;
  box_type: "corner" | "cube" | "full";
  chams_enabled: boolean;
  chams_fill: boolean;
  chams_fill_opacity: number;
  chams_hidden_fill_color: string;
  chams_outline: boolean;
  chams_outline_opacity: number;
  chams_target_fill_color: string;
  chams_team_fill_color: string;
  chams_through_walls: boolean;
  display_name: boolean;
  distance: boolean;
  direction_length: number;
  enemy_esp: boolean;
  enabled: boolean;
  fade_distance: number;
  fixed_height: number;
  font: "inter" | "inter_medium" | "monospace";
  font_size: number;
  glow: boolean;
  glow_color: string;
  glow_thickness: number;
  head_dot: boolean;
  head_dot_glow: boolean;
  head_dot_glow_color: string;
  head_dot_glow_size: number;
  health_bar: boolean;
  health_bar_color: string;
  health_based_color: boolean;
  health_high_color: string;
  health_low_color: string;
  health_text: boolean;
  health_text_position: "bottom" | "left" | "right" | "top";
  ignore_friends: boolean;
  indicator: boolean;
  joint_dots: boolean;
  look_direction: boolean;
  max_distance: number;
  name: boolean;
  not_visible_color: string;
  offscreen_style: "avatar_chip" | "minimal_chevron" | "segmented_arc";
  prediction_dot: boolean;
  profile_picture: boolean;
  render_bots: boolean;
  self_esp: boolean;
  skeleton: boolean;
  skeleton_thickness: number;
  sizing_type: "fixed" | "projected";
  snapline: boolean;
  target_color: string;
  target_highlight: boolean;
  target_line: boolean;
  target_part_dot: boolean;
  team_check: boolean;
  team_color: string;
  team_esp: boolean;
  team_label: boolean;
  text_color: string;
  text_background: boolean;
  text_background_color: string;
  text_gradient: boolean;
  text_gradient_color: string;
  text_outline: boolean;
  text_shadow: boolean;
  tracer_origin: "bottom" | "center" | "mouse";
  tracer_thickness: number;
  tracers: boolean;
  visible_color: string;
  wallcheck: boolean;
  weapons: boolean;

};

export type universal_crosshair_settings = {

  color: string;
  dot: boolean;
  dot_color: string;
  dot_color_enabled: boolean;
  dot_scale: number;
  enabled: boolean;
  follow_target: boolean;
  gap: number;
  lines: boolean;
  opacity: number;
  outline: boolean;
  outline_color: string;
  outline_thickness: number;
  rotation: number;
  segments: number;
  size: number;
  spin_enabled: boolean;
  spin_speed: number;
  target_color: string;
  target_color_enabled: boolean;
  thickness: number;

};

export type universal_utilities_settings = {

  anti_afk: { binding: bound_feature_settings; idle_seconds: number; key: number };
  array_list_enabled: boolean;
  auto_clicker: { binding: bound_feature_settings; clicks_per_second: number };
  crosshair: universal_crosshair_settings;
  damage_reticles_enabled: boolean;
  lag_notifier_enabled: boolean;
  music_player_enabled: boolean;
  target_hud_enabled: boolean;
  freecam: { binding: bound_feature_settings; speed: number; sensitivity: number };

};

export type universal_fastflag_settings = {

  continuously_set_fastflags: boolean;
  custom_values: Record<string, unknown>;
  disable_shadows: boolean;
  disable_shadows_value: number;
  display_roblox_fps: boolean;
  excluded_flags: string[];
  fps_boost: boolean;
  fps_ping_boost_streamable: boolean;
  gray_sky: boolean;
  lag_ball: boolean;
  low_quality: boolean;
  low_quality_value: number;
  ping_boost: boolean;

};

export type fastflag_preset_state = {

  applied: boolean;
  enabled: boolean;
  error: string | null;
  file: string;
  key: string;
  name: string;
  preset: string;

};

export type fastflag_action = {

  action: string;
  error: string | null;
  preset: string | null;
  success: boolean;

};

export type fastflag_state = {

  actions: fastflag_action[];
  assets_ready: boolean;
  last_error: string | null;
  live_supported: boolean;
  presets: fastflag_preset_state[];
  rollback_status: string;
  status: string;
  target_version: string;
  updated_at_ms: number;

};

export type universal_modifier_settings = {

  binding: bound_feature_settings;
  value: number;

};

export type universal_click_tp_settings = {

  enabled: boolean;
  keybind: number;
  max_distance: number;
  notify: boolean;

};

export type universal_hitbox_settings = {

  color: string;
  enabled: boolean;
  health_check: boolean;
  part: "all" | "head" | "humanoid_root_part";
  size: number;
  team_check: boolean;
  visualize: boolean;

};

export type universal_backtrack_settings = {

  binding: bound_feature_settings;
  color: string;
  interval_ms: number;
  use_tick: boolean;
  visualize: boolean;

};

export type universal_target_hovering_settings = {

  binding: bound_feature_settings;
  color: string;
  display_circle: boolean;
  health_check: boolean;
  radius: number;
  speed: number;
  team_check: boolean;

};

export type universal_desync_settings = {

  binding: bound_feature_settings;
  remove_walk_animation: boolean;
  display_server_position: boolean;
  reset_on_desync_off: boolean;
  use_tick: boolean;
  interval_ms: number;

};

export type universal_timer_settings = {

  binding: bound_feature_settings;
  multiply: number;

};

export type universal_player_mods_settings = {

  anti_fling: bound_feature_settings;
  backtrack: universal_backtrack_settings;
  camera_fov: universal_modifier_settings;
  click_tp: universal_click_tp_settings;
  desync: universal_desync_settings;
  hitbox_extender: universal_hitbox_settings;
  target_hovering: universal_target_hovering_settings;
  timer: universal_timer_settings;
  fly: universal_modifier_settings;
  float: universal_modifier_settings;
  jump_power: universal_modifier_settings;
  infinite_jump: bound_feature_settings;
  noclip: bound_feature_settings;
  spinbot: universal_modifier_settings;
  walkspeed: universal_modifier_settings;

};

export type universal_npc_visual_settings = {

  enabled: boolean;
  box_enabled: boolean;
  name: boolean;
  distance: boolean;
  health_bar: boolean;
  tracers: boolean;
  skeleton: boolean;
  chams: boolean;
  color: string;
  max_distance: number;

};

export type universal_npc_settings = {

  id: string;
  name: string;
  path: string;
  enabled: boolean;
  source: "directory" | "model";
  match_mode: "exact_path" | "name";
  allow_multiple: boolean;
  ignore_players: boolean;
  hostile: boolean;
  visuals: universal_npc_visual_settings;

};

export type universal_settings = {

  aimbot: universal_aimbot_settings;
  combat_v2: universal_combat_v2_settings;
  esp: universal_esp_settings;
  radar: vd_radar_settings;
  fastflags: universal_fastflag_settings;
  npcs: universal_npc_settings[];
  player_mods: universal_player_mods_settings;
  silent_aim: universal_silent_settings;
  triggerbot: universal_trigger_settings;
  utilities: universal_utilities_settings;
  world: {

    ambient: { color: string; enabled: boolean };
    brightness: { enabled: boolean; value: number };
    exposure: { enabled: boolean; value: number };
    fog: { enabled: boolean; end: number; start: number };
    sky: {

      enabled: boolean;
      skybox_bk: string;
      skybox_dn: string;
      skybox_ft: string;
      skybox_lf: string;
      skybox_rt: string;
      skybox_up: string;

    };
    time: { enabled: boolean; value: number };

  };

};

export type macro_state = {

  status: "empty" | "armed_record" | "recording" | "armed_play" | "playing" | "ready" | "failed";
  events: number;
  duration_ms: number;
  submitted: number;
  error: string | null;

};

export type freecam_teleport = {

  ticket: string;
  position: { x: number; y: number; z: number };
  applied: boolean;

};

export type universal_state = {
  mouse_free?: { released: boolean; visible: boolean; camera_blocked: boolean; error: string | null };

  active: boolean;
  click_tp?: { status: string; sequence: number; destination: { x: number; y: number; z: number } | null; error: string | null; updated_at_ms: number };
  hitbox_extender?: { status: string; eligible_players: number; applied_parts: number; error: string | null; updated_at_ms: number };
  backtrack?: { status: string; tracked_players: number; historical_players: number; requested_age_ms: number; selected_age_ms: number | null; updated_at_ms: number };
  target_hovering?: { status: string; target: string | null; target_key: string | null; destination: { x: number; y: number; z: number } | null; applied: boolean; error: string | null; updated_at_ms: number };
  desync?: { status: string; phase: string; server_position: { x: number; y: number; z: number } | null; sender_rate: number | null; bandwidth_bps: number | null; bandwidth_scaling: number | null; walk_tracks_removed: number; applied: boolean; error: string | null; updated_at_ms: number };
  timer?: { status: string; requested_multiply: number; applied_world_steps: number | null; applied: boolean; error: string | null; updated_at_ms: number };
  combat_v2_capabilities: combat_capabilities;
  combat_v2_dispatch: combat_dispatch_receipt | null;
  combat_v2_drop_reason: combat_drop_reason | null;
  combat_v2_mode: combat_runtime_mode;
  requested_combat_mode?: combat_runtime_mode;
  applied_combat_mode?: combat_runtime_mode | null;
  combat_mode_transition_pending?: boolean;
  combat_mode_transition_error?: string | null;
  combat_v2_shadow: combat_shadow_diff | null;
  combat_v2_telemetry: targeting_telemetry | null;
  input_allowed: boolean;
  input_block_reason?: string | null;
  session_tools?: { anti_afk: session_tool_state; auto_clicker: session_tool_state; macro_recorder?: macro_state };
  freecam?: { active: boolean; cleanup_pending: boolean; position: freecam_teleport["position"] | null; revision: number; error: string | null };
  updated_at_ms?: number;
  silent_aim_restore_error: string | null;
  silent_aim_status: string;
  spear_passive?: boolean | null;
  district_aim?: {

    weapon: string | null;
    status: string;
    reason: string | null;
    target_player_address: number | null;
    target_generation: number | null;
    prediction_at_ms: number | null;

  } | null;
  triggerbot_status: string;
  visibility_capability: "overflow" | "ready" | "scanning" | "stale" | "unsupported";
  wallcheck_supported: boolean;

};

export type session_tool_state = {

  error: string | null;
  sequence: number | null;
  status: "disabled" | "failed" | "paused" | "submitted" | "waiting";
  submitted: number;

};

export type universal_app_state = {

  settings: {

    universal: universal_settings;

  };

};

export type universal_patch = Record<string, unknown>;

type patch_sender = {

  enqueue: (patch: universal_patch, revision: number) => void;

};

type patch_callbacks<result_type> = {

  on_error: (error: unknown, revision: number) => void;
  on_success: (result: result_type, revision: number) => void;

};

function targeting_defaults(radius = 150): universal_targeting_settings {

  return {

    air_part: "upper_torso",
    air_part_enabled: true,
    break_dwell_ms: 100,
    dont_reacquire: false,
    fixed_part: "head",
    forcefield_check: false,
    fov: {

      anchor: "auto",
      break_scale: 1.25,
      circle_visible: true,
      color: "#FFFFFF",
      filled: false,
      gate_enabled: true,
      glow: false,
      glow_color: "#4E8CFF",
      glow_thickness: 2,
      opacity: 1,
      radius,
      thickness: 1,
      unit: "pixels",

    },
    health_check: true,
    hit_part_mode: "fixed",
    ignore_friends: false,
    motion: {

      acceleration_confidence: 0.85,
      history_confidence: 0.7,
      history_samples: 24,
      history_window_ms: 250,
      raw_fallback_confidence: 0.5,
      recent_half_life_ms: 80,
      residual_threshold_studs: 1.5,
      source: "auto_resolver",
      teleport_distance_studs: 12,
      teleport_speed_studs_per_second: 300,

    },
    occlusion_break_ms: 50,
    prediction: {

      debug_point: false,
      debug_point_color: "#FFFFFF",
      enabled: false,
      lead_mode: "auto_latency",
      manual_horizontal_ms: 0,
      manual_vertical_ms: 0,
      max_effective_ms: 250,
      motion_model: "constant_velocity",
      network_model: "unknown",
      network_ratio: 0,
      projectile: {

        available: false,
        gravity: 196.2,
        launch_delay_ms: 0,
        launch_speed: 0,
        max_flight_ms: 2000,
        radius: 0,

      },
      user_bias_ms: 0,

    },
    priority: "closest_to_crosshair",
    range: 1000,
    render_bots: true,
    sticky: true,
    switch_dwell_ms: 75,
    switch_margin: 0.12,
    team_check: true,
    wallcheck: false,
    weights: {

      distance: 0.25,
      fov: 0.65,
      health: 0.1,

    },

  };

}

export const __universal_defaults: universal_settings = {

  aimbot: {

    aim_logic: "closest_to_fov",
    aiming_method: "mouse",
    air_target_bone: "upper_torso",
    airpart_enabled: true,
    dampen_fall: false,
    dampen_fall_multiplier: 0.5,
    dont_reacquire: false,
    enabled: false,
    fall_multiplier_enabled: false,
    fall_multiplier_value: 1,
    fov: 150,
    fov_color: "#FFFFFF",
    fov_filled: false,
    fov_glow: false,
    fov_glow_color: "#4E8CFF",
    fov_glow_thickness: 2,
    fov_style: "smooth",
    health_check: true,
    invert_fall: false,
    invert_fall_multiplier: 1,
    keybind: 2,
    mode: "hold",
    notify: false,
    prediction_enabled: false,
    prediction_math_mode: "multiply",
    prediction_only_fov: true,
    prediction_point: false,
    prediction_point_color: "#FFFFFF",
    prediction_time_x: 0,
    prediction_time_y: 0,
    prediction_type: "linear",
    rage_method: "camera_teleport",
    rage_method_enabled: false,
    range: 1000,
    render_bots: true,
    resolver: false,
    sensitivity: 1,
    shake_enabled: false,
    shake_keybind: 0,
    shake_mode: "hold",
    shake_notify: false,
    shake_smoothness: 1,
    shake_speed: 8,
    shake_x: 0,
    shake_y: 0,
    show_fov_circle: true,
    smoothing_enabled: true,
    smoothness: 0.8,
    smoothness_multiplier: 1,
    smoothness_y: 0.8,
    sticky_aim: true,
    target_bone: "head",
    team_check: true,
    wallcheck: false,

  },
  combat_v2: {

    aimbot: {

      binding: {

        enabled: false,
        keybind: 2,
        mode: "hold",
        notify: false,

      },
      output: {

        mode: "mouse_relative",
        sensitivity: 1,
        shake_enabled: false,
        shake_speed: 8,
        shake_x: 0,
        shake_y: 0,
        smoothing: {

          max_angular_acceleration_degrees_per_second_squared: 6000,
          max_angular_rate_degrees_per_second: 720,
          method: "exponential",
          response_x_ms: 90,
          response_y_ms: 110,

        },

      },
      targeting: targeting_defaults(),

    },
    migration_notice: null,
    runtime_mode: "shadow",
    schema_version: 2,
    silent: {

      binding: {

        enabled: false,
        keybind: 69,
        mode: "hold",
        notify: false,

      },
      fire_chance: 100,
      hold_mode: "auto",
      method: "primitive_click_redirect",
      redirect_hold_ms: 16,
      targeting: targeting_defaults(),

    },
    trigger: {

      binding: {

        enabled: false,
        keybind: 0,
        mode: "hold",
        notify: false,

      },
      cooldown_ms: 0,
      delay_max_ms: 0,
      delay_min_ms: 0,
      delay_mode: "fixed",
      fire_chance: 100,
      hit_test: "selected_part",
      precision: "allow_approximate",
      release_ms: 0,
      screen_padding_px: 0,
      targeting: {

        ...targeting_defaults(120),
        forcefield_check: true,
        sticky: false,

      },
      world_scale: 1,

    },

  },
  esp: {

    arrow_distance: 18,
    arrow_opacity: 1,
    arrow_size: 12,
    box_enabled: true,
    box_fill_opacity: 0.12,
    box_filled: false,
    box_outline: true,
    box_thickness: 1.2,
    box_type: "full",
    chams_enabled: false,
    chams_fill: true,
    chams_fill_opacity: 0.82,
    chams_hidden_fill_color: "#FF4D5A",
    chams_outline: false,
    chams_outline_opacity: 1,
    chams_target_fill_color: "#FFD166",
    chams_team_fill_color: "#4E8CFF",
    chams_through_walls: true,
    display_name: false,
    distance: true,
    direction_length: 24,
    enemy_esp: true,
    enabled: false,
    fade_distance: 800,
    fixed_height: 96,
    font: "inter_medium",
    font_size: 10,
    glow: false,
    glow_color: "#FFFFFF",
    glow_thickness: 3,
    head_dot: false,
    head_dot_glow: false,
    head_dot_glow_color: "#FFFFFF",
    head_dot_glow_size: 6,
    health_bar: true,
    health_bar_color: "#38D477",
    health_based_color: false,
    health_high_color: "#38D477",
    health_low_color: "#FF4D5A",
    health_text: false,
    health_text_position: "top",
    ignore_friends: true,
    indicator: false,
    joint_dots: false,
    look_direction: false,
    max_distance: 1000,
    name: true,
    not_visible_color: "#FF4D5A",
    offscreen_style: "minimal_chevron",
    prediction_dot: false,
    profile_picture: false,
    render_bots: true,
    self_esp: false,
    skeleton: false,
    skeleton_thickness: 1,
    sizing_type: "projected",
    snapline: false,
    target_color: "#FFD166",
    target_highlight: false,
    target_line: false,
    target_part_dot: false,
    team_check: true,
    team_color: "#4E8CFF",
    team_esp: false,
    team_label: false,
    text_color: "#FFFFFF",
    text_background: false,
    text_background_color: "#000000",
    text_gradient: false,
    text_gradient_color: "#4E8CFF",
    text_outline: false,
    text_shadow: false,
    tracer_origin: "bottom",
    tracer_thickness: 1,
    tracers: false,
    visible_color: "#FFFFFF",
    wallcheck: false,
    weapons: false,

  },
  npcs: [],
  radar: __radar_defaults,
  fastflags: {

    continuously_set_fastflags: true,
    custom_values: {},
    disable_shadows: false,
    disable_shadows_value: 1,
    display_roblox_fps: false,
    excluded_flags: [],
    fps_boost: false,
    fps_ping_boost_streamable: false,
    gray_sky: false,
    lag_ball: false,
    low_quality: false,
    low_quality_value: 44,
    ping_boost: false,

  },
  player_mods: {

    anti_fling: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    backtrack: { binding: { enabled: false, keybind: 0, mode: "hold", notify: false }, color: "#A855F7", interval_ms: 125, use_tick: true, visualize: false },
    camera_fov: { binding: { enabled: false, keybind: 0, mode: "toggle", notify: false }, value: 70 },
    click_tp: { enabled: false, keybind: 0, max_distance: 2000, notify: false },
    desync: { binding: { enabled: false, keybind: 0, mode: "toggle", notify: false }, remove_walk_animation: false, display_server_position: true, reset_on_desync_off: true, use_tick: true, interval_ms: 125 },
    hitbox_extender: { color: "#FF4D5A", enabled: false, health_check: true, part: "all", size: 8, team_check: true, visualize: false },
    target_hovering: { binding: { enabled: false, keybind: 0, mode: "hold", notify: false }, color: "#4E8CFF", display_circle: false, health_check: true, radius: 10, speed: 90, team_check: true },
    timer: { binding: { enabled: false, keybind: 0, mode: "toggle", notify: false }, multiply: 2 },
    fly: { binding: { enabled: false, keybind: 0, mode: "toggle", notify: false }, value: 50 },
    float: { binding: { enabled: false, keybind: 0, mode: "toggle", notify: false }, value: 0 },
    jump_power: { binding: { enabled: false, keybind: 0, mode: "toggle", notify: false }, value: 50 },
    infinite_jump: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    noclip: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    spinbot: { binding: { enabled: false, keybind: 0, mode: "toggle", notify: false }, value: 1 },
    walkspeed: { binding: { enabled: false, keybind: 0, mode: "toggle", notify: false }, value: 32 },

  },
  silent_aim: {

    enabled: false,
    fov: 150,
    fov_color: "#FFFFFF",
    fov_filled: false,
    fov_glow: false,
    fov_glow_color: "#4E8CFF",
    fov_style: "smooth",
    health_check: true,
    keybind: 69,
    method: "experimental",
    mode: "hold",
    notify: false,
    prediction_enabled: false,
    prediction_math_mode: "divide",
    prediction_time_x: 0,
    prediction_time_y: 0,
    prediction_type: "linear",
    range: 1000,
    redirect_hold_ms: 16,
    render_bots: true,
    resolver: false,
    show_fov_circle: true,
    sticky_aim: true,
    target_bone: "head",
    team_check: true,
    wallcheck: false,

  },
  triggerbot: {

    delay_ms: 0,
    enabled: false,
    forcefield_check: true,
    fov: 120,
    fov_check: true,
    hitchance: 100,
    hitbox_multiplier: 1,
    keybind: 0,
    mode: "hold",
    notify: false,
    prediction_enabled: false,
    prediction_math_mode: "multiply",
    prediction_only_fov: true,
    prediction_point: false,
    prediction_point_color: "#FFFFFF",
    prediction_time_x: 0,
    prediction_time_y: 0,
    prediction_type: "linear",
    release_ms: 0,
    render_bots: true,
    target_bone: "head",
    team_check: true,
    threshold: 12,
    wallcheck: false,

  },
  utilities: {

    array_list_enabled: false,
    damage_reticles_enabled: false,
    lag_notifier_enabled: false,
    music_player_enabled: false,
    target_hud_enabled: false,
    anti_afk: { binding: { enabled: false, keybind: 0, mode: "toggle", notify: false }, idle_seconds: 600, key: 32 },
    freecam: { binding: { enabled: false, keybind: 0, mode: "toggle", notify: false }, speed: 30, sensitivity: 0.2 },
    auto_clicker: { binding: { enabled: false, keybind: 0, mode: "toggle", notify: false }, clicks_per_second: 10 },
    crosshair: {

      color: "#FFFFFF",
      dot: false,
      dot_color: "#FFFFFF",
      dot_color_enabled: false,
      dot_scale: 1,
      enabled: false,
      follow_target: false,
      gap: 0,
      lines: true,
      opacity: 1,
      outline: false,
      outline_color: "#000000",
      outline_thickness: 1,
      rotation: 0,
      segments: 4,
      size: 4,
      spin_enabled: false,
      spin_speed: 90,
      target_color: "#FF4D5A",
      target_color_enabled: false,
      thickness: 1,

    },

  },

  world: {

    ambient: { color: "#808080", enabled: false },
    brightness: { enabled: false, value: 2 },
    exposure: { enabled: false, value: 0 },
    fog: { enabled: false, end: 1000, start: 0 },
    sky: {

      enabled: false,
      skybox_bk: "162001887",
      skybox_dn: "161998893",
      skybox_ft: "162001897",
      skybox_lf: "162001904",
      skybox_rt: "162001919",
      skybox_up: "162001926",

    },
    time: { enabled: false, value: 12 },

  },

};

/**begin merge patch */
export function merge_patch(left: universal_patch, right: universal_patch): universal_patch {

  const __next = { ...left };

  for (const [key, value] of Object.entries(right)) {

    const __left = __next[key];

    __next[key] = is_object(__left) && is_object(value) ? merge_patch(__left, value) : value;

  }

  return __next;

}

/**begin patch sender */
export function create_patch_sender<result_type>(send: (patch: universal_patch) => Promise<result_type>, callbacks: patch_callbacks<result_type>): patch_sender {

  let __queued: universal_patch | null = null;
  let __queued_revision                = 0;
  let __running                        = false;

  async function flush() {

    if (__running || __queued === null) return;

    const __patch    = __queued;
    const __revision = __queued_revision;

    __queued  = null;
    __running = true;

    try {

      callbacks.on_success(await send(__patch), __revision);

    } catch (error) {

      callbacks.on_error(error, __revision);

    } finally {

      __running = false;
      if (__queued !== null) void flush();

    }

  }

  function enqueue(patch: universal_patch, revision: number) {

    __queued          = merge_patch(__queued ?? {}, patch);
    __queued_revision = revision;
    void flush();

  }

  return { enqueue };

}

function is_object(value: unknown): value is universal_patch {

  return typeof value === "object" && value !== null && !Array.isArray(value);

}
