export type connection_status = "searching" | "attached" | "error" | "stopped";
export type game_profile = "universal" | "blade_ball" | "violence_district" | "hypershoot";
export type game_profile_availability = "available" | "unavailable";
export type profile_status = "idle" | "switching" | "active" | "error";
export type feature_mode = "hold" | "toggle";
export type parry_type = "keyboard" | "mouse";
export type curve_mode = "random" | "accelerated" | "backwards" | "high";
export type anti_phantom_mode = "delay" | "suppress";
export type combat_logic_mode = "modern" | "external_2";
export type esp_layout = "combined" | "external_2";
export type universal_aim_part = "head" | "humanoid_root_part" | "upper_torso" | "lower_torso" | "left_upper_arm" | "left_lower_arm" | "left_hand" | "right_upper_arm" | "right_lower_arm" | "right_hand" | "left_upper_leg" | "left_lower_leg" | "left_foot" | "right_upper_leg" | "right_lower_leg" | "right_foot" | "random" | "closest_part";
export type universal_output_mode = "mouse" | "camera_smooth" | "camera_snap";
export type universal_aim_logic = "closest_player" | "closest_to_fov";
export type universal_prediction_type = "linear" | "exponential";
export type universal_prediction_math_mode = "multiply" | "divide";
export type universal_wallcheck_action = "hide" | "color";
export type universal_tracer_origin = "top" | "center" | "bottom" | "mouse" | "custom";
export type universal_esp_position = "top" | "bottom" | "left" | "right";
export type universal_box_type = "full" | "corner";
export type universal_esp_style = "standard" | "external_2";
export type auth_status = "signed_out" | "authenticating" | "active" | "expired" | "denied" | "unavailable";

export interface game_profile_descriptor_dto {
  profile: game_profile;
  label: string;
  availability: game_profile_availability;
  reason: string | null;
}

export interface auth_state_dto {
  status: auth_status;
  session_id: string | null;
  device_id: string | null;
  release_id: string | null;
  build_id: string | null;
  generation: string | null;
  expires_at_s: string | null;
  failure_code: string | null;
  retryable: boolean;
}

export interface bound_feature_settings {
  enabled: boolean;
  keybind: number;
  mode: feature_mode;
  notify: boolean;
}

export interface auto_parry_tuning_settings {
  minimum_lead_ms: number;
  maximum_lead_ms: number;
  lag_minimum_lead_ms: number;
  lag_maximum_lead_ms: number;
  fast_lead_start_speed: number;
  fast_lead_base_ms: number;
  fast_lead_per_speed_ms: number;
  lag_lead_bonus_ms: number;
  close_clash_distance: number;
  close_clash_full_distance: number;
  close_clash_base_bonus_ms: number;
  close_clash_speed_bonus_ms: number;
  contact_override_speed: number;
  clash_minimum_radius: number;
  clash_maximum_radius: number;
  target_reentry_distance: number;
  pass_radial_minimum: number;
  recovery_enabled: boolean;
  recovery_delay_ms: number;
  recovery_normal_delay_ms: number;
  recovery_deadline_ms: number;
  recovery_distance: number;
}

export interface auto_spam_tuning_settings {
  post_parry_grace_ms: number;
  contact_rescue_grace_ms: number;
  contact_rescue_delay_ms: number;
  contact_rescue_window_ms: number;
  contact_rescue_distance: number;
  clash_player_distance: number;
  clash_minimum_speed: number;
  clash_maximum_tti_ms: number;
  clash_confirm_speed: number;
  clash_latch_ms: number;
  source_parry_window_ms: number;
}

export interface vec3 {
  x: number;
  y: number;
  z: number;
}

export interface vec2 {
  x: number;
  y: number;
}

