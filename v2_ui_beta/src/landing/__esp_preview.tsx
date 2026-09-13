import { motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState, type CSSProperties, type ReactNode, type RefObject } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";

import __mock_avatar from "../assets/fuckin_mock.av.png";
import { __Icon } from "../components/__icon";
import { __EspDrawFrame, type esp_draw_frame } from "../components/__esp_draw_frame";
import {
  build_avatar_preview,
  dispose_avatar_preview,
  load_avatar_preview_scene,
  type avatar_preview_avatar,
  type avatar_preview_texture,
} from "../lib/__avatar_preview_scene";
import { get_icon } from "../lib/__icon_services";
import { invoke_preview_backend } from "../lib/__bridge";

export type esp_preview_settings = {

  arrow_distance?: number;
  arrow_opacity?: number;
  arrow_size?: number;
  box_enabled: boolean;
  box_fill_opacity?: number;
  box_filled?: boolean;
  box_mode?: "corner" | "full";
  box_outline?: boolean;
  box_thickness?: number;
  box_type?: "corner" | "cube" | "full";
  chams_enabled?: boolean;
  chams_fill?: boolean;
  chams_fill_opacity?: number;
  chams_hidden_fill_color?: string;
  chams_outline?: boolean;
  chams_outline_opacity?: number;
  chams_target_fill_color?: string;
  chams_team_fill_color?: string;
  chams_through_walls?: boolean;
  display_name: boolean;
  distance: boolean;
  direction_length?: number;
  enemy_esp?: boolean;
  enabled: boolean;
  fade_distance?: number;
  font?: "inter" | "inter_medium" | "monospace";
  font_size?: number;
  head_dot?: boolean;
  health_bar: boolean;
  health_bar_color: string;
  health_text: boolean;
  ignore_friends?: boolean;
  indicator?: boolean;
  joint_dots?: boolean;
  look_direction?: boolean;
  max_distance?: number;
  name: boolean;
  not_visible_color?: string;
  offscreen_style?: "avatar_chip" | "minimal_chevron" | "segmented_arc";
  opacity?: number;
  prediction_dot?: boolean;
  profile_picture?: boolean;
  skeleton?: boolean;
  skeleton_thickness?: number;
  snapline?: boolean;
  target_color?: string;
  target_highlight?: boolean;
  target_line?: boolean;
  target_part_dot?: boolean;
  team_check?: boolean;
  team_color?: string;
  team_esp?: boolean;
  team_label?: boolean;
  text_color: string;
  text_background?: boolean;
  text_background_color?: string;
  text_gradient?: boolean;
  text_gradient_color?: string;
  text_outline?: boolean;
  text_shadow?: boolean;
  tracer_origin?: "bottom" | "center" | "mouse";
  tracer_thickness?: number;
  tracers?: boolean;
  visible_color: string;
  wallcheck?: boolean;
  weapons: boolean;

};

export type esp_preview_state = "enemy" | "friend" | "hidden" | "offscreen" | "target" | "team";

type screen_point = {

  x: number;
  y: number;

};

type screen_rig = {

  direction: { end: screen_point; start: screen_point } | null;
  lines: { from: string; start: screen_point; to: string; end: screen_point }[];
  parts: { forward: screen_point | null; name: string; position: screen_point; size: screen_point; up: screen_point | null }[];
  points: { name: string; point: screen_point }[];

};

type screen_box = {

  bottom: number;
  height: number;
  left: number;
  right: number;
  rig: screen_rig;
  top: number;
  viewport_height: number;
  viewport_width: number;
  width: number;

};

type pill_style = CSSProperties & {

  text_gradient?: string | undefined;

};

type rig_cache = {

  bounds: Map<THREE.Object3D, THREE.Box3>;
  curves: Map<THREE.Object3D, ReturnType<typeof limb_curve>>;
  fronts: Map<THREE.Object3D, THREE.Vector3>;
  objects: Map<string, THREE.Object3D | undefined>;

};

function create_rig_cache(): rig_cache {

  return { bounds: new Map(), curves: new Map(), fronts: new Map(), objects: new Map() };

}

function object_bounds(object: THREE.Object3D, cache: rig_cache) {

  let bounds = cache.bounds.get(object);

  if (!bounds) {
    bounds = new THREE.Box3().setFromObject(object);
    cache.bounds.set(object, bounds);
  }
  return bounds;

}

type scene_api = {

  dispose: () => void;
  get_view: () => preview_view;
  reset_camera: () => void;
  set_avatar: (avatar: avatar_preview_avatar, textures: avatar_preview_texture[]) => boolean;
  set_chams: (style: chams_style | null) => void;
  set_view: (view: preview_view) => void;

};

type chams_style = {

  color: string;
  fill: boolean;
  fill_opacity: number;
  outline: boolean;
  outline_opacity: number;
  through_walls: boolean;

};

export type preview_view = {

  position: [number, number, number];
  target: [number, number, number];

};

type preview_status = "loading" | "ready" | "unavailable";

const __camera_icon = get_icon("camera-1");
const __rig_parts = [

  ["Head", ["Head"]],
  ["HumanoidRootPart", ["HumanoidRootPart"]],
  ["UpperTorso", ["UpperTorso"]],
  ["LowerTorso", ["LowerTorso"]],
  ["LeftUpperArm", ["LeftUpperArm"]],
  ["LeftLowerArm", ["LeftLowerArm"]],
  ["LeftHand", ["LeftHand"]],
  ["RightUpperArm", ["RightUpperArm"]],
  ["RightLowerArm", ["RightLowerArm"]],
  ["RightHand", ["RightHand"]],
  ["LeftUpperLeg", ["LeftUpperLeg"]],
  ["LeftLowerLeg", ["LeftLowerLeg"]],
  ["LeftFoot", ["LeftFoot"]],
  ["RightUpperLeg", ["RightUpperLeg"]],
  ["RightLowerLeg", ["RightLowerLeg"]],
  ["RightFoot", ["RightFoot"]],
  ["Torso", ["Torso"]],
  ["Left Arm", ["Left Arm", "Left_Arm"]],
  ["Right Arm", ["Right Arm", "Right_Arm"]],
  ["Left Leg", ["Left Leg", "Left_Leg"]],
  ["Right Leg", ["Right Leg", "Right_Leg"]],

] as const;
const __rig_bones = [

  ["Head", "UpperTorso"],
  ["UpperTorso", "LowerTorso"],
  ["UpperTorso", "LeftUpperArm"],
  ["LeftUpperArm", "LeftLowerArm"],
  ["LeftLowerArm", "LeftHand"],
  ["UpperTorso", "RightUpperArm"],
  ["RightUpperArm", "RightLowerArm"],
  ["RightLowerArm", "RightHand"],
  ["LowerTorso", "LeftUpperLeg"],
  ["LeftUpperLeg", "LeftLowerLeg"],
  ["LeftLowerLeg", "LeftFoot"],
  ["LowerTorso", "RightUpperLeg"],
  ["RightUpperLeg", "RightLowerLeg"],
  ["RightLowerLeg", "RightFoot"],

] as const;

