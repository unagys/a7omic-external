import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { RiCloseLine } from "@remixicon/react";
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { OBJLoader } from "three/examples/jsm/loaders/OBJLoader.js";

import { __Icon } from "../components/__icon";
import { __SettingsSelect as __Select } from "../components/__settings_controls";
import { build_avatar_preview, dispose_avatar_preview, load_avatar_preview_scene, load_world_preview_scene } from "../lib/__avatar_preview_scene";
import { get_icon } from "../lib/__icon_services";
import type { violence_district_settings } from "../lib/__settings_state";
import { add_generator_overlay, get_generator_style } from "./__generator_esp";
import { __VdPreviewHud, __VdPreviewIdentity, preview_opacity, type preview_health } from "./__vd_preview_hud";

const __bundled_models = import.meta.glob<string>("../assets/models/violence_district/*.obj", { eager: true, query: "?url", import: "default" });
const __bundled_world_scenes = import.meta.glob<string>("../assets/models/violence_district/*.scene.json", { eager: true, query: "?url", import: "default" });

export type preview_model_id = "exit_gate" | "generator" | "hatch" | "hook" | "killer" | "pallet" | "pallet_dropped" | "survivor" | "window";
type preview_kind = "player" | "world";

type preview_model = {

  color_key: keyof violence_district_settings["visuals"];
  distance: number;
  enabled_key: keyof violence_district_settings["visuals"];
  id: preview_model_id;
  kind: preview_kind;
  label: string;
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
    role: "Survivor",

  },
  killer: {

    color_key: "killer_color",
    distance: 68,
    enabled_key: "killer_esp",
    id: "killer",
    kind: "player",
    label: "Killer",
    role: "Killer",

  },
  generator: {

    color_key: "generator_color",
    distance: 24,
    enabled_key: "generators",
    id: "generator",
    kind: "world",
    label: "Generator",

  },
  pallet: {

    color_key: "pallet_color",
    distance: 18,
    enabled_key: "pallets",
    id: "pallet",
    kind: "world",
    label: "Pallet",

  },
  pallet_dropped: {

    color_key: "pallet_color",
    distance: 22,
    enabled_key: "pallets",
    id: "pallet_dropped",
    kind: "world",
    label: "Dropped Pallet",

  },
  window: {

    color_key: "window_color",
    distance: 14,
    enabled_key: "windows",
    id: "window",
    kind: "world",
    label: "Window",

  },
  exit_gate: {

    color_key: "exit_gate_color",
    distance: 42,
    enabled_key: "exit_gates",
    id: "exit_gate",
    kind: "world",
    label: "Exit Gate",

  },
  hook: {

    color_key: "hook_color",
    distance: 30,
    enabled_key: "hooks",
    id: "hook",
    kind: "world",
    label: "Hook",

  },
  hatch: {

    color_key: "hatch_color",
    distance: 12,
    enabled_key: "hatch",
    id: "hatch",
    kind: "world",
    label: "Hatch",

  },

};

const __model_order: preview_model_id[] = ["survivor", "killer", "generator", "pallet", "pallet_dropped", "window", "exit_gate", "hook", "hatch"];
const __unavailable_models = __model_order
  .filter((id) => {

    const __asset_id = id === "pallet_dropped" ? "pallet" : id;

    return __models[id].kind === "world"
      && !__bundled_models[`../assets/models/violence_district/${__asset_id}.obj`]
      && !__bundled_world_scenes[`../assets/models/violence_district/${__asset_id}.scene.json`];

  })
  .map((id) => __models[id].label);
const __unavailable_reasons = Object.fromEntries(__unavailable_models.map((label) => [label, "Preview model not captured yet"]));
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
const __facing_length = 12;
const __facing_width  = 5.5;

