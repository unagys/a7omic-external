import { RiArrowGoBackLine, RiCamera3Line, RiEyeLine, RiLayoutRightLine } from "@remixicon/react";
import { motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState, type CSSProperties } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";

import __compass from "../assets/icons/central-icons-fill/compass-pointer.svg";
import __heart from "../assets/icons/central-icons-fill/heart.svg";
import { has_backend, invoke_backend } from "../lib/__bridge";

type avatar_preview = {

  data_url: string;
  user_id: number;

};

type esp_preview_mesh = {

  index_count: number;
  indices: string;
  normals: string;
  positions: string;
  vertex_count: number;

};

type esp_preview_avatar = {

  distance: number;
  health: number;
  max_health: number;
  meshes: esp_preview_mesh[];
  user_id: number | null;
  username: string;
  weapon: string | null;

};

type esp_preview_scene = {

  avatars: esp_preview_avatar[];

};

type screen_box = {

  bottom: number;
  height: number;
  left: number;
  right: number;
  top: number;
  width: number;

};

type rig_part = {

  color: number;
  crop: readonly [number, number, number, number];
  name: string;
  position: readonly [number, number, number];
  size: readonly [number, number, number];

};

type scene_api = {

  dispose: () => void;
  front_camera: () => void;
  reset_camera: () => void;
  set_avatar: (url: string | null) => void;
  set_scene: (scene: esp_preview_scene, user_id: number | null) => esp_preview_avatar | null;
  set_wall: (position: number, enabled: boolean, wallcheck: boolean) => void;
  side_camera: () => void;

};

type hud_props = {

  avatar: avatar_preview | null;
  box: screen_box;
  box_enabled: boolean;
  distance: number;
  health: number;
  health_bar: boolean;
  health_text: boolean;
  labels: boolean;
  occluded: boolean;
  text_color: string;
  username: string;
  visible_color: string;
  wallcheck: boolean;
  weapon: boolean;

};

const __parts = [

  { color: 0xd9b19a, crop: [0.27, 0.03, 0.46, 0.36], name: "head", position: [0, 4.28, 0], size: [1.64, 1.54, 1.46] },
  { color: 0x20242a, crop: [0.25, 0.33, 0.5, 0.33], name: "torso", position: [0, 2.62, 0], size: [2.2, 1.8, 1.16] },
  { color: 0x20242a, crop: [0.3, 0.57, 0.4, 0.16], name: "waist", position: [0, 1.46, 0], size: [1.72, 0.56, 1.02] },
  { color: 0xd9b19a, crop: [0.06, 0.34, 0.25, 0.36], name: "left_arm", position: [-1.5, 2.63, 0], size: [0.76, 2.08, 0.88] },
  { color: 0xd9b19a, crop: [0.69, 0.34, 0.25, 0.36], name: "right_arm", position: [1.5, 2.63, 0], size: [0.76, 2.08, 0.88] },
  { color: 0x30343a, crop: [0.28, 0.67, 0.23, 0.31], name: "left_leg", position: [-0.48, 0.05, 0], size: [0.82, 2.2, 0.96] },
  { color: 0x30343a, crop: [0.49, 0.67, 0.23, 0.31], name: "right_leg", position: [0.48, 0.05, 0], size: [0.82, 2.2, 0.96] },

] satisfies readonly rig_part[];

const __chams_vertex = `
void main() {
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}
`;

const __chams_fragment = `
uniform sampler2D wall_depth;
uniform vec2 resolution;
uniform vec3 chams_color;
uniform float chams_opacity;
uniform float edge_softness;

float sample_occlusion(vec2 offset) {
  vec2 uv = (gl_FragCoord.xy + offset) / resolution;
  float depth = texture2D(wall_depth, uv).r;
  float has_wall = 1.0 - step(0.99999, depth);
  return has_wall * smoothstep(0.00004, 0.0011, gl_FragCoord.z - depth);
}

void main() {
  float mask = sample_occlusion(vec2(-edge_softness, -edge_softness));
  mask += sample_occlusion(vec2(0.0, -edge_softness)) * 2.0;
  mask += sample_occlusion(vec2(edge_softness, -edge_softness));
  mask += sample_occlusion(vec2(-edge_softness, 0.0)) * 2.0;
  mask += sample_occlusion(vec2(0.0, 0.0)) * 4.0;
  mask += sample_occlusion(vec2(edge_softness, 0.0)) * 2.0;
  mask += sample_occlusion(vec2(-edge_softness, edge_softness));
  mask += sample_occlusion(vec2(0.0, edge_softness)) * 2.0;
  mask += sample_occlusion(vec2(edge_softness, edge_softness));
  mask /= 16.0;

  if (mask < 0.01) discard;
  gl_FragColor = vec4(chams_color, chams_opacity * smoothstep(0.04, 0.96, mask));
}
`;

function clamp(value: number, minimum: number, maximum: number) {

  return Math.min(maximum, Math.max(minimum, value));

}

async function load_avatar() {

  if (has_backend()) {
    try {
      return await invoke_backend<avatar_preview | null>("get_esp_preview_avatar");
    } catch {
      // dev can still read the local cache without the desktop backend
    }
  }
  const __response = await fetch("/__esp-preview/avatar.json", { cache: "no-store" });

  if (!__response.ok) return null;
  return await __response.json() as avatar_preview;

}

async function load_scene() {

  if (has_backend()) {
    for (let __attempt = 0; __attempt < 40; __attempt += 1) {
      try {
        const __scene = await invoke_backend<esp_preview_scene | null>("get_esp_preview_scene");

        if (__scene?.avatars.length) return __scene;
      } catch {
        break;
      }
      await new Promise((resolve) => window.setTimeout(resolve, 250));
    }
  }
  const __response = await fetch("/__esp-preview/scene.json", { cache: "no-store" });

  if (!__response.ok) return null;
  const __scene = await __response.json() as esp_preview_scene;

  return __scene.avatars.length ? __scene : null;

}