export interface auto_parry_settings {
  enabled: boolean;
  keybind: number;
  mode: feature_mode;
  notify: boolean;
  parry_type: parry_type;
  game_parry_key: number;
  accuracy: number;
  dot_protection: boolean;
  singularity_check: bound_feature_settings;
  curve_multiplier: number;
  cooldown_protection: bound_feature_settings;
  humanizer_enabled: boolean;
  humanizer_keybind: number;
  humanizer_mode: feature_mode;
  humanizer_notify: boolean;
  humanizer_distance_min: number;
  humanizer_distance_max: number;
  auto_curve_enabled: boolean;
  auto_curve_keybind: number;
  auto_curve_mode: feature_mode;
  auto_curve_notify: boolean;
  camera_sensitivity: number;
  curve_mode: curve_mode;
  hotkey_mode: boolean;
  curve_angle: number;
  backwards_y: number;
  accelerated_y: number;
  randomized_curve_multiplier: bound_feature_settings;
  min_curve_multiplier: number;
  max_curve_multiplier: number;
  dribble_detection: bound_feature_settings;
  bounty_detection: bound_feature_settings;
  aerodynamic_slash_detection: bound_feature_settings;
  telekinesis_detection: bound_feature_settings;
  freeze_detection: bound_feature_settings;
  martyrdom_detection: bound_feature_settings;
  anti_phantom: bound_feature_settings;
  anti_phantom_mode: anti_phantom_mode;
  tuning: auto_parry_tuning_settings;
}

export interface triggerbot_settings {
  enabled: boolean;
  keybind: number;
  mode: feature_mode;
  notify: boolean;
  parry_type: parry_type;
  reaction_time_ms: number;
  no_click_on_spawn: boolean;
  minimum_speed: number;
  auto_turn_off_auto_parry: boolean;
  singularity_detection: bound_feature_settings;
  dribble_detection: bound_feature_settings;
  randomized_reaction_time: boolean;
  min_reaction_time_ms: number;
  max_reaction_time_ms: number;
}

export interface ability_triggerbot_settings {
  enabled: boolean;
  keybind: number;
  mode: feature_mode;
  notify: boolean;
  reaction_time_ms: number;
  no_click_on_spawn: boolean;
  minimum_speed: number;
  singularity_detection: bound_feature_settings;
  randomized_reaction_time: boolean;
  min_reaction_time_ms: number;
  max_reaction_time_ms: number;
}

export interface auto_spam_settings {
  enabled: boolean;
  keybind: number;
  mode: feature_mode;
  notify: boolean;
  rps: number;
  parry_type: parry_type;
  spam_threshold: number;
  min_spam_distance_speed_divisor: number;
  min_spam_distance: number;
  max_speed_divisor: number;
  max_spam_distance: number;
  singularity_check: bound_feature_settings;
  dribble_detection: bound_feature_settings;
  pulse_detection: bound_feature_settings;
  tuning: auto_spam_tuning_settings;
}

export interface manual_spam_settings {
  enabled: boolean;
  keybind: number;
  mode: feature_mode;
  notify: boolean;
  target_cps: number;
  parry_type: parry_type;
}

export interface esp_settings {
  enabled: boolean;
  names: boolean;
  names_color: string;
  ability_esp: boolean;
  ability_esp_keybind: number;
  ability_esp_mode: feature_mode;
  ability_esp_notify: boolean;
  ability_esp_color: string;
  distance: boolean;
  distance_color: string;
  layout: esp_layout;
}

export interface player_mods_settings {
  walkspeed_enabled: boolean;
  walkspeed: number;
  jump_power_enabled: boolean;
  jump_power: number;
  camera_fov_enabled: boolean;
  camera_fov_degrees: number;
  noclip_enabled: boolean;
  fly_enabled: boolean;
  fly_speed: number;
  spinbot_enabled: boolean;
  spinbot_speed: number;
}

