import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";

import {
  build_avatar_preview,
  dispose_avatar_preview,
  load_avatar_preview_scene,
  type avatar_preview_avatar,
  type avatar_preview_texture
} from "./__avatar_preview_scene";

type screen_point = {
  x: number;
  y: number;
};

type screen_rig = {
  direction: { end: screen_point; start: screen_point } | null;
  lines: { from: string; start: screen_point; to: string; end: screen_point }[];
  parts: {
    forward: screen_point | null;
    name: string;
    position: screen_point;
    size: screen_point;
    up: screen_point | null;
  }[];
  points: { name: string; point: screen_point }[];
};

export type screen_box = {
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

export type scene_api = {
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
  ["Right Leg", ["Right Leg", "Right_Leg"]]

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
  ["RightLowerLeg", "RightFoot"]

] as const;

/**begin clamp */
export function clamp(value: number, minimum: number, maximum: number) {

  return Math.min(maximum, Math.max(minimum, value));

}

function project_point(point: THREE.Vector3, camera: THREE.PerspectiveCamera, width: number, height: number) {

  const __point = point.clone().project(camera);

  if (![__point.x, __point.y, __point.z].every(Number.isFinite)) return null;
  return {
    x: (__point.x * 0.5 + 0.5) * width,
    y: (-__point.y * 0.5 + 0.5) * height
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
    new THREE.Vector3(bounds.max.x, bounds.max.y, bounds.max.z)
  ]
    .map((point) => project_point(point, camera, width, height))
    .filter((point): point is screen_point => Boolean(point));
  const __x      = __points.map((point) => point.x);
  const __y      = __points.map((point) => point.y);

  return {
    bottom: Math.max(...__y),
    left: Math.min(...__x),
    right: Math.max(...__x),
    top: Math.min(...__y)
  };

}

function project_axis(
  object: THREE.Object3D,
  origin: THREE.Vector3,
  axis: THREE.Vector3,
  camera: THREE.PerspectiveCamera,
  width: number,
  height: number
) {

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

  return new THREE.Vector3((__slice.min.x + __slice.max.x) * 0.5, y, (__slice.min.z + __slice.max.z) * 0.5);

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
    top: slice_center(__points, bounds, bounds.max.y, __radius)
  };

}

function front_point(object: THREE.Object3D, origin: THREE.Vector3, forward: THREE.Vector3) {

  const __points = object_vertices(object);
  const __extent = __points.reduce((extent, point) => Math.max(extent, point.clone().sub(origin).dot(forward)), 0);

  return origin.clone().addScaledVector(forward, __extent);

}