function dispose_material(material: THREE.Material | readonly THREE.Material[]) {

  const __materials = Array.isArray(material) ? [...new Set(material)] : [material];

  for (const __material of __materials) {
    if (__material instanceof THREE.MeshStandardMaterial || __material instanceof THREE.MeshBasicMaterial) __material.map?.dispose();
    __material.dispose();
  }

}

function build_character(chams: boolean, chams_material?: THREE.Material) {

  const __group = new THREE.Group();

  __group.name = chams ? "wall_chams" : "avatar";
  for (const __part of __parts) {
    const __geometry = new THREE.BoxGeometry(...__part.size);
    const __material = chams
      ? chams_material ?? new THREE.MeshBasicMaterial({ color: 0xff3344, depthTest: false, depthWrite: false, opacity: 0.82, transparent: true })
      : new THREE.MeshStandardMaterial({ color: __part.color, metalness: 0.02, roughness: 0.72 });
    const __mesh = new THREE.Mesh(__geometry, __material);

    __mesh.castShadow    = !chams;
    __mesh.receiveShadow = !chams;
    __mesh.name          = __part.name;
    __mesh.position.set(...__part.position);
    __mesh.renderOrder = chams ? 20 : 0;
    __group.add(__mesh);

    if (!chams) {
      const __edges = new THREE.LineSegments(
        new THREE.EdgesGeometry(__geometry, 24),
        new THREE.LineBasicMaterial({ color: 0x08090a, opacity: 0.34, transparent: true }),
      );

      __edges.renderOrder = 1;
      __mesh.add(__edges);
    }
  }
  __group.position.y = 1.14;

  return __group;

}

function decode_bytes(value: string) {

  const __binary = window.atob(value);
  const __bytes  = new Uint8Array(__binary.length);

  for (let __index = 0; __index < __binary.length; __index += 1) __bytes[__index] = __binary.charCodeAt(__index);

  return __bytes;

}

function decode_f32(value: string) {

  const __bytes = decode_bytes(value);
  const __copy  = __bytes.buffer.slice(__bytes.byteOffset, __bytes.byteOffset + __bytes.byteLength);

  return new Float32Array(__copy);

}

function decode_u32(value: string) {

  const __bytes = decode_bytes(value);
  const __copy  = __bytes.buffer.slice(__bytes.byteOffset, __bytes.byteOffset + __bytes.byteLength);

  return new Uint32Array(__copy);

}

function select_avatar(scene: esp_preview_scene, user_id: number | null) {

  return scene.avatars.find((avatar) => user_id !== null && avatar.user_id === user_id) ?? scene.avatars[0] ?? null;

}

function align_character(group: THREE.Group) {

  let __count = 0;
  let __sum_x = 0;
  let __sum_z = 0;

  group.traverse((object) => {

    if (!(object instanceof THREE.Mesh)) return;
    const __position = object.geometry.getAttribute("position");

    if (!(__position instanceof THREE.BufferAttribute)) return;
    for (let __index = 0; __index < __position.count; __index += 1) {
      __sum_x += __position.getX(__index);
      __sum_z += __position.getZ(__index);
      __count += 1;
    }

  });
  if (__count < 3) return;
  const __mean_x = __sum_x / __count;
  const __mean_z = __sum_z / __count;
  let __xx       = 0;
  let __xz       = 0;
  let __zz       = 0;

  group.traverse((object) => {

    if (!(object instanceof THREE.Mesh)) return;
    const __position = object.geometry.getAttribute("position");

    if (!(__position instanceof THREE.BufferAttribute)) return;
    for (let __index = 0; __index < __position.count; __index += 1) {
      const __x = __position.getX(__index) - __mean_x;
      const __z = __position.getZ(__index) - __mean_z;

      __xx += __x * __x;
      __xz += __x * __z;
      __zz += __z * __z;
    }

  });
  if (!Number.isFinite(__xx + __xz + __zz) || Math.abs(__xx - __zz) + Math.abs(__xz) < 0.00001) return;
  group.rotation.y = 0.5 * Math.atan2(2 * __xz, __xx - __zz);

}

function build_exact_character(avatar: esp_preview_avatar, chams: boolean, chams_material?: THREE.Material) {

  const __group = new THREE.Group();

  __group.name = chams ? "wall_chams" : "avatar";
  for (const [__index, __part] of avatar.meshes.entries()) {
    const __positions = decode_f32(__part.positions);
    const __normals   = decode_f32(__part.normals);
    const __indices   = decode_u32(__part.indices);

    if (__positions.length !== __part.vertex_count * 3 || __normals.length !== __positions.length || __indices.length !== __part.index_count) continue;
    const __geometry = new THREE.BufferGeometry();

    __geometry.setAttribute("position", new THREE.BufferAttribute(__positions, 3));
    __geometry.setAttribute("normal", new THREE.BufferAttribute(__normals, 3));
    __geometry.setIndex(new THREE.BufferAttribute(__indices, 1));
    __geometry.computeBoundingBox();
    __geometry.computeBoundingSphere();
    const __material = chams
      ? chams_material ?? new THREE.MeshBasicMaterial({ color: 0xff3344, depthTest: false, depthWrite: false, opacity: 0.82, transparent: true })
      : new THREE.MeshStandardMaterial({ color: 0xe7e8ea, metalness: 0.01, roughness: 0.7 });
    const __mesh = new THREE.Mesh(__geometry, __material);

    __mesh.castShadow    = !chams;
    __mesh.receiveShadow = !chams;
    __mesh.name          = `exact_${__index}`;
    __mesh.renderOrder   = chams ? 20 : 0;
    __group.add(__mesh);
  }
  align_character(__group);

  return __group;

}

