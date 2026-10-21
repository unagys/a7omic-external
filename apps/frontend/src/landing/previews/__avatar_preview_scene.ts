import * as THREE from "three";

export type avatar_preview_effect = {
  name: string;
  opacity: number;
  position: [number, number, number];
  scale: [number, number];
  texture: string;
};

export type avatar_preview_mesh = {
  color?: [number, number, number, number];
  emissive_map?: string;
  emissive_strength?: number;
  emissive_tint?: [number, number, number];
  index_count: number;
  indices: string;
  metalness?: number;
  metalness_map?: string;
  name?: string;
  normal_map?: string;
  normals: string;
  opacity?: number;
  path?: string;
  positions: string;
  roughness?: number;
  roughness_map?: string;
  texture?: string | null;
  transparent?: boolean;
  uvs?: string;
  vertex_count: number;
  visible?: boolean;
};

export type avatar_preview_texture = {
  data: string;
  key: string;
  mime: string;
};

export type avatar_preview_avatar = {
  display_name?: string;
  distance: number;
  effects?: avatar_preview_effect[];
  health: number;
  is_local: boolean;
  max_health: number;
  meshes: avatar_preview_mesh[];
  user_id: number | null;
  username: string;
  weapon: string | null;
};

export type avatar_preview_scene = {
  avatars: avatar_preview_avatar[];
  format?: number;
  source?: string;
  textures?: avatar_preview_texture[];
};

export type static_avatar_id = "7bb_bian1" | "x28bian";
export type static_world_id  = "generator" | "pallet";

const __bundled_scenes       = import.meta.glob<string>("../../assets/models/avatars/*.scene.json", {
  eager: true,
  query: "?url",
  import: "default"
});
const __bundled_world_scenes = import.meta.glob<string>("../../assets/models/violence_district/*.scene.json", {
  eager: true,
  query: "?url",
  import: "default"
});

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

function valid_source(texture: avatar_preview_texture) {

  return (

    texture.key.length > 0 && /^image\/(?:png|jpeg|webp)$/.test(texture.mime) && /^[a-zA-Z0-9+/=]+$/.test(texture.data)

  );

}

function color_from_channels(channels: number[] | undefined, fallback: number) {

  if (!channels || channels.length < 3) return new THREE.Color(fallback);

  return new THREE.Color(channels[0]! / 255, channels[1]! / 255, channels[2]! / 255);

}

