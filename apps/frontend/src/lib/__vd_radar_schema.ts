import type {
  radar_actor,
  radar_frame,
  radar_geometry,
  radar_metrics,
  radar_objective,
  radar_packet,
  radar_point,
  radar_special,
  vd_radar_settings
} from "./__vd_radar";
import { __radar_defaults } from "./__vd_radar";

type unknown_record = Record<string, unknown>;

function object_record(value: unknown): unknown_record | null {

  return typeof value === "object" && value !== null && !Array.isArray(value) ? (value as unknown_record) : null;

}

function finite_number(value: unknown, minimum = -1_000_000, maximum = 1_000_000): value is number {

  return typeof value === "number" && Number.isFinite(value) && value >= minimum && value <= maximum;

}

function safe_integer(value: unknown, minimum = 0, maximum = Number.MAX_SAFE_INTEGER): value is number {

  return Number.isSafeInteger(value) && (value as number) >= minimum && (value as number) <= maximum;

}

function text_value(value: unknown, maximum = 512): value is string {

  return typeof value === "string" && value.length <= maximum;

}

function source_value(value: unknown): value is string {

  return typeof value === "string" && value.length > 0 && value.length <= 32 && /^[0-9a-f]+$/i.test(value);

}

function nullable_number(value: unknown, minimum = -1_000_000, maximum = 1_000_000): value is number | null {

  return value === null || finite_number(value, minimum, maximum);

}

function nullable_integer(value: unknown, maximum = Number.MAX_SAFE_INTEGER): value is number | null {

  return value === null || safe_integer(value, 0, maximum);

}

function point_value(value: unknown): value is radar_point {

  return Array.isArray(value) && value.length === 3 && value.every((item) => finite_number(item));

}

function tuple_value(value: unknown, length: number): value is number[] {

  return Array.isArray(value) && value.length === length && value.every((item) => finite_number(item));

}

function parse_list<T>(value: unknown, maximum: number, parse: (item: unknown) => T | null): T[] | null {

  if (!Array.isArray(value) || value.length > maximum) return null;
  const result: T[] = [];
  for (const item of value) {
    const parsed = parse(item);
    if (parsed === null) return null;
    result.push(parsed);
  }
  return result;

}

function parse_actor(value: unknown): radar_actor | null {

  const actor = object_record(value);
  if (
    !actor ||
    !text_value(actor.id, 160) ||
    !source_value(actor.source) ||
    !(
      actor.user_id === undefined ||
      actor.user_id === "" ||
      (typeof actor.user_id === "string" && /^[0-9]{1,20}$/.test(actor.user_id))
    ) ||
    !safe_integer(actor.generation, 1) ||
    !safe_integer(actor.sampled_at_ms, 1) ||
    !text_value(actor.name, 256) ||
    !["survivor", "killer", "unknown"].includes(actor.role as string) ||
    !point_value(actor.position) ||
    !(actor.forward === null || tuple_value(actor.forward, 2)) ||
    !["alive", "injured", "downed", "carried", "hooked", "unknown"].includes(actor.life as string) ||
    !(actor.status === null || text_value(actor.status, 512)) ||
    !(actor.item === null || text_value(actor.item, 256)) ||
    !Array.isArray(actor.bones) ||
    actor.bones.length > 32 ||
    !actor.bones.every((bone) => tuple_value(bone, 6)) ||
    !(actor.head === null || point_value(actor.head))
  )
    return null;
  return actor as unknown as radar_actor;

}

function parse_objective(value: unknown): radar_objective | null {

  const objective = object_record(value);
  if (
    !objective ||
    !text_value(objective.id, 160) ||
    !source_value(objective.source) ||
    !safe_integer(objective.generation, 1) ||
    !safe_integer(objective.sampled_at_ms, 1) ||
    !(objective.number === null || objective.number === undefined || safe_integer(objective.number, 0, 10_000)) ||
    !["generator", "pallet", "window", "gate", "hook", "hatch"].includes(objective.kind as string) ||
    !point_value(objective.position) ||
    !nullable_number(objective.progress, 0, 1) ||
    !nullable_integer(objective.repairing) ||
    !nullable_integer(objective.kicks) ||
    !(objective.paused === null || typeof objective.paused === "boolean") ||
    !(objective.trend === null || ["rising", "falling", "steady"].includes(objective.trend as string)) ||
    !(objective.dropped === null || typeof objective.dropped === "boolean")
  )
    return null;
  return objective as unknown as radar_objective;

}

function parse_special(value: unknown): radar_special | null {

  const special = object_record(value);
  if (
    !special ||
    !text_value(special.id, 160) ||
    !source_value(special.source) ||
    !safe_integer(special.generation, 1) ||
    !safe_integer(special.sampled_at_ms, 1) ||
    !["chase", "hazard", "scp"].includes(special.kind as string) ||
    !text_value(special.label, 256) ||
    special.label.length === 0 ||
    !["neutral", "unknown"].includes(special.allegiance as string) ||
    !point_value(special.position)
  )
    return null;
  return special as unknown as radar_special;

}

