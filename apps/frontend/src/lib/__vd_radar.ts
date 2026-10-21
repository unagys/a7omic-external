export { parse_radar_geometry, parse_radar_packet } from "./__vd_radar_schema";

export type radar_layer = "players" | "generators" | "pallets" | "windows" | "gates" | "specials";

export type vd_radar_settings = {
  enabled: boolean;
  locked: boolean;
  protected: boolean;
  range: number;
  auto_floor: boolean;
  floor_y: number;
  style: "markers" | "characters";
  names: boolean;
  objectives: boolean;
  view: "chase" | "explore";
  orientation: "north" | "player" | "camera";
  players: boolean;
  player_filter: "all" | "killer" | "survivor" | "selected";
  selected_players: string[];
  pinned_player: string;
  generators: boolean;
  pallets: boolean;
  windows: boolean;
  gates: boolean;
  hooks: boolean;
  hatch: boolean;
  specials: boolean;
  incomplete_only: boolean;
  standing_only: boolean;
  terrain: boolean;
  distances: boolean;
  quick_layers: [radar_layer, radar_layer, radar_layer];
  x: number;
  y: number;
  width: number;
  height: number;
};

export const __radar_defaults: vd_radar_settings = {

  enabled: false,
  locked: true,
  protected: true,
  range: 160,
  auto_floor: true,
  floor_y: 0,
  style: "markers",
  names: false,
  objectives: true,
  view: "chase",
  orientation: "camera",
  players: true,
  player_filter: "all",
  selected_players: [],
  pinned_player: "",
  generators: true,
  pallets: true,
  windows: true,
  gates: true,
  hooks: true,
  hatch: true,
  specials: true,
  incomplete_only: false,
  standing_only: false,
  terrain: true,
  distances: true,
  quick_layers: ["players", "generators", "pallets"],
  x: 40,
  y: 140,
  width: 280,
  height: 280

};

export const __radar_height_scale = 1.7;

export type radar_point = [number, number, number];

const __motion_max_lead_ms = 32;
const __motion_max_speed   = 300;

function motion_ratio(previous_at: number, current_at: number, now: number): number {

  if (
    ![previous_at, current_at, now].every(Number.isFinite) ||
    previous_at <= 0 ||
    current_at <= previous_at ||
    now <= current_at
  )
    return 0;
  const interval = current_at - previous_at;
  return Math.min(now - current_at, interval, __motion_max_lead_ms) / interval;

}

/**begin next-frame position */
export function predict_point(
  previous: radar_point,
  current: radar_point,
  previous_at: number,
  current_at: number,
  now: number
): radar_point {

  if (![...previous, ...current].every(Number.isFinite)) return current;
  const interval = current_at - previous_at;
  const distance = Math.hypot(current[0] - previous[0], current[1] - previous[1], current[2] - previous[2]);
  const ratio    = motion_ratio(previous_at, current_at, now);

  if (!ratio || !Number.isFinite(distance) || (distance * 1_000) / interval > __motion_max_speed) return current;
  return [
    current[0] + (current[0] - previous[0]) * ratio,
    current[1] + (current[1] - previous[1]) * ratio,
    current[2] + (current[2] - previous[2]) * ratio
  ];

}

/**begin next-frame heading */
export function predict_direction(
  previous: [number, number] | null,
  current: [number, number] | null,
  previous_at: number,
  current_at: number,
  now: number
): [number, number] | null {

  if (!previous || !current || ![...previous, ...current].every(Number.isFinite)) return current;
  const ratio = motion_ratio(previous_at, current_at, now);
  if (!ratio) return current;
  const x      = current[0] + (current[0] - previous[0]) * ratio;
  const z      = current[1] + (current[1] - previous[1]) * ratio;
  const length = Math.hypot(x, z);
  return Number.isFinite(length) && length > 0.0001 ? [x / length, z / length] : current;

}

export type radar_actor = {
  id: string;
  user_id?: string;
  source: string;
  generation: number;
  sampled_at_ms: number;
  name: string;
  role: "survivor" | "killer" | "unknown";
  position: radar_point;
  forward: [number, number] | null;
  life: "alive" | "injured" | "downed" | "carried" | "hooked" | "unknown";
  status?: string | null;
  item: string | null;
  bones: [number, number, number, number, number, number][];
  head: radar_point | null;
};