export interface fastflag_settings {
  continuously_set_fastflags: boolean;
  fps_boost: boolean;
  gray_sky: boolean;
  force_region: boolean;
  lag_ball: boolean;
  disable_shadows: boolean;
  disable_shadows_value: number;
  hide_gui: boolean;
  ping_boost: boolean;
  low_quality: boolean;
  low_quality_value: number;
  display_roblox_fps: boolean;
  fps_ping_boost_streamable: boolean;
}

export interface universal_aimbot_settings {
  enabled: boolean;
  keybind: number;
  mode: feature_mode;
  notify: boolean;
  output_mode: universal_output_mode;
  aim_logic: universal_aim_logic;
  sticky_aim: boolean;
  dont_reacquire: boolean;
  team_check: boolean;
  wallcheck: boolean;
  health_check: boolean;
  render_bots: boolean;
  fov: number;
  range: number;
  smoothing_enabled: boolean;
  smoothness: number;
  smoothness_y: number;
  sensitivity: number;
  resolver: boolean;
  target_bone: universal_aim_part;
  airpart_enabled: boolean;
  air_target_bone: universal_aim_part;
  prediction_enabled: boolean;
  prediction_keybind: number;
  prediction_mode: feature_mode;
  prediction_notify: boolean;
  prediction_type: universal_prediction_type;
  prediction_math_mode: universal_prediction_math_mode;
  prediction_time_x: number;
  prediction_time_y: number;
  prediction_only_fov: boolean;
  prediction_point: boolean;
  prediction_point_color: string;
  dampen_fall: boolean;
  dampen_fall_multiplier: number;
  fall_multiplier_enabled: boolean;
  fall_multiplier_value: number;
  invert_fall: boolean;
  invert_fall_multiplier: number;
  shake_enabled: boolean;
  shake_keybind: number;
  shake_mode: feature_mode;
  shake_notify: boolean;
  shake_speed: number;
  shake_smoothness: number;
  shake_x: number;
  shake_y: number;
  show_fov_circle: boolean;
  fov_filled: boolean;
  fov_color: string;
  fov_glow: boolean;
  fov_glow_color: string;
  fov_glow_thickness: number;
}

export interface universal_silent_aim_settings {
  enabled: boolean;
  keybind: number;
  mode: feature_mode;
  notify: boolean;
  team_check: boolean;
  wallcheck: boolean;
  health_check: boolean;
  sticky_aim: boolean;
  render_bots: boolean;
  range: number;
  target_bone: universal_aim_part;
  resolver: boolean;
  prediction_enabled: boolean;
  prediction_type: universal_prediction_type;
  prediction_math_mode: universal_prediction_math_mode;
  prediction_time_x: number;
  prediction_time_y: number;
  show_fov_circle: boolean;
  fov: number;
  fov_filled: boolean;
  fov_color: string;
  fov_glow: boolean;
  fov_glow_color: string;
  redirect_hold_ms: number;
}

export interface universal_triggerbot_settings {
  enabled: boolean;
  keybind: number;
  mode: feature_mode;
  notify: boolean;
  delay_ms: number;
  release_ms: number;
  hitbox_multiplier: number;
  fov: number;
  fov_check: boolean;
  threshold: number;
  hitchance: number;
  team_check: boolean;
  wallcheck: boolean;
  forcefield_check: boolean;
  render_bots: boolean;
  target_bone: universal_aim_part;
  prediction_enabled: boolean;
  prediction_keybind: number;
  prediction_mode: feature_mode;
  prediction_notify: boolean;
  prediction_type: universal_prediction_type;
  prediction_math_mode: universal_prediction_math_mode;
  prediction_time_x: number;
  prediction_time_y: number;
  prediction_only_fov: boolean;
  prediction_point: boolean;
  prediction_point_color: string;
}

