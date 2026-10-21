import {
  isometric_point,
  floor_relation,
  frame_fresh,
  map_fresh,
  map_angle,
  predict_direction,
  predict_point,
  radar_point_at,
  actor_visible,
  objective_visible,
  marker_fresh,
  type radar_actor,
  type radar_map,
  type radar_objective,
  type radar_packet,
  type radar_special,
  type vd_radar_settings
} from "./__vd_radar";

export type radar_bitmap = {
  image: ImageBitmap;
  explore?: ImageBitmap | undefined;
  explore_bounds?: [number, number, number, number] | undefined;
  explore_error?: string | undefined;
  geometry: radar_map;
  epoch: number;
  resolution: number;
};

export type radar_icon =
  | "local"
  | "player"
  | "killer"
  | "generator"
  | "pallet"
  | "window"
  | "gate"
  | "hook"
  | "hatch"
  | "chase"
  | "hazard"
  | "scp";

export type radar_resources = {
  avatar_stroke?: boolean | undefined;
  icons: Partial<Record<radar_icon, ImageBitmap>>;
  avatars: Map<string, ImageBitmap>;
};

const __colors = {

  survivor: "#9ad6e5",
  killer: "#ef777d",
  unknown: "#a6a7a5",
  injured: "#cbbca1",
  generator: "#efc56f",
  pallet: "#90c6a5",
  window: "#87b9d2",
  gate: "#e1ded3",
  hook: "#c2a0cf",
  hatch: "#c4bc96",
  chase: "#9ac8ca",
  hazard: "#d8a29c",
  scp: "#b7a5c8"

} as const;

const __shapes = new WeakMap<HTMLCanvasElement, { width: number; height: number; path: Path2D }>();
const __views  = new WeakMap<
  HTMLCanvasElement,
  { local: radar_actor; settings: vd_radar_settings; camera_forward: [number, number] | null; cache_key: string }
>();

function minimap_shape(canvas: HTMLCanvasElement, width: number, height: number): Path2D {

  const cached = __shapes.get(canvas);
  if (cached?.width === width && cached.height === height) return cached.path;
  const size = Math.min(width, height) - 10;
  const path = new Path2D();
  path.arc(width / 2, height / 2, size / 2, 0, Math.PI * 2);
  path.closePath();
  __shapes.set(canvas, { width, height, path });
  return path;

}

function direction_cone(context: CanvasRenderingContext2D, actor: radar_actor, x: number, y: number, radius: number) {

  if (!actor.forward) return;
  const angle = Math.atan2(actor.forward[1], actor.forward[0]);
  const light = context.createRadialGradient(x, y, 0, x, y, radius);
  light.addColorStop(0, "#dddde42c");
  light.addColorStop(0.8, "#b7b7c419");
  light.addColorStop(1, "#b7b7c400");
  context.fillStyle = light;
  context.beginPath();
  context.moveTo(x, y);
  context.arc(x, y, radius, angle - 0.58, angle + 0.58);
  context.closePath();
  context.fill();

}

function chevron(context: CanvasRenderingContext2D, x: number, y: number, above: boolean) {

  const tip = above ? -3 : 3;
  context.beginPath();
  context.moveTo(x - 3, y - tip);
  context.lineTo(x, y + tip);
  context.lineTo(x + 3, y - tip);
  context.stroke();

}

function marker_position(x: number, y: number, width: number, height: number, padding = 18) {

  const dx      = x - width / 2;
  const dy      = y - height / 2;
  const size    = Math.min(width, height) - 10;
  const radius  = Math.max(1, size / 2 - padding);
  const extent  = Math.hypot(dx, dy) / radius;
  const divisor = Math.max(1, extent);
  return { x: width / 2 + dx / divisor, y: height / 2 + dy / divisor, edge: extent > 1, angle: Math.atan2(dy, dx) };

}

function draw_image(context: CanvasRenderingContext2D, image: CanvasImageSource, x: number, y: number, size: number) {

  context.drawImage(image, x - size / 2, y - size / 2, size, size);

}

