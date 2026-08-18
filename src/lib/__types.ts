export type connection_status = "searching" | "attached" | "error" | "stopped";

export interface aimbot_settings {
  enabled: boolean;
  show_fov: boolean;
  fov_radius: number;
  smoothing: number;
  aim_target: number;
  aim_method: number;
  aimbot_key: number;
}

export interface esp_settings {
  enabled: boolean;
  boxes: boolean;
  names: boolean;
  distance: boolean;
  health_bar: boolean;
  snaplines: boolean;
  snaplines_origin: number;
  snaplines_destination: number;
  snaplines_style: number;
  snaplines_thickness: number;
  snaplines_outline: boolean;
  skeleton: boolean;
  skeleton_thickness: number;
  skeleton_outline: boolean;
  dead_check: boolean;
}

export interface exploit_settings {
  animation_changer: boolean;
  idle_animation: number;
  run_animation: number;
  walk_animation: number;
  jump_animation: number;
  fall_animation: number;
  climb_animation: number;
  swim_animation: number;
}

export interface local_settings {
  speed_enabled: boolean;
  walk_speed: number;
  jump_enabled: boolean;
  jump_power: number;
  desync_enabled: boolean;
}

export interface misc_settings {
  stream_proof: boolean;
}

export interface app_settings {
  team_check: boolean;
  aimbot: aimbot_settings;
  esp: esp_settings;
  exploits: exploit_settings;
  local: local_settings;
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

export type settings_patch = Partial<{
  team_check: boolean;
  aimbot: Partial<aimbot_settings>;
  esp: Partial<esp_settings>;
  exploits: Partial<exploit_settings>;
  local: Partial<local_settings>;
  misc: Partial<misc_settings>;
}>;