function parse_settings(value: unknown): vd_radar_settings | null {

  const raw = object_record(value);
  if (!raw) return null;
  if (
    [
      "enabled",
      "locked",
      "protected",
      "range",
      "auto_floor",
      "floor_y",
      "style",
      "names",
      "objectives",
      "x",
      "y",
      "width",
      "height"
    ].some((key) => !(key in raw))
  )
    return null;
  const settings = { ...__radar_defaults, ...raw };
  const layers   = ["players", "generators", "pallets", "windows", "gates", "specials"];
  if (
    !["chase", "explore"].includes(settings.view) ||
    !["north", "player", "camera"].includes(settings.orientation) ||
    !["all", "killer", "survivor", "selected"].includes(settings.player_filter) ||
    ![
      settings.players,
      settings.generators,
      settings.pallets,
      settings.windows,
      settings.gates,
      settings.hooks,
      settings.hatch,
      settings.specials,
      settings.incomplete_only,
      settings.standing_only,
      settings.terrain,
      settings.distances
    ].every((v) => typeof v === "boolean") ||
    !Array.isArray(settings.selected_players) ||
    settings.selected_players.length > 256 ||
    !settings.selected_players.every((id) => typeof id === "string" && /^[0-9]{1,20}$/.test(id)) ||
    new Set(settings.selected_players).size !== settings.selected_players.length ||
    !(
      settings.pinned_player === "" ||
      (typeof settings.pinned_player === "string" && /^[0-9]{1,20}$/.test(settings.pinned_player))
    ) ||
    !Array.isArray(settings.quick_layers) ||
    settings.quick_layers.length !== 3 ||
    new Set(settings.quick_layers).size !== 3 ||
    !settings.quick_layers.every((layer) => layers.includes(layer))
  )
    return null;
  if (
    !settings ||
    typeof settings.enabled !== "boolean" ||
    typeof settings.locked !== "boolean" ||
    typeof settings.protected !== "boolean" ||
    !finite_number(settings.range, 20, 1_000) ||
    typeof settings.auto_floor !== "boolean" ||
    !finite_number(settings.floor_y, -100_000, 100_000) ||
    !["markers", "characters"].includes(settings.style as string) ||
    typeof settings.names !== "boolean" ||
    typeof settings.objectives !== "boolean" ||
    !safe_integer(settings.x, -65_536, 65_536) ||
    !safe_integer(settings.y, -65_536, 65_536) ||
    !safe_integer(settings.width, 240, 1_200) ||
    !safe_integer(settings.height, 280, 1_200)
  )
    return null;
  return settings as unknown as vd_radar_settings;

}

function parse_frame(value: unknown): radar_frame | null {

  const frame = object_record(value);
  if (
    !frame ||
    !safe_integer(frame.sequence) ||
    !safe_integer(frame.epoch) ||
    !safe_integer(frame.sampled_at_ms) ||
    !text_value(frame.map_key, 64) ||
    !(frame.camera_forward === null || tuple_value(frame.camera_forward, 2)) ||
    !safe_integer(frame.geometry_revision) ||
    !text_value(frame.geometry_cache_key, 64) ||
    !nullable_integer(frame.geometry_age_ms) ||
    typeof frame.geometry_cached !== "boolean" ||
    !nullable_number(frame.floor_y, -100_000, 100_000) ||
    !Array.isArray(frame.levels) ||
    frame.levels.length > 256 ||
    !frame.levels.every((level) => finite_number(level, -100_000, 100_000)) ||
    !(frame.local === null || parse_actor(frame.local)) ||
    !text_value(frame.note, 512) ||
    !safe_integer(frame.dropped_requests)
  )
    return null;
  const actors     = parse_list(frame.actors, 256, parse_actor);
  const objectives = parse_list(frame.objectives, 4_096, parse_objective);
  const specials   = parse_list(frame.specials, 256, parse_special);
  if (!actors || !objectives || !specials) return null;
  if (frame.local !== null && (!frame.epoch || !frame.sampled_at_ms)) return null;
  return { ...frame, local: frame.local as radar_actor | null, actors, objectives, specials } as radar_frame;

}