function draw_avatar(
  context: CanvasRenderingContext2D,
  image: CanvasImageSource,
  x: number,
  y: number,
  size: number,
  color: string,
  stroke: boolean
) {

  context.save();
  context.beginPath();
  context.arc(x, y, size / 2, 0, Math.PI * 2);
  context.clip();
  context.drawImage(image, x - size / 2, y - size / 2, size, size);
  context.restore();
  if (!stroke) return;
  context.strokeStyle = color;
  context.lineWidth = 1.5;
  context.beginPath();
  context.arc(x, y, size / 2, 0, Math.PI * 2);
  context.stroke();

}

function draw_terrain(
  context: CanvasRenderingContext2D,
  bitmap: radar_bitmap,
  local: radar_actor,
  settings: vd_radar_settings,
  camera_forward: [number, number] | null,
  width: number,
  height: number
) {

  if (!settings.terrain) return;
  const scale = Math.min(width, height) / (settings.range * 2);
  context.save();
  context.globalAlpha = 1;
  context.translate(width / 2, height / 2);
  if (settings.view === "explore") {
    if (bitmap.explore && bitmap.explore_bounds) {
      const bounds = bitmap.explore_bounds;
      const [x, y] = isometric_point(local.position);
      context.drawImage(
        bitmap.explore,
        (bounds[0] - x) * scale,
        (bounds[1] - y) * scale,
        (bounds[2] - bounds[0]) * scale,
        (bounds[3] - bounds[1]) * scale
      );
    }
  } else {
    const bounds = bitmap.geometry.bounds;
    context.rotate(map_angle(settings, local, camera_forward));
    context.drawImage(
      bitmap.image,
      (bounds[0] - local.position[0]) * scale,
      (bounds[1] - local.position[2]) * scale,
      (bounds[2] - bounds[0]) * scale,
      (bounds[3] - bounds[1]) * scale
    );
  }
  context.restore();

}

function draw_killer(
  context: CanvasRenderingContext2D,
  actor: radar_actor,
  local: radar_actor,
  width: number,
  height: number,
  range: number,
  floor: number | null,
  scale: number,
  label: boolean,
  settings: vd_radar_settings,
  camera_forward: [number, number] | null,
  resources?: radar_resources
) {

  const [x, y] = radar_point_at(actor.position, local, width, height, settings, camera_forward);
  const marker = marker_position(x, y, width, height, 23);
  context.save();
  context.strokeStyle = __colors.killer;
  context.fillStyle = __colors.killer;
  context.lineWidth = 1.5;
  const pinned = !!actor.user_id && actor.user_id === settings.pinned_player;
  if (marker.edge) {
    const dx = Math.cos(marker.angle);
    const dy = Math.sin(marker.angle);
    context.beginPath();
    context.moveTo(marker.x + dx * 16, marker.y + dy * 16);
    context.lineTo(marker.x + dx * 10 - dy * 3, marker.y + dy * 10 + dx * 3);
    context.lineTo(marker.x + dx * 10 + dy * 3, marker.y + dy * 10 - dx * 3);
    context.closePath();
    context.fill();
  }
  if (pinned) {
    context.strokeStyle = "#f6dba4";
    context.lineWidth = 2;
  }
  context.beginPath();
  context.arc(marker.x, marker.y, 10, 0, Math.PI * 2);
  context.stroke();
  if (actor.forward) {
    const angle    = map_angle(settings, local, camera_forward);
    const [fx, fz] = actor.forward;
    const [dx, dy] =
      settings.view === "explore"
        ? isometric_point([fx, 0, fz])
        : [fx * Math.cos(angle) - fz * Math.sin(angle), fx * Math.sin(angle) + fz * Math.cos(angle)];
    const length   = Math.hypot(dx, dy) || 1;
    context.beginPath();
    context.moveTo(marker.x + (dx / length) * 10, marker.y + (dy / length) * 10);
    context.lineTo(marker.x + (dx / length) * 16, marker.y + (dy / length) * 16);
    context.stroke();
  }
  // threat readability does not depend on names, floor geometry, or pose availability.
  draw_actor(context, actor, marker.x, marker.y, floor, false, false, scale, resources);
  if (label) {
    const distance = Math.round(
      Math.hypot(
        actor.position[0] - local.position[0],
        actor.position[1] - local.position[1],
        actor.position[2] - local.position[2]
      )
    );
    const text     = `KILLER · ${distance} st`;
    context.font = "600 10px Inter, sans-serif";
    context.textAlign = "center";
    context.textBaseline = "middle";
    const text_width = context.measureText(text).width + 10;
    // move the label inward near the rim so the bearing stays readable.
    const horizontal_edge = marker.edge && Math.abs(marker.x - width / 2) > Math.abs(marker.y - height / 2);
    const label_x         = horizontal_edge ? marker.x - Math.sign(marker.x - width / 2) * (text_width / 2 + 20) : marker.x;
    const label_y         = marker.edge && !horizontal_edge ? marker.y - Math.sign(marker.y - height / 2) * 26 : marker.y + 20;
    const anchor          = marker_position(label_x, label_y, width, height, text_width / 2 + 8);
    context.fillStyle = "#242424";
    context.beginPath();
    context.roundRect(anchor.x - text_width / 2, anchor.y - 8, text_width, 16, 4);
    context.fill();
    context.fillStyle = "#ffb0b3";
    context.fillText(text, anchor.x, anchor.y);
  }
  context.restore();

}