/**begin build avatar preview */
export function build_avatar_preview(avatar: avatar_preview_avatar, textures: avatar_preview_texture[]) {

  const __group   = new THREE.Group();
  const __sources = new Map(textures.filter(valid_source).map((texture) => [texture.key, texture]));
  const __maps    = new Map<string, THREE.Texture>();

  function get_texture(key: string | null | undefined, color: boolean) {

    if (!key) return null;
    const __source = __sources.get(key);

    if (!__source) return null;
    const __cache_key = `${color ? "color" : "data"}:${key}`;
    const __cached    = __maps.get(__cache_key);

    if (__cached) return __cached;
    const __texture = new THREE.TextureLoader().load(`data:${__source.mime};base64,${__source.data}`);

    __texture.colorSpace = color ? THREE.SRGBColorSpace : THREE.NoColorSpace;
    __texture.flipY = false;
    __maps.set(__cache_key, __texture);
    return __texture;

  }

  __group.name = "local_avatar";
  for (const [__index, __part] of avatar.meshes.entries()) {
    if (__part.visible === false) continue;
    const __positions = decode_f32(__part.positions);
    const __normals   = decode_f32(__part.normals);
    const __indices   = decode_u32(__part.indices);
    const __uvs       = __part.uvs ? decode_f32(__part.uvs) : null;

    if (
      __positions.length !== __part.vertex_count * 3 ||
      __normals.length !== __positions.length ||
      __indices.length !== __part.index_count
    )
      continue;
    const __geometry = new THREE.BufferGeometry();

    __geometry.setAttribute("position", new THREE.BufferAttribute(__positions, 3));
    __geometry.setAttribute("normal", new THREE.BufferAttribute(__normals, 3));
    if (__uvs?.length === __part.vertex_count * 2) __geometry.setAttribute("uv", new THREE.BufferAttribute(__uvs, 2));
    __geometry.setIndex(new THREE.BufferAttribute(__indices, 1));
    __geometry.computeBoundingBox();
    __geometry.computeBoundingSphere();
    const __map           = __uvs ? get_texture(__part.texture, true) : null;
    const __normal_map    = __uvs ? get_texture(__part.normal_map, false) : null;
    const __roughness_map = __uvs ? get_texture(__part.roughness_map, false) : null;
    const __metalness_map = __uvs ? get_texture(__part.metalness_map, false) : null;
    const __emissive_map  = __uvs ? get_texture(__part.emissive_map, true) : null;
    const __transparent   = __part.transparent === true;
    const __material      = new THREE.MeshStandardMaterial({
      alphaTest: __transparent ? 0.015 : 0,
      color: __map ? 0xffffff : color_from_channels(__part.color, 0xd8dbe0 - (__index % 4) * 0x060606),
      emissive: color_from_channels(__part.emissive_tint, 0xffffff),
      emissiveIntensity: Math.max(0, __part.emissive_strength ?? 0),
      emissiveMap: __emissive_map,
      map: __map,
      metalness: __part.metalness ?? 0.02,
      metalnessMap: __metalness_map,
      normalMap: __normal_map,
      opacity: Math.max(0, Math.min(1, __part.opacity ?? 1)),
      roughness: __part.roughness ?? 0.68,
      roughnessMap: __roughness_map,
      side: THREE.DoubleSide,
      transparent: __transparent
    });
    const __mesh          = new THREE.Mesh(__geometry, __material);

    __mesh.castShadow = true;
    __mesh.receiveShadow = true;
    __mesh.name = __part.name || `local_mesh_${__index}`;
    __mesh.userData.path = __part.path;
    __group.add(__mesh);
  }

  for (const [__index, __effect] of (avatar.effects ?? []).entries()) {
    const __map = get_texture(__effect.texture, true);

    if (!__map) continue;
    const __material = new THREE.SpriteMaterial({
      blending: THREE.AdditiveBlending,
      depthTest: true,
      depthWrite: false,
      map: __map,
      opacity: Math.max(0, Math.min(1, __effect.opacity)),
      transparent: true
    });
    const __sprite   = new THREE.Sprite(__material);

    __sprite.name = __effect.name || `avatar_effect_${__index}`;
    __sprite.position.set(...__effect.position);
    __sprite.scale.set(__effect.scale[0], __effect.scale[1], 1);
    __sprite.renderOrder = 12;
    __group.add(__sprite);
  }

  return __group;

}

/**begin dispose avatar preview */
export function dispose_avatar_preview(group: THREE.Group) {

  const __geometries = new Set<THREE.BufferGeometry>();
  const __materials  = new Set<THREE.Material>();
  const __textures   = new Set<THREE.Texture>();

  group.traverse((object) => {

    if (object instanceof THREE.Mesh || object instanceof THREE.LineSegments) __geometries.add(object.geometry);
    if (!(object instanceof THREE.Mesh || object instanceof THREE.LineSegments || object instanceof THREE.Sprite))
      return;
    const __owned = Array.isArray(object.material) ? object.material : [object.material];

    for (const __material of __owned) {
      __materials.add(__material);
      for (const __value of Object.values(__material)) {
        if ((__value as { isTexture?: boolean } | null)?.isTexture === true) __textures.add(__value as THREE.Texture);
      }
    }

  });
  for (const __geometry of __geometries) __geometry.dispose();
  for (const __material of __materials) __material.dispose();
  for (const __texture of __textures) __texture.dispose();

}

async function load_preview_scene(asset: string | undefined, id: string, signal?: AbortSignal) {

  if (!asset) return null;
  try {
    const __response = await fetch(asset, {
      cache: import.meta.env.DEV ? "no-store" : "force-cache",
      ...(signal ? { signal } : {})
    });

    if (!__response.ok) return null;
    const __scene = (await __response.json()) as avatar_preview_scene;

    if (!Array.isArray(__scene.avatars) || __scene.avatars.length !== 1 || !Array.isArray(__scene.textures))
      return null;
    const __avatar = __scene.avatars[0];

    if (!__avatar || __avatar.username !== id || !Array.isArray(__avatar.meshes) || __avatar.meshes.length === 0)
      return null;
    return __scene;
  } catch {
    return null;
  }

}

/**begin load avatar preview scene */
export async function load_avatar_preview_scene(id: static_avatar_id, signal?: AbortSignal) {

  const __asset = __bundled_scenes[`../../assets/models/avatars/${id}.scene.json`];

  return load_preview_scene(__asset, id, signal);

}

/**begin load world preview scene */
export async function load_world_preview_scene(id: static_world_id, signal?: AbortSignal) {

  const __asset = __bundled_world_scenes[`../../assets/models/violence_district/${id}.scene.json`];

  return load_preview_scene(__asset, id, signal);

}