export interface universal_esp_settings {
  enabled: boolean;
  style: universal_esp_style;
  team_check: boolean;
  wallcheck: boolean;
  wallcheck_action: universal_wallcheck_action;
  render_bots: boolean;
  max_distance: number;
  visible_color: string;
  not_visible_color: string;
  box_enabled: boolean;
  box_type: universal_box_type;
  box_fill: boolean;
  box_fill_color: string;
  box_glow: boolean;
  box_glow_color: string;
  name: boolean;
  display_name: boolean;
  name_color: string;
  name_position: universal_esp_position;
  health_bar: boolean;
  health_bar_color: string;
  health_bar_position: universal_esp_position;
  health_text: boolean;
  health_text_color: string;
  health_text_position: universal_esp_position;
  distance: boolean;
  distance_color: string;
  distance_position: universal_esp_position;
  weapons: boolean;
  weapon_color: string;
  weapon_position: universal_esp_position;
  skeleton: boolean;
  skeleton_color: string;
  flags: boolean;
  flags_color: string;
  flags_position: universal_esp_position;
  tracers: boolean;
  tracer_color: string;
  tracer_origin: universal_tracer_origin;
  tracer_bezier: boolean;
  tracer_tension: number;
  tracer_thickness: number;
  origin_x: number;
  origin_y: number;
  china_hat: boolean;
  china_hat_color: string;
  indicator: boolean;
  indicator_color: string;
  sonar: boolean;
  sonar_color: string;
  sonar_base_radius: number;
  sonar_pulse_multiplier: number;
  sonar_thickness: number;
  chams: boolean;
  chams_color: string;
  glow: boolean;
  glow_color: string;
  glow_value: number;
  external_2_box_color: string;
  external_2_chams_color: string;
  external_2_glow_color: string;
  external_2_health_bar_color: string;
}

export interface universal_modifier_settings {
  binding: bound_feature_settings;
  value: number;
}

export interface universal_player_mods_settings {
  walkspeed: universal_modifier_settings;
  jump_power: universal_modifier_settings;
  camera_fov: universal_modifier_settings;
  noclip: bound_feature_settings;
  fly: universal_modifier_settings;
  spinbot: universal_modifier_settings;
}

export interface universal_fastflag_settings {
  continuously_set_fastflags: boolean;
  fps_boost: boolean;
  gray_sky: boolean;
  force_region: boolean;
  lag_ball: boolean;
  disable_shadows: boolean;
  disable_shadows_value: number;
  ping_boost: boolean;
  low_quality: boolean;
  low_quality_value: number;
  display_roblox_fps: boolean;
  fps_ping_boost_streamable: boolean;
}

export interface universal_settings {
  aimbot: universal_aimbot_settings;
  silent_aim: universal_silent_aim_settings;
  triggerbot: universal_triggerbot_settings;
  esp: universal_esp_settings;
  player_mods: universal_player_mods_settings;
  fastflags: universal_fastflag_settings;
}

export interface violence_district_combat_settings {
  auto_attack: boolean;
  attack_range: number;
  auto_parry: boolean;
  parry_range: number;
  parry_angle: number;
  parry_cooldown_ms: number;
  auto_skill_check: boolean;
  skill_check_tolerance: number;
  attack_key: number;
  parry_key: number;
  skill_check_key: number;
}

export interface violence_district_object_esp_settings {
  enabled: boolean;
  show_distance: boolean;
  max_distance: number;
  generators: boolean;
  gates: boolean;
  hooks: boolean;
  pallets: boolean;
  windows: boolean;
  generator_color: string;
  gate_color: string;
  hook_color: string;
  pallet_color: string;
  window_color: string;
  closest_hook: boolean;
  velocity_arrows: boolean;
  offscreen_arrows: boolean;
}

export interface violence_district_world_settings {
  object_esp: violence_district_object_esp_settings;
  crosshair: boolean;
  fullbright: boolean;
  no_fog: boolean;
  hide_skill_check_ui: boolean;
  third_person: boolean;
  shift_lock: boolean;
}

export interface violence_district_lab_settings {
  enabled: boolean;
  teleport_generator: boolean;
  teleport_gate: boolean;
  teleport_hook: boolean;
  auto_flee: boolean;
  flee_distance: number;
  hitbox_enabled: boolean;
  hitbox_size: number;
}