function draw_actor(
  context: CanvasRenderingContext2D,
  actor: radar_actor,
  x: number,
  y: number,
  floor_y: number | null,
  local: boolean,
  characters: boolean,
  scale: number,
  resources?: radar_resources
) {

  const relation = floor_y === null ? "same" : floor_relation(actor.position[1], floor_y);
  const color    = local
    ? "#f1f7f7"
    : ["downed", "hooked", "carried", "injured"].includes(actor.life)
      ? __colors.injured
      : __colors[actor.role];
  context.save();
  context.globalAlpha = relation === "same" || local || actor.role === "killer" ? 1 : 0.55;
  context.strokeStyle = "#0d1418";
  context.fillStyle = color;
  context.lineWidth = 2.5;
  context.lineCap = "round";
  if (local && actor.forward) {
    context.translate(x, y);
    context.rotate(Math.atan2(actor.forward[1], actor.forward[0]) + Math.PI / 2);
    context.shadowColor = "#f4f4ed88";
    context.shadowBlur = 4;
    const icon = resources?.icons.local;
    if (icon) draw_image(context, icon, 0, 0, 18);
    else {
      context.beginPath();
      context.moveTo(0, -10);
      context.lineTo(5.5, 7);
      context.lineTo(0, 4);
      context.lineTo(-5.5, 7);
      context.closePath();
      context.fill();
    }
    context.restore();
    return;
  } else if (characters && actor.bones.length) {
    const body_scale = Math.max(scale, 2.2);
    for (const bone of actor.bones) {
      const ax = x + (bone[0] - actor.position[0]) * body_scale;
      const ay = y + (bone[2] - actor.position[2]) * body_scale;
      const bx = x + (bone[3] - actor.position[0]) * body_scale;
      const by = y + (bone[5] - actor.position[2]) * body_scale;
      context.beginPath();
      context.moveTo(ax, ay);
      context.lineTo(bx, by);
      context.lineWidth = 5;
      context.strokeStyle = "#0d1418";
      context.stroke();
      context.lineWidth = 2.8;
      context.strokeStyle = color;
      context.stroke();
    }
    if (actor.head) {
      context.beginPath();
      context.arc(
        x + (actor.head[0] - actor.position[0]) * body_scale,
        y + (actor.head[2] - actor.position[2]) * body_scale,
        3.3,
        0,
        Math.PI * 2
      );
      context.fill();
    }
  } else {
    const avatar = actor.user_id ? resources?.avatars.get(actor.user_id) : undefined;
    if (avatar)
      draw_avatar(context, avatar, x, y, actor.role === "killer" ? 16 : 14, color, resources?.avatar_stroke !== false);
    else if (resources?.icons.player)
      draw_image(context, resources.icons.player, x, y, actor.role === "killer" ? 14 : 12);
    else {
      context.beginPath();
      context.arc(x, y, local ? 3.5 : actor.role === "killer" ? 7 : 2.6, 0, Math.PI * 2);
      context.lineWidth = 1.5;
      context.stroke();
      context.fill();
    }
    if (actor.role === "killer" && resources?.icons.killer) {
      context.fillStyle = "#16191b";
      context.beginPath();
      context.arc(x + 6, y + 6, 5.5, 0, Math.PI * 2);
      context.fill();
      draw_image(context, resources.icons.killer, x + 6, y + 6, 9);
    }
  }
  if (characters && actor.forward) {
    const [fx, fz] = actor.forward;
    context.strokeStyle = color;
    context.lineWidth = 1.8;
    context.beginPath();
    context.moveTo(x + fx * 8, y + fz * 8);
    context.lineTo(x + fx * 15, y + fz * 15);
    context.stroke();
  }
  if (!local && relation !== "same") {
    context.strokeStyle = color;
    context.lineWidth = 1.6;
    chevron(context, x + 9, y, relation === "above");
  }
  context.restore();

}

