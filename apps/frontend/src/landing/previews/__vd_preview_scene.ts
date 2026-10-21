import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { OBJLoader } from "three/examples/jsm/loaders/OBJLoader.js";

import {
  build_avatar_preview,
  dispose_avatar_preview,
  load_avatar_preview_scene,
  load_world_preview_scene
} from "./__avatar_preview_scene";
import { add_generator_overlay } from "./__generator_esp";
import { __bundled_models, hex_value, type preview_model, type preview_model_id } from "./__vd_preview_models";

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

export type model_projection = {
  box: screen_box;
  parts: Record<string, screen_point>;
  viewport_width: number;
};

export type scene_api = {
  dispose: () => void;
  reset_camera: () => void;
  set_facing_direction: (visible: boolean, opacity: number) => void;
  set_world_style: (visible: boolean, color: string, opacity: number) => void;
  set_model: (model: preview_model) => Promise<boolean>;
};

const __part_names    = ["Head", "Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg"] as const;
const __facing_length = 12;
const __facing_width  = 5.5;

/**begin clamp */
export function clamp(value: number, minimum: number, maximum: number) {

  return Math.min(maximum, Math.max(minimum, value));

}

function dispose_model(model: THREE.Group) {

  dispose_avatar_preview(model);

}

function project_point(point: THREE.Vector3, camera: THREE.PerspectiveCamera, width: number, height: number) {

  point.project(camera);
  return {
    x: (point.x * 0.5 + 0.5) * width,
    y: (-point.y * 0.5 + 0.5) * height
  };

}

function project_model(
  model: THREE.Group,
  camera: THREE.PerspectiveCamera,
  width: number,
  height: number,
  meshes?: THREE.Mesh[]
): model_projection {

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
    new THREE.Vector3(__maximum.x, __maximum.y, __maximum.z)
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
  const __left                                = Math.min(...__corners.map((point) => point.x));
  const __right                               = Math.max(...__corners.map((point) => point.x));
  const __top                                 = Math.min(...__corners.map((point) => point.y));
  const __bottom                              = Math.max(...__corners.map((point) => point.y));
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
      width: __right - __left
    },
    parts: __parts,
    viewport_width: width
  };

}

function create_facing_direction() {

  const __apex     = new THREE.Vector3(0, 0.06, 0.65);
  const __left     = new THREE.Vector3(-__facing_width, 0.06, __facing_length);
  const __right    = new THREE.Vector3(__facing_width, 0.06, __facing_length);
  const __geometry = new THREE.BufferGeometry().setFromPoints([__apex, __left, __apex, __right, __left, __right]);
  const __material = new THREE.LineDashedMaterial({
    color: 0xffffff,
    dashSize: 0.9,
    depthTest: false,
    depthWrite: false,
    gapSize: 0.55,
    opacity: 1,
    transparent: true
  });
  const __line     = new THREE.LineSegments(__geometry, __material);

  __line.computeLineDistances();
  __line.renderOrder = 20;
  __line.visible = false;
  return __line;

}