function skin_character(group: THREE.Group, url: string, valid: () => boolean, on_ready: () => void) {

  const __image = new Image();

  __image.decoding = "async";
  __image.onload = () => {

    if (!valid()) return;
    for (const __part of __parts) {
      const __mesh = group.getObjectByName(__part.name);

      if (!(__mesh instanceof THREE.Mesh)) continue;
      const [__x, __y, __width, __height] = __part.crop;
      const __canvas                     = document.createElement("canvas");
      const __context                    = __canvas.getContext("2d");

      __canvas.width  = 160;
      __canvas.height = 160;
      if (!__context) continue;
      __context.clearRect(0, 0, 160, 160);
      __context.drawImage(
        __image,
        __image.width * __x,
        __image.height * __y,
        __image.width * __width,
        __image.height * __height,
        0,
        0,
        160,
        160,
      );
      const __texture = new THREE.CanvasTexture(__canvas);

      __texture.colorSpace = THREE.SRGBColorSpace;
      __texture.anisotropy = 4;
      const __side  = new THREE.MeshStandardMaterial({ color: __part.color, metalness: 0.02, roughness: 0.72 });
      const __front = new THREE.MeshStandardMaterial({ alphaTest: 0.03, map: __texture, metalness: 0.01, roughness: 0.76, transparent: true });

      dispose_material(__mesh.material);
      __mesh.material = [__side, __side, __side, __side, __front, __side];
    }
    on_ready();

  };
  __image.src = url;

}

function project_character(group: THREE.Group, camera: THREE.PerspectiveCamera, width: number, height: number) {

  const __bounds  = new THREE.Box3().setFromObject(group);
  const __minimum = __bounds.min;
  const __maximum = __bounds.max;
  const __points  = [

    new THREE.Vector3(__minimum.x, __minimum.y, __minimum.z),
    new THREE.Vector3(__minimum.x, __minimum.y, __maximum.z),
    new THREE.Vector3(__minimum.x, __maximum.y, __minimum.z),
    new THREE.Vector3(__minimum.x, __maximum.y, __maximum.z),
    new THREE.Vector3(__maximum.x, __minimum.y, __minimum.z),
    new THREE.Vector3(__maximum.x, __minimum.y, __maximum.z),
    new THREE.Vector3(__maximum.x, __maximum.y, __minimum.z),
    new THREE.Vector3(__maximum.x, __maximum.y, __maximum.z),

  ];
  let __left   = Number.POSITIVE_INFINITY;
  let __right  = Number.NEGATIVE_INFINITY;
  let __top    = Number.POSITIVE_INFINITY;
  let __bottom = Number.NEGATIVE_INFINITY;

  for (const __point of __points) {
    __point.project(camera);
    const __x = (__point.x * 0.5 + 0.5) * width;
    const __y = (-__point.y * 0.5 + 0.5) * height;

    __left   = Math.min(__left, __x);
    __right  = Math.max(__right, __x);
    __top    = Math.min(__top, __y);
    __bottom = Math.max(__bottom, __y);
  }
  return {

    bottom: __bottom,
    height: __bottom - __top,
    left: __left,
    right: __right,
    top: __top,
    width: __right - __left,

  } satisfies screen_box;

}

function character_occluded(group: THREE.Group, wall: THREE.Mesh, camera: THREE.PerspectiveCamera, raycaster: THREE.Raycaster) {

  if (!wall.visible) return false;
  const __camera_position = camera.getWorldPosition(new THREE.Vector3());
  const __bounds          = new THREE.Box3().setFromObject(group);
  const __minimum         = __bounds.min;
  const __maximum         = __bounds.max;
  const __samples         = [

    __bounds.getCenter(new THREE.Vector3()),
    new THREE.Vector3(__minimum.x, __minimum.y, __minimum.z),
    new THREE.Vector3(__minimum.x, __minimum.y, __maximum.z),
    new THREE.Vector3(__minimum.x, __maximum.y, __minimum.z),
    new THREE.Vector3(__minimum.x, __maximum.y, __maximum.z),
    new THREE.Vector3(__maximum.x, __minimum.y, __minimum.z),
    new THREE.Vector3(__maximum.x, __minimum.y, __maximum.z),
    new THREE.Vector3(__maximum.x, __maximum.y, __minimum.z),
    new THREE.Vector3(__maximum.x, __maximum.y, __maximum.z),

  ];

  group.traverse((object) => {

    if (object instanceof THREE.Mesh) __samples.push(new THREE.Box3().setFromObject(object).getCenter(new THREE.Vector3()));

  });
  for (const __sample of __samples) {
    const __distance  = __camera_position.distanceTo(__sample);
    const __direction = __sample.clone().sub(__camera_position).normalize();

    raycaster.set(__camera_position, __direction);
    const __hit = raycaster.intersectObject(wall, false)[0];

    if (__hit && __hit.distance < __distance - 0.01) return true;
  }
  return false;

}