function draw_objective(
  context: CanvasRenderingContext2D,
  object: radar_objective,
  x: number,
  y: number,
  floor_y: number | null,
  labels: boolean,
  resources?: radar_resources
) {

  const relation = floor_y === null ? "same" : floor_relation(object.position[1], floor_y);
  context.save();
  context.globalAlpha = relation === "same" ? 0.95 : 0.4;
  context.fillStyle = "#181818";
  context.beginPath();
  context.arc(x, y, 8, 0, Math.PI * 2);
  context.fill();
  context.strokeStyle = __colors[object.kind];
  context.lineWidth = 1.6;
  context.lineCap = "round";
  context.lineJoin = "round";
  const icon = resources?.icons[object.kind];
  if (icon) draw_image(context, icon, x, y, 13);
  else {
    context.beginPath();
    if (object.kind === "generator") {
      context.roundRect(x - 5, y - 3, 10, 7, 1.5);
      context.moveTo(x - 2, y - 3);
      context.lineTo(x - 2, y - 5);
      context.lineTo(x + 2, y - 5);
      context.lineTo(x + 2, y - 3);
      context.moveTo(x + 1, y - 1.5);
      context.lineTo(x - 1.5, y + 1);
      context.lineTo(x + 1.5, y + 1);
      context.lineTo(x - 1, y + 3);
      context.moveTo(x - 3, y + 4);
      context.lineTo(x - 3, y + 5);
      context.moveTo(x + 3, y + 4);
      context.lineTo(x + 3, y + 5);
    } else if (object.kind === "hook") {
      context.moveTo(x - 3, y - 5);
      context.lineTo(x + 2, y - 5);
      context.lineTo(x + 2, y + 1);
      context.bezierCurveTo(x + 2, y + 7, x - 5, y + 7, x - 5, y + 1);
      context.lineTo(x - 3, y + 2);
    } else if (object.kind === "gate") {
      context.moveTo(x - 5, y + 5);
      context.lineTo(x - 5, y - 5);
      context.lineTo(x + 4, y - 5);
      context.lineTo(x + 4, y - 2);
      context.moveTo(x - 1, y + 1);
      context.lineTo(x + 5, y + 1);
      context.moveTo(x + 2, y - 2);
      context.lineTo(x + 5, y + 1);
      context.lineTo(x + 2, y + 4);
    } else if (object.kind === "window") {
      context.rect(x - 4, y - 5, 8, 9);
      context.moveTo(x, y - 5);
      context.lineTo(x, y + 4);
      context.moveTo(x - 4, y - 1);
      context.lineTo(x + 4, y - 1);
      context.moveTo(x - 6, y + 5);
      context.lineTo(x + 6, y + 5);
    } else if (object.kind === "pallet") {
      for (const offset of [-4, 0, 4]) {
        context.moveTo(x - 5, y + offset);
        context.lineTo(x + 5, y + offset);
      }
      context.moveTo(x - 3, y - 5);
      context.lineTo(x - 3, y + 5);
      context.moveTo(x + 3, y - 5);
      context.lineTo(x + 3, y + 5);
      if (object.dropped) {
        context.moveTo(x - 5, y + 5);
        context.lineTo(x + 5, y - 5);
      }
    } else {
      context.moveTo(x - 5, y);
      context.lineTo(x - 1, y - 4);
      context.lineTo(x + 5, y - 1);
      context.lineTo(x + 1, y + 4);
      context.closePath();
      context.moveTo(x - 2, y + 3);
      context.lineTo(x - 2, y + 6);
      context.moveTo(x + 1, y + 4);
      context.lineTo(x + 1, y + 6);
    }
    context.stroke();
  }
  if (object.kind === "generator" && object.progress !== null) {
    context.strokeStyle =
      object.trend === "falling" ? __colors.killer : object.trend === "rising" ? __colors.survivor : __colors.generator;
    context.lineWidth = 2;
    context.beginPath();
    context.arc(x, y, 10, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * Math.max(0, Math.min(1, object.progress)));
    context.stroke();
  }
  if (object.kind === "generator" && object.paused === true) {
    context.strokeStyle = __colors.hazard;
    context.lineWidth = 1.6;
    context.beginPath();
    context.moveTo(x - 2, y - 2.5);
    context.lineTo(x - 2, y + 2.5);
    context.moveTo(x + 2, y - 2.5);
    context.lineTo(x + 2, y + 2.5);
    context.stroke();
  }
  if (labels && object.kind === "generator" && relation === "same") {
    const workers  = object.repairing != null && object.repairing > 0 ? `${object.repairing} repairing` : "";
    const trend    = object.trend === "falling" ? "falling" : object.trend === "rising" ? "rising" : "";
    const number   = object.number != null ? `Gen ${object.number}` : "";
    const progress = object.progress !== null ? `${Math.round(Math.max(0, Math.min(1, object.progress)) * 100)}%` : "";
    const paused   = object.paused === true ? "paused" : "";
    const label    = [number, progress, workers, trend, paused].filter(Boolean).join(" · ");
    if (label) {
      context.font = "500 10px Inter, sans-serif";
      context.textAlign = "center";
      context.textBaseline = "top";
      context.lineWidth = 3;
      context.strokeStyle = "#101518";
      context.strokeText(label, x, y + 11);
      context.fillStyle = object.trend === "falling" ? __colors.killer : "#dce6e7";
      context.fillText(label, x, y + 11);
    }
  }
  if (relation !== "same") chevron(context, x + 8, y, relation === "above");
  context.restore();

}