function clamp(value: number, minimum: number, maximum: number) {

  return Math.min(maximum, Math.max(minimum, value));

}

function project_point(point: THREE.Vector3, camera: THREE.PerspectiveCamera, width: number, height: number) {

  const __point = point.clone().project(camera);

  if (![__point.x, __point.y, __point.z].every(Number.isFinite)) return null;
  return {

    x: (__point.x * 0.5 + 0.5) * width,
    y: (-__point.y * 0.5 + 0.5) * height,

  } satisfies screen_point;

}

function project_bounds(bounds: THREE.Box3, camera: THREE.PerspectiveCamera, width: number, height: number) {

  const __points = [

    new THREE.Vector3(bounds.min.x, bounds.min.y, bounds.min.z),
    new THREE.Vector3(bounds.min.x, bounds.min.y, bounds.max.z),
    new THREE.Vector3(bounds.min.x, bounds.max.y, bounds.min.z),
    new THREE.Vector3(bounds.min.x, bounds.max.y, bounds.max.z),
    new THREE.Vector3(bounds.max.x, bounds.min.y, bounds.min.z),
    new THREE.Vector3(bounds.max.x, bounds.min.y, bounds.max.z),
    new THREE.Vector3(bounds.max.x, bounds.max.y, bounds.min.z),
    new THREE.Vector3(bounds.max.x, bounds.max.y, bounds.max.z),

  ].map((point) => project_point(point, camera, width, height)).filter((point): point is screen_point => Boolean(point));
  const __x = __points.map((point) => point.x);
  const __y = __points.map((point) => point.y);

  return {

    bottom: Math.max(...__y),
    left: Math.min(...__x),
    right: Math.max(...__x),
    top: Math.min(...__y),

  };

}

function project_axis(object: THREE.Object3D, origin: THREE.Vector3, axis: THREE.Vector3, camera: THREE.PerspectiveCamera, width: number, height: number) {

  const __start = project_point(origin, camera, width, height);
  const __end   = project_point(axis.transformDirection(object.matrixWorld).add(origin), camera, width, height);

  if (!__start || !__end) return null;
  return { x: __end.x - __start.x, y: __end.y - __start.y };

}

function object_vertices(object: THREE.Object3D) {

  const __points: THREE.Vector3[] = [];

  object.traverse((child) => {

    if (!(child instanceof THREE.Mesh)) return;
    const __positions = child.geometry.getAttribute("position");

    if (!__positions) return;
    for (let index = 0; index < __positions.count; index += 1) {
      __points.push(new THREE.Vector3().fromBufferAttribute(__positions, index).applyMatrix4(child.matrixWorld));
    }

  });
  return __points;

}

function slice_center(points: THREE.Vector3[], bounds: THREE.Box3, y: number, radius: number) {

  const __near  = points.filter((point) => Math.abs(point.y - y) <= radius);
  const __slice = new THREE.Box3().setFromPoints(__near.length > 0 ? __near : points);

  return new THREE.Vector3(
    (__slice.min.x + __slice.max.x) * 0.5,
    y,
    (__slice.min.z + __slice.max.z) * 0.5,
  );

}

function limb_curve(object: THREE.Object3D, bounds: THREE.Box3) {

  const __points = object_vertices(object);
  const __height = bounds.max.y - bounds.min.y;

  if (__points.length < 3 || !Number.isFinite(__height) || __height <= Number.EPSILON) return null;
  const __radius = __height * 0.18;
  const __middle = (bounds.max.y + bounds.min.y) * 0.5;

  return {

    bottom: slice_center(__points, bounds, bounds.min.y, __radius),
    middle: slice_center(__points, bounds, __middle, __radius),
    top: slice_center(__points, bounds, bounds.max.y, __radius),

  };

}

function front_point(object: THREE.Object3D, origin: THREE.Vector3, forward: THREE.Vector3) {

  const __points = object_vertices(object);
  const __extent = __points.reduce((extent, point) => Math.max(extent, point.clone().sub(origin).dot(forward)), 0);

  return origin.clone().addScaledVector(forward, __extent);

}