function project_rig(
  group: THREE.Group,
  camera: THREE.PerspectiveCamera,
  width: number,
  height: number,
  cache: rig_cache
) {

  const __objects                    = new Map<string, THREE.Object3D>();
  const __bounds                     = new Map<string, THREE.Box3>();
  const __world                      = new Map<string, THREE.Vector3>();
  const __points                     = new Map<string, screen_point>();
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
      up: null
    });

  }

  for (const [__name, __aliases] of __rig_parts) {
    if (!cache.objects.has(__name))
      cache.objects.set(__name, __aliases.map((alias) => group.getObjectByName(alias)).find(Boolean));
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
      up: project_axis(__object, __center, new THREE.Vector3(0, 1, 0), camera, width, height)
    });
  }
  const __line_names: (readonly [string, string])[] = [];
  const __torso                                     = __bounds.get("Torso");
  const __r6_limbs = [

    ["Left Arm", "Top", "Torso Top"],
    ["Right Arm", "Top", "Torso Top"],
    ["Left Leg", "Top", "Torso Bottom"],
    ["Right Leg", "Top", "Torso Bottom"]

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
      const __center = __box.getCenter(new THREE.Vector3());
      const __object = __objects.get(__name)!;

      if (!cache.curves.has(__object)) cache.curves.set(__object, limb_curve(__object, __box));
      const __curve     = cache.curves.get(__object);
      const __top       = `${__name} ${__proximal}`;
      const __bottom    = `${__name} Bottom`;
      const __top_point = __curve?.top ?? new THREE.Vector3(__center.x, __box.max.y, __center.z);
      const __end_point = __curve?.bottom ?? new THREE.Vector3(__center.x, __box.min.y, __center.z);
      const __elbow     = __name === "Left Arm" ? "Left Arm Elbow" : __name === "Right Arm" ? "Right Arm Elbow" : null;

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
  const __direction_name                   = ["Head", "HumanoidRootPart", "UpperTorso", "Torso"].find((name) => __points.has(name));
  let __direction: screen_rig["direction"] = null;

  if (__direction_name) {
    const __object  = __objects.get(__direction_name)!;
    const __center  = __world.get(__direction_name)!;
    const __forward = new THREE.Vector3(0, 0, 1).transformDirection(__object.matrixWorld);
    if (!cache.fronts.has(__object)) cache.fronts.set(__object, front_point(__object, __center, __forward));
    const __origin = cache.fronts.get(__object)!;
    const __start  = project_point(__origin, camera, width, height);
    const __end    = project_point(__origin.clone().add(__forward), camera, width, height);

    if (__start && __end && Math.hypot(__end.x - __start.x, __end.y - __start.y) > Number.EPSILON) {
      __direction = { end: __end, start: __start };
      __parts.push({
        forward: { x: __end.x - __start.x, y: __end.y - __start.y },
        name: "__PreviewLookOrigin",
        position: __start,
        size: { x: 0, y: 0 },
        up: project_axis(__object, __origin, new THREE.Vector3(0, 1, 0), camera, width, height)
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

    })
  } satisfies screen_rig;

}

function project_character(
  group: THREE.Group,
  camera: THREE.PerspectiveCamera,
  width: number,
  height: number,
  cache: rig_cache
) {

  const __bounds = object_bounds(group, cache);
  const __screen = project_bounds(__bounds, camera, width, height);

  return {
    bottom: __screen.bottom,
    height: __screen.bottom - __screen.top,
    left: __screen.left,
    right: __screen.right,
    rig: project_rig(group, camera, width, height, cache),
    top: __screen.top,
    viewport_height: height,
    viewport_width: width,
    width: __screen.right - __screen.left
  } satisfies screen_box;

}

/**begin esp scene */
export function create_scene(canvas: HTMLCanvasElement, host: HTMLElement, on_box: (box: screen_box) => void) {

  const __renderer                        = new THREE.WebGLRenderer({
    alpha: true,
    antialias: true,
    canvas,
    powerPreference: "high-performance"
  });
  const __scene                           = new THREE.Scene();
  const __camera                          = new THREE.PerspectiveCamera(35, 1, 0.1, 120);
  const __controls                        = new OrbitControls(__camera, canvas);
  const __ground                          = new THREE.Mesh(
    new THREE.CircleGeometry(4.8, 64),
    new THREE.MeshStandardMaterial({ color: 0x17191d, metalness: 0.02, roughness: 0.94 })
  );
  let __avatar                            = new THREE.Group();
  let __rig_cache                         = create_rig_cache();
  let __focus_y                           = 3;
  let __camera_distance                   = 12;
  let __disposed                          = false;
  let __intersecting                      = true;
  let __last_height                       = 0;
  let __last_pixel_ratio                  = 0;
  let __last_width                        = 0;
  let __looping                           = false;
  let __chams_fill: THREE.Group | null    = null;
  let __chams_outline: THREE.Group | null = null;
  let __chams_style: chams_style | null   = null;

  __renderer.outputColorSpace = THREE.SRGBColorSpace;
  __renderer.shadowMap.enabled = true;
  __renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  __renderer.shadowMap.autoUpdate = false;
  __renderer.shadowMap.needsUpdate = true;
  __camera.position.set(4.8, 4.6, 10.8);
  __controls.target.set(0, 3, 0);
  __controls.enableDamping = false;
  __controls.enablePan = false;
  __controls.maxPolarAngle = Math.PI * 0.55;
  __controls.minPolarAngle = Math.PI * 0.16;
  __controls.update();
  __ground.rotation.x = -Math.PI * 0.5;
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
    __chams_fill = null;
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
      object.castShadow = false;
      object.receiveShadow = false;
      object.renderOrder = style.through_walls ? 30 : 3;
      object.material = new THREE.MeshBasicMaterial({
        color: style.color,
        depthTest: !style.through_walls,
        depthWrite: false,
        opacity: clamp(opacity, 0, 1),
        side,
        transparent: true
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
    __ground.position.y = __bounds.min.y - Math.max(0.01, __size.y * 0.005);
    __focus_y = __center.y;
    __camera_distance = clamp((__size.y / (2 * Math.tan(THREE.MathUtils.degToRad(__camera.fov * 0.5)))) * 1.24, 5, 40);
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
    __last_width = __width;
    __last_height = __height;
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
  const __intersection = new IntersectionObserver(
    (entries) => {

      const __latest = entries.at(-1);

      if (!__latest) return;
      __intersecting = __latest.isIntersecting;

      if (!__intersecting) {
        stop_loop();
        return;
      }

      resize();
      start_loop();

    },
    { threshold: 0.01 }
  );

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
      target: [__controls.target.x, __controls.target.y, __controls.target.z]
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
          if (material instanceof THREE.MeshStandardMaterial && material.alphaTest > 0 && material.map)
            __shadow_maps.add(material.map);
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

    }
  } satisfies scene_api;

}

/**begin load esp scene */
export async function load_scene(active: () => boolean, signal: AbortSignal) {

  if (!active()) return null;
  const __scene = await load_avatar_preview_scene("x28bian", signal);

  if (!active() || !__scene) return null;
  return {
    avatar: __scene.avatars[0]!,
    textures: __scene.textures ?? []
  };

}