export interface violence_district_settings {
  aim: universal_aimbot_settings;
  player_esp: universal_esp_settings;
  player_mods: universal_player_mods_settings;
  combat: violence_district_combat_settings;
  world: violence_district_world_settings;
  lab: violence_district_lab_settings;
}

export interface ranked_tracker_settings {
  enabled: boolean;
  webhook_url: string;
}

export interface ball_stats_settings {
  targeting: boolean;
  targeting_color: string;
  speed: boolean;
  speed_color: string;
  peak_speed: boolean;
  peak_speed_color: string;
  distance: boolean;
  distance_color: string;
  dot: boolean;
  dot_color: string;
  curve_check: boolean;
  curve_check_color: string;
}

export interface misc_settings {
  display_fps: boolean;
  display_ping: boolean;
  stream_proof: boolean;
  stealth_mode: boolean;
  fast_loading: boolean;
  auto_select_game: boolean;
  menu_key_enabled: boolean;
  menu_keybind: number;
  menu_key_mode: feature_mode;
  menu_key_notify: boolean;
  staff_detection: boolean;
}

export interface app_settings {
  universal: universal_settings;
  violence_district: violence_district_settings;
  team_check: boolean;
  combat_logic_mode: combat_logic_mode;
  auto_parry: auto_parry_settings;
  triggerbot: triggerbot_settings;
  ability_triggerbot: ability_triggerbot_settings;
  auto_spam: auto_spam_settings;
  manual_spam: manual_spam_settings;
  ball_stats: ball_stats_settings;
  esp: esp_settings;
  player_mods: player_mods_settings;
  fastflags: fastflag_settings;
  ranked_tracker: ranked_tracker_settings;
  misc: misc_settings;
}

export interface affinity_status {
  requested: boolean;
  applied: boolean;
  affinity: number;
  error: string | null;
}

export interface streamproof_status {
  menu: affinity_status;
  overlay: affinity_status;
}

export interface app_state_dto {
  connection: connection_status;
  target_pid: number | null;
  target_path?: string | null;
  target_identity_verified?: boolean;
  target_version: string | null;
  selected_game: game_profile | null;
  profile_status: profile_status;
  profile_error: string | null;
  menu_open: boolean;
  error: string | null;
  settings: app_settings;
  streamproof: streamproof_status;
}

export type deep_partial<T> = {
  [key in keyof T]?: T[key] extends object ? deep_partial<T[key]> : T[key];
};

export type settings_patch = Partial<{
  universal: deep_partial<universal_settings>;
  violence_district: violence_district_settings;
  team_check: boolean;
  combat_logic_mode: combat_logic_mode;
  auto_parry: deep_partial<auto_parry_settings>;
  triggerbot: deep_partial<triggerbot_settings>;
  ability_triggerbot: deep_partial<ability_triggerbot_settings>;
  auto_spam: deep_partial<auto_spam_settings>;
  manual_spam: deep_partial<manual_spam_settings>;
  ball_stats: deep_partial<ball_stats_settings>;
  esp: deep_partial<esp_settings>;
  player_mods: deep_partial<player_mods_settings>;
  fastflags: deep_partial<fastflag_settings>;
  ranked_tracker: deep_partial<ranked_tracker_settings>;
  misc: deep_partial<misc_settings>;
}>;