/**begin preview model options */
export function get_preview_model_options() {

  return __model_order.map((id) => __models[id].label);

}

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

  dispose_avatar_preview(model);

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
  let __world_color      = 0x478af7;
  let __world_opacity    = 1;
  let __world_visible    = false;
  let __model_id: preview_model_id = "survivor";
  let __focus_y          = 0;
  let __distance         = 12;
  let __generation       = 0;
  let __disposed         = false;
  let __intersecting     = true;
  let __last_height      = 0;
  let __last_pixel_ratio = 0;
  let __last_width       = 0;
  let __looping          = false;

  __renderer.outputColorSpace = THREE.SRGBColorSpace;
  __renderer.setClearColor(0x5b5b5b, 1);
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

    if (__model_id === "pallet_dropped") {
      __camera.position.set(__distance * 0.72, __focus_y + __distance * 0.92, __distance * 0.72);
      __controls.target.set(0, __focus_y * 0.35, 0);
    } else if (__model_id === "hatch") {
      __camera.position.set(__distance * 0.56, __focus_y + __distance * 0.9, __distance * 0.68);
      __controls.target.set(0, __focus_y * 0.28, 0);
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
        ? 1.75
        : __model_id === "hatch"
          ? 1.55
        : __model_id === "pallet"
          ? 1.5
          : 1.3;

    if (!Number.isFinite(__size.y) || __size.y <= 0.01) return;
    __focus_y  = __center.y;
    __distance = clamp(
      Math.max(__size.y, __size.x / Math.max(__camera.aspect, 0.25), __size.z)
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

    if (__disposed) return;
    const __width        = Math.max(1, host.clientWidth);
    const __height       = Math.max(1, host.clientHeight);
    const __pixel_ratio  = Math.min(window.devicePixelRatio, 2);
    const __size_changed = __width !== __last_width || __height !== __last_height;

    if (!__size_changed && __pixel_ratio === __last_pixel_ratio) {

      return;

    }

    if (__pixel_ratio !== __last_pixel_ratio) __renderer.setPixelRatio(__pixel_ratio);
    if (__size_changed) __renderer.setSize(__width, __height, false);
    __last_width       = __width;
    __last_height      = __height;
    __last_pixel_ratio = __pixel_ratio;

    __viewport.set(__width, __height);

    if (!__size_changed) {

      update_projection();
      return;

    }

    __camera.aspect = __width / __height;
    __camera.updateProjectionMatrix();
    if (__model.children.length > 0) fit_model();

  }

  function render() {

    if (!__disposed) __renderer.render(__scene, __camera);

  }

  function stop_loop() {

    if (!__looping) return;
    __renderer.setAnimationLoop(null);
    __looping = false;

  }

  function start_loop() {

    if (__disposed || __looping || document.hidden || !__intersecting) return;
    __renderer.setAnimationLoop(render);
    __looping = true;

  }

  function handle_visibility() {

    if (document.hidden) {

      stop_loop();
      return;

    }

    resize();
    start_loop();

  }

  const __resize = new ResizeObserver(resize);
  const __intersection = new IntersectionObserver((entries) => {

    const __latest = entries.at(-1);

    if (!__latest) return;
    __intersecting = __latest.isIntersecting;

    if (!__intersecting) {

      stop_loop();
      return;

    }

    resize();
    start_loop();

  }, { threshold: 0.01 });

  __resize.observe(host);
  __intersection.observe(host);
  __controls.addEventListener("change", update_projection);
  document.addEventListener("visibilitychange", handle_visibility);
  window.addEventListener("resize", resize);
  resize();
  start_loop();

  return {

    dispose: () => {

      __disposed = true;
      __generation += 1;
      __looping = false;
      __renderer.setAnimationLoop(null);
      __resize.disconnect();
      __intersection.disconnect();
      __controls.removeEventListener("change", update_projection);
      __controls.dispose();
      document.removeEventListener("visibilitychange", handle_visibility);
      window.removeEventListener("resize", resize);
      dispose_model(__model);
      __facing.geometry.dispose();
      __facing.material.dispose();
      __renderer.dispose();

    },
    reset_camera,
    set_facing_direction: (visible, opacity) => {

      __facing.visible = visible;
      __facing.material.opacity = clamp(opacity, 0, 1);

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
        let __next: THREE.Group;
        let __keep_world_materials = false;

        if (model.kind === "player") {
          const __scene = await load_avatar_preview_scene(model.id === "killer" ? "7bb_bian1" : "x28bian");
          const __avatar = __scene?.avatars[0];

          if (!__scene || !__avatar) return false;
          __next = build_avatar_preview(__avatar, __scene.textures ?? []);
        } else {
          const __asset_id = model.id === "pallet_dropped" ? "pallet" : model.id;
          const __world_scene = __asset_id === "generator" || __asset_id === "pallet"
            ? await load_world_preview_scene(__asset_id)
            : null;
          const __world_model = __world_scene?.avatars[0];

          if (__world_scene && __world_model) {
            __next = build_avatar_preview(__world_model, __world_scene.textures ?? []);
            __keep_world_materials = true;
          } else {
            const __asset = __bundled_models[`../assets/models/violence_district/${__asset_id}.obj`];

            if (!__asset) return false;
            __next = await __loader.loadAsync(__asset);
          }
        }

        if (__disposed || __request !== __generation) {
          dispose_model(__next);
          return false;
        }
        const __outlined = true;
        const __silhouette = model.kind === "player" || model.id === "generator";
        const __next_world_lines: THREE.LineSegments[] = [];
        const __next_world_meshes: THREE.Mesh[] = [];

        if (model.id === "pallet_dropped") __next.rotation.z = Math.PI * 0.5;

        __next.traverse((object) => {

          if (!(object instanceof THREE.Mesh)) return;
          if (model.kind === "world" && !__keep_world_materials) {
            const __material = new THREE.MeshStandardMaterial({ color: model.id === "generator" ? 0x222a31 : 0xd6d9dd, metalness: 0.02, roughness: 0.72 });

            if (Array.isArray(object.material)) {
              for (const __old of object.material) __old.dispose();
            } else object.material.dispose();
            object.material = __material;
          }
          if (__outlined) __next_world_meshes.push(object);

        });
        const __next_generator = __silhouette
          ? add_generator_overlay(__next_world_meshes, __viewport)
          : null;

        if (__outlined && !__silhouette) {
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

function __PlayerHud({ health = "Healthy", model, projection, settings }: { health?: preview_health; model: preview_model; projection: model_projection; settings: violence_district_settings["visuals"] }) {

  const __box = projection.box;
  const __opacity = clamp(settings.esp_opacity / 100, 0, 1);
  const __model_color = rgba_from_hex(health === "Downed" && model.id === "survivor" && settings.downed_indicator ? settings.downed_survivor_color : String(settings[model.color_key]), __opacity);
  const __text_color = rgba_from_hex("#F5F5F5", __opacity);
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
      {settings.esp_preset === "detailed" ? <__VdPreviewIdentity box={__box} health={health} id={model.id === "killer" ? "killer" : "survivor"} meters={Math.round(model.distance * 0.28)} settings={settings} /> : null}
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

function __RollingText({ value }: { value: string }) {

  const __reduced_motion = useReducedMotion();

  return (

    <span className="grid h-4 overflow-hidden leading-4">
      <AnimatePresence initial={false}>
        <motion.span
          animate={{ opacity: 1, y: 0 }}
          className="col-start-1 row-start-1"
          exit={{ opacity: 0, y: __reduced_motion ? 0 : -8 }}
          initial={{ opacity: 0, y: __reduced_motion ? 0 : 8 }}
          key={value}
          transition={{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }}
        >
          {value}
        </motion.span>
      </AnimatePresence>
    </span>

  );

}

/**begin violence district preview */
export function __ViolenceDistrictPreview({ controls, model_id: selected_model_id, on_close, settings }: { controls?: ReactNode; model_id?: preview_model_id; on_close?: (() => void) | undefined; settings: violence_district_settings["visuals"] }) {

  const __reduced_motion               = useReducedMotion();
  const __canvas_ref                   = useRef<HTMLCanvasElement>(null);
  const __host_ref                     = useRef<HTMLDivElement>(null);
  const __scene_ref                    = useRef<scene_api | null>(null);
  const [local_model_id, set_model_id] = useState<preview_model_id>("survivor");
  const [projection, set_projection]   = useState<model_projection | null>(null);
  const [status, set_status]           = useState<"loading" | "ready" | "unavailable">("loading");
  const [far, set_far]                 = useState(false);
  const [focused, set_focused]         = useState(true);
  const [health, set_health]           = useState<preview_health>("Healthy");
  const [reset_turn, set_reset_turn]   = useState(0);
  const model_id                       = selected_model_id ?? local_model_id;
  const __model                        = __models[model_id];
  const __meters                       = far ? 60 : 18;
  const __detailed                     = settings.esp_preset === "detailed";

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

    const __outlined = true;

    __scene_ref.current?.set_world_style(
      status === "ready"
        && __outlined
        && (__model.kind === "world" || settings.esp)
        && Boolean(settings[__model.enabled_key]),
      model_id === "survivor" && health === "Downed" && settings.downed_indicator ? settings.downed_survivor_color : get_world_color(__model, settings),
      settings.esp_opacity / 100 * preview_opacity(settings.esp_preset, __meters, focused, model_id === "killer" || (model_id === "survivor" && health === "Downed" && settings.downed_indicator)),
    );

  }, [__meters, __model, focused, health, model_id, settings, status]);

  function select_model(label: string) {

    const __next = __model_order.find((id) => __models[id].label === label);

    if (__next) set_model_id(__next);

  }

  return (

    <section className="flex size-full flex-col overflow-hidden bg-settings-full text-settings-text-primary" data-vd-preview>
      <header className="flex h-[70px] shrink-0 items-center justify-between px-6">
        <div>
          <h2 className="m-0 text-[18px] leading-[26px] font-medium tracking-[-0.01em] text-settings-text-primary">Preview</h2>
          <p className="m-0 text-[11px] leading-4 font-medium text-settings-text-secondary">{__model.label} ESP</p>
        </div>
        {on_close ? <motion.button aria-label="Close 3D preview" className="grid size-7 place-items-center rounded-full text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-white/50" onClick={on_close} type="button" whileHover={{ color: "#FFFFFF" }}><RiCloseLine className="size-4" /></motion.button> : null}
      </header>
      <div className="relative mx-3 mb-3 min-h-0 flex-1 overflow-hidden rounded-2xl bg-[#5B5B5B]" ref={__host_ref}>
        <canvas aria-label="Violence District 3D ESP preview" className="block size-full cursor-grab active:cursor-grabbing" ref={__canvas_ref} />
        <div className="absolute top-3 right-12 z-40">
          {controls ?? <__Select disabled_options={__unavailable_models} label="Violence District preview model" on_change={select_model} option_reasons={__unavailable_reasons} options={get_preview_model_options()} pill value={__model.label} />}
        </div>
        <motion.button
          aria-label="Reset preview camera"
          className="absolute top-3 right-3 z-40 grid size-8 place-items-center rounded-full border border-settings-border bg-settings-primary text-settings-text-primary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]"
          onClick={() => {

            __scene_ref.current?.reset_camera();
            set_reset_turn((turn) => turn + 1);

          }}
          type="button"
          whileHover={{ backgroundColor: "lab(27.036% 0 0)", borderColor: "lab(48.496% 0 0)" }}
        >
          <motion.span animate={{ rotate: reset_turn * -360 }} className="grid size-3.5 place-items-center" transition={{ duration: __reduced_motion ? 0 : 0.42, ease: [0.22, 1, 0.36, 1] }}>
            <__Icon class_name="size-3.5" src={__reset_icon} />
          </motion.span>
        </motion.button>
        {!controls ? <div className="absolute bottom-3 left-3 z-30 flex items-center gap-1">
          {model_id === "survivor" ? <motion.button aria-label="Preview health" className="rounded-full bg-black/25 px-2 py-1 text-[11px] text-white/60" onClick={() => set_health(health === "Healthy" ? "Injured" : health === "Injured" ? "Downed" : "Healthy")} type="button" whileHover={{ color: "#FFFFFF" }}><__RollingText value={health} /></motion.button> : null}
          <motion.button aria-label="Preview distance" className="rounded-full bg-black/25 px-2 py-1 text-[11px] text-white/60" onClick={() => set_far(!far)} type="button" whileHover={{ color: "#FFFFFF" }}><__RollingText value={far ? "Far" : "Near"} /></motion.button>
          {settings.esp_preset === "focus" ? <motion.button aria-label="Preview focus" aria-pressed={focused} className="rounded-full bg-black/25 px-2 py-1 text-[11px] text-white/60" onClick={() => set_focused(!focused)} type="button" whileHover={{ color: "#FFFFFF" }}><__RollingText value={focused ? "Focused" : "Unfocused"} /></motion.button> : null}
        </div> : null}
        {status === "ready" && projection && __model.kind === "player" ? <__PlayerHud health={health} model={{ ...__model, distance: __meters / 0.28 }} projection={projection} settings={settings} /> : null}
        {status === "ready" && projection && __detailed && __model.kind === "world" ? <__WorldHud model={{ ...__model, distance: __meters / 0.28 }} projection={projection} settings={settings} /> : null}
        {status === "ready" && projection && !__detailed ? <__VdPreviewHud box={projection.box} focused={focused} health={health} id={model_id} label={__model.label} meters={__meters} settings={settings} /> : null}
        {status !== "ready" ? <div className="pointer-events-none absolute inset-0 grid place-items-center px-8 text-center">
          <p className="m-0 max-w-[210px] text-[11px] font-medium leading-5 text-white/54">{status === "loading" ? "Loading model" : "Model unavailable"}</p>
        </div> : null}
      </div>
    </section>

  );

}