function create_scene(
  canvas: HTMLCanvasElement,
  host: HTMLElement,
  on_box: (box: screen_box) => void,
  on_occlusion: (occluded: boolean) => void,
) {

  const __renderer          = new THREE.WebGLRenderer({ alpha: false, antialias: true, canvas, powerPreference: "high-performance" });
  const __scene             = new THREE.Scene();
  const __chams_scene       = new THREE.Scene();
  const __wall_depth_scene  = new THREE.Scene();
  const __camera            = new THREE.PerspectiveCamera(38, 1, 0.1, 120);
  const __controls          = new OrbitControls(__camera, canvas);
  const __wall_depth_target = new THREE.WebGLRenderTarget(1, 1, {

    depthBuffer: true,
    magFilter: THREE.NearestFilter,
    minFilter: THREE.NearestFilter,
    stencilBuffer: false,

  });
  const __depth_texture = new THREE.DepthTexture(1, 1, THREE.UnsignedIntType);

  __depth_texture.format = THREE.DepthFormat;
  __depth_texture.magFilter = THREE.NearestFilter;
  __depth_texture.minFilter = THREE.NearestFilter;
  __wall_depth_target.depthTexture = __depth_texture;
  const __chams_material = new THREE.ShaderMaterial({

    depthTest: false,
    depthWrite: false,
    fragmentShader: __chams_fragment,
    transparent: true,
    uniforms: {

      chams_color: { value: new THREE.Color(0xff3344) },
      chams_opacity: { value: 0.68 },
      edge_softness: { value: 2 },
      resolution: { value: new THREE.Vector2(1, 1) },
      wall_depth: { value: __depth_texture },

    },
    vertexShader: __chams_vertex,

  });
  let __avatar = build_character(false);
  let __chams  = build_character(true, __chams_material);
  const __wall     = new THREE.Mesh(
    new THREE.BoxGeometry(3.3, 6.3, 0.42),
    new THREE.MeshStandardMaterial({ color: 0x30343a, metalness: 0.04, roughness: 0.86 }),
  );
  const __wall_depth = new THREE.Mesh(__wall.geometry, new THREE.MeshDepthMaterial());
  const __ground = new THREE.Mesh(
    new THREE.PlaneGeometry(80, 80),
    new THREE.MeshStandardMaterial({ color: 0x777a7d, metalness: 0.02, roughness: 0.94 }),
  );
  const __raycaster = new THREE.Raycaster();
  let __skin_generation = 0;
  let __wall_position   = 3.7;
  let __side_view       = false;
  let __wallcheck       = false;
  let __disposed        = false;
  let __exact_avatar    = false;
  let __focus_y         = 3.15;
  let __camera_distance = 14.4;

  __renderer.outputColorSpace = THREE.SRGBColorSpace;
  __renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  __renderer.shadowMap.enabled = true;
  __renderer.shadowMap.type    = THREE.PCFShadowMap;
  __scene.background = new THREE.Color(0x777a7d);
  __scene.fog        = new THREE.Fog(0x777a7d, 18, 46);

  __camera.position.set(0, 5.2, 14.4);
  __controls.target.set(0, 3.15, 0);
  __controls.enableDamping = false;
  __controls.enablePan     = false;
  __controls.maxDistance   = 24;
  __controls.minDistance   = 7;
  __controls.maxPolarAngle = Math.PI * 0.53;
  __controls.minPolarAngle = Math.PI * 0.19;
  __controls.update();

  __ground.rotation.x    = -Math.PI * 0.5;
  __ground.position.y    = 0;
  __ground.receiveShadow = true;
  place_wall();
  __wall.castShadow    = true;
  __wall.receiveShadow = true;

  const __grid = new THREE.GridHelper(80, 80, 0x303236, 0x525559);

  __grid.position.y = 0.012;
  __scene.add(__ground, __grid, __wall, __avatar);
  __chams_scene.add(__chams);
  __wall_depth_scene.add(__wall_depth);
  __scene.add(new THREE.HemisphereLight(0xe9f1ff, 0x292c31, 2.35));
  const __key = new THREE.DirectionalLight(0xffffff, 3.2);

  __key.castShadow = true;
  __key.position.set(-5, 11, 8);
  __key.shadow.mapSize.set(2048, 2048);
  __scene.add(__key);
  const __rim = new THREE.DirectionalLight(0x95bfff, 1.3);

  __rim.position.set(8, 5, -6);
  __scene.add(__rim);

  function place_wall() {

    if (__side_view) {
      __wall.position.set(2.7, __focus_y, __wall_position - 0.5);
      __wall.rotation.y = Math.PI * 0.5;
    } else {
      __wall.position.set(__wall_position, __focus_y, 2.7);
      __wall.rotation.y = 0;
    }
    __wall_depth.position.copy(__wall.position);
    __wall_depth.rotation.copy(__wall.rotation);

  }

  function dispose_character(group: THREE.Group, keep_material?: THREE.Material) {

    group.traverse((object) => {

      if (!(object instanceof THREE.Mesh || object instanceof THREE.LineSegments)) return;
      object.geometry.dispose();
      const __materials = Array.isArray(object.material) ? object.material : [object.material];

      for (const __material of __materials) {
        if (__material !== keep_material) dispose_material(__material);
      }

    });

  }

  function fit_character() {

    const __bounds = new THREE.Box3().setFromObject(__avatar);
    const __size   = __bounds.getSize(new THREE.Vector3());
    const __center = __bounds.getCenter(new THREE.Vector3());

    if (!Number.isFinite(__size.y) || __size.y <= 0.01) return;
    __focus_y         = __center.y;
    __camera_distance = clamp(__size.y / (2 * Math.tan(THREE.MathUtils.degToRad(__camera.fov * 0.5))) * 1.24, 7, 44);
    const __wall_scale = Math.max(1, __size.y / 6.3 * 1.08);

    __wall.scale.y = __wall_scale;
    __wall_depth.scale.y = __wall_scale;
    place_wall();
    __camera.position.set(0, __focus_y + __size.y * 0.08, __camera_distance);
    __controls.target.set(0, __focus_y, 0);
    __controls.minDistance = Math.max(2.5, __camera_distance * 0.45);
    __controls.maxDistance = __camera_distance * 2.2;
    __controls.update();

  }

  function resize() {

    const __width  = Math.max(1, host.clientWidth);
    const __height = Math.max(1, host.clientHeight);

    __renderer.setSize(__width, __height, false);
    const __drawing_size = __renderer.getDrawingBufferSize(new THREE.Vector2());

    __wall_depth_target.setSize(__drawing_size.x, __drawing_size.y);
    __chams_material.uniforms.edge_softness!.value = __renderer.getPixelRatio() * 4;
    __chams_material.uniforms.resolution?.value.copy(__drawing_size);
    __camera.aspect = __width / __height;
    __camera.updateProjectionMatrix();
    render();

  }

  function render() {

    if (__disposed) return;
    __scene.updateMatrixWorld(true);
    __chams_scene.updateMatrixWorld(true);
    __wall_depth_scene.updateMatrixWorld(true);
    const __occluded = character_occluded(__avatar, __wall, __camera, __raycaster);

    on_occlusion(__occluded);
    on_box(project_character(__avatar, __camera, host.clientWidth, host.clientHeight));
    __wall_depth.visible = __wall.visible;
    __renderer.setRenderTarget(__wall_depth_target);
    __renderer.clear();
    __renderer.render(__wall_depth_scene, __camera);
    __renderer.setRenderTarget(null);
    __renderer.render(__scene, __camera);
    if (__wallcheck && __wall.visible) {
      __renderer.autoClear = false;
      __renderer.render(__chams_scene, __camera);
      __renderer.autoClear = true;
    }

  }

  const __resize = new ResizeObserver(resize);

  __resize.observe(host);
  __controls.addEventListener("change", render);
  resize();

  const __api: scene_api = {

    dispose: () => {

      __disposed = true;
      __resize.disconnect();
      __controls.dispose();
      __scene.traverse((object) => {

        if (object instanceof THREE.Mesh || object instanceof THREE.LineSegments) {
          object.geometry.dispose();
          dispose_material(object.material);
        }

      });
      __chams_scene.traverse((object) => {

        if (object instanceof THREE.Mesh) object.geometry.dispose();

      });
      __chams_material.dispose();
      __wall_depth.material.dispose();
      __wall_depth_target.dispose();
      __renderer.dispose();

    },
    front_camera: () => {

      __side_view = false;
      place_wall();
      __camera.position.set(0, __focus_y + __camera_distance * 0.14, __camera_distance);
      __controls.target.set(0, __focus_y, 0);
      __controls.update();
      render();

    },
    reset_camera: () => {

      __side_view = false;
      place_wall();
      __camera.position.set(__camera_distance * 0.58, __focus_y + __camera_distance * 0.2, __camera_distance * 0.88);
      __controls.target.set(0, __focus_y, 0);
      __controls.update();
      render();

    },
    set_avatar: (url) => {

      const __generation = ++__skin_generation;

      if (url && !__exact_avatar) skin_character(__avatar, url, () => !__disposed && __generation === __skin_generation, render);
      else render();

    },
    set_scene: (scene, user_id) => {

      const __selected = select_avatar(scene, user_id);

      if (!__selected) return null;
      const __next_avatar = build_exact_character(__selected, false);
      const __next_chams  = build_exact_character(__selected, true, __chams_material);

      if (__next_avatar.children.length === 0 || __next_chams.children.length === 0) {
        dispose_character(__next_avatar);
        dispose_character(__next_chams, __chams_material);
        return null;
      }
      __scene.remove(__avatar);
      __chams_scene.remove(__chams);
      dispose_character(__avatar);
      dispose_character(__chams, __chams_material);
      __avatar = __next_avatar;
      __chams  = __next_chams;
      __exact_avatar = true;
      __scene.add(__avatar);
      __chams_scene.add(__chams);
      fit_character();
      render();

      return __selected;

    },
    set_wall: (position, enabled, wallcheck) => {

      __wall.visible = enabled;
      __wall_position = position;
      place_wall();
      __wallcheck = wallcheck;
      render();

    },
    side_camera: () => {

      __side_view = true;
      place_wall();
      __camera.position.set(__camera_distance, __focus_y + __camera_distance * 0.14, 0.15);
      __controls.target.set(0, __focus_y, 0);
      __controls.update();
      render();

    },

  };

  return __api;

}