export interface ball_telemetry_dto {
  ball_id: string | null;
  ball_name: string | null;
  target: string | null;
  target_state: string;
  local_player: string | null;
  real_ball: boolean;
  local_target: boolean;
  local_alive: boolean;
  snapshot_consistent: boolean;
  clash_ready: boolean;
  block_cooldown_known: boolean;
  block_cooldown_active: boolean;
  cooldown_rescue_available: boolean;
  cooldown_rescue_sent: boolean;
  position: vec3 | null;
  velocity: vec3 | null;
  reported_velocity_valid: boolean;
  speed: number | null;
  command_velocity: vec3 | null;
  command_speed: number | null;
  command_velocity_valid: boolean;
  derived_speed: number | null;
  reported_velocity_trusted: boolean;
  distance: number | null;
  time_to_impact_ms: number | null;
  conservative_tti_ms: number | null;
  approach_dot: number | null;
  curve_score: number | null;
  predicted_miss: number | null;
  stable_speed: number | null;
  closing_speed: number | null;
  trigger_distance: number | null;
  hard_trigger_distance: number | null;
  observation_age_ms: number | null;
  replication_interval_ms: number | null;
  lag_ball_compensated: boolean;
  motion_confidence: number | null;
  required_lead_ms: number | null;
  preferred_lead_ms: number | null;
  context_cushion_ms: number | null;
  timing_pressure: number | null;
  preferred_extra_distance: number | null;
  stationary_fallback: boolean;
  timing_reason: string;
  geometry_mode: string;
  pass_phase: string;
  humanizer_offset_studs: number | null;
  action_sequence: number | null;
  swept_contact: boolean;
  pass_generation: number;
  would_fire: boolean;
  decision: string;
  ping_ms: number | null;
  accuracy_roll: number | null;
  accuracy_chance: number | null;
  last_input_result: string | null;
  auto_curve_active: boolean;
  curve_multiplier: number | null;
  input_ack_state: string;
  input_retry_count: number;
  singularity_active: boolean;
  dribble_active: boolean;
  bounty_active: boolean;
  aerodynamic_slash_active: boolean;
  telekinesis_active: boolean;
  freeze_active: boolean;
  martyrdom_active: boolean;
  phantom_active: boolean;
  pulse_active: boolean;
  updated_at_ms: number;
}

export type combat_owner = "none" | "manual_spam" | "auto_spam" | "ability_triggerbot" | "triggerbot" | "auto_parry";

export interface combat_activity {
  auto_parry: boolean;
  triggerbot: boolean;
  ability_triggerbot: boolean;
  auto_spam: boolean;
  manual_spam: boolean;
  humanizer: boolean;
  auto_curve: boolean;
}

export interface combat_state_dto {
  owner: combat_owner;
  activity: combat_activity;
  detector_state: string;
  triggerbot_armed: boolean;
  ability_triggerbot_armed: boolean;
  auto_spam_armed: boolean;
  auto_parry_armed: boolean;
  triggerbot_pending_ms: number | null;
  ability_triggerbot_pending_ms: number | null;
  auto_spam_ball_window: number | null;
  auto_spam_target_window: number | null;
  combat_logic_mode: combat_logic_mode;
  source_targeted_ball_counter: number;
  source_auto_spam_reason: string;
  source_auto_spam_dynamic_distance: number | null;
  source_auto_spam_ping_scale: number | null;
  closest_player_distance: number | null;
  active_special_signal: string | null;
  manual_spam_actual_rps: number;
  auto_spam_actual_rps: number;
  manual_spam_dropped_pulses: number;
  auto_spam_dropped_pulses: number;
  last_action_source: combat_owner | null;
  last_input_result: string | null;
  updated_at_ms: number;
}

export interface player_mods_state_dto {
  status: string;
  foreground: boolean;
  walkspeed_applied: boolean;
  jump_power_applied: boolean;
  camera_fov_applied: boolean;
  noclip_applied: boolean;
  fly_applied: boolean;
  spinbot_applied: boolean;
  writes: number;
  last_error: string | null;
  updated_at_ms: number;
}

export interface viewport_sample_dto {
  generation: number;
  age_ms: number;
  x: number;
  y: number;
  width: number;
  height: number;
  anchor: vec2;
  anchor_mode: "captured" | "free";
}

export interface world_snapshot_dto {
  generation: number;
  sampled_at_ms: number;
  age_ms: number;
  player_count: number;
}