export type radar_objective = {
  id: string;
  source: string;
  generation: number;
  sampled_at_ms: number;
  number?: number | null;
  kind: "generator" | "pallet" | "window" | "gate" | "hook" | "hatch";
  position: radar_point;
  progress: number | null;
  repairing: number | null;
  kicks: number | null;
  paused: boolean | null;
  trend: "rising" | "falling" | "steady" | null;
  dropped: boolean | null;
};

export type radar_special = {
  id: string;
  source: string;
  generation: number;
  sampled_at_ms: number;
  kind: "chase" | "hazard" | "scp";
  label: string;
  allegiance: "neutral" | "unknown";
  position: radar_point;
};

export type radar_ghost_level = {
  floor_y: number;
  walls: [number, number, number, number][];
  truncated: boolean;
};

export type radar_geometry = {
  epoch: number;
  revision: number;
  sampled_at_ms: number;
  map_key: string;
  cache_key: string;
  cached: boolean;
  floor_y: number;
  levels: number[];
  bounds: [number, number, number, number];
  walls: [number, number, number, number][];
  surfaces: [number, number, number, number, number, number][];
  raised_surfaces?: [number, number, number, number, number, number, number][];
  mesh_vertices?: radar_point[];
  mesh_indices?: number[];
  roof_vertices?: radar_point[];
  roof_indices?: number[];
  ghost_levels?: radar_ghost_level[];
  mesh_top_y?: number | null;
  partial: boolean;
  truncated: boolean;
};

export type radar_map = Omit<
  radar_geometry,
  | "walls"
  | "surfaces"
  | "raised_surfaces"
  | "mesh_vertices"
  | "mesh_indices"
  | "roof_vertices"
  | "roof_indices"
  | "ghost_levels"
> & {
  wall_count?: number;
  surface_count?: number;
  raised_count?: number;
  mesh_count?: number;
  roof_count?: number;
  ghost_count?: number;
};

/**begin retain current map while the next revision is drawing */
export function map_fresh(frame: radar_frame, geometry: radar_map, now: number): boolean {

  if (
    !frame_fresh(frame, now) ||
    geometry.epoch !== frame.epoch ||
    ((!!geometry.map_key || !!frame.map_key) && geometry.map_key !== frame.map_key) ||
    frame.floor_y === null ||
    Math.abs(geometry.floor_y - frame.floor_y) > 0.01 ||
    !frame.geometry_revision ||
    geometry.revision > frame.geometry_revision
  )
    return false;
  if (geometry.cached) return !!frame.map_key && geometry.map_key === frame.map_key;
  const source_age      = now - geometry.sampled_at_ms;
  const observation_age = (frame.geometry_age_ms ?? Infinity) + now - frame.sampled_at_ms;
  return (

    observation_age >= 0 &&
    observation_age <= 2_000 &&
    source_age >= 0 &&
    (geometry.revision === frame.geometry_revision || source_age <= 2_000)

  );

}

export type radar_frame = {
  sequence: number;
  epoch: number;
  sampled_at_ms: number;
  map_key: string;
  camera_forward: [number, number] | null;
  geometry_revision: number;
  geometry_cache_key: string;
  geometry_age_ms: number | null;
  geometry_cached: boolean;
  floor_y: number | null;
  levels: number[];
  local: radar_actor | null;
  actors: radar_actor[];
  objectives: radar_objective[];
  specials: radar_special[];
  note: string;
  dropped_requests: number;
};

export type radar_metrics = {
  received_at_ms: number;
  observed_for_ms: number;
  refresh_hz: number | null;
  raf_fps: number;
  interval_p50_us: number;
  interval_p95_us: number;
  render_p95_us: number;
  request_p95_us: number;
  present_fps: number;
  present_p50_us: number;
  present_p95_us: number;
  control_p95_us: number;
  maintenance_p95_us: number;
  snapshot_age_p95_ms: number;
  stale_frames: number;
  dropped_frames: number;
};

export type radar_packet = {
  settings: vd_radar_settings;
  window: {
    visible: boolean;
    error: string | null;
    capture: { requested: boolean; applied: boolean; affinity: number; error: string | null };
  };
  frame: radar_frame;
  refresh_hz: number | null;
  metrics: radar_metrics | null;
};

/**begin map transform */
export function map_point(
  point: radar_point,
  center: radar_point,
  width: number,
  height: number,
  range: number
): [number, number] {

  const scale = Math.max(width, height) / (range * 2);
  return [width / 2 + (point[0] - center[0]) * scale, height / 2 + (point[2] - center[2]) * scale];

}

