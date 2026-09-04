import { RiCamera3Line, RiEyeLine } from "@remixicon/react";
import { motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState, type CSSProperties, type RefObject } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";

import { has_backend, invoke_backend } from "../lib/__bridge";
import type { universal_esp_settings } from "../lib/__universal";

type esp_preview_mesh = {

  index_count: number;
  indices: string;
  normals: string;
  positions: string;
  vertex_count: number;

};

type esp_preview_avatar = {

  display_name?: string;
  distance: number;
  health: number;
  is_local: boolean;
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

type scene_api = {

  dispose: () => void;
  get_view: () => preview_view;
  reset_camera: () => void;
  set_avatar: (avatar: esp_preview_avatar) => boolean;
  set_view: (view: preview_view) => void;

};

export type preview_view = {

  position: [number, number, number];
  target: [number, number, number];

};

type preview_status = "loading" | "ready" | "unavailable";

function clamp(value: number, minimum: number, maximum: number) {

  return Math.min(maximum, Math.max(minimum, value));

}

function decode_bytes(value: string) {

  const __binary = window.atob(value);
  const __bytes  = new Uint8Array(__binary.length);

  for (let __index = 0; __index < __binary.length; __index += 1) __bytes[__index] = __binary.charCodeAt(__index);

  return __bytes;

}

function decode_f32(value: string) {

  const __bytes = decode_bytes(value);
  return new Float32Array(__bytes.buffer);

}

function decode_u32(value: string) {

  const __bytes = decode_bytes(value);
  return new Uint32Array(__bytes.buffer);

}

function build_character(avatar: esp_preview_avatar) {

  const __group = new THREE.Group();

  __group.name = "local_avatar";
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
    const __shade    = 0xd8dbe0 - (__index % 4) * 0x060606;
    const __material = new THREE.MeshStandardMaterial({ color: __shade, metalness: 0.02, roughness: 0.68 });
    const __mesh     = new THREE.Mesh(__geometry, __material);

    __mesh.castShadow    = true;
    __mesh.receiveShadow = true;
    __mesh.name          = `local_mesh_${__index}`;
    __group.add(__mesh);
  }

  return __group;

}