export interface control_intent_dto {
  generation: number;
  channel: string;
  viewport_generation: number;
  world_generation: number;
  age_ms: number;
  dropped: boolean;
}

export interface universal_state_dto {
  active: boolean;
  input_allowed: boolean;
  wallcheck_supported: boolean;
  visibility_capability: "scanning" | "ready" | "stale" | "overflow" | "unsupported";
  visibility_generation: number;
  visibility_age_ms: number | null;
  viewport_generation: number;
  viewport_age_ms: number | null;
  world_generation: number;
  world_age_ms: number | null;
  output_intent_age_ms: number | null;
  viewport_anchor_mode: "captured" | "free";
  viewport_sample: viewport_sample_dto | null;
  world_snapshot: world_snapshot_dto;
  control_intent: control_intent_dto | null;
  aimbot_active: boolean;
  aimbot_status: string;
  aimbot_target: string | null;
  aimbot_target_bone: universal_aim_part | null;
  aimbot_screen_distance: number | null;
  aimbot_prediction_point: vec2 | null;
  aimbot_input_result: string | null;
  silent_aim_active: boolean;
  silent_aim_status: string;
  silent_aim_target: string | null;
  silent_aim_redirect_point: vec3 | null;
  silent_aim_transaction_phase: string;
  silent_aim_input_replayed: boolean;
  silent_aim_part_redirected: boolean;
  silent_aim_restored: boolean;
  silent_aim_restore_error: string | null;
  triggerbot_active: boolean;
  triggerbot_status: string;
  triggerbot_target: string | null;
  triggerbot_prediction_point: vec2 | null;
  triggerbot_pending_ms: number | null;
  triggerbot_roll: number | null;
  triggerbot_input_result: string | null;
  esp_status: string;
  esp_players: number;
  updated_at_ms: number;
}

export interface runtime_lane_dto {
  samples: number;
  p50_us: number;
  p95_us: number;
  p99_us: number;
  deadline_misses: number;
}

export interface runtime_perf_dto {
  refresh_hz: number;
  control: runtime_lane_dto;
  render: runtime_lane_dto;
  maintenance: runtime_lane_dto;
  present_interval: runtime_lane_dto;
  present_fps: number;
  dropped_frames: number;
  coalesced_events: number;
  viewport_anchor_mode: string;
  viewport_generation: number;
  viewport_age_ms: number | null;
  trace_enabled: boolean;
  trace_events_buffered: number;
  updated_at_ms: number;
}

export type combat_v2_runtime_mode = "legacy" | "shadow" | "v2";

export type combat_v2_drop_reason =
  | "authentication_lost"
  | "focus_lost"
  | "frame_skew"
  | "inactive"
  | "input_blocked"
  | "invalid_prediction"
  | "invalid_process"
  | "invalid_viewport"
  | "menu_open"
  | "missing_capability"
  | "no_target"
  | "projectile_no_solution"
  | "projectile_unavailable"
  | "trajectory_unverified"
  | "viewport_stale"
  | "visibility_stale"
  | "world_stale";

export type combat_v2_shadow_reason =
  | "both_idle"
  | "legacy_only"
  | "match"
  | "part_mismatch"
  | "target_mismatch"
  | "v2_dropped"
  | "v2_only";

export interface runtime_trace_event_dto {
  sequence: number;
  lane: string;
  generation: number;
  elapsed_us: number;
  deadline_us: number;
  viewport_generation: number;
  viewport_age_ms: number | null;
  world_generation: number;
  world_age_ms: number | null;
  anchor_mode: string | null;
  target_locked: boolean | null;
  target_bone: string | null;
  aim_error_px: number | null;
  intent_age_ms: number | null;
  dropped: number;
  coalesced: number;
  combat_v2_mode: combat_v2_runtime_mode | null;
  combat_v2_drop_reason: combat_v2_drop_reason | null;
  shadow_aimbot: combat_v2_shadow_reason | null;
  shadow_trigger: combat_v2_shadow_reason | null;
  shadow_silent: combat_v2_shadow_reason | null;
}