function __MaskIcon({ color, source }: { color: string; source: string }) {

  return (

    <span
      aria-hidden="true"
      className="block shrink-0"
      style={{ backgroundColor: color, height: "var(--icon-size)", mask: `url(${source}) center / contain no-repeat`, width: "var(--icon-size)" }}
    />

  );

}

function __Pill({ avatar, children, icon, icon_color, style }: { avatar?: string; children: string; icon?: string; icon_color: string; style: CSSProperties }) {

  return (

    <div className="flex items-center bg-[rgba(8,9,10,0.91)] font-semibold whitespace-nowrap shadow-[0_1px_3px_rgba(0,0,0,0.28)]" style={style}>
      {avatar ? <img alt="" className="shrink-0 rounded-full object-cover" src={avatar} style={{ height: "var(--icon-size)", width: "var(--icon-size)" }} /> : icon ? <__MaskIcon color={icon_color} source={icon} /> : null}
      <span>{children}</span>
    </div>

  );

}

function __EspHud(props: hud_props) {

  const __show       = !props.wallcheck || props.occluded;
  const __height     = props.box.height;
  const __pill       = clamp(__height * 0.13, 18, 24);
  const __font       = Math.round(clamp(__pill * 0.56, 10, 12));
  const __gap        = clamp(__pill * 0.22, 4, 5);
  const __avatar_gap = clamp(__height * 0.12, 8, 18);
  const __bar_width  = clamp(__height * 0.035, 4, 7);
  const __bar_gap    = clamp(__height * 0.015, 3, 5);
  const __pill_style = {

    "--icon-size": `${__pill * 0.56}px`,
    borderRadius: __pill * 0.5,
    color: props.text_color,
    fontSize: __font,
    gap: __pill * 0.2,
    height: __pill,
    paddingInline: __pill * 0.34,

  } as CSSProperties;

  if (!__show) return null;

  return (

    <div aria-label="Rust ESP overlay preview" className="pointer-events-none absolute inset-0 z-20">
      {props.box_enabled ? (
        <div
          className="absolute"
          style={{

            border: `1.2px solid ${props.visible_color}`,
            boxShadow: "0 0 0 2px rgba(0,0,0,0.82)",
            height: props.box.height,
            left: props.box.left,
            top: props.box.top,
            width: props.box.width,

          }}
        />
      ) : null}
      {props.health_bar ? (
        <div
          className="absolute overflow-hidden rounded-full bg-[#121416] shadow-[0_0_0_1px_rgba(0,0,0,0.86)]"
          style={{ height: props.box.height + 2, left: props.box.left - __bar_gap - __bar_width, top: props.box.top - 1, width: __bar_width }}
        >
          <div className="absolute inset-x-[1px] bottom-[1px] rounded-full bg-[#35d7b3]" style={{ height: `calc(${props.health}% - 2px)` }} />
        </div>
      ) : null}
      {props.labels ? (
        <div
          className="absolute flex items-center"
          style={{ gap: __gap, left: (props.box.left + props.box.right) * 0.5, top: props.box.top - __avatar_gap - __pill, transform: "translateX(-50%)" }}
        >
          {props.health_text ? <__Pill icon={__heart} icon_color="#35d7b3" style={__pill_style}>{Math.round(props.health).toString()}</__Pill> : null}
          <__Pill {...(props.avatar ? { avatar: props.avatar.data_url } : {})} icon_color={props.text_color} style={__pill_style}>{props.username}</__Pill>
          <__Pill icon={__compass} icon_color={props.text_color} style={__pill_style}>{`${Math.round(props.distance)}m`}</__Pill>
        </div>
      ) : null}
      {props.weapon ? (
        <div className="absolute" style={{ left: (props.box.left + props.box.right) * 0.5, top: props.box.bottom + __avatar_gap, transform: "translateX(-50%)" }}>
          <__Pill icon_color={props.text_color} style={__pill_style}>⌁ Unarmed</__Pill>
        </div>
      ) : null}
    </div>

  );

}

