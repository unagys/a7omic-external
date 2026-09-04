import { motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState, type CSSProperties } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { OBJLoader } from "three/examples/jsm/loaders/OBJLoader.js";

import { __Icon } from "../components/__icon";
import { has_backend, invoke_backend } from "../lib/__bridge";
import { get_icon } from "../lib/__icon_services";
import type { violence_district_settings } from "../lib/__settings_state";
import { add_generator_overlay, get_generator_style } from "./__generator_esp";

type preview_model_id = "exit_gate" | "generator" | "hook" | "killer" | "pallet" | "pallet_dropped" | "survivor" | "window";
type preview_kind = "player" | "world";

type preview_model = {

  color_key: keyof violence_district_settings["visuals"];
  distance: number;
  enabled_key: keyof violence_district_settings["visuals"];
  id: preview_model_id;
  kind: preview_kind;
  label: string;
  path: string;
  role?: "Killer" | "Survivor";

};

type screen_point = {

  x: number;
  y: number;

};

export type screen_box = {

  bottom: number;
  height: number;
  left: number;
  right: number;
  top: number;
  width: number;

};

type model_projection = {

  box: screen_box;
  parts: Record<string, screen_point>;
  viewport_width: number;

};

type preview_identity = {

  avatar_url: string | null;
  username: string;

};

type preview_scene = {

  avatars?: Array<{

    is_local: boolean;
    user_id: number | null;
    username: string;

  }>;

};

type scene_api = {

  dispose: () => void;
  reset_camera: () => void;
  set_facing_direction: (visible: boolean, opacity: number) => void;
  set_world_style: (visible: boolean, color: string, opacity: number) => void;
  set_model: (model: preview_model) => Promise<boolean>;

};

export type player_hud_style = {

  avatar_gap: number;
  font_size: number;
  gap: number;
  height: number;
  icon_gap: number;
  icon_size: number;
  padding: number;

};

const __models: Record<preview_model_id, preview_model> = {

  survivor: {

    color_key: "survivor_color",
    distance: 68,
    enabled_key: "survivor_esp",
    id: "survivor",
    kind: "player",
    label: "Survivor",
    path: "survivor_persistent/survivor.obj",
    role: "Survivor",

  },
  killer: {

    color_key: "killer_color",
    distance: 68,
    enabled_key: "killer_esp",
    id: "killer",
    kind: "player",
    label: "Killer",
    path: "killer_persistent/killer.obj",
    role: "Killer",

  },
  generator: {

    color_key: "generator_color",
    distance: 24,
    enabled_key: "generators",
    id: "generator",
    kind: "world",
    label: "Generator",
    path: "generator_persistent/generator.obj",

  },
  pallet: {

    color_key: "pallet_color",
    distance: 18,
    enabled_key: "pallets",
    id: "pallet",
    kind: "world",
    label: "Pallet",
    path: "pallet_persistent/pallet.obj",

  },
  pallet_dropped: {

    color_key: "pallet_color",
    distance: 22,
    enabled_key: "pallets",
    id: "pallet_dropped",
    kind: "world",
    label: "Dropped Pallet",
    path: "pallet_persistent/pallet.obj",

  },
  window: {

    color_key: "window_color",
    distance: 14,
    enabled_key: "windows",
    id: "window",
    kind: "world",
    label: "Window",
    path: "window_persistent/window.obj",

  },
  exit_gate: {

    color_key: "exit_gate_color",
    distance: 42,
    enabled_key: "exit_gates",
    id: "exit_gate",
    kind: "world",
    label: "Exit Gate",
    path: "exit_gate_persistent/exit_gate.obj",

  },
  hook: {

    color_key: "hook_color",
    distance: 30,
    enabled_key: "hooks",
    id: "hook",
    kind: "world",
    label: "Hook",
    path: "hook_persistent/hook.obj",

  },

};

const __model_order = ["survivor", "killer", "generator", "pallet", "pallet_dropped", "window", "exit_gate", "hook"] as const;
const __part_names  = ["Head", "Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg"] as const;
const __r6_bones    = [

  ["Head", "Torso"],
  ["Torso", "Left Arm"],
  ["Torso", "Right Arm"],
  ["Torso", "Left Leg"],
  ["Torso", "Right Leg"],

] as const;
const __heart_icon   = get_icon("heart");
const __distance_icon = get_icon("compass-pointer");
const __person_icon  = get_icon("user");
const __hook_icon    = get_icon("hook");
const __reset_icon   = get_icon("arrow-rotate-counter-clockwise");
const __chevron_icon = get_icon("chevron-bottom");
const __facing_length = 12;
const __facing_width  = 5.5;

function clamp(value: number, minimum: number, maximum: number) {

  return Math.min(maximum, Math.max(minimum, value));

}

/**begin player hud style */
export function get_player_hud_style(avatar_height: number): player_hud_style {

  const __height = clamp(avatar_height * 0.13, 18, 24);

  return {

    avatar_gap: clamp(avatar_height * 0.12, 8, 18),
    font_size: Math.round(clamp(__height * 0.56, 10, 12)),
    gap: clamp(__height * 0.22, 4, 5),
    height: __height,
    icon_gap: __height * 0.2,
    icon_size: __height * 0.56,
    padding: __height * 0.34,

  };

}