function parse_metrics(value: unknown): radar_metrics | null {

  const metrics = object_record(value);
  if (
    !metrics ||
    !safe_integer(metrics.received_at_ms) ||
    !finite_number(metrics.observed_for_ms, 10_000, 60_000) ||
    !(metrics.refresh_hz === null || finite_number(metrics.refresh_hz, 1, 2_000))
  )
    return null;
  for (const name of [
    "raf_fps",
    "interval_p50_us",
    "interval_p95_us",
    "render_p95_us",
    "request_p95_us",
    "present_fps",
    "present_p50_us",
    "present_p95_us",
    "control_p95_us",
    "maintenance_p95_us",
    "snapshot_age_p95_ms"
  ] as const) {
    if (!finite_number(metrics[name], 0, 10_000_000)) return null;
  }
  if (!safe_integer(metrics.stale_frames, 0, 100_000_000) || !safe_integer(metrics.dropped_frames, 0, 100_000_000))
    return null;
  return metrics as unknown as radar_metrics;

}

/**begin validate current radar packet */
export function parse_radar_packet(value: unknown): radar_packet | null {

  const packet = object_record(value);
  if (!packet) return null;
  const settings     = parse_settings(packet.settings);
  const frame        = parse_frame(packet.frame);
  const window_state = object_record(packet.window);
  const capture      = object_record(window_state?.capture);
  const metrics      = packet.metrics === null ? null : parse_metrics(packet.metrics);
  if (
    !settings ||
    !frame ||
    !window_state ||
    !capture ||
    typeof window_state.visible !== "boolean" ||
    !(window_state.error === null || text_value(window_state.error, 1_024)) ||
    typeof capture.requested !== "boolean" ||
    typeof capture.applied !== "boolean" ||
    !safe_integer(capture.affinity) ||
    !(capture.error === null || text_value(capture.error, 1_024)) ||
    !(packet.refresh_hz === null || finite_number(packet.refresh_hz, 1, 2_000))
  )
    return null;
  return { settings, window: window_state, frame, refresh_hz: packet.refresh_hz, metrics } as radar_packet;

}

/**begin validate observed geometry */
export function parse_radar_geometry(value: unknown): radar_geometry | null {

  const geometry = object_record(value);
  if (
    !geometry ||
    !safe_integer(geometry.epoch, 1) ||
    !safe_integer(geometry.revision, 1) ||
    !safe_integer(geometry.sampled_at_ms, 1) ||
    !finite_number(geometry.floor_y, -100_000, 100_000) ||
    !text_value(geometry.map_key, 64) ||
    !text_value(geometry.cache_key, 64) ||
    typeof geometry.cached !== "boolean" ||
    !Array.isArray(geometry.levels) ||
    geometry.levels.length > 256 ||
    !geometry.levels.every((level) => finite_number(level, -100_000, 100_000)) ||
    !tuple_value(geometry.bounds, 4) ||
    geometry.bounds[2]! <= geometry.bounds[0]! ||
    geometry.bounds[3]! <= geometry.bounds[1]! ||
    !Array.isArray(geometry.walls) ||
    geometry.walls.length > 40_000 ||
    !geometry.walls.every((wall) => tuple_value(wall, 4)) ||
    !Array.isArray(geometry.surfaces) ||
    geometry.surfaces.length > 30_000 ||
    !geometry.surfaces.every((surface) => tuple_value(surface, 6)) ||
    (geometry.raised_surfaces !== undefined &&
      (!Array.isArray(geometry.raised_surfaces) ||
        geometry.surfaces.length + geometry.raised_surfaces.length > 30_000 ||
        !geometry.raised_surfaces.every(
          (surface) => tuple_value(surface, 7) && finite_number(surface[6], 0.6, 5.01)
        ))) ||
    typeof geometry.partial !== "boolean" ||
    typeof geometry.truncated !== "boolean"
  )
    return null;
  if (
    geometry.ghost_levels !== undefined &&
    (!Array.isArray(geometry.ghost_levels) ||
      geometry.ghost_levels.length > 2 ||
      !geometry.ghost_levels.every((value) => {

        const level = object_record(value);
        return (

          !!level &&
          finite_number(level.floor_y, -100_000, 100_000) &&
          Array.isArray(level.walls) &&
          level.walls.length <= 8_000 &&
          level.walls.every((wall) => tuple_value(wall, 4)) &&
          typeof level.truncated === "boolean"

        );

      }))
  )
    return null;
  if (geometry.mesh_top_y !== undefined && !nullable_number(geometry.mesh_top_y)) return null;
  let vertex_count = 0;
  let index_count  = 0;
  for (const layer of ["mesh", "roof"] as const) {
    const vertices = geometry[`${layer}_vertices`];
    const indices  = geometry[`${layer}_indices`];
    if (vertices === undefined && indices === undefined) continue;
    if (!Array.isArray(vertices) || !Array.isArray(indices)) return null;
    vertex_count += vertices.length;
    index_count += indices.length;
    if (
      vertex_count > 150_000 ||
      index_count > 300_000 ||
      !vertices.every(point_value) ||
      indices.length % 3 !== 0 ||
      !indices.every((index) => safe_integer(index, 0, vertices.length - 1))
    )
      return null;
  }
  return geometry as unknown as radar_geometry;

}