function __Switch({ checked, label, on_change }: { checked: boolean; label: string; on_change: (checked: boolean) => void }) {

  return (

    <label className="flex cursor-pointer items-center justify-between gap-3 py-1 text-[12px] font-medium text-white/74">
      <span>{label}</span>
      <button
        aria-checked={checked}
        aria-label={label}
        className={`relative h-[18px] w-8 rounded-full border-0 p-0 ${checked ? "bg-[#35d7b3]" : "bg-white/16"}`}
        onClick={() => on_change(!checked)}
        role="switch"
        type="button"
      >
        <motion.span animate={{ x: checked ? 15 : 2 }} className="absolute top-0.5 left-0 block size-3.5 rounded-full bg-white shadow-sm" transition={{ damping: 28, stiffness: 360, type: "spring" }} />
      </button>
    </label>

  );

}

function __Range({ label, max, min, on_change, step = 1, suffix, value }: { label: string; max: number; min: number; on_change: (value: number) => void; step?: number; suffix?: string; value: number }) {

  return (

    <label className="block py-1.5 text-[11px] font-medium text-white/54">
      <span className="mb-1 flex justify-between"><span>{label}</span><span className="font-mono text-white/84">{value}{suffix}</span></span>
      <input className="h-1 w-full cursor-pointer accent-[#35d7b3]" max={max} min={min} onChange={(event) => on_change(Number(event.target.value))} step={step} type="range" value={value} />
    </label>

  );

}