function estimated_text_width(text: string, font_size: number) {

  return Array.from(text).reduce((width, character) => {

    if (/[ijlI.,:;!|]/.test(character)) return width + 0.28 * font_size;
    if (/[mwMW@]/.test(character)) return width + 0.86 * font_size;
    if (character === " ") return width + 0.32 * font_size;
    if (/[A-Z]/.test(character)) return width + 0.66 * font_size;
    return width + 0.56 * font_size;

  }, 0);

}

/**begin player pill width */
export function get_player_pill_width(text: string, style: player_hud_style) {

  return style.padding * 2 + style.icon_size + style.icon_gap + estimated_text_width(text, style.font_size);

}

function rgba_from_hex(hex: string, opacity: number) {

  const __value      = hex_value(hex);
  const __red        = (__value >> 16) & 0xff;
  const __green      = (__value >> 8) & 0xff;
  const __blue       = __value & 0xff;

  return `rgba(${__red}, ${__green}, ${__blue}, ${clamp(opacity, 0, 1)})`;

}

function hex_value(hex: string) {

  const __normalized = hex.trim().replace(/^#/, "");

  return /^[0-9a-f]{6}$/i.test(__normalized) ? Number.parseInt(__normalized, 16) : 0xffffff;

}

function dispose_model(model: THREE.Group) {

  const __geometries = new Set<THREE.BufferGeometry>();
  const __materials = new Set<THREE.Material>();

  model.traverse((object) => {

    if (!(object instanceof THREE.Mesh || object instanceof THREE.LineSegments)) return;
    __geometries.add(object.geometry);
    const __owned = Array.isArray(object.material) ? object.material : [object.material];

    for (const __material of __owned) __materials.add(__material);

  });
  for (const __geometry of __geometries) __geometry.dispose();
  for (const __material of __materials) __material.dispose();

}

function project_point(point: THREE.Vector3, camera: THREE.PerspectiveCamera, width: number, height: number) {

  point.project(camera);
  return {

    x: (point.x * 0.5 + 0.5) * width,
    y: (-point.y * 0.5 + 0.5) * height,

  };

}

function project_model(model: THREE.Group, camera: THREE.PerspectiveCamera, width: number, height: number, meshes?: THREE.Mesh[]): model_projection {

  const __bounds  = new THREE.Box3().setFromObject(model);
  const __minimum = __bounds.min;
  const __maximum = __bounds.max;
  const __corners = [

    new THREE.Vector3(__minimum.x, __minimum.y, __minimum.z),
    new THREE.Vector3(__minimum.x, __minimum.y, __maximum.z),
    new THREE.Vector3(__minimum.x, __maximum.y, __minimum.z),
    new THREE.Vector3(__minimum.x, __maximum.y, __maximum.z),
    new THREE.Vector3(__maximum.x, __minimum.y, __minimum.z),
    new THREE.Vector3(__maximum.x, __minimum.y, __maximum.z),
    new THREE.Vector3(__maximum.x, __maximum.y, __minimum.z),
    new THREE.Vector3(__maximum.x, __maximum.y, __maximum.z),

  ].map((point) => project_point(point, camera, width, height));
  if (meshes) {
    // match native per-part bounds, not the much larger world-axis box.
    __corners.length = 0;
    const __point = new THREE.Vector3();

    for (const __mesh of meshes) {
      if (!__mesh.geometry.boundingBox) __mesh.geometry.computeBoundingBox();
      const __box = __mesh.geometry.boundingBox!;

      for (const x of [__box.min.x, __box.max.x]) {
        for (const y of [__box.min.y, __box.max.y]) {
          for (const z of [__box.min.z, __box.max.z]) {
            __point.set(x, y, z).applyMatrix4(__mesh.matrixWorld);
            __corners.push(project_point(__point, camera, width, height));
          }
        }
      }
    }
  }
  const __left   = Math.min(...__corners.map((point) => point.x));
  const __right  = Math.max(...__corners.map((point) => point.x));
  const __top    = Math.min(...__corners.map((point) => point.y));
  const __bottom = Math.max(...__corners.map((point) => point.y));
  const __parts: Record<string, screen_point> = {};

  model.traverse((object) => {

    const __part = __part_names.find((part) => object.name.endsWith(part.replaceAll(" ", "_")));

    if (!__part || __parts[__part]) return;
    const __part_bounds = new THREE.Box3().setFromObject(object);

    if (__part_bounds.isEmpty()) return;
    __parts[__part] = project_point(__part_bounds.getCenter(new THREE.Vector3()), camera, width, height);

  });

  return {

    box: {

      bottom: __bottom,
      height: __bottom - __top,
      left: __left,
      right: __right,
      top: __top,
      width: __right - __left,

    },
    parts: __parts,
    viewport_width: width,

  };

}

function create_facing_direction() {

  const __apex = new THREE.Vector3(0, 0.06, 0.65);
  const __left = new THREE.Vector3(-__facing_width, 0.06, __facing_length);
  const __right = new THREE.Vector3(__facing_width, 0.06, __facing_length);
  const __geometry = new THREE.BufferGeometry().setFromPoints([

    __apex, __left,
    __apex, __right,
    __left, __right,

  ]);
  const __material = new THREE.LineDashedMaterial({

    color: 0xffffff,
    dashSize: 0.9,
    depthTest: false,
    depthWrite: false,
    gapSize: 0.55,
    opacity: 1,
    transparent: true,

  });
  const __line = new THREE.LineSegments(__geometry, __material);

  __line.computeLineDistances();
  __line.renderOrder = 20;
  __line.visible = false;
  return __line;

}

function create_scene(canvas: HTMLCanvasElement, host: HTMLElement, on_projection: (projection: model_projection) => void) {

  const __renderer = new THREE.WebGLRenderer({ antialias: true, canvas, powerPreference: "high-performance", stencil: true });
  const __scene    = new THREE.Scene();
  const __camera   = new THREE.PerspectiveCamera(35, 1, 0.1, 500);
  const __controls = new OrbitControls(__camera, canvas);
  const __loader   = new OBJLoader();
  const __facing   = create_facing_direction();
  const __viewport = new THREE.Vector2(1, 1);
  let __generator: ReturnType<typeof add_generator_overlay> | null = null;
  let __model      = new THREE.Group();
  let __world_lines: THREE.LineSegments[] = [];
  let __world_meshes: THREE.Mesh[] = [];
  let __world_color   = 0x478af7;
  let __world_opacity = 1;
  let __world_visible = false;
  let __model_id: preview_model_id = "survivor";
  let __focus_y    = 0;
  let __distance   = 12;
  let __generation = 0;
  let __disposed   = false;

  __renderer.outputColorSpace = THREE.SRGBColorSpace;
  __renderer.setClearColor(0x5b5b5b, 1);
  __renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  __camera.position.set(4.8, 4.6, 10.8);
  __controls.target.set(0, 2.8, 0);
  __controls.enableDamping = false;
  __controls.enablePan     = false;
  __controls.maxPolarAngle = Math.PI * 0.76;
  __controls.minPolarAngle = Math.PI * 0.08;
  __controls.update();
  __scene.add(__model);
  __scene.add(__facing);
  __scene.add(new THREE.HemisphereLight(0xf1f4f7, 0x31343a, 2.8));
  const __key = new THREE.DirectionalLight(0xffffff, 3.2);

  __key.position.set(-5, 10, 8);
  __scene.add(__key);
  const __rim = new THREE.DirectionalLight(0xb9d1e7, 1.2);

  __rim.position.set(7, 4, -8);
  __scene.add(__rim);

  function update_world_style() {

    __generator?.set_style(__world_visible, `#${__world_color.toString(16).padStart(6, "0")}`, __world_opacity);
    for (const __mesh of __world_meshes) {
      const __materials = Array.isArray(__mesh.material) ? __mesh.material : [__mesh.material];

      for (const __material of __materials) {
        if (!(__material instanceof THREE.MeshBasicMaterial)) continue;
        __material.color.setHex(__world_visible ? 0x06111a : 0xd6d9dd);
        __material.opacity     = __world_visible ? (__model_id === "hook" ? 0 : 0.1) : 1;
        __material.transparent = __world_visible;
        __material.depthWrite  = true;
        __material.needsUpdate = true;
      }
    }
    for (const __line of __world_lines) {
      const __material = __line.material;

      if (!(__material instanceof THREE.LineBasicMaterial)) continue;
      __line.visible = __world_visible;
      __material.color.setHex(__world_color);
      __material.opacity = __world_opacity * 0.8;
    }

  }

  function update_projection() {

    if (__model.children.length === 0) return;
    __camera.updateMatrixWorld(true);
    __scene.updateMatrixWorld(true);
    on_projection(project_model(__model, __camera, host.clientWidth, host.clientHeight, __model_id === "generator" ? __world_meshes : undefined));

  }

  function reset_camera() {

    if (__facing.visible) {
      __camera.position.set(
        __distance * 0.7,
        __focus_y + __distance * 1.05,
        Math.max(__distance * 1.9, __facing_length * 1.45),
      );
      __controls.target.set(0, __focus_y * 0.45, __facing_length * 0.36);
    } else if (__model_id === "pallet_dropped") {
      __camera.position.set(__distance * 0.28, __focus_y + __distance * 1.35, __distance * 0.36);
      __controls.target.set(0, __focus_y * 0.2, 0);
    } else if (__model_id === "pallet") {
      __camera.position.set(__distance * 0.92, __focus_y + __distance * 0.1, __distance * 0.35);
      __controls.target.set(0, __focus_y, 0);
    } else {
      __camera.position.set(__distance * 0.34, __focus_y + __distance * 0.1, __distance);
      __controls.target.set(0, __focus_y, 0);
    }
    __controls.update();
    update_projection();

  }

  function fit_model() {

    const __bounds = new THREE.Box3().setFromObject(__model);
    const __size   = __bounds.getSize(new THREE.Vector3());
    const __center = __bounds.getCenter(new THREE.Vector3());
    const __fit_scale = __model_id === "generator"
      ? 1.6
      : __model_id === "pallet_dropped"
        ? 3
        : __model_id === "pallet"
          ? 2.8
          : 1.3;

    if (!Number.isFinite(__size.y) || __size.y <= 0.01) return;
    __focus_y  = __center.y;
    __distance = clamp(
      Math.max(__size.y, __size.x / Math.max(__camera.aspect, 0.25))
        / (2 * Math.tan(THREE.MathUtils.degToRad(__camera.fov * 0.5)))
        * __fit_scale,
      4,
      120,
    );
    __controls.minDistance = Math.max(2, __distance * 0.45);
    __controls.maxDistance = __distance * 2.2;
    reset_camera();

  }

  function resize() {

    const __width  = Math.max(1, host.clientWidth);
    const __height = Math.max(1, host.clientHeight);

    __renderer.setSize(__width, __height, false);
    __viewport.set(__width, __height);
    __camera.aspect = __width / __height;
    __camera.updateProjectionMatrix();
    if (__model.children.length > 0) fit_model();

  }

  const __resize = new ResizeObserver(resize);

  __resize.observe(host);
  __controls.addEventListener("change", update_projection);
  __renderer.setAnimationLoop(() => {

    if (!__disposed) __renderer.render(__scene, __camera);

  });
  resize();

  return {

    dispose: () => {

      __disposed = true;
      __generation += 1;
      __renderer.setAnimationLoop(null);
      __resize.disconnect();
      __controls.removeEventListener("change", update_projection);
      __controls.dispose();
      dispose_model(__model);
      __facing.geometry.dispose();
      __facing.material.dispose();
      __renderer.dispose();

    },
    reset_camera,
    set_facing_direction: (visible, opacity) => {

      const __changed = __facing.visible !== visible;

      __facing.visible = visible;
      __facing.material.opacity = clamp(opacity, 0, 1);
      if (__changed) reset_camera();

    },
    set_world_style: (visible, color, opacity) => {

      __world_visible = visible;
      __world_color   = hex_value(color);
      __world_opacity = clamp(opacity, 0, 1);
      update_world_style();

    },
    set_model: async (model) => {

      const __request = ++__generation;

      __facing.visible = false;
      __world_visible  = false;
      update_world_style();

      try {
        const __next = await __loader.loadAsync(`/__vd-models/${model.path}`);

        if (__disposed || __request !== __generation) {
          dispose_model(__next);
          return false;
        }
        const __outlined = ["generator", "pallet", "pallet_dropped", "hook"].includes(model.id);
        const __next_world_lines: THREE.LineSegments[] = [];
        const __next_world_meshes: THREE.Mesh[] = [];

        if (model.id === "pallet_dropped") __next.rotation.z = Math.PI * 0.5;

        __next.traverse((object) => {

          if (!(object instanceof THREE.Mesh)) return;
          const __material = __outlined && model.id !== "generator"
            ? new THREE.MeshBasicMaterial({ color: 0xd6d9dd })
            : new THREE.MeshStandardMaterial({ color: model.id === "generator" ? 0x222a31 : 0xd6d9dd, metalness: 0.02, roughness: 0.72 });

          if (Array.isArray(object.material)) {
            for (const __old of object.material) __old.dispose();
          } else object.material.dispose();
          object.material = __material;
          if (__outlined) __next_world_meshes.push(object);

        });
        const __next_generator = model.id === "generator"
          ? add_generator_overlay(__next_world_meshes, __viewport)
          : null;

        if (__outlined && model.id !== "generator") {
          for (const __mesh of __next_world_meshes) {
            const __edges    = new THREE.EdgesGeometry(__mesh.geometry, 45);
            const __material = new THREE.LineBasicMaterial({

              color: __world_color,
              depthTest: true,
              depthWrite: false,
              opacity: __world_opacity,
              transparent: true,

            });
            const __lines = new THREE.LineSegments(__edges, __material);

            __lines.renderOrder = 18;
            __mesh.add(__lines);
            __next_world_lines.push(__lines);
          }
        }
        const __bounds = new THREE.Box3().setFromObject(__next);
        const __center = __bounds.getCenter(new THREE.Vector3());

        __next.position.set(-__center.x, -__bounds.min.y, -__center.z);
        __scene.remove(__model);
        dispose_model(__model);
        __model        = __next;
        __model_id     = model.id;
        __world_lines  = __next_world_lines;
        __world_meshes = __next_world_meshes;
        __generator   = __next_generator;
        __renderer.setClearColor(model.id === "generator" ? 0x14171a : 0x5b5b5b, 1);
        __scene.add(__model);
        update_world_style();
        fit_model();
        return true;
      } catch {
        return false;
      }

    },

  } satisfies scene_api;

}

async function load_identity(): Promise<preview_identity> {

  let __scene: preview_scene | null = null;

  try {
    const __response = await fetch("/__esp-preview/scene.json", { cache: "no-store" });

    if (__response.ok) __scene = await __response.json() as preview_scene;
  } catch {
    __scene = null;
  }
  if (!__scene && has_backend()) {
    try {
      __scene = await invoke_backend<preview_scene | null>("get_esp_preview_scene");
    } catch {
      __scene = null;
    }
  }
  const __avatar = __scene?.avatars?.find((avatar) => avatar.is_local) ?? __scene?.avatars?.[0];

  return {

    avatar_url: __avatar?.user_id ? `/__esp-preview/avatar/${__avatar.user_id}.image` : null,
    username: __avatar?.username?.trim() || "Player",

  };

}

function __EspPill({ avatar_url, icon, icon_color, style, text }: { avatar_url?: string | null; icon: string; icon_color: string; style: player_hud_style; text: string }) {

  const __width      = get_player_pill_width(text, style);
  const __icon_style = {

    height: style.icon_size,
    left: style.padding,
    top: (style.height - style.icon_size) * 0.5,
    width: style.icon_size,

  } satisfies CSSProperties;

  return (

    <div className="relative shrink-0 rounded-full" style={{ backgroundColor: "rgba(8, 9, 10, 0.91)", height: style.height, width: __width }}>
      <span className="absolute grid place-items-center overflow-hidden rounded-full" style={{ ...__icon_style, color: icon_color }}>
        <__Icon class_name="size-full" src={icon} />
        {avatar_url ? <img alt="" className="absolute inset-0 size-full rounded-full object-cover" onError={(event) => { event.currentTarget.style.display = "none"; }} src={avatar_url} /> : null}
      </span>
      <span
        className="absolute whitespace-nowrap font-medium text-center"
        style={{

          color: "inherit",
          fontFamily: "Inter Variable, Inter, sans-serif",
          fontSize: style.font_size,
          fontWeight: 500,
          left: style.padding + style.icon_size + style.icon_gap,
          lineHeight: `${style.height}px`,
          right: style.padding,
          top: 0,

        }}
      >{text}</span>
    </div>

  );

}

function __PlayerHud({ identity, model, projection, settings }: { identity: preview_identity; model: preview_model; projection: model_projection; settings: violence_district_settings["visuals"] }) {

  const __box          = projection.box;
  const __opacity      = clamp(settings.esp_opacity / 100, 0, 1);
  const __model_color  = rgba_from_hex(String(settings[model.color_key]), __opacity);
  const __text_color   = rgba_from_hex("#F5F5F5", __opacity);
  const __health_color = rgba_from_hex("#38D477", __opacity);
  const __style        = get_player_hud_style(__box.height);
  const __health       = "100";
  const __distance     = `${Math.round(model.distance * 0.28)}m`;
  const __pills        = [

    settings.health_bar ? { avatar_url: null, icon: __heart_icon, icon_color: __health_color, text: __health } : null,
    settings.name ? { avatar_url: identity.avatar_url, icon: __person_icon, icon_color: __text_color, text: identity.username } : null,
    settings.player_distance ? { avatar_url: null, icon: __distance_icon, icon_color: __text_color, text: __distance } : null,

  ].filter((pill): pill is NonNullable<typeof pill> => pill !== null);
  const __row_width = __pills.reduce((width, pill) => width + get_player_pill_width(pill.text, __style), 0)
    + __style.gap * Math.max(0, __pills.length - 1);
  const __row_left = clamp(
    (__box.left + __box.right - __row_width) * 0.5,
    4,
    Math.max(4, projection.viewport_width - __row_width - 4),
  );
  const __row_top = Math.max(4, __box.top - __style.avatar_gap - __style.height);
  const __health_width = clamp(__box.height * 0.035, 4, 7);
  const __health_gap   = clamp(__box.height * 0.015, 3, 5);
  const __corner_x     = __box.width * 0.3;
  const __corner_y     = __box.height * 0.2;
  const __complete_r6  = __r6_bones.every(([from, to]) => projection.parts[from] && projection.parts[to]);

  if (!settings.esp || !Boolean(settings[model.enabled_key])) return null;
  return (

    <div aria-label="Violence District player ESP preview" className="pointer-events-none absolute inset-0 z-20" style={{ color: __text_color }}>
      {settings.tracer ? <svg className="absolute inset-0 size-full overflow-visible"><line stroke={__model_color} strokeWidth={settings.tracer_thickness} x1="50%" x2={( __box.left + __box.right) * 0.5} y1="100%" y2={__box.bottom} /></svg> : null}
      {settings.box_enabled && settings.box_mode === "full" ? <div className="absolute" style={{ border: `${settings.box_thickness}px solid ${__model_color}`, height: __box.height, left: __box.left, top: __box.top, width: __box.width }} /> : null}
      {settings.box_enabled && settings.box_mode === "corner" ? <svg className="absolute inset-0 size-full overflow-visible">
        {[

          [__box.left, __box.top, __box.left + __corner_x, __box.top], [__box.left, __box.top, __box.left, __box.top + __corner_y],
          [__box.right, __box.top, __box.right - __corner_x, __box.top], [__box.right, __box.top, __box.right, __box.top + __corner_y],
          [__box.left, __box.bottom, __box.left + __corner_x, __box.bottom], [__box.left, __box.bottom, __box.left, __box.bottom - __corner_y],
          [__box.right, __box.bottom, __box.right - __corner_x, __box.bottom], [__box.right, __box.bottom, __box.right, __box.bottom - __corner_y],

        ].map(([x1, y1, x2, y2], index) => <line key={index} stroke={__model_color} strokeWidth={settings.box_thickness} x1={x1} x2={x2} y1={y1} y2={y2} />)}
      </svg> : null}
      {settings.skeleton && __complete_r6 ? <svg className="absolute inset-0 size-full overflow-visible">
        {__r6_bones.map(([from, to]) => <line key={`${from}-${to}`} stroke={__model_color} strokeWidth={settings.skeleton_thickness} x1={projection.parts[from]!.x} x2={projection.parts[to]!.x} y1={projection.parts[from]!.y} y2={projection.parts[to]!.y} />)}
      </svg> : null}
      {settings.health_bar ? <div className="absolute rounded-full bg-[rgba(0,0,0,0.863)]" style={{ height: __box.height + 2, left: __box.left - __health_gap - __health_width, top: __box.top - 1, width: __health_width }}>
        <div className="absolute rounded-full bg-[rgba(18,20,22,0.902)]" style={{ inset: `1px 1px 1px 1px` }} />
        <div className="absolute rounded-full" style={{ backgroundColor: __health_color, bottom: 1, height: __box.height, left: 1, right: 1 }} />
      </div> : null}
      {__pills.length > 0 ? <div className="absolute flex items-center" style={{ gap: __style.gap, left: __row_left, top: __row_top }}>
        {__pills.map((pill) => <__EspPill avatar_url={pill.avatar_url} icon={pill.icon} icon_color={pill.icon_color} key={pill.text} style={__style} text={pill.text} />)}
      </div> : null}
      {settings.role && model.role ? <div className="absolute" style={{ left: clamp((__box.left + __box.right - get_player_pill_width(model.role, __style)) * 0.5, 4, Math.max(4, projection.viewport_width - get_player_pill_width(model.role, __style) - 4)), top: Math.max(4, __box.bottom + __style.avatar_gap) }}>
        <__EspPill icon={__person_icon} icon_color={__text_color} style={__style} text={model.role} />
      </div> : null}
    </div>

  );

}

function get_world_color(model: preview_model, settings: violence_district_settings["visuals"]) {

  if (model.id === "pallet_dropped") return "#E66B61";
  return String(settings[model.color_key]);

}

/**begin world label */
export function get_world_label(model_id: preview_model_id, settings: violence_district_settings["visuals"]) {

  const __model = __models[model_id];

  if (__model.kind !== "world" || !Boolean(settings[__model.enabled_key])) return null;
  if (model_id === "generator") {
    const __progress = settings.generator_progress ? "63%" : null;

    return {

      color: get_world_color(__model, settings),
      detail: __progress,
      text: __model.label,

    };
  }
  if (model_id === "pallet" || model_id === "pallet_dropped") {
    return {

      color: get_world_color(__model, settings),
      detail: null,
      text: settings.world_distance ? `${Math.round(__model.distance * 0.28)}m` : "",

    };
  }
  if (model_id === "hook") {
    return {

      color: get_world_color(__model, settings),
      detail: null,
      text: settings.world_distance ? `${Math.round(__model.distance)}m` : "",

    };
  }
  if (model_id === "window") {
    return {

      color: get_world_color(__model, settings),
      detail: null,
      text: "",

    };
  }
  let __text = __model.label;

  if (settings.world_distance) __text += ` · ${Math.round(__model.distance)} studs`;
  return {

    color: get_world_color(__model, settings),
    detail: null,
    text: __text,

  };

}

function __WorldHud({ model, projection, settings }: { model: preview_model; projection: model_projection; settings: violence_district_settings["visuals"] }) {

  const __label   = get_world_label(model.id, settings);
  const __opacity = clamp(settings.esp_opacity / 100, 0, 1);
  const __outline = settings.text_outline
    ? "-1px -1px 0 rgba(0,0,0,.9), 1px -1px 0 rgba(0,0,0,.9), -1px 1px 0 rgba(0,0,0,.9), 1px 1px 0 rgba(0,0,0,.9)"
    : "none";

  if (!__label) return null;
  if (model.id === "window") {
    return (

      <svg
        aria-label="Violence District window ESP preview"
        className="pointer-events-none absolute z-20 overflow-visible"
        preserveAspectRatio="none"
        style={{

          color: rgba_from_hex(__label.color, __opacity),
          filter: "drop-shadow(0 0 2px currentColor) drop-shadow(0 0 7px currentColor)",
          height: projection.box.height,
          left: projection.box.left,
          top: projection.box.top,
          width: projection.box.width,

        }}
        viewBox="0 0 100 100"
      >
        <rect fill="none" height="96" rx="1" stroke="currentColor" strokeWidth="1.8" vectorEffect="non-scaling-stroke" width="96" x="2" y="2" />
        <path d="M50 92 V55 M50 55 L36 68 M50 55 L64 68" fill="none" stroke="currentColor" strokeLinecap="square" strokeLinejoin="miter" strokeWidth="2.4" vectorEffect="non-scaling-stroke" />
      </svg>

    );
  }
  if (model.id === "hook") {
    return (

      <div
        aria-label="Violence District hook ESP preview"
        className="pointer-events-none absolute z-20 flex flex-col items-center whitespace-nowrap font-medium"
        style={{

          color: rgba_from_hex(__label.color, __opacity),
          filter: settings.text_outline ? "drop-shadow(0 1px 1px rgba(0,0,0,.95)) drop-shadow(0 0 2px rgba(0,0,0,.9))" : "none",
          fontFamily: "Inter Variable, Inter, sans-serif",
          left: (projection.box.left + projection.box.right) * 0.5,
          top: Math.max(64, projection.box.top - 8),
          transform: "translate(-50%, -100%)",

        }}
      >
        <span className="relative grid size-[24px] place-items-center rounded-full border-[2px] border-current">
          <__Icon class_name="size-[12px] text-[#F5F5F8]" src={__hook_icon} />
          <span className="absolute top-[19px] left-1/2 size-0 -translate-x-1/2 border-x-[7px] border-t-[10px] border-x-transparent border-t-current" />
        </span>
        {__label.text ? <span className="mt-[12px] text-[#DADAE0]" style={{ fontSize: clamp(settings.text_size, 12, 14), lineHeight: 1 }}>{__label.text}</span> : null}
      </div>

    );
  }
  if (model.id === "pallet" || model.id === "pallet_dropped") {
    if (!__label.text) return null;
    return (

      <div
        aria-label={`Violence District ${model.id === "pallet" ? "available" : "dropped"} pallet ESP preview`}
        className="pointer-events-none absolute z-20 flex flex-col items-center whitespace-nowrap font-medium"
        style={{

          color: rgba_from_hex(__label.color, __opacity),
          filter: settings.text_outline ? "drop-shadow(0 1px 1px rgba(0,0,0,.95)) drop-shadow(0 0 2px rgba(0,0,0,.9))" : "none",
          fontFamily: "Inter Variable, Inter, sans-serif",
          fontSize: settings.text_size,
          left: (projection.box.left + projection.box.right) * 0.5,
          top: Math.max(50, projection.box.top - 5),
          transform: "translate(-50%, -100%)",

        }}
      >
        <span style={{ lineHeight: 1 }}>{__label.text}</span>
        <svg aria-hidden="true" className="mt-1 h-5 w-4 overflow-visible" viewBox="0 0 16 20">
          <circle cx="8" cy="3" fill="currentColor" r="2" />
          <path d="M8 5 L8 16 M5 13 L8 17 L11 13" fill="none" stroke="currentColor" strokeLinecap="round" strokeLinejoin="round" strokeWidth="1.8" />
        </svg>
      </div>

    );
  }
  if (model.id === "generator") {
    if (!settings.esp) return null;
    const __style       = get_generator_style(__label.color, settings.text_size, settings.esp_opacity);
    const __rail_height = clamp(projection.box.height * 0.62, 20, 96);
    const __rail_width  = clamp(__rail_height * 0.075, 3, 6);
    const __rail_left   = projection.box.right + clamp(projection.box.width * 0.08, 8, 18);
    const __rail_top    = (projection.box.top + projection.box.bottom - __rail_height) * 0.5;

    return (

      <>
        <div
          aria-label="Violence District generator ESP preview"
          className="pointer-events-none absolute z-20 flex flex-col items-center whitespace-nowrap font-medium"
          style={{

            color: rgba_from_hex(__style.color, __style.opacity),
            fontFamily: "Inter Variable, Inter, sans-serif",
            left: (projection.box.left + projection.box.right) * 0.5,
            textShadow: __outline,
            top: projection.box.top - 8,
            transform: "translate(-50%, -100%)",

          }}
        >
          <span style={{ color: __style.label_color, fontSize: __style.label_size, lineHeight: 1.2 }}>{__label.text}</span>
          <svg aria-hidden="true" className="mt-[5px] h-1 w-[10px] overflow-visible" viewBox="0 0 10 4">
            <path d="M0 0 L5 4 L10 0" fill="none" stroke="currentColor" strokeWidth="1.5" />
          </svg>
        </div>
        {__label.detail ? (
          <div
            aria-label="Violence District generator progress preview"
            className="pointer-events-none absolute z-20 flex flex-col items-center whitespace-nowrap font-medium"
            style={{

              color: rgba_from_hex(__label.color, __style.opacity),
              fontFamily: "Inter Variable, Inter, sans-serif",
              left: __rail_left + __rail_width * 0.5,
              textShadow: __outline,
              top: __rail_top,
              transform: "translateX(-50%)",

            }}
          >
            <span style={{ color: __style.progress_color, fontSize: __style.progress_size, lineHeight: 1, marginBottom: 5 }}>{__label.detail}</span>
            <span
              className="relative overflow-hidden border border-current bg-[#070B10]/60"
              style={{ borderRadius: __rail_width * 0.35, height: __rail_height, width: __rail_width }}
            >
              <span
                className="absolute right-0 bottom-0 left-0 bg-current"
                style={{ boxShadow: "0 0 8px currentColor", height: "63%" }}
              />
            </span>
          </div>
        ) : null}
      </>

    );
  }
  return (

    <div
      aria-label="Violence District world ESP preview"
      className="pointer-events-none absolute z-20 whitespace-nowrap font-medium"
      style={{

        color: rgba_from_hex(__label.color, __opacity),
        fontFamily: "Inter Variable, Inter, sans-serif",
        fontSize: settings.text_size,
        left: (projection.box.left + projection.box.right) * 0.5,
        textShadow: __outline,
        top: (projection.box.top + projection.box.bottom) * 0.5,
        transform: "translate(-50%, -50%)",

      }}
    >{__label.text}</div>

  );

}

/**begin violence district preview */
export function __ViolenceDistrictPreview({ settings }: { settings: violence_district_settings["visuals"] }) {

  const __reduced_motion               = useReducedMotion();
  const __canvas_ref                   = useRef<HTMLCanvasElement>(null);
  const __host_ref                     = useRef<HTMLDivElement>(null);
  const __scene_ref                    = useRef<scene_api | null>(null);
  const [identity, set_identity]       = useState<preview_identity>({ avatar_url: null, username: "Player" });
  const [model_id, set_model_id]       = useState<preview_model_id>("survivor");
  const [projection, set_projection]   = useState<model_projection | null>(null);
  const [status, set_status]           = useState<"loading" | "ready" | "unavailable">("loading");
  const __model                        = __models[model_id];

  useEffect(() => {

    const __canvas = __canvas_ref.current;
    const __host   = __host_ref.current;

    if (!__canvas || !__host) return;
    try {
      const __scene = create_scene(__canvas, __host, set_projection);

      __scene_ref.current = __scene;
      return () => {

        __scene.dispose();
        __scene_ref.current = null;

      };
    } catch {
      set_status("unavailable");
      return;
    }

  }, []);

  useEffect(() => {

    let __active = true;

    set_status("loading");
    set_projection(null);
    void __scene_ref.current?.set_model(__model).then((loaded) => {

      if (__active) set_status(loaded ? "ready" : "unavailable");

    });
    return () => {

      __active = false;

    };

  }, [__model]);

  useEffect(() => {

    __scene_ref.current?.set_facing_direction(
      status === "ready"
        && model_id === "killer"
        && settings.esp
        && settings.killer_esp
        && settings.facing_direction,
      settings.esp_opacity / 100,
    );

  }, [model_id, settings.esp, settings.esp_opacity, settings.facing_direction, settings.killer_esp, status]);

  useEffect(() => {

    const __outlined = ["generator", "pallet", "pallet_dropped", "hook"].includes(model_id);

    __scene_ref.current?.set_world_style(
      status === "ready"
        && __outlined
        && settings.esp
        && Boolean(settings[__model.enabled_key]),
      get_world_color(__model, settings),
      settings.esp_opacity / 100,
    );

  }, [__model, model_id, settings, status]);

  useEffect(() => {

    let __active = true;

    void load_identity().then((next) => {

      if (__active) set_identity(next);

    });
    return () => {

      __active = false;

    };

  }, []);

  return (

    <section className="flex size-full flex-col overflow-hidden bg-settings-full text-settings-text-primary" data-vd-preview>
      <header className="flex h-[70px] shrink-0 items-center justify-between gap-3 px-5">
        <div className="min-w-0">
          <h2 className="m-0 text-[18px] leading-[26px] font-medium tracking-[-0.01em] text-settings-text-primary">Preview</h2>
          <p className="m-0 text-[11px] leading-4 font-medium text-settings-text-secondary">Violence District</p>
        </div>
        <div className="flex items-center gap-2">
          <label className="relative block">
            <span className="sr-only">Preview model</span>
            <select
              aria-label="Preview model"
              className="h-8 appearance-none rounded-full border border-white/10 bg-black/28 pr-8 pl-3 text-[11px] font-medium text-white/72 outline-none focus-visible:ring-2 focus-visible:ring-white/50"
              onChange={(event) => set_model_id(event.target.value as preview_model_id)}
              value={model_id}
            >
              {__model_order.map((id) => <option key={id} value={id}>{__models[id].label}</option>)}
            </select>
            <__Icon class_name="pointer-events-none absolute top-1/2 right-2.5 size-3 -translate-y-1/2 text-white/46" src={__chevron_icon} />
          </label>
          <motion.button
            aria-label="Reset preview camera"
            className="grid size-8 place-items-center rounded-full border border-white/10 bg-black/28 text-white/58 outline-none focus-visible:ring-2 focus-visible:ring-white/50"
            onClick={() => __scene_ref.current?.reset_camera()}
            type="button"
            whileHover={{ backgroundColor: "rgba(0,0,0,0.5)", color: "rgba(255,255,255,0.9)" }}
            {...(!__reduced_motion ? { whileTap: { scale: 0.94 } } : {})}
          >
            <__Icon class_name="size-3.5" src={__reset_icon} />
          </motion.button>
        </div>
      </header>
      <div className="relative mx-3 mb-3 min-h-0 flex-1 overflow-hidden rounded-2xl bg-[#5B5B5B]" ref={__host_ref}>
        <canvas aria-label="Violence District 3D ESP preview" className="block size-full cursor-grab active:cursor-grabbing" ref={__canvas_ref} />
        {status === "ready" && projection && __model.kind === "player" ? <__PlayerHud identity={identity} model={__model} projection={projection} settings={settings} /> : null}
        {status === "ready" && projection && __model.kind === "world" ? <__WorldHud model={__model} projection={projection} settings={settings} /> : null}
        {status !== "ready" ? <div className="pointer-events-none absolute inset-0 grid place-items-center px-8 text-center">
          <p className="m-0 max-w-[210px] text-[11px] font-medium leading-5 text-white/54">{status === "loading" ? `Loading exact ${__model.label.toLowerCase()} model` : "VD model pack unavailable"}</p>
        </div> : null}
      </div>
    </section>

  );

}