function project_rig(group: THREE.Group, camera: THREE.PerspectiveCamera, width: number, height: number, cache: rig_cache) {

  const __objects = new Map<string, THREE.Object3D>();
  const __bounds  = new Map<string, THREE.Box3>();
  const __world   = new Map<string, THREE.Vector3>();
  const __points  = new Map<string, screen_point>();
  const __parts: screen_rig["parts"] = [];

  function add_point(name: string, point: THREE.Vector3) {

    const __screen = project_point(point, camera, width, height);

    if (!__screen) return;
    __world.set(name, point);
    __points.set(name, __screen);

  }

  function add_preview_point(name: string, point: THREE.Vector3) {

    const __screen = project_point(point, camera, width, height);

    if (!__screen) return;
    __world.set(name, point);
    __points.set(name, __screen);
    __parts.push({

      forward: null,
      name,
      position: __screen,
      size: { x: 0, y: 0 },
      up: null,

    });

  }

  for (const [__name, __aliases] of __rig_parts) {
    if (!cache.objects.has(__name)) cache.objects.set(__name, __aliases.map((alias) => group.getObjectByName(alias)).find(Boolean));
    const __object = cache.objects.get(__name);

    if (!__object) continue;
    const __box    = object_bounds(__object, cache);
    const __center = __box.getCenter(new THREE.Vector3());

    __objects.set(__name, __object);
    __bounds.set(__name, __box);
    add_point(__name, __center);
    const __screen_bounds = project_bounds(__box, camera, width, height);

    __parts.push({

      forward: project_axis(__object, __center, new THREE.Vector3(0, 0, -1), camera, width, height),
      name: __name,
      position: project_point(__center, camera, width, height)!,
      size: { x: __screen_bounds.right - __screen_bounds.left, y: __screen_bounds.bottom - __screen_bounds.top },
      up: project_axis(__object, __center, new THREE.Vector3(0, 1, 0), camera, width, height),

    });
  }
  const __line_names: (readonly [string, string])[] = [];
  const __torso = __bounds.get("Torso");
  const __r6_limbs = [

    ["Left Arm", "Top", "Torso Top"],
    ["Right Arm", "Top", "Torso Top"],
    ["Left Leg", "Top", "Torso Bottom"],
    ["Right Leg", "Top", "Torso Bottom"],

  ] as const;

  if (__torso && __r6_limbs.some(([name]) => __bounds.has(name))) {
    const __center = __torso.getCenter(new THREE.Vector3());

    add_preview_point("Torso Top", new THREE.Vector3(__center.x, __torso.max.y, __center.z));
    add_preview_point("Torso Bottom", new THREE.Vector3(__center.x, __torso.min.y, __center.z));
    if (__points.has("Head")) __line_names.push(["Head", "Torso Top"]);
    __line_names.push(["Torso Top", "Torso"], ["Torso", "Torso Bottom"]);
    for (const [__name, __proximal, __hub] of __r6_limbs) {
      const __box = __bounds.get(__name);

      if (!__box) continue;
      const __center     = __box.getCenter(new THREE.Vector3());
      const __object     = __objects.get(__name)!;

      if (!cache.curves.has(__object)) cache.curves.set(__object, limb_curve(__object, __box));
      const __curve      = cache.curves.get(__object);
      const __top        = `${__name} ${__proximal}`;
      const __bottom     = `${__name} Bottom`;
      const __top_point  = __curve?.top ?? new THREE.Vector3(__center.x, __box.max.y, __center.z);
      const __end_point  = __curve?.bottom ?? new THREE.Vector3(__center.x, __box.min.y, __center.z);
      const __elbow      = __name === "Left Arm" ? "Left Arm Elbow" : __name === "Right Arm" ? "Right Arm Elbow" : null;

      add_preview_point(__top, __top_point);
      add_preview_point(__bottom, __end_point);
      if (__elbow) {
        add_preview_point(__elbow, __curve?.middle ?? __center);
        __line_names.push([__hub, __top], [__top, __elbow], [__elbow, __bottom]);
      } else {
        __line_names.push([__hub, __top], [__top, __name], [__name, __bottom]);
      }
    }
  } else {
    __line_names.push(...__rig_bones);
  }
  const __lines = __line_names.flatMap(([from, to]) => {

    const __start = __points.get(from);
    const __end   = __points.get(to);

    return __start && __end ? [{ from, start: __start, to, end: __end }] : [];

  });
  const __used = new Set(__lines.flatMap(({ from, to }) => [from, to]));

  if (__points.has("Head")) __used.add("Head");
  const __direction_name = ["Head", "HumanoidRootPart", "UpperTorso", "Torso"].find((name) => __points.has(name));
  let __direction: screen_rig["direction"] = null;

  if (__direction_name) {
    const __object = __objects.get(__direction_name)!;
    const __center  = __world.get(__direction_name)!;
    const __forward = new THREE.Vector3(0, 0, 1).transformDirection(__object.matrixWorld);
    if (!cache.fronts.has(__object)) cache.fronts.set(__object, front_point(__object, __center, __forward));
    const __origin  = cache.fronts.get(__object)!;
    const __start   = project_point(__origin, camera, width, height);
    const __end     = project_point(__origin.clone().add(__forward), camera, width, height);

    if (__start && __end && Math.hypot(__end.x - __start.x, __end.y - __start.y) > Number.EPSILON) {
      __direction = { end: __end, start: __start };
      __parts.push({

        forward: { x: __end.x - __start.x, y: __end.y - __start.y },
        name: "__PreviewLookOrigin",
        position: __start,
        size: { x: 0, y: 0 },
        up: project_axis(__object, __origin, new THREE.Vector3(0, 1, 0), camera, width, height),

      });
    }
  }
  return {

    direction: __direction,
    lines: __lines,
    parts: __parts,
    points: Array.from(__used).flatMap((name) => {

      const __point = __points.get(name);

      return __point ? [{ name, point: __point }] : [];

    }),

  } satisfies screen_rig;

}

function project_character(group: THREE.Group, camera: THREE.PerspectiveCamera, width: number, height: number, cache: rig_cache) {

  const __bounds  = object_bounds(group, cache);
  const __screen  = project_bounds(__bounds, camera, width, height);

  return {

    bottom: __screen.bottom,
    height: __screen.bottom - __screen.top,
    left: __screen.left,
    right: __screen.right,
    rig: project_rig(group, camera, width, height, cache),
    top: __screen.top,
    viewport_height: height,
    viewport_width: width,
    width: __screen.right - __screen.left,

  } satisfies screen_box;

}

