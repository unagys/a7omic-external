export type connection_status = "searching" | "attached" | "error" | "stopped";
export type feature_mode = "hold" | "toggle";
export type parry_type = "keyboard" | "mouse";
export type curve_mode = "random" | "accelerated" | "backwards" | "high";
export type anti_phantom_mode = "delay" | "suppress";
export type combat_logic_mode = "modern" | "external_2";
export type esp_layout = "combined" | "external_2";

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
  fps_boost: boolean;
  gray_sky: boolean;
  force_region: boolean;
  lag_ball: boolean;
  disable_shadows: boolean;
  hide_gui: boolean;
  ping_boost: boolean;
  low_quality: boolean;
  display_roblox_fps: boolean;
  fps_ping_boost_streamable: boolean;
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
  target_version: string | null;
  menu_open: boolean;
  error: string | null;
  settings: app_settings;
  streamproof: streamproof_status;
}

export type deep_partial<T> = {
  [key in keyof T]?: T[key] extends object ? deep_partial<T[key]> : T[key];
};

export type settings_patch = Partial<{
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
  block_cooldown_active: boolean;
  cooldown_rescue_sent: boolean;
  position: vec3 | null;
  velocity: vec3 | null;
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
  video_running: boolean;
  error: string | null;
}

export interface config_entry_dto {
  name: string;
  modified_at_ms: number;
  size: number;
  auto_load: boolean;
}