/**begin floor relation */
export function floor_relation(y: number, floor_y: number): "above" | "below" | "same" {

  const relative = y - floor_y;
  return relative > 7 ? "above" : relative < -1 ? "below" : "same";

}

/**begin fresh map frame */
export function frame_fresh(frame: radar_frame, now: number): boolean {

  return (

    frame.local !== null &&
    frame.epoch > 0 &&
    frame.sampled_at_ms > 0 &&
    now >= frame.sampled_at_ms &&
    now - frame.sampled_at_ms <= 750

  );

}

/**begin adjacent map floor */
export function adjacent_floor(levels: readonly number[], current: number, direction: -1 | 1): number | null {

  const candidates = levels.filter((level) => Number.isFinite(level) && (level - current) * direction > 0.5);
  return candidates.length ? (direction > 0 ? Math.min(...candidates) : Math.max(...candidates)) : null;

}

/**begin current marker source */
export function marker_fresh(
  marker: { source: string; generation: number; sampled_at_ms: number },
  now: number,
  maximum_age: number
): boolean {

  return (

    marker.source.length > 0 &&
    marker.source.length <= 32 &&
    /^[0-9a-f]+$/i.test(marker.source) &&
    Number.isSafeInteger(marker.generation) &&
    marker.generation > 0 &&
    Number.isSafeInteger(marker.sampled_at_ms) &&
    marker.sampled_at_ms > 0 &&
    now >= marker.sampled_at_ms &&
    now - marker.sampled_at_ms <= maximum_age

  );

}

/**begin minimap heading */
export function map_angle(
  settings: vd_radar_settings,
  local: radar_actor,
  camera_forward: [number, number] | null = null
): number {

  const forward =
    settings.orientation === "camera" ? camera_forward : settings.orientation === "player" ? local.forward : null;
  return settings.view === "chase" && forward ? -Math.PI / 2 - Math.atan2(forward[1], forward[0]) : 0;

}

/**begin minimap projection */
export function isometric_point(point: radar_point): [number, number] {

  return [
    (point[0] - point[2]) / Math.SQRT2,
    (point[0] + point[2]) / Math.sqrt(6) - point[1] * Math.sqrt(2 / 3) * __radar_height_scale
  ];

}

/**begin minimap projection */
export function radar_point_at(
  point: radar_point,
  local: radar_actor,
  width: number,
  height: number,
  settings: vd_radar_settings,
  camera_forward: [number, number] | null = null
): [number, number] {

  const angle = map_angle(settings, local, camera_forward);
  const scale = Math.min(width, height) / (2 * settings.range);
  const dx    = point[0] - local.position[0];
  const dz    = point[2] - local.position[2];
  if (settings.view === "explore") {
    const [x, y] = isometric_point([dx, point[1] - local.position[1], dz]);
    return [width / 2 + x * scale, height / 2 + y * scale];
  }
  return [
    width / 2 + (dx * Math.cos(angle) - dz * Math.sin(angle)) * scale,
    height / 2 + (dx * Math.sin(angle) + dz * Math.cos(angle)) * scale
  ];

}

/**begin player layer selection */
export function actor_visible(actor: radar_actor, settings: vd_radar_settings): boolean {

  return (

    settings.players &&
    (settings.player_filter === "all" ||
      settings.player_filter === actor.role ||
      (settings.player_filter === "selected" && !!actor.user_id && settings.selected_players.includes(actor.user_id)))

  );

}

/**begin objective layer selection */
export function objective_visible(object: radar_objective, settings: vd_radar_settings): boolean {

  const layer = {

    generator: "generators",
    pallet: "pallets",
    window: "windows",
    gate: "gates",
    hook: "hooks",
    hatch: "hatch"

  } as const;
  return (

    settings.objectives &&
    settings[layer[object.kind]] &&
    !(object.kind === "generator" && settings.incomplete_only && object.progress !== null && object.progress >= 1) &&
    !(object.kind === "pallet" && settings.standing_only && object.dropped === true)

  );

}

/**begin quick layer assignment */
export function assign_layer(
  slots: vd_radar_settings["quick_layers"],
  index: number,
  layer: radar_layer
): vd_radar_settings["quick_layers"] {

  const next: vd_radar_settings["quick_layers"] = [...slots];
  const other                                   = next.indexOf(layer);
  if (other >= 0) next[other] = next[index]!;
  next[index] = layer;
  return next;

}