/**begin violence district scene */
export function create_scene(
  canvas: HTMLCanvasElement,
  host: HTMLElement,
  on_projection: (projection: model_projection) => void
) {

  const __renderer                                                 = new THREE.WebGLRenderer({
    antialias: true,
    canvas,
    powerPreference: "high-performance",
    stencil: true
  });
  const __scene                                                    = new THREE.Scene();
  const __camera                                                   = new THREE.PerspectiveCamera(35, 1, 0.1, 500);
  const __controls                                                 = new OrbitControls(__camera, canvas);
  const __loader                                                   = new OBJLoader();
  const __facing                                                   = create_facing_direction();
  const __viewport                                                 = new THREE.Vector2(1, 1);
  let __generator: ReturnType<typeof add_generator_overlay> | null = null;
  let __model                                                      = new THREE.Group();
  let __world_lines: THREE.LineSegments[]                          = [];
  let __world_meshes: THREE.Mesh[]                                 = [];
  let __world_color                                                = 0x478af7;
  let __world_opacity                                              = 1;
  let __world_visible                                              = false;
  let __model_id: preview_model_id                                 = "survivor";
  let __focus_y                                                    = 0;
  let __distance                                                   = 12;
  let __generation                                                 = 0;
  let __disposed                                                   = false;
  let __intersecting                                               = true;
  let __last_height                                                = 0;
  let __last_pixel_ratio                                           = 0;
  let __last_width                                                 = 0;
  let __looping                                                    = false;

  __renderer.outputColorSpace = THREE.SRGBColorSpace;
  __renderer.setClearColor(0x5b5b5b, 1);
  __camera.position.set(4.8, 4.6, 10.8);
  __controls.target.set(0, 2.8, 0);
  __controls.enableDamping = false;
  __controls.enablePan = false;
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
        __material.opacity = __world_visible ? (__model_id === "hook" ? 0 : 0.1) : 1;
        __material.transparent = __world_visible;
        __material.depthWrite = true;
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
    on_projection(
      project_model(
        __model,
        __camera,
        host.clientWidth,
        host.clientHeight,
        __model_id === "generator" ? __world_meshes : undefined
      )
    );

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

    const __bounds    = new THREE.Box3().setFromObject(__model);
    const __size      = __bounds.getSize(new THREE.Vector3());
    const __center    = __bounds.getCenter(new THREE.Vector3());
    const __fit_scale =
      __model_id === "generator"
        ? 1.6
        : __model_id === "pallet_dropped"
          ? 1.75
          : __model_id === "hatch"
            ? 1.55
            : __model_id === "pallet"
              ? 1.5
              : 1.3;

    if (!Number.isFinite(__size.y) || __size.y <= 0.01) return;
    __focus_y = __center.y;
    __distance = clamp(
      (Math.max(__size.y, __size.x / Math.max(__camera.aspect, 0.25), __size.z) /
        (2 * Math.tan(THREE.MathUtils.degToRad(__camera.fov * 0.5)))) *
        __fit_scale,
      4,
      120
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
    __last_width = __width;
    __last_height = __height;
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
      __world_color = hex_value(color);
      __world_opacity = clamp(opacity, 0, 1);
      update_world_style();

    },
    set_model: async (model) => {

      const __request = ++__generation;

      __facing.visible = false;
      __world_visible = false;
      update_world_style();

      try {
        let __next: THREE.Group;
        let __keep_world_materials = false;

        if (model.kind === "player") {
          const __scene  = await load_avatar_preview_scene(model.id === "killer" ? "7bb_bian1" : "x28bian");
          const __avatar = __scene?.avatars[0];

          if (!__scene || !__avatar) return false;
          __next = build_avatar_preview(__avatar, __scene.textures ?? []);
        } else {
          const __asset_id    = model.id === "pallet_dropped" ? "pallet" : model.id;
          const __world_scene =
            __asset_id === "generator" || __asset_id === "pallet" ? await load_world_preview_scene(__asset_id) : null;
          const __world_model = __world_scene?.avatars[0];

          if (__world_scene && __world_model) {
            __next = build_avatar_preview(__world_model, __world_scene.textures ?? []);
            __keep_world_materials = true;
          } else {
            const __asset = __bundled_models[`../../assets/models/violence_district/${__asset_id}.obj`];

            if (!__asset) return false;
            __next = await __loader.loadAsync(__asset);
          }
        }

        if (__disposed || __request !== __generation) {
          dispose_model(__next);
          return false;
        }
        const __outlined                               = true;
        const __silhouette                             = model.kind === "player" || model.id === "generator";
        const __next_world_lines: THREE.LineSegments[] = [];
        const __next_world_meshes: THREE.Mesh[]        = [];

        if (model.id === "pallet_dropped") __next.rotation.z = Math.PI * 0.5;

        __next.traverse((object) => {

          if (!(object instanceof THREE.Mesh)) return;
          if (model.kind === "world" && !__keep_world_materials) {
            const __material = new THREE.MeshStandardMaterial({
              color: model.id === "generator" ? 0x222a31 : 0xd6d9dd,
              metalness: 0.02,
              roughness: 0.72
            });

            if (Array.isArray(object.material)) {
              for (const __old of object.material) __old.dispose();
            } else object.material.dispose();
            object.material = __material;
          }
          if (__outlined) __next_world_meshes.push(object);

        });
        const __next_generator = __silhouette ? add_generator_overlay(__next_world_meshes, __viewport) : null;

        if (__outlined && !__silhouette) {
          for (const __mesh of __next_world_meshes) {
            const __edges    = new THREE.EdgesGeometry(__mesh.geometry, 45);
            const __material = new THREE.LineBasicMaterial({
              color: __world_color,
              depthTest: true,
              depthWrite: false,
              opacity: __world_opacity,
              transparent: true
            });
            const __lines    = new THREE.LineSegments(__edges, __material);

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
        __model = __next;
        __model_id = model.id;
        __world_lines = __next_world_lines;
        __world_meshes = __next_world_meshes;
        __generator = __next_generator;
        __renderer.setClearColor(model.id === "generator" ? 0x14171a : 0x5b5b5b, 1);
        __scene.add(__model);
        update_world_style();
        fit_model();
        return true;
      } catch {
        return false;
      }

    }
  } satisfies scene_api;

}