export type violence_district_role = "lobby" | "survivor" | "killer" | "unknown";

export interface violence_district_state_dto {
  active: boolean;
  compatible_game: boolean;
  offset_compatible: boolean;
  roblox_build: string;
  place_id: number;
  universe_id: number;
  role: violence_district_role;
  map_name: string | null;
  player_count: number;
  ping_ms: number | null;
  equipped_item: string | null;
  active_animation: string | null;
  animation_mapping: string;
  qte_mapping: string;
  qte_active: boolean;
  qte_delta_degrees: number | null;
  object_count: number;
  nearest_threat: string | null;
  nearest_threat_distance: number | null;
  last_action: string | null;
  last_action_reason: string;
  runtime_status: string;
  input_dispatched: boolean;
  game_state_observed: boolean;
  world_status: string;
  world_error: string | null;
  unavailable_reason: string | null;
  updated_at_ms: number;
}

export type fastflag_preset = "fps_boost" | "gray_sky" | "force_region" | "lag_ball" | "disable_shadows" | "hide_gui" | "ping_boost" | "low_quality" | "display_roblox_fps" | "fps_ping_boost_streamable";

export interface fastflag_preset_state_dto {
  preset: fastflag_preset;
  key: keyof fastflag_settings;
  name: string;
  file: string;
  enabled: boolean;
  applied: boolean;
  error: string | null;
}

export interface fastflag_action_dto {
  action: string;
  preset: fastflag_preset | null;
  success: boolean;
  error: string | null;
}

export interface fastflag_state_dto {
  status: string;
  assets_ready: boolean;
  live_supported: boolean;
  target_version: string;
  rollback_status: string;
  presets: fastflag_preset_state_dto[];
  actions: fastflag_action_dto[];
  last_error: string | null;
  updated_at_ms: number;
}

export type ranked_phase = "unavailable" | "unsupported" | "lobby" | "match";

export interface ranked_tracker_state_dto {
  phase: ranked_phase;
  universe_id: number;
  place_id: number;
  selected_game: number;
  game_loaded: boolean;
  display_name: string;
  elo_status: string;
  elo_before: number | null;
  elo_after: number | null;
  elo_delta: number | null;
  player_count: number;
  stable_samples: number;
  match_samples: number;
  webhook_status: string;
  last_event: string | null;
  last_error: string | null;
  updated_at_ms: number;
}

export interface feature_notice_dto {
  label: string;
  enabled: boolean;
}

export interface notification_test_dto {
  title: string;
  description: string;
}

export interface workspace_scan_dto {
  generation: number;
  scanned_at_ms: number;
  total_nodes: number;
  direct_children: number;
  real_balls: number;
  truncated: boolean;
  errors: string[];
}

export interface workspace_node_dto {
  id: string;
  parent_id: string | null;
  name: string;
  class_name: string;
  path: string;
  depth: number;
  child_count: number;
  attributes: string[];
  real_ball: boolean;
  position: vec3 | null;
  velocity: vec3 | null;
}

export interface workspace_page_dto {
  generation: number;
  total: number;
  offset: number;
  nodes: workspace_node_dto[];
}

export type recorder_status = "idle" | "recording" | "finalizing" | "ready" | "error";

export interface recorder_state_dto {
  status: recorder_status;
  session_id: string | null;
  directory: string | null;
  started_at_ms: number | null;
  elapsed_ms: number;
  sample_count: number;
  event_count: number;
  death_count: number;
  bytes_written: number;
  dropped_samples: number;
  video_running: boolean;
  error: string | null;
}

export interface config_entry_dto {
  id: string;
  name: string;
  scope: "settings" | "universal" | "blade_ball" | "violence_district" | "bundle";
  profile: game_profile | null;
  modified_at_ms: number;
  size: number;
  version: number;
  auto_load: boolean;
}