function draw_special(
  context: CanvasRenderingContext2D,
  special: radar_special,
  x: number,
  y: number,
  floor_y: number | null,
  labels: boolean,
  resources?: radar_resources
) {

  const relation = floor_y === null ? "same" : floor_relation(special.position[1], floor_y);
  const color    = __colors[special.kind];
  context.save();
  context.globalAlpha = relation === "same" ? 1 : 0.45;
  context.strokeStyle = color;
  context.fillStyle = "#121212";
  context.lineWidth = special.kind === "chase" ? 2 : 1.5;
  const icon = resources?.icons[special.kind];
  if (icon) draw_image(context, icon, x, y, 13);
  else {
    context.beginPath();
    if (special.kind === "chase") {
      context.moveTo(x, y - 6);
      context.lineTo(x + 6, y);
      context.lineTo(x, y + 6);
      context.lineTo(x - 6, y);
      context.closePath();
    } else if (special.kind === "hazard") {
      context.moveTo(x, y - 5.5);
      context.lineTo(x + 5, y + 4);
      context.lineTo(x - 5, y + 4);
      context.closePath();
    } else {
      context.arc(x, y, 5, 0, Math.PI * 2);
    }
    context.fill();
    context.stroke();
  }
  if (!icon && special.kind === "scp") {
    context.beginPath();
    context.arc(x, y, 1.8, 0, Math.PI * 2);
    context.fillStyle = color;
    context.fill();
  }
  if (relation !== "same") chevron(context, x + 9, y, relation === "above");
  if ((labels || special.kind === "chase") && relation === "same") {
    const label = special.label.length > 24 ? `${special.label.slice(0, 23)}…` : special.label;
    context.font = "500 10px Inter Variable, Inter, sans-serif";
    context.textAlign = "center";
    context.textBaseline = "top";
    context.lineWidth = 3;
    context.strokeStyle = "#101518";
    context.strokeText(label, x, y + 9);
    context.fillStyle = color;
    context.fillText(label, x, y + 9);
  }
  context.restore();

}