function create_scene(canvas: HTMLCanvasElement, host: HTMLElement, on_box: (box: screen_box) => void) {

  const __renderer = new THREE.WebGLRenderer({ alpha: true, antialias: true, canvas, powerPreference: "high-performance" });
  const __scene    = new THREE.Scene();
  const __camera   = new THREE.PerspectiveCamera(35, 1, 0.1, 120);
  const __controls = new OrbitControls(__camera, canvas);
  const __ground   = new THREE.Mesh(
    new THREE.CircleGeometry(4.8, 64),
    new THREE.MeshStandardMaterial({ color: 0x17191d, metalness: 0.02, roughness: 0.94 }),
  );
  let __avatar           = new THREE.Group();
  let __rig_cache         = create_rig_cache();
  let __focus_y          = 3;
  let __camera_distance  = 12;
  let __disposed         = false;
  let __intersecting     = true;
  let __last_height      = 0;
  let __last_pixel_ratio = 0;
  let __last_width       = 0;
  let __looping          = false;
  let __chams_fill: THREE.Group | null = null;
  let __chams_outline: THREE.Group | null = null;
  let __chams_style: chams_style | null = null;

  __renderer.outputColorSpace = THREE.SRGBColorSpace;
  __renderer.shadowMap.enabled     = true;
  __renderer.shadowMap.type        = THREE.PCFSoftShadowMap;
  __renderer.shadowMap.autoUpdate  = false;
  __renderer.shadowMap.needsUpdate = true;
  __camera.position.set(4.8, 4.6, 10.8);
  __controls.target.set(0, 3, 0);
  __controls.enableDamping = false;
  __controls.enablePan     = false;
  __controls.maxPolarAngle = Math.PI * 0.55;
  __controls.minPolarAngle = Math.PI * 0.16;
  __controls.update();
  __ground.rotation.x    = -Math.PI * 0.5;
  __ground.receiveShadow = true;
  __scene.add(__ground, __avatar);
  __scene.add(new THREE.HemisphereLight(0xe8efff, 0x181a1e, 2.6));
  const __key = new THREE.DirectionalLight(0xffffff, 3.4);

  __key.castShadow = true;
  __key.position.set(-5, 10, 8);
  __key.shadow.mapSize.set(1024, 1024);
  __scene.add(__key);
  const __rim = new THREE.DirectionalLight(0x93b9ff, 1.6);

  __rim.position.set(6, 5, -7);
  __scene.add(__rim);

  function dispose_chams(group: THREE.Group | null) {

    if (!group) return;
    __scene.remove(group);
    group.traverse((object) => {

      if (!(object instanceof THREE.Mesh)) return;
      const __materials = Array.isArray(object.material) ? object.material : [object.material];

      for (const __material of __materials) __material.dispose();

    });

  }

  function clear_chams() {

    dispose_chams(__chams_fill);
    dispose_chams(__chams_outline);
    __chams_fill    = null;
    __chams_outline = null;

  }

  function build_chams(name: string, style: chams_style, opacity: number, side: THREE.Side) {

    const __group = __avatar.clone(true);

    __group.name = name;
    __group.traverse((object) => {

      if (object instanceof THREE.Sprite) {

        object.visible = false;
        return;

      }
      if (!(object instanceof THREE.Mesh)) return;
      object.castShadow    = false;
      object.receiveShadow = false;
      object.renderOrder   = style.through_walls ? 30 : 3;
      object.material      = new THREE.MeshBasicMaterial({

        color: style.color,
        depthTest: !style.through_walls,
        depthWrite: false,
        opacity: clamp(opacity, 0, 1),
        side,
        transparent: true,

      });

    });
    return __group;

  }

  function set_chams(style: chams_style | null) {

    clear_chams();
    __chams_style = style;
    if (!style || __avatar.children.length === 0) return;
    if (style.outline) {
      __chams_outline = build_chams("esp_chams_outline", style, style.outline_opacity, THREE.BackSide);
      __chams_outline.scale.setScalar(1.018);
      __scene.add(__chams_outline);
    }
    if (style.fill) {
      __chams_fill = build_chams("esp_chams_fill", style, style.fill_opacity, THREE.DoubleSide);
      __scene.add(__chams_fill);
    }

  }

  function update_box() {

    if (__avatar.children.length === 0) return;
    __scene.updateMatrixWorld(true);
    on_box(project_character(__avatar, __camera, host.clientWidth, host.clientHeight, __rig_cache));

  }

  function reset_camera() {

    __camera.position.set(__camera_distance * 0.42, __focus_y + __camera_distance * 0.12, __camera_distance);
    __controls.target.set(0, __focus_y, 0);
    __controls.update();
    update_box();

  }

  function fit_character() {

    const __bounds = new THREE.Box3().setFromObject(__avatar);
    const __size   = __bounds.getSize(new THREE.Vector3());
    const __center = __bounds.getCenter(new THREE.Vector3());

    if (!Number.isFinite(__size.y) || __size.y <= 0.01) return;
    __ground.position.y  = __bounds.min.y - Math.max(0.01, __size.y * 0.005);
    __focus_y         = __center.y;
    __camera_distance = clamp(__size.y / (2 * Math.tan(THREE.MathUtils.degToRad(__camera.fov * 0.5))) * 1.24, 5, 40);
    __controls.minDistance = Math.max(2.5, __camera_distance * 0.48);
    __controls.maxDistance = __camera_distance * 2;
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

    if (!__size_changed) {

      update_box();
      return;

    }

    __camera.aspect = __width / __height;
    __camera.updateProjectionMatrix();
    update_box();

  }

  function render() {

    if (__disposed) return;
    __renderer.render(__scene, __camera);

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
  __controls.addEventListener("change", update_box);
  document.addEventListener("visibilitychange", handle_visibility);
  window.addEventListener("resize", resize);
  resize();
  start_loop();

  return {

    dispose: () => {

      __disposed = true;
      __looping = false;
      __renderer.setAnimationLoop(null);
      __resize.disconnect();
      __intersection.disconnect();
      __controls.removeEventListener("change", update_box);
      __controls.dispose();
      document.removeEventListener("visibilitychange", handle_visibility);
      window.removeEventListener("resize", resize);
      clear_chams();
      dispose_avatar_preview(__avatar);
      __ground.geometry.dispose();
      (__ground.material as THREE.Material).dispose();
      __key.shadow.dispose();
      __scene.clear();
      __renderer.dispose();

    },
    get_view: (): preview_view => ({

      position: [__camera.position.x, __camera.position.y, __camera.position.z],
      target: [__controls.target.x, __controls.target.y, __controls.target.z],

    }),
    reset_camera,
    set_avatar: (avatar, textures) => {

      const __next = build_avatar_preview(avatar, textures);

      if (__next.children.length === 0) {
        dispose_avatar_preview(__next);
        return false;
      }
      clear_chams();
      __scene.remove(__avatar);
      dispose_avatar_preview(__avatar);
      __avatar = __next;
      // geometry and world transforms stay fixed until the avatar is replaced
      __rig_cache = create_rig_cache();
      const __shadow_maps = new Set<THREE.Texture>();

      __avatar.traverse((object) => {

        if (!(object instanceof THREE.Mesh)) return;
        const materials = Array.isArray(object.material) ? object.material : [object.material];

        for (const material of materials) {
          if (material instanceof THREE.MeshStandardMaterial && material.alphaTest > 0 && material.map) __shadow_maps.add(material.map);
        }

      });
      for (const texture of __shadow_maps) {
        const update = texture.onUpdate;

        texture.onUpdate = (value) => {

          update?.(value);
          // cutout textures can finish uploading after the first shadow pass
          if (!__disposed && __avatar === __next) __renderer.shadowMap.needsUpdate = true;

        };
      }
      __scene.add(__avatar);
      fit_character();
      __renderer.shadowMap.needsUpdate = true;
      if (__chams_style) set_chams(__chams_style);
      return true;

    },
    set_chams,
    set_view: (view) => {

      __camera.position.set(...view.position);
      __controls.target.set(...view.target);
      __controls.update();
      update_box();

    },

  } satisfies scene_api;

}

async function load_scene(active: () => boolean, signal: AbortSignal) {

  if (!active()) return null;
  const __scene = await load_avatar_preview_scene("x28bian", signal);

  if (!active() || !__scene) return null;
  return {

    avatar: __scene.avatars[0]!,
    textures: __scene.textures ?? [],

  };

}

function __Pill({ avatar = false, children, style }: { avatar?: boolean; children: ReactNode; style: pill_style }) {

  const __avatar_size = typeof style.height === "number" ? Math.max(12, style.height - 6) : 14;
  const { text_gradient, ...__container_style } = style;
  const __text_style = text_gradient ? {

    backgroundImage: text_gradient,
    WebkitBackgroundClip: "text",
    WebkitTextFillColor: "transparent",

  } satisfies CSSProperties : undefined;

  return (

    <div className="flex items-center whitespace-nowrap rounded-full bg-[rgba(8,9,10,0.9)] font-semibold shadow-[0_1px_4px_rgba(0,0,0,0.34)]" data-esp-identity={avatar || undefined} style={{ ...__container_style, gap: avatar ? Math.max(3, __avatar_size * 0.22) : undefined }}>
      {avatar ? <img alt="" aria-hidden="true" className="shrink-0 rounded-full object-contain" data-esp-avatar draggable={false} height={__avatar_size} src={__mock_avatar} width={__avatar_size} /> : null}
      <span style={__text_style}>{children}</span>
    </div>

  );

}

function __EspHud({ avatar, box, preview_state, settings }: { avatar: avatar_preview_avatar; box: screen_box; preview_state: esp_preview_state; settings: esp_preview_settings }) {

  if (!settings.enabled) return null;
  const __is_team         = preview_state === "team";
  const __is_friend       = preview_state === "friend";
  const __is_target       = preview_state === "target";
  const __is_offscreen    = preview_state === "offscreen";
  const __team_blocked    = __is_team && settings.team_check !== false && settings.team_esp !== true;
  const __enemy_blocked   = !__is_team && settings.enemy_esp === false;
  const __friend_blocked  = __is_friend && settings.ignore_friends === true;
  const __max_distance    = settings.max_distance ?? Number.POSITIVE_INFINITY;

  if (__team_blocked || __enemy_blocked || __friend_blocked || avatar.distance > __max_distance) return null;
  const __fade_distance   = Math.min(settings.fade_distance ?? __max_distance, __max_distance);
  const __distance_alpha  = Number.isFinite(__max_distance) && __max_distance > __fade_distance && avatar.distance > __fade_distance
    ? clamp((__max_distance - avatar.distance) / (__max_distance - __fade_distance), 0, 1)
    : 1;
  const __height          = box.height;
  const __pill_height     = clamp(__height * 0.105, 18, 23);
  const __font_size       = settings.font_size ?? Math.round(clamp(__pill_height * 0.54, 9, 12));
  const __gap             = clamp(__pill_height * 0.2, 3, 5);
  const __label_gap       = clamp(__height * 0.07, 7, 14);
  const __bar_width       = clamp(__height * 0.028, 4, 6);
  const __bar_gap         = clamp(__height * 0.014, 3, 5);
  const __box_thickness   = settings.box_thickness ?? 1.2;
  const __skeleton_width  = settings.skeleton_thickness ?? 1;
  const __tracer_width    = settings.tracer_thickness ?? 1;
  const __box_mode        = settings.box_type ?? settings.box_mode ?? "full";
  const __health_percent  = clamp(avatar.max_health > 0 ? avatar.health / avatar.max_health * 100 : avatar.health, 0, 100);
  const __target_color    = settings.target_color ?? "#FFD166";
  const __color           = __is_target && settings.target_highlight
    ? __target_color
    : __is_team
      ? settings.team_color ?? settings.visible_color
      : preview_state === "hidden" && settings.wallcheck === true
        ? settings.not_visible_color ?? settings.visible_color
        : settings.visible_color;
  const __pill_style      = {

    backgroundColor: settings.text_background ? settings.text_background_color ?? "#000000" : undefined,
    color: settings.text_color,
    fontFamily: "Inter Variable, Inter, sans-serif",
    fontSize: __font_size,
    fontWeight: settings.font === "inter" ? 400 : 600,
    height: __pill_height,
    lineHeight: `${__pill_height}px`,
    paddingInline: __pill_height * 0.34,
    textShadow: settings.text_shadow ? "0 1px 3px rgba(0,0,0,0.95)" : "none",
    WebkitTextStroke: settings.text_outline ? "0.65px rgba(0,0,0,0.95)" : "0 transparent",
    text_gradient: settings.text_gradient ? `linear-gradient(90deg, ${settings.text_color}, ${settings.text_gradient_color ?? settings.visible_color})` : undefined,

  } satisfies pill_style;
  const __names = [

    settings.display_name ? avatar.display_name || avatar.username : null,
    settings.name ? `@${avatar.username}` : null,

  ].filter((value): value is string => Boolean(value));
  const __center_x      = (box.left + box.right) * 0.5;
  const __center_y      = (box.top + box.bottom) * 0.5;
  const __corner_path   = `M 0 ${box.height * 0.22} V 0 H ${box.width * 0.3} M ${box.width * 0.7} 0 H ${box.width} V ${box.height * 0.22} M ${box.width} ${box.height * 0.78} V ${box.height} H ${box.width * 0.7} M ${box.width * 0.3} ${box.height} H 0 V ${box.height * 0.78}`;
  const __tracer_origin = settings.tracer_origin === "center"
    ? [box.viewport_width * 0.5, box.viewport_height * 0.5]
    : settings.tracer_origin === "mouse"
      ? [box.viewport_width * 0.72, box.viewport_height * 0.62]
      : [box.viewport_width * 0.5, box.viewport_height];
  const __head = box.rig.points.find(({ name }) => name === "Head")?.point;
  const __direction = box.rig.direction ? (() => {

    const __delta_x = box.rig.direction.end.x - box.rig.direction.start.x;
    const __delta_y = box.rig.direction.end.y - box.rig.direction.start.y;
    const __length  = Math.hypot(__delta_x, __delta_y);
    const __size    = settings.direction_length ?? 24;

    if (!Number.isFinite(__length) || __length <= Number.EPSILON) return null;
    return {

      end: {

        x: box.rig.direction.start.x + __delta_x / __length * __size,
        y: box.rig.direction.start.y + __delta_y / __length * __size,

      },
      start: box.rig.direction.start,

    };

  })() : null;

  if (__is_offscreen) return (

    <div aria-label="ESP overlay preview" className="pointer-events-none absolute inset-0 z-20" style={{ opacity: clamp((settings.opacity ?? 1) * __distance_alpha, 0, 1) }}>
      {settings.indicator ? <__OffscreenIndicator avatar={avatar} box={box} color={__color} pill_style={__pill_style} settings={settings} /> : null}
    </div>

  );

  return (

    <div aria-label="ESP overlay preview" className="pointer-events-none absolute inset-0 z-20" data-preview-state={preview_state} style={{ opacity: clamp((settings.opacity ?? 1) * __distance_alpha, 0, 1) }}>
      {settings.box_enabled && settings.box_filled ? <div data-esp-box-fill className="absolute" style={{ backgroundColor: __color, height: box.height, left: box.left, opacity: clamp(settings.box_fill_opacity ?? 0.12, 0, 1), top: box.top, width: box.width }} /> : null}
      {settings.box_enabled && __box_mode === "corner" ? <svg className="absolute overflow-visible" data-esp-box="corner" height={box.height} style={{ left: box.left, top: box.top }} viewBox={`0 0 ${box.width} ${box.height}`} width={box.width}>
        {settings.box_outline !== false ? <path d={__corner_path} fill="none" stroke="rgba(0,0,0,0.82)" strokeLinecap="square" strokeWidth={__box_thickness + 3} /> : null}
        <path d={__corner_path} fill="none" stroke={__color} strokeLinecap="square" strokeWidth={__box_thickness} />
      </svg> : settings.box_enabled ? <div data-esp-box="full" className="absolute" style={{ border: `${__box_thickness}px solid ${__color}`, boxShadow: settings.box_outline === false ? "none" : "0 0 0 2px rgba(0,0,0,0.82)", height: box.height, left: box.left, top: box.top, width: box.width }} /> : null}
      {__is_target && settings.target_highlight ? <div data-esp-target-highlight className="absolute" style={{ boxShadow: `0 0 18px 2px ${__target_color}`, height: box.height, left: box.left, top: box.top, width: box.width }} /> : null}
      {settings.skeleton || settings.head_dot || settings.joint_dots || settings.look_direction || (__is_target && (settings.target_part_dot || settings.prediction_dot)) ? <svg className="absolute inset-0 size-full overflow-visible" data-esp-rig viewBox={`0 0 ${box.viewport_width} ${box.viewport_height}`}>
        {settings.skeleton ? <g data-esp-skeleton stroke={__color} strokeLinecap="round" strokeWidth={__skeleton_width}>{box.rig.lines.map((line) => <line data-from={line.from} data-to={line.to} key={`${line.from}-${line.to}`} x1={line.start.x} x2={line.end.x} y1={line.start.y} y2={line.end.y} />)}</g> : null}
        {settings.joint_dots ? <g data-esp-joint-dots fill={__color}>{box.rig.points.map(({ name, point }) => <circle cx={point.x} cy={point.y} data-joint={name} key={name} r={Math.max(1, __skeleton_width * 0.9)} />)}</g> : null}
        {settings.head_dot && __head ? <circle cx={__head.x} cy={__head.y} data-esp-head-dot fill={__color} r="3.2" stroke="rgba(0,0,0,0.82)" strokeWidth="1.2" /> : null}
        {settings.look_direction && __direction ? <line data-esp-look-direction stroke={__color} strokeLinecap="round" strokeWidth={__skeleton_width} x1={__direction.start.x} x2={__direction.end.x} y1={__direction.start.y} y2={__direction.end.y} /> : null}
        {__is_target && settings.target_part_dot && __head ? <circle cx={__head.x} cy={__head.y} data-esp-target-part-dot fill={__target_color} r="2.4" stroke="rgba(0,0,0,0.82)" strokeWidth="1" /> : null}
        {__is_target && settings.prediction_dot && __head ? <circle cx={__head.x + 8} cy={__head.y - 3} data-esp-prediction-dot fill="none" r="3" stroke={__target_color} strokeWidth="1.4" /> : null}
      </svg> : null}
      {settings.tracers || settings.snapline || (__is_target && settings.target_line) ? <svg className="absolute inset-0 size-full overflow-visible" data-esp-lines viewBox={`0 0 ${box.viewport_width} ${box.viewport_height}`}>
        {settings.tracers ? <line data-esp-tracer stroke={__color} strokeWidth={__tracer_width} x1={__tracer_origin[0]} x2={__center_x} y1={__tracer_origin[1]} y2={__center_y} /> : null}
        {settings.snapline ? <line data-esp-snapline stroke={__color} strokeDasharray="4 3" strokeWidth={__tracer_width} x1={box.viewport_width * 0.5} x2={__center_x} y1={box.viewport_height} y2={box.bottom} /> : null}
        {__is_target && settings.target_line ? <line data-esp-target-line stroke={__target_color} strokeDasharray="2 3" strokeWidth={Math.max(1, __tracer_width)} x1={box.viewport_width * 0.5} x2={__center_x} y1={box.viewport_height * 0.5} y2={__center_y} /> : null}
      </svg> : null}
      {settings.health_bar ? (
        <div data-esp-health-bar className="absolute overflow-hidden rounded-full bg-[#121416] shadow-[0_0_0_1px_rgba(0,0,0,0.86)]" style={{ height: box.height + 2, left: box.left - __bar_gap - __bar_width, top: box.top - 1, width: __bar_width }}>
          <div className="absolute inset-x-[1px] bottom-[1px] rounded-full" style={{ backgroundColor: settings.health_bar_color, height: `calc(${__health_percent}% - 2px)` }} />
        </div>
      ) : null}
      {__names.length > 0 || settings.health_text ? (
        <div className="absolute flex flex-wrap items-center justify-center" data-esp-top-labels style={{ gap: __gap, left: __center_x, top: box.top - __label_gap - __pill_height, transform: "translateX(-50%)", width: Math.max(box.width * 1.8, 190) }}>
          {__names.map((name, index) => <__Pill avatar={settings.profile_picture === true && index === 0} key={name} style={__pill_style}>{name}</__Pill>)}
          {settings.health_text ? <__Pill style={{ ...__pill_style, color: settings.health_bar_color }}>{Math.round(avatar.health).toString()}</__Pill> : null}
        </div>
      ) : null}
      {settings.distance || settings.weapons || settings.team_label ? (
        <div className="absolute flex items-center" data-esp-bottom-labels style={{ gap: __gap, left: __center_x, top: box.bottom + __label_gap, transform: "translateX(-50%)" }}>
          {settings.distance ? <__Pill style={__pill_style}>{`${Math.round(avatar.distance)} studs`}</__Pill> : null}
          {settings.weapons ? <__Pill style={__pill_style}>{avatar.weapon || "Unarmed"}</__Pill> : null}
          {settings.team_label ? <__Pill style={{ ...__pill_style, color: __color }}>{__is_team ? "Blue Team" : __is_friend ? "Friend" : __is_target ? "Target" : "Enemy"}</__Pill> : null}
        </div>
      ) : null}
    </div>

  );

}

function __OffscreenIndicator({ avatar, box, color, pill_style, settings }: { avatar: avatar_preview_avatar; box: screen_box; color: string; pill_style: pill_style; settings: esp_preview_settings }) {

  const __size           = clamp(settings.arrow_size ?? 12, 6, 32);
  const __scale          = __size / 12;
  const __distance       = `${Math.round(avatar.distance)} studs`;
  const __health         = clamp(avatar.max_health > 0 ? avatar.health / avatar.max_health : 0, 0, 1);
  const __right          = Math.max(8, settings.arrow_distance ?? 18);
  const __glow           = `drop-shadow(0 0 ${5 * __scale}px ${color}) drop-shadow(0 0 ${12 * __scale}px ${color})`;
  const __style          = settings.offscreen_style ?? "minimal_chevron";
  const __segment_angles = [-64, -48, -32, -16, 0, 16, 32, 48, 64];

  if (__style === "avatar_chip") return (

    <div className="absolute flex flex-col items-center" data-esp-offscreen-avatar style={{ opacity: clamp(settings.arrow_opacity ?? 1, 0, 1), right: __right, top: box.viewport_height * 0.35, transform: `scale(${__scale})`, transformOrigin: "right center" }}>
      <div className="relative size-[70px]" style={{ filter: __glow }}>
        <div className="absolute inset-[5px] overflow-hidden rounded-full border-[3px] border-[#30333a] bg-[#0d0e11] shadow-[inset_0_0_18px_rgba(0,0,0,0.8)]">
          <img alt="" aria-hidden="true" className="size-full object-cover" draggable={false} src={__mock_avatar} />
        </div>
        <svg aria-hidden="true" className="absolute inset-0 size-full -rotate-90" viewBox="0 0 70 70">
          <circle cx="35" cy="35" fill="none" r="31" stroke="rgba(80,84,94,0.82)" strokeWidth="5" />
          <circle cx="35" cy="35" fill="none" r="31" stroke={color} strokeDasharray={`${194.8 * __health} 194.8`} strokeLinecap="round" strokeWidth="5" />
        </svg>
        <svg aria-hidden="true" className="absolute left-[61px] top-[21px] size-8 overflow-visible" data-esp-offscreen-arrow viewBox="0 0 32 32">
          <path d="M 6 4 L 27 16 L 6 28 Z" fill={color} stroke="rgba(255,255,255,0.7)" strokeLinejoin="round" strokeWidth="1.2" />
        </svg>
      </div>
      {settings.distance ? <__Pill style={{ ...pill_style, marginTop: 3 }}>{__distance}</__Pill> : null}
      {settings.health_bar ? <div className="mt-1 h-[7px] w-[68px] overflow-hidden rounded-full border border-white/20 bg-[#30343c] p-[1px] shadow-[0_0_8px_rgba(0,0,0,0.65)]" data-esp-offscreen-health><div className="h-full rounded-full" style={{ backgroundColor: color, width: `${__health * 100}%` }} /></div> : null}
    </div>

  );

  if (__style === "segmented_arc") return (

    <div className="absolute flex items-center" style={{ filter: __glow, opacity: clamp(settings.arrow_opacity ?? 1, 0, 1), right: __right, top: box.viewport_height * 0.3, transform: `scale(${__scale})`, transformOrigin: "right center" }}>
      <svg aria-hidden="true" className="h-[126px] w-[86px] overflow-visible" viewBox="0 0 86 126">
        <g data-esp-offscreen-segments>
          {__segment_angles.map((angle, index) => {

            const __radians = angle * Math.PI / 180;
            const __x       = 7 + Math.cos(__radians) * 43;
            const __y       = 63 + Math.sin(__radians) * 57;
            const __alpha   = 0.34 + (1 - Math.abs(index - 4) / 4) * 0.66;

            return <rect fill={color} height="19" key={angle} opacity={__alpha} rx="2" transform={`translate(${__x} ${__y}) rotate(${angle})`} width="10" x="-5" y="-9.5" />;

          })}
        </g>
        <path d="M 50 48 L 76 63 L 50 78 Z" data-esp-offscreen-arrow fill={color} stroke="rgba(255,255,255,0.55)" strokeLinejoin="round" strokeWidth="1" />
      </svg>
      {settings.distance ? <__Pill style={pill_style}>{__distance}</__Pill> : null}
    </div>

  );

  return (

    <div className="absolute flex items-center gap-1.5" data-esp-offscreen-minimal style={{ filter: __glow, opacity: clamp(settings.arrow_opacity ?? 1, 0, 1), right: __right, top: box.viewport_height * 0.44 }}>
      {settings.distance ? <__Pill style={pill_style}>{__distance}</__Pill> : null}
      <svg aria-hidden="true" data-esp-offscreen-arrow height={__size * 2.2} viewBox="0 0 24 32" width={__size * 1.65}>
        <path d="M 4 3 L 19 16 L 4 29" fill="none" stroke="rgba(255,255,255,0.92)" strokeLinecap="round" strokeLinejoin="round" strokeWidth="3" />
      </svg>
    </div>

  );

}

/**begin esp preview */
export function __EspPreview({ controls, preview_state = "enemy", settings, view }: { controls?: ReactNode; preview_state?: esp_preview_state; settings: esp_preview_settings; view?: RefObject<preview_view | null> }) {

  const __reduced_motion             = useReducedMotion();
  const __canvas_ref                 = useRef<HTMLCanvasElement>(null);
  const __host_ref                   = useRef<HTMLDivElement>(null);
  const __scene_ref                  = useRef<scene_api | null>(null);
  const __ready_ref                  = useRef(false);
  const [avatar, set_avatar]         = useState<avatar_preview_avatar | null>(null);
  const [box, set_box]               = useState<screen_box | null>(null);
  const [frame, set_frame]           = useState<esp_draw_frame | null>(null);
  const [status, set_status]         = useState<preview_status>("loading");
  const __frame_queue                = useRef<{ running: boolean; pending: (() => Promise<void>) | null }>({ running: false, pending: null });
  const __frame_context              = useRef({ active: false, valid: false });

  useEffect(() => {

    const __canvas = __canvas_ref.current;
    const __host   = __host_ref.current;

    if (!__canvas || !__host) return;
    try {
      const __scene = create_scene(__canvas, __host, set_box);

      __scene_ref.current = __scene;
      return () => {

        if (view && __ready_ref.current) view.current = __scene.get_view();
        __ready_ref.current = false;
        __scene.dispose();
        __scene_ref.current = null;

      };
    } catch {
      set_status("unavailable");
      return;
    }

  }, [view]);

  useEffect(() => {

    const __color = preview_state === "target"
      ? settings.chams_target_fill_color ?? settings.target_color ?? "#FFD166"
      : preview_state === "team"
        ? settings.chams_team_fill_color ?? settings.team_color ?? "#4E8CFF"
        : settings.chams_hidden_fill_color ?? settings.not_visible_color ?? "#FF4D5A";
    const __active = settings.chams_enabled === true && settings.chams_through_walls !== false && (settings.chams_fill !== false || settings.chams_outline === true);

    __scene_ref.current?.set_chams(__active ? {

      color: __color,
      fill: settings.chams_fill !== false,
      fill_opacity: settings.chams_fill_opacity ?? 0.82,
      outline: settings.chams_outline === true,
      outline_opacity: settings.chams_outline_opacity ?? 1,
      through_walls: settings.chams_through_walls !== false,

    } : null);

  }, [preview_state, settings.chams_enabled, settings.chams_fill, settings.chams_fill_opacity, settings.chams_hidden_fill_color, settings.chams_outline, settings.chams_outline_opacity, settings.chams_target_fill_color, settings.chams_team_fill_color, settings.chams_through_walls, settings.not_visible_color, settings.target_color, settings.team_color]);

  useEffect(() => {

    const context = { active: true, valid: false };

    __frame_context.current = context;
    set_frame(null);
    return () => {

      context.active = false;

    };

  }, [avatar, preview_state, settings]);

  useEffect(() => {

    const __context = __frame_context.current;
    const __queue = __frame_queue.current;

    if (!avatar || !box || box.viewport_width < 1 || box.viewport_height < 1 || ![box.left, box.right, box.top, box.bottom].every(Number.isFinite)) {
      __context.valid = false;
      __queue.pending = null;
      set_frame(null);
      return;
    }
    __context.valid = true;
    const __box = box;

    async function request_frame() {

      if (!__context.active || !__context.valid) return;
      try {
        const next_frame = await invoke_preview_backend<esp_draw_frame>("get_esp_preview_frame", {

          request: {

            height: Math.round(__box.viewport_height),
            max: { x: __box.right, y: __box.bottom },
            min: { x: __box.left, y: __box.top },
            parts: __box.rig.parts,
            settings: {

              ...settings,
              box_type: settings.box_type ?? settings.box_mode ?? "full",

            },
            state: preview_state,
            width: Math.round(__box.viewport_width),

          },

        });

        // camera motion replaces pending work without starving completed frames
        if (__context.active && __context.valid && next_frame.width > 0 && next_frame.height > 0 && Array.isArray(next_frame.commands)) set_frame(next_frame);
      } catch (error) {
        if (__context.active && __context.valid) {
          console.warn("ESP preview renderer is unavailable", error);
          set_frame(null);
        }
      }

    }

    async function drain_frames() {

      if (__queue.running) return;
      __queue.running = true;
      try {
        while (__queue.pending) {
          const request = __queue.pending;

          __queue.pending = null;
          await request();
        }
      } finally {
        __queue.running = false;
      }

    }

    __queue.pending = request_frame;
    void drain_frames();

    return () => {

      if (__queue.pending === request_frame) __queue.pending = null;

    };

  }, [avatar, box, preview_state, settings]);

  useEffect(() => {

    let __active = true;
    const __abort = new AbortController();

    void load_scene(() => __active, __abort.signal).then((next_scene) => {

      if (!__active) return;
      const __loaded = next_scene ? __scene_ref.current?.set_avatar(next_scene.avatar, next_scene.textures) === true : false;

      if (!next_scene || !__loaded) {
        set_status("unavailable");
        return;
      }
      if (view?.current) __scene_ref.current?.set_view(view.current);
      __ready_ref.current = true;
      set_avatar(next_scene.avatar);
      set_status("ready");

    });

    return () => {

      __active = false;
      __abort.abort();

    };

  }, [view]);

  const __empty_text = status === "loading"
    ? "Loading x28bian avatar asset"
    : "Static avatar asset failed to load";

  return (

    <section className="flex size-full flex-col overflow-hidden bg-settings-full text-settings-text-primary" data-esp-preview>
      <header className="flex h-[70px] shrink-0 items-center px-6">
        <div>
          <h2 className="m-0 text-[18px] leading-[26px] font-medium tracking-[-0.01em] text-settings-text-primary">Preview</h2>
        </div>
      </header>

      <div className="relative mx-3 mb-3 min-h-0 flex-1 overflow-hidden rounded-2xl bg-settings-secondary" ref={__host_ref}>
        <canvas aria-label="Local 3D avatar preview" className={`block size-full cursor-grab active:cursor-grabbing ${preview_state === "offscreen" ? "opacity-0" : ""}`} ref={__canvas_ref} />
        {controls ? <div className="absolute top-3 right-12 z-40">{controls}</div> : null}
        {frame ? <__EspDrawFrame avatar={__mock_avatar} frame={frame} opacity={settings.opacity} /> : avatar && box ? <__EspHud avatar={avatar} box={box} preview_state={preview_state} settings={settings} /> : null}
        {status !== "ready" ? (
          <div className="pointer-events-none absolute inset-0 grid place-items-center px-8 text-center">
            <p className="m-0 max-w-[190px] text-[11px] font-medium leading-5 text-white/40">{__empty_text}</p>
          </div>
        ) : null}
        {status === "ready" ? <motion.button
          aria-label="Reset preview camera"
          className="absolute top-3 right-3 grid size-8 place-items-center rounded-full border border-settings-border bg-settings-primary text-settings-text-secondary outline-none hover:border-settings-border-hover hover:bg-settings-primary-hover hover:text-settings-text-primary focus-visible:ring-2 focus-visible:ring-[#478af7]"
          onClick={() => __scene_ref.current?.reset_camera()}
          type="button"
          {...(!__reduced_motion ? { whileTap: { scale: 0.94 } } : {})}
        >
          <__Icon class_name="size-3.5" src={__camera_icon} />
        </motion.button> : null}
      </div>
    </section>

  );

}