function dispose_character(group: THREE.Group) {

  group.traverse((object) => {

    if (!(object instanceof THREE.Mesh)) return;
    object.geometry.dispose();
    const __materials = Array.isArray(object.material) ? object.material : [object.material];

    for (const __material of __materials) __material.dispose();

  });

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

function create_scene(canvas: HTMLCanvasElement, host: HTMLElement, on_box: (box: screen_box) => void) {

  const __renderer = new THREE.WebGLRenderer({ alpha: true, antialias: true, canvas, powerPreference: "high-performance" });
  const __scene    = new THREE.Scene();
  const __camera   = new THREE.PerspectiveCamera(35, 1, 0.1, 120);
  const __controls = new OrbitControls(__camera, canvas);
  const __ground   = new THREE.Mesh(
    new THREE.CircleGeometry(4.8, 64),
    new THREE.MeshStandardMaterial({ color: 0x17191d, metalness: 0.02, roughness: 0.94 }),
  );
  let __avatar          = new THREE.Group();
  let __focus_y         = 3;
  let __camera_distance = 12;
  let __disposed        = false;

  __renderer.outputColorSpace = THREE.SRGBColorSpace;
  __renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  __renderer.shadowMap.enabled = true;
  __renderer.shadowMap.type    = THREE.PCFSoftShadowMap;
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

  function update_box() {

    if (__avatar.children.length === 0) return;
    __scene.updateMatrixWorld(true);
    on_box(project_character(__avatar, __camera, host.clientWidth, host.clientHeight));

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
    __focus_y         = __center.y;
    __camera_distance = clamp(__size.y / (2 * Math.tan(THREE.MathUtils.degToRad(__camera.fov * 0.5))) * 1.24, 5, 40);
    __controls.minDistance = Math.max(2.5, __camera_distance * 0.48);
    __controls.maxDistance = __camera_distance * 2;
    reset_camera();

  }

  function resize() {

    const __width  = Math.max(1, host.clientWidth);
    const __height = Math.max(1, host.clientHeight);

    __renderer.setSize(__width, __height, false);
    __camera.aspect = __width / __height;
    __camera.updateProjectionMatrix();
    update_box();

  }

  function render() {

    if (__disposed) return;
    __renderer.render(__scene, __camera);

  }

  const __resize = new ResizeObserver(resize);

  __resize.observe(host);
  __controls.addEventListener("change", update_box);
  __renderer.setAnimationLoop(render);
  resize();

  return {

    dispose: () => {

      __disposed = true;
      __renderer.setAnimationLoop(null);
      __resize.disconnect();
      __controls.removeEventListener("change", update_box);
      __controls.dispose();
      dispose_character(__avatar);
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
    set_avatar: (avatar) => {

      const __next = build_character(avatar);

      if (avatar.is_local !== true || __next.children.length === 0) {
        dispose_character(__next);
        return false;
      }
      __scene.remove(__avatar);
      dispose_character(__avatar);
      __avatar = __next;
      __scene.add(__avatar);
      fit_character();
      return true;

    },
    set_view: (view) => {

      __camera.position.set(...view.position);
      __controls.target.set(...view.target);
      __controls.update();
      update_box();

    },

  } satisfies scene_api;

}

async function load_scene(active: () => boolean, signal: AbortSignal) {

  if (has_backend()) {
    for (let __attempt = 0; __attempt < 60 && active(); __attempt += 1) {
      try {
        const __scene = await invoke_backend<esp_preview_scene | null>("get_esp_preview_scene");
        const __local = __scene?.avatars.find((avatar) => avatar.is_local === true);

        if (__local) return __local;
      } catch {
        break;
      }
      await new Promise((resolve) => window.setTimeout(resolve, 250));
    }
  }

  if (!active()) return null;

  try {
    const __response = await fetch("/__esp-preview/scene.json", { cache: "no-store", signal });

    if (!__response.ok) return null;
    const __scene = await __response.json() as esp_preview_scene;

    return __scene.avatars.find((avatar) => avatar.is_local === true) ?? null;
  } catch {
    return null;
  }

}

function __Pill({ children, style }: { children: string; style: CSSProperties }) {

  return (

    <div className="whitespace-nowrap rounded-full bg-[rgba(8,9,10,0.9)] font-semibold shadow-[0_1px_4px_rgba(0,0,0,0.34)]" style={style}>{children}</div>

  );

}

function __EspHud({ avatar, box, settings }: { avatar: esp_preview_avatar; box: screen_box; settings: universal_esp_settings }) {

  if (!settings.enabled) return null;
  const __height         = box.height;
  const __pill_height    = clamp(__height * 0.105, 18, 23);
  const __font_size      = Math.round(clamp(__pill_height * 0.54, 9, 12));
  const __gap            = clamp(__pill_height * 0.2, 3, 5);
  const __label_gap      = clamp(__height * 0.07, 7, 14);
  const __bar_width      = clamp(__height * 0.028, 4, 6);
  const __bar_gap        = clamp(__height * 0.014, 3, 5);
  const __health_percent = clamp(avatar.max_health > 0 ? avatar.health / avatar.max_health * 100 : avatar.health, 0, 100);
  const __pill_style     = {

    color: settings.text_color,
    fontSize: __font_size,
    height: __pill_height,
    lineHeight: `${__pill_height}px`,
    paddingInline: __pill_height * 0.34,

  } satisfies CSSProperties;
  const __names = [

    settings.display_name ? avatar.display_name || avatar.username : null,
    settings.name ? `@${avatar.username}` : null,

  ].filter((value): value is string => Boolean(value));

  return (

    <div aria-label="ESP overlay preview" className="pointer-events-none absolute inset-0 z-20">
      {settings.box_enabled ? <div className="absolute" style={{ border: `1.2px solid ${settings.visible_color}`, boxShadow: "0 0 0 2px rgba(0,0,0,0.82)", height: box.height, left: box.left, top: box.top, width: box.width }} /> : null}
      {settings.health_bar ? (
        <div className="absolute overflow-hidden rounded-full bg-[#121416] shadow-[0_0_0_1px_rgba(0,0,0,0.86)]" style={{ height: box.height + 2, left: box.left - __bar_gap - __bar_width, top: box.top - 1, width: __bar_width }}>
          <div className="absolute inset-x-[1px] bottom-[1px] rounded-full" style={{ backgroundColor: settings.health_bar_color, height: `calc(${__health_percent}% - 2px)` }} />
        </div>
      ) : null}
      {__names.length > 0 || settings.health_text ? (
        <div className="absolute flex flex-wrap items-center justify-center" style={{ gap: __gap, left: (box.left + box.right) * 0.5, top: box.top - __label_gap - __pill_height, transform: "translateX(-50%)", width: Math.max(box.width * 1.8, 190) }}>
          {__names.map((name) => <__Pill key={name} style={__pill_style}>{name}</__Pill>)}
          {settings.health_text ? <__Pill style={{ ...__pill_style, color: settings.health_bar_color }}>{Math.round(avatar.health).toString()}</__Pill> : null}
        </div>
      ) : null}
      {settings.distance || settings.weapons ? (
        <div className="absolute flex items-center" style={{ gap: __gap, left: (box.left + box.right) * 0.5, top: box.bottom + __label_gap, transform: "translateX(-50%)" }}>
          {settings.distance ? <__Pill style={__pill_style}>{`${Math.round(avatar.distance)} studs`}</__Pill> : null}
          {settings.weapons ? <__Pill style={__pill_style}>{avatar.weapon || "Unarmed"}</__Pill> : null}
        </div>
      ) : null}
    </div>

  );

}

/**begin universal preview */
export function __UniversalPreview({ settings, view }: { settings: universal_esp_settings; view?: RefObject<preview_view | null> }) {

  const __reduced_motion             = useReducedMotion();
  const __canvas_ref                 = useRef<HTMLCanvasElement>(null);
  const __host_ref                   = useRef<HTMLDivElement>(null);
  const __scene_ref                  = useRef<scene_api | null>(null);
  const __ready_ref                  = useRef(false);
  const [avatar, set_avatar]         = useState<esp_preview_avatar | null>(null);
  const [box, set_box]               = useState<screen_box | null>(null);
  const [status, set_status]         = useState<preview_status>("loading");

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

    let __active = true;
    const __abort = new AbortController();

    void load_scene(() => __active, __abort.signal).then((next_avatar) => {

      if (!__active) return;
      const __loaded = next_avatar ? __scene_ref.current?.set_avatar(next_avatar) === true : false;

      if (!next_avatar || !__loaded) {
        set_status("unavailable");
        return;
      }
      if (view?.current) __scene_ref.current?.set_view(view.current);
      __ready_ref.current = true;
      set_avatar(next_avatar);
      set_status("ready");

    });

    return () => {

      __active = false;
      __abort.abort();

    };

  }, [view]);

  const __status_text = status === "ready"
    ? "Local avatar · GPU"
    : status === "loading"
      ? "Preparing local avatar"
      : "Local avatar unavailable";
  const __empty_text = status === "loading"
    ? "Reading your avatar from Roblox"
    : "Open Roblox to load your local avatar";

  return (

    <section className="flex size-full flex-col overflow-hidden bg-settings-full text-settings-text-primary" data-universal-preview>
      <header className="flex h-[70px] shrink-0 items-center justify-between px-6">
        <div>
          <h2 className="m-0 text-[18px] leading-[26px] font-medium tracking-[-0.01em] text-settings-text-primary">Preview</h2>
          <p className="m-0 text-[11px] leading-4 font-medium text-settings-text-secondary">{__status_text}</p>
        </div>
        <span className={`size-1.5 rounded-full ${status === "ready" ? "bg-[#35d7b3]" : "bg-white/24"}`} />
      </header>

      <div className="relative mx-3 mb-3 min-h-0 flex-1 overflow-hidden rounded-2xl bg-settings-secondary" ref={__host_ref}>
        <canvas aria-label="Local 3D avatar preview" className="block size-full cursor-grab active:cursor-grabbing" ref={__canvas_ref} />
        {avatar && box ? <__EspHud avatar={avatar} box={box} settings={settings} /> : null}
        {status !== "ready" ? (
          <div className="pointer-events-none absolute inset-0 grid place-items-center px-8 text-center">
            <p className="m-0 max-w-[190px] text-[11px] font-medium leading-5 text-white/40">{__empty_text}</p>
          </div>
        ) : null}
        {status === "ready" && !settings.enabled ? <div className="pointer-events-none absolute right-3 bottom-3 rounded-full bg-black/48 px-2.5 py-1 text-[9px] font-semibold text-white/46 backdrop-blur-md">ESP off</div> : null}
        {status === "ready" ? <motion.button
          aria-label="Reset preview camera"
          className="absolute top-3 right-3 grid size-8 place-items-center rounded-full border border-white/10 bg-black/42 text-white/58 backdrop-blur-md"
          onClick={() => __scene_ref.current?.reset_camera()}
          type="button"
          whileHover={{ backgroundColor: "rgba(0,0,0,0.64)", color: "rgba(255,255,255,0.92)" }}
          {...(!__reduced_motion ? { whileTap: { scale: 0.94 } } : {})}
        >
          <RiCamera3Line className="size-3.5" />
        </motion.button> : null}
        {status === "ready" ? <div className="pointer-events-none absolute bottom-3 left-3 flex items-center gap-1.5 rounded-full bg-black/42 px-2.5 py-1.5 text-[9px] font-medium text-white/44 backdrop-blur-md">
          <RiEyeLine className="size-3 text-[#35d7b3]" /> Drag to rotate
        </div> : null}
      </div>
    </section>

  );

}