/**begin draw radar frame */
export function draw_radar(
  canvas: HTMLCanvasElement,
  packet: radar_packet | null,
  bitmap: radar_bitmap | null,
  now: number,
  resources?: radar_resources,
  motion_previous?: radar_packet | null
): void {

  const width  = canvas.clientWidth;
  const height = canvas.clientHeight;
  const ratio  = window.devicePixelRatio || 1;
  if (!width || !height) return;
  if (canvas.width !== Math.round(width * ratio) || canvas.height !== Math.round(height * ratio)) {
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
  }
  const context = canvas.getContext("2d", { alpha: true });
  if (!context) return;
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  context.clearRect(0, 0, width, height);
  const path = minimap_shape(canvas, width, height);
  context.globalAlpha = 1;
  context.fillStyle = "#121212";
  context.fill(path);
  context.globalAlpha = 1;
  context.strokeStyle = "#121212";
  context.lineWidth = 5;
  context.stroke(path);
  const rim = "#484848";
  context.strokeStyle = rim;
  context.lineWidth = 1.4;
  context.stroke(path);
  if (!packet || !packet.settings.enabled || !frame_fresh(packet.frame, now) || !packet.frame.local) {
    const retained = __views.get(canvas);
    if (bitmap && retained?.cache_key === bitmap.geometry.cache_key) {
      context.save();
      context.clip(path);
      draw_terrain(context, bitmap, retained.local, retained.settings, retained.camera_forward, width, height);
      context.restore();
      context.strokeStyle = rim;
      context.lineWidth = 1.4;
      context.stroke(path);
    }
    return;
  }
  context.save();
  context.clip(path);
  const frame          = packet.frame;
  const source_local   = frame.local!;
  const previous_frame = motion_previous?.frame;
  const previous_local =
    previous_frame?.epoch === frame.epoch &&
    previous_frame.local?.id === source_local.id &&
    previous_frame.local.generation === source_local.generation
      ? previous_frame.local
      : null;
  const local          = previous_local
    ? {
        ...source_local,
        position: predict_point(
          previous_local.position,
          source_local.position,
          previous_local.sampled_at_ms,
          source_local.sampled_at_ms,
          now
        ),
        forward: predict_direction(
          previous_local.forward,
          source_local.forward,
          previous_local.sampled_at_ms,
          source_local.sampled_at_ms,
          now
        )
      }
    : source_local;
  const camera_forward =
    previous_frame?.epoch === frame.epoch
      ? predict_direction(
          previous_frame.camera_forward,
          frame.camera_forward,
          previous_frame.sampled_at_ms,
          frame.sampled_at_ms,
          now
        )
      : frame.camera_forward;
  const settings       = packet.settings;
  const scale          = Math.min(width, height) / (settings.range * 2);
  const angle          = map_angle(settings, local, camera_forward);
  const project        = (point: [number, number, number]) =>
    radar_point_at(point, local, width, height, settings, camera_forward);
  const facing = (actor: radar_actor): radar_actor => {

    if (!actor.forward || (!angle && settings.view !== "explore")) return actor;
    const [fx, fz] = actor.forward;
    return {
      ...actor,
      forward:
        settings.view === "explore"
          ? isometric_point([fx, 0, fz])
          : [fx * Math.cos(angle) - fz * Math.sin(angle), fx * Math.sin(angle) + fz * Math.cos(angle)]
    };

  };
  const floor   = frame.floor_y;
  const aligned = bitmap?.epoch === frame.epoch && map_fresh(frame, bitmap.geometry, now);
  if (aligned && bitmap && settings.terrain) {
    draw_terrain(context, bitmap, local, settings, camera_forward, width, height);
    __views.set(canvas, { local, settings, camera_forward, cache_key: bitmap.geometry.cache_key });
  } else if (bitmap && settings.terrain) {
    const retained = __views.get(canvas);
    if (
      retained?.cache_key === bitmap.geometry.cache_key &&
      (!frame.map_key || frame.map_key === bitmap.geometry.map_key)
    ) {
      draw_terrain(context, bitmap, retained.local, retained.settings, retained.camera_forward, width, height);
    }
  }
  direction_cone(context, facing(local), width / 2, height / 2, Math.min(width, height) * 0.18);
  const visible = (x: number, y: number) => !marker_position(x, y, width, height).edge;
  if (packet.settings.objectives) {
    for (const object of frame.objectives) {
      if (!marker_fresh(object, now, 1_000) || !objective_visible(object, settings)) continue;
      const [x, y] = project(object.position);
      if (visible(x, y)) draw_objective(context, object, x, y, floor, packet.settings.names, resources);
    }
  }
  if (settings.specials && settings.objectives)
    for (const special of frame.specials) {
      const maximum_age = special.kind === "scp" ? 250 : 100;
      if (!marker_fresh(special, now, maximum_age)) continue;
      const [x, y] = project(special.position);
      if (visible(x, y)) draw_special(context, special, x, y, floor, packet.settings.names, resources);
    }
  const labels: [number, number, number, number][] = [];
  let label_count                                  = 0;
  let closest_killer: radar_actor | null           = null;
  let closest_distance                             = Infinity;
  context.font = "500 10px Inter Variable, Inter, sans-serif";
  context.textBaseline = "middle";
  for (const actor of frame.actors) {
    if (!marker_fresh(actor, now, 500) || !actor_visible(actor, settings)) continue;
    if (actor.role === "killer") {
      const distance = Math.hypot(
        actor.position[0] - local.position[0],
        actor.position[1] - local.position[1],
        actor.position[2] - local.position[2]
      );
      if (distance < closest_distance) {
        closest_killer = actor;
        closest_distance = distance;
      }
      continue;
    }
    const [x, y] = project(actor.position);
    const pinned = !!actor.user_id && actor.user_id === settings.pinned_player;
    if (!visible(x, y) && !pinned) continue;
    const anchor = pinned ? marker_position(x, y, width, height) : { x, y };
    if (pinned) {
      context.strokeStyle = "#f6dba4";
      context.lineWidth = 1.5;
      context.beginPath();
      context.arc(anchor.x, anchor.y, 8, 0, Math.PI * 2);
      context.stroke();
    }
    draw_actor(
      context,
      facing(actor),
      anchor.x,
      anchor.y,
      floor,
      false,
      settings.style === "characters" && settings.view === "chase" && angle === 0,
      scale,
      resources
    );
    if (packet.settings.names && label_count < 8) {
      const identity   = actor.name.length > 16 ? `${actor.name.slice(0, 15)}…` : actor.name;
      const name       = actor.status ? `${identity} · ${actor.status}` : identity;
      const text_width = context.measureText(name).width;
      const box: [number, number, number, number] = [

        Math.min(width - text_width - 9, Math.max(5, x - text_width / 2 - 4)),
        y + 12,
        text_width + 8,
        16

      ];
      if (
        box[1] + box[3] > height - 6 ||
        labels.some(
          (b) => box[0] < b[0] + b[2] && box[0] + box[2] > b[0] && box[1] < b[1] + b[3] && box[1] + box[3] > b[1]
        )
      )
        continue;
      labels.push(box);
      label_count++;
      context.fillStyle = "#121212";
      context.beginPath();
      context.roundRect(...box, 4);
      context.fill();
      context.fillStyle = "#c3d1d4";
      context.fillText(name, box[0] + 4, box[1] + 8);
    }
  }
  for (const actor of frame.actors) {
    if (
      actor.role !== "killer" ||
      actor === closest_killer ||
      !marker_fresh(actor, now, 500) ||
      !actor_visible(actor, settings)
    )
      continue;
    draw_killer(
      context,
      actor,
      local,
      width,
      height,
      packet.settings.range,
      floor,
      scale,
      false,
      settings,
      camera_forward,
      resources
    );
  }
  if (closest_killer)
    draw_killer(
      context,
      closest_killer,
      local,
      width,
      height,
      packet.settings.range,
      floor,
      scale,
      true,
      settings,
      camera_forward,
      resources
    );
  draw_actor(
    context,
    facing(local),
    width / 2,
    height / 2,
    floor,
    true,
    packet.settings.style === "characters",
    scale,
    resources
  );
  context.restore();
  context.strokeStyle = rim;
  context.lineWidth = 1.4;
  context.stroke(path);

}