/**begin esp preview */
export function __EspPreview() {

  const __reduced_motion                         = useReducedMotion();
  const __canvas_ref                             = useRef<HTMLCanvasElement>(null);
  const __host_ref                               = useRef<HTMLDivElement>(null);
  const __scene_ref                              = useRef<scene_api | null>(null);
  const [avatar, set_avatar]                     = useState<avatar_preview | null>(null);
  const [avatar_status, set_avatar_status]       = useState("fallback rig");
  const [box, set_box]                           = useState<screen_box | null>(null);
  const [box_enabled, set_box_enabled]           = useState(true);
  const [distance, set_distance]                 = useState(92);
  const [health, set_health]                     = useState(100);
  const [health_bar, set_health_bar]             = useState(true);
  const [health_text, set_health_text]           = useState(true);
  const [labels, set_labels]                     = useState(true);
  const [occluded, set_occluded]                 = useState(false);
  const [panel_open, set_panel_open]             = useState(true);
  const [text_color, set_text_color]             = useState("#ffffff");
  const [username, set_username]                 = useState("Blue_Khezu");
  const [visible_color, set_visible_color]       = useState("#ffffff");
  const [wall_enabled, set_wall_enabled]         = useState(true);
  const [wall_position, set_wall_position]       = useState(3.7);
  const [wallcheck, set_wallcheck]               = useState(false);
  const [weapon, set_weapon]                     = useState(true);

  useEffect(() => {

    const __canvas = __canvas_ref.current;
    const __host   = __host_ref.current;

    if (!__canvas || !__host) return;
    const __scene = create_scene(__canvas, __host, set_box, set_occluded);

    __scene_ref.current = __scene;
    return () => {

      __scene.dispose();
      __scene_ref.current = null;

    };

  }, []);

  useEffect(() => {

    __scene_ref.current?.set_wall(wall_position, wall_enabled, wallcheck);

  }, [wall_enabled, wall_position, wallcheck]);

  useEffect(() => {

    let __active = true;

    set_avatar_status("reading live exact scene…");
    void Promise.all([load_avatar(), load_scene()])
      .then(([preview, scene]) => {

        if (!__active) return;
        if (preview) {
          set_avatar(preview);
          set_username(`cache_${preview.user_id}`);
          __scene_ref.current?.set_avatar(preview.data_url);
        }
        const __selected = scene ? __scene_ref.current?.set_scene(scene, preview?.user_id ?? null) : null;

        if (__selected) {
          set_username(__selected.username || (__selected.user_id ? `cache_${__selected.user_id}` : "Unknown"));
          set_health(clamp(__selected.max_health > 0 ? __selected.health / __selected.max_health * 100 : __selected.health, 0, 100));
          set_distance(__selected.distance);
          set_avatar_status(`live exact mesh · ${__selected.meshes.length} parts`);
        } else if (preview) {
          set_avatar_status(`local cache · ${preview.user_id} · fallback rig`);
        } else {
          set_avatar_status("cache unavailable · fallback rig");
        }

      })
      .catch(() => {

        if (__active) set_avatar_status("cache unavailable · fallback rig");

      });

    return () => {

      __active = false;

    };

  }, []);

  return (

    <main className="relative size-full min-h-[640px] overflow-hidden bg-[#777a7d] text-white" data-esp-preview>
      <div className="absolute inset-0" ref={__host_ref}>
        <canvas aria-label="Three.js ESP test scene" className="block size-full cursor-grab active:cursor-grabbing" ref={__canvas_ref} />
        {box ? (
          <__EspHud
            avatar={avatar}
            box={box}
            box_enabled={box_enabled}
            distance={distance}
            health={health}
            health_bar={health_bar}
            health_text={health_text}
            labels={labels}
            occluded={occluded}
            text_color={text_color}
            username={username}
            visible_color={visible_color}
            wallcheck={wallcheck}
            weapon={weapon}
          />
        ) : null}
      </div>

      <motion.header
        animate={{ opacity: 1, y: 0 }}
        className="pointer-events-none absolute inset-x-0 top-0 z-30 flex h-14 items-center justify-between border-b border-black/12 bg-[rgba(14,15,17,0.78)] px-5 backdrop-blur-xl"
        initial={{ opacity: 0, y: __reduced_motion ? 0 : -12 }}
      >
        <div>
          <div className="text-[11px] font-bold tracking-[0.19em] text-[#35d7b3]">ESP RENDER LAB</div>
          <div className="mt-0.5 text-[10px] font-medium tracking-wide text-white/44">THREE.JS · RUST PARITY SURFACE</div>
        </div>
        <div className="flex items-center gap-2 text-[10px] font-semibold tracking-[0.08em]">
          <span className={`size-1.5 rounded-full ${occluded ? "bg-[#ff3344]" : "bg-[#35d7b3]"}`} />
          <span className="text-white/68">{occluded ? "WALL OCCLUDED" : "DIRECT VISIBLE"}</span>
        </div>
      </motion.header>

      <motion.div animate={{ opacity: 1, x: 0 }} className="absolute top-[72px] left-4 z-30 flex gap-2" initial={{ opacity: 0, x: __reduced_motion ? 0 : -14 }}>
        <motion.button aria-label="Go back" className="grid size-9 place-items-center rounded-full border border-white/10 bg-black/64 text-white/76 backdrop-blur-xl" onClick={() => history.back()} type="button" whileHover={{ backgroundColor: "rgba(0,0,0,0.82)", color: "#ffffff" }} whileTap={{ scale: 0.94 }}><RiArrowGoBackLine className="size-4" /></motion.button>
        <motion.button aria-label="Toggle test controls" className="grid size-9 place-items-center rounded-full border border-white/10 bg-black/64 text-white/76 backdrop-blur-xl" onClick={() => set_panel_open((current) => !current)} type="button" whileHover={{ backgroundColor: "rgba(0,0,0,0.82)", color: "#ffffff" }} whileTap={{ scale: 0.94 }}><RiLayoutRightLine className="size-4" /></motion.button>
      </motion.div>

      <motion.aside
        animate={{ opacity: panel_open ? 1 : 0, x: panel_open ? 0 : 28 }}
        aria-hidden={!panel_open}
        className="absolute top-[72px] right-4 bottom-4 z-40 w-[286px] overflow-y-auto rounded-[18px] border border-white/10 bg-[rgba(10,11,13,0.92)] p-4 shadow-[0_24px_64px_rgba(0,0,0,0.38)] backdrop-blur-2xl"
        initial={{ opacity: 0, x: __reduced_motion ? 0 : 28 }}
        style={{ pointerEvents: panel_open ? "auto" : "none" }}
        transition={{ damping: 30, stiffness: 280, type: "spring" }}
      >
        <div className="mb-4 flex items-start justify-between gap-3">
          <div>
            <h1 className="m-0 text-[14px] font-semibold tracking-[-0.02em]">Overlay controls</h1>
            <p className="mt-1 mb-0 text-[10px] font-medium text-white/42">{avatar_status}</p>
          </div>
          {avatar ? <img alt="Cached Roblox avatar" className="size-9 rounded-full bg-white/5 object-cover ring-1 ring-white/12" src={avatar.data_url} /> : null}
        </div>

        <section className="border-t border-white/8 pt-3">
          <div className="mb-1 text-[9px] font-bold tracking-[0.16em] text-white/34">ELEMENTS</div>
          <__Switch checked={box_enabled} label="Box" on_change={set_box_enabled} />
          <__Switch checked={labels} label="Identity row" on_change={set_labels} />
          <__Switch checked={health_bar} label="Health bar" on_change={set_health_bar} />
          <__Switch checked={health_text} label="Health value" on_change={set_health_text} />
          <__Switch checked={weapon} label="Weapon pill" on_change={set_weapon} />
        </section>

        <section className="mt-3 border-t border-white/8 pt-3">
          <div className="mb-1 text-[9px] font-bold tracking-[0.16em] text-white/34">WALL TEST</div>
          <__Switch checked={wall_enabled} label="Wall" on_change={set_wall_enabled} />
          <__Switch checked={wallcheck} label="Wall-only ESP" on_change={set_wallcheck} />
          <__Range label="Wall position" max={5} min={-5} on_change={set_wall_position} step={0.1} value={wall_position} />
          <div className="mt-2 grid grid-cols-2 gap-1.5">
            <motion.button className="h-7 rounded-lg bg-white/7 text-[10px] font-semibold text-white/68" onClick={() => set_wall_position(3.7)} type="button" whileHover={{ backgroundColor: "rgba(255,255,255,0.12)", color: "#fff" }} whileTap={{ scale: 0.97 }}>Clear view</motion.button>
            <motion.button className="h-7 rounded-lg bg-[#ff3344]/14 text-[10px] font-semibold text-[#ff7a86]" onClick={() => set_wall_position(-1.2)} type="button" whileHover={{ backgroundColor: "rgba(255,51,68,0.22)" }} whileTap={{ scale: 0.97 }}>Occlude</motion.button>
          </div>
          <div className={`mt-1 rounded-lg px-2.5 py-2 text-[10px] font-semibold ${occluded ? "bg-[#ff3344]/14 text-[#ff7a86]" : "bg-[#35d7b3]/12 text-[#66e5c9]"}`}>
            {!wall_enabled ? "Wall disabled · direct scene" : wallcheck ? (occluded ? "Depth hit · wall chams active" : "Normal character · overlay hidden") : occluded ? "Wall blocks center · wall-only off" : "Direct line of sight"}
          </div>
        </section>

        <section className="mt-3 border-t border-white/8 pt-3">
          <div className="mb-1 text-[9px] font-bold tracking-[0.16em] text-white/34">DATA</div>
          <label className="block py-1 text-[11px] font-medium text-white/56">Username<input className="mt-1 h-8 w-full rounded-lg border border-white/10 bg-white/6 px-2.5 text-[11px] text-white outline-none focus:border-[#35d7b3]/60" onChange={(event) => set_username(event.target.value)} value={username} /></label>
          <__Range label="Health" max={100} min={0} on_change={set_health} suffix=" HP" value={health} />
          <__Range label="Distance" max={500} min={1} on_change={set_distance} suffix="m" value={distance} />
          <div className="mt-2 grid grid-cols-2 gap-2">
            <label className="flex items-center justify-between rounded-lg bg-white/5 px-2.5 py-2 text-[10px] text-white/58">ESP<input aria-label="ESP color" className="size-5 cursor-pointer border-0 bg-transparent p-0" onChange={(event) => set_visible_color(event.target.value)} type="color" value={visible_color} /></label>
            <label className="flex items-center justify-between rounded-lg bg-white/5 px-2.5 py-2 text-[10px] text-white/58">Text<input aria-label="Text color" className="size-5 cursor-pointer border-0 bg-transparent p-0" onChange={(event) => set_text_color(event.target.value)} type="color" value={text_color} /></label>
          </div>
        </section>

        <section className="mt-3 border-t border-white/8 pt-3">
          <div className="mb-2 text-[9px] font-bold tracking-[0.16em] text-white/34">CAMERA</div>
          <div className="grid grid-cols-3 gap-1.5">
            <motion.button className="h-8 rounded-lg bg-white/7 text-[10px] font-semibold text-white/68" onClick={() => __scene_ref.current?.front_camera()} type="button" whileHover={{ backgroundColor: "rgba(255,255,255,0.12)", color: "#fff" }} whileTap={{ scale: 0.97 }}>Front</motion.button>
            <motion.button className="h-8 rounded-lg bg-white/7 text-[10px] font-semibold text-white/68" onClick={() => __scene_ref.current?.side_camera()} type="button" whileHover={{ backgroundColor: "rgba(255,255,255,0.12)", color: "#fff" }} whileTap={{ scale: 0.97 }}>Side</motion.button>
            <motion.button aria-label="Reset camera" className="grid h-8 place-items-center rounded-lg bg-white/7 text-white/68" onClick={() => __scene_ref.current?.reset_camera()} type="button" whileHover={{ backgroundColor: "rgba(255,255,255,0.12)", color: "#fff" }} whileTap={{ scale: 0.97 }}><RiCamera3Line className="size-4" /></motion.button>
          </div>
        </section>
      </motion.aside>

      <div className="pointer-events-none absolute bottom-4 left-4 z-30 flex items-center gap-2 rounded-full border border-white/9 bg-black/58 px-3 py-2 text-[10px] font-medium text-white/54 backdrop-blur-xl">
        <RiEyeLine className="size-3.5 text-[#35d7b3]" /> Drag to orbit · wheel to zoom · move wall to test depth
      </div>
    </main>

  );

}
