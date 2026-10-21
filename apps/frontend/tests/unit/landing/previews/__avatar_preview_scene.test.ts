import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const __bundles = [

  {
    effects: 3,
    id: "x28bian",
    is_local: true,
    meshes: 16,
    raw_surfaces: 11,
    required_parts: ["Head", "Face", "Torso", "Left_Arm", "Right_Arm", "Left_Leg", "Right_Leg", "Sword", "Sheath"],
    resident: 14,
    textures: 20,
    triangles: 42123,
    user_id: 8131952550,
    vertices: 43117
  },
  {
    effects: 1,
    id: "7bb_bian1",
    is_local: false,
    meshes: 8,
    raw_surfaces: 7,
    required_parts: ["Head", "Torso", "Left_Arm", "Right_Arm", "Left_Leg", "Right_Leg", "Machete", "Mask"],
    resident: 7,
    textures: 11,
    triangles: 31067,
    user_id: 11520969658,
    vertices: 19632
  }

] as const;

async function read_bundle(id: string) {

  const __scene_path    = resolve(process.cwd(), "src", "assets", "models", "avatars", `${id}.scene.json`);
  const __manifest_path = resolve(process.cwd(), "src", "assets", "models", "avatars", `${id}.manifest.json`);
  const __raw           = await readFile(__scene_path, "utf8");

  return {
    manifest: JSON.parse(await readFile(__manifest_path, "utf8")),
    raw: __raw,
    scene: JSON.parse(__raw)
  };

}

async function read_world_bundle(id: string) {

  const __scene_path    = resolve(process.cwd(), "src", "assets", "models", "violence_district", `${id}.scene.json`);
  const __manifest_path = resolve(process.cwd(), "src", "assets", "models", "violence_district", `${id}.manifest.json`);
  const __raw           = await readFile(__scene_path, "utf8");

  return {
    manifest: JSON.parse(await readFile(__manifest_path, "utf8")),
    raw: __raw,
    scene: JSON.parse(__raw)
  };

}

describe("static avatar preview bundles", () => {

  for (const __expected of __bundles) {
    it(`keeps ${__expected.id} self-contained and exact`, async () => {

      const { manifest: __manifest, raw: __raw, scene: __scene } = await read_bundle(__expected.id);
      const __avatar                                             = __scene.avatars[0];
      const __texture_keys                                       = new Set(__scene.textures.map((texture: { key: string }) => texture.key));
      const __mesh_names                                         = new Set(__avatar.meshes.map((mesh: { name: string }) => mesh.name));
      const __vertices                                           = __avatar.meshes.reduce(
        (sum: number, mesh: { vertex_count: number }) => sum + mesh.vertex_count,
        0
      );
      const __triangles                                          = __avatar.meshes.reduce(
        (sum: number, mesh: { index_count: number }) => sum + mesh.index_count / 3,
        0
      );

      expect(__scene.format).toBe(3);
      expect(__scene.source).toBe("static_captured_avatar_asset");
      expect(__scene.avatars).toHaveLength(1);
      expect(__avatar).toMatchObject({
        is_local: __expected.is_local,
        user_id: __expected.user_id,
        username: __expected.id
      });
      expect(__avatar.meshes).toHaveLength(__expected.meshes);
      expect(__avatar.effects).toHaveLength(__expected.effects);
      expect(__scene.textures).toHaveLength(__expected.textures);
      expect(__vertices).toBe(__expected.vertices);
      expect(__triangles).toBe(__expected.triangles);
      expect(__expected.required_parts.every((name) => __mesh_names.has(name))).toBe(true);
      expect(__avatar).not.toHaveProperty("animations");
      expect(__avatar).not.toHaveProperty("animation_tracks");
      expect(
        __manifest.surfaces.filter((surface: { source: string }) => surface.source === "roblox_rbx_storage_exact")
      ).toHaveLength(__expected.raw_surfaces);

      if (__expected.id === "7bb_bian1") {
        expect(__avatar.meshes.find((mesh: { name: string }) => mesh.name === "Head")?.visible).toBe(false);
        expect(__manifest.orientation).toEqual({
          body_front_degrees: 0,
          head_to_body_degrees: 0,
          mask_source_correction_degrees: 0
        });
      }
      if (__expected.id === "x28bian") {
        expect(__avatar.meshes.find((mesh: { name: string }) => mesh.name === "Face")).toMatchObject({
          texture: "x28bian_face_bake",
          transparent: true
        });
        expect(__manifest.catalog.face).toMatchObject({
          dynamic_head_asset_id: 12936972483,
          height: 168,
          source: "roblox_current_avatar_thumbnail_static_bake",
          width: 244
        });
        expect(__manifest.surfaces).toEqual(
          expect.arrayContaining([
            expect.objectContaining({ key: "x28bian_head_skin", source: "captured_head_color" }),
            expect.objectContaining({
              key: "x28bian_face_bake",
              source: "roblox_current_avatar_thumbnail_face_bake",
              transparent: true
            })
          ])
        );
      }

      for (const __mesh of __avatar.meshes) {
        for (const __key of [
          __mesh.texture,
          __mesh.normal_map,
          __mesh.roughness_map,
          __mesh.metalness_map,
          __mesh.emissive_map
        ]) {
          if (__key) expect(__texture_keys.has(__key)).toBe(true);
        }
      }
      for (const __effect of __avatar.effects) expect(__texture_keys.has(__effect.texture)).toBe(true);
      for (const __surface of __manifest.surfaces.filter(
        (surface: { source: string }) => surface.source === "roblox_rbx_storage_exact"
      )) {
        expect(__surface.cache_key).toMatch(/^[a-f0-9]{32}$/);
        expect(__surface.correlation).toBeGreaterThan(0.98);
        expect(__surface.mse).toBeLessThan(0.001);
      }

      expect(__manifest.identity).toMatchObject({ user_id: __expected.user_id, username: __expected.id });
      expect(__manifest.asset).toMatchObject({
        bytes: Buffer.byteLength(__raw),
        dynamic_animation_tracks: 0,
        frozen_effects: __expected.effects,
        mesh_count: __expected.meshes,
        resident_requested: __expected.resident,
        resident_unresolved: 0,
        texture_count: __expected.textures,
        triangles: __expected.triangles,
        vertices: __expected.vertices
      });
      expect(createHash("sha256").update(__raw).digest("hex")).toBe(__manifest.asset.sha256);

    });
  }

});

describe("static world preview bundles", () => {

  it("keeps the Generator scene self-contained and traceable to the live capture", async () => {

    const { manifest: __manifest, raw: __raw, scene: __scene } = await read_world_bundle("generator");
    const __world                                              = __scene.avatars[0];
    const __texture_keys                                       = new Set(__scene.textures.map((texture: { key: string }) => texture.key));
    const __vertices                                           = __world.meshes.reduce(
      (sum: number, mesh: { vertex_count: number }) => sum + mesh.vertex_count,
      0
    );
    const __triangles                                          = __world.meshes.reduce(
      (sum: number, mesh: { index_count: number }) => sum + mesh.index_count / 3,
      0
    );
    const __lamps                                              = __world.meshes.filter((mesh: { name: string }) => /^Lamp\d$/.test(mesh.name));

    expect(__scene).toMatchObject({
      format: 3,
      source: "static captured Violence District world model"
    });
    expect(__scene.avatars).toHaveLength(1);
    expect(__world).toMatchObject({ user_id: null, username: "generator" });
    expect(__world.meshes).toHaveLength(11);
    expect(__scene.textures).toHaveLength(12);
    expect(__vertices).toBe(15400);
    expect(__triangles).toBe(10676);
    expect(__lamps).toHaveLength(3);
    expect(
      __lamps.every(
        (mesh: { opacity: number; transparent: boolean }) => mesh.transparent && Math.abs(mesh.opacity - 0.8) < 0.000001
      )
    ).toBe(true);

    for (const __mesh of __world.meshes) {
      for (const __key of [
        __mesh.texture,
        __mesh.normal_map,
        __mesh.roughness_map,
        __mesh.metalness_map,
        __mesh.emissive_map
      ]) {
        if (__key) expect(__texture_keys.has(__key)).toBe(true);
      }
    }

    expect(__manifest.source).toMatchObject({
      game_id: 6739698191,
      place_id: 93978595733734,
      source_path: "Workspace/Map/newGenerators/Generator",
      user_id: 8131952550,
      username: "x28bian"
    });
    expect(
      __manifest.geometry.filter(
        (mesh: { proof: string }) => mesh.proof === "typed resident MeshContentProvider asset-id match"
      )
    ).toHaveLength(4);
    expect(
      __manifest.geometry.filter((mesh: { proof: string }) => mesh.proof === "A7OMIC asset-id-named Roblox mesh cache")
    ).toHaveLength(3);
    expect(
      __manifest.geometry.filter(
        (mesh: { proof: string }) =>
          mesh.proof === "same-batch Roblox rbx-storage mesh with exact live bounds; first LOD selected"
      )
    ).toHaveLength(2);
    expect(
      __manifest.geometry.filter(
        (mesh: { proof: string }) =>
          mesh.proof === "identical official thumbnail geometry and live dimensions reuse Lamp1 asset-id mesh"
      )
    ).toHaveLength(2);
    expect(
      __manifest.geometry.filter((mesh: { source_kind: string }) => mesh.source_kind === "roblox_rbx_storage")
    ).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          asset_id: "77818227707016",
          lod_offsets: [0, 884, 1238, 1356, 1408, 1436],
          triangle_count: 884
        }),
        expect.objectContaining({
          asset_id: "121634718080705",
          lod_offsets: [0, 1472, 2208, 2572, 2716, 2786],
          triangle_count: 1472
        })
      ])
    );

    for (const __texture of __scene.textures) {
      const __proof = __manifest.textures.find((texture: { asset_id: string }) => texture.asset_id === __texture.key);

      expect(__proof).toMatchObject({
        height: 1024,
        requested_size: 1024,
        source: "official Roblox CDN noFilter asset image",
        width: 1024
      });
      expect(createHash("sha256").update(Buffer.from(__texture.data, "base64")).digest("hex")).toBe(__proof.sha256);
    }

    expect(__manifest.asset).toMatchObject({
      bytes: Buffer.byteLength(__raw),
      mesh_count: 11,
      texture_count: 12,
      triangle_count: 10676,
      vertex_count: 15400
    });
    expect(createHash("sha256").update(__raw).digest("hex")).toBe(__manifest.asset.scene_sha256);

  });

  it("keeps the Pallet scene self-contained and tied to all ten asset-id mesh files", async () => {

    const { manifest: __manifest, raw: __raw, scene: __scene } = await read_world_bundle("pallet");
    const __world                                              = __scene.avatars[0];
    const __texture_keys                                       = new Set(__scene.textures.map((texture: { key: string }) => texture.key));
    const __vertices                                           = __world.meshes.reduce(
      (sum: number, mesh: { vertex_count: number }) => sum + mesh.vertex_count,
      0
    );
    const __triangles                                          = __world.meshes.reduce(
      (sum: number, mesh: { index_count: number }) => sum + mesh.index_count / 3,
      0
    );
    const __asset_ids                                          = new Set(__manifest.geometry.map((mesh: { asset_id: string }) => mesh.asset_id));

    expect(__scene).toMatchObject({
      format: 3,
      source: "static captured Violence District world model"
    });
    expect(__world).toMatchObject({ user_id: null, username: "pallet" });
    expect(__world.meshes).toHaveLength(10);
    expect(__scene.textures).toHaveLength(1);
    expect(__vertices).toBe(2885);
    expect(__triangles).toBe(1545);
    expect([...__asset_ids].sort()).toEqual([
      "112046715636980",
      "131684286437527",
      "132167593411960",
      "77349827499369",
      "85509884238065",
      "85624119485916",
      "90105597638161",
      "94118852194667",
      "94408751545944",
      "95720881548775"
    ]);
    expect(
      __manifest.geometry.every(
        (mesh: { proof: string; source_kind: string }) =>
          mesh.proof === "A7OMIC asset-id-named Roblox mesh cache" && mesh.source_kind === "a7omic_asset_id_cache"
      )
    ).toBe(true);
    expect(__manifest.source).toMatchObject({
      game_id: 6739698191,
      place_id: 93978595733734,
      source_path: "Workspace/Map/Palletwrong",
      user_id: 8131952550,
      username: "x28bian"
    });

    for (const __mesh of __world.meshes) expect(__texture_keys.has(__mesh.texture)).toBe(true);
    const __texture = __scene.textures[0];
    const __proof   = __manifest.textures[0];

    expect(__texture.key).toBe("140645875501530");
    expect(__proof).toMatchObject({
      asset_id: "140645875501530",
      cache_key: "2c9b144ff218b10a4548bea7e3ea4523",
      height: 1024,
      original_height: 1024,
      original_width: 1024,
      width: 1024
    });
    expect(__proof.correlation).toBeGreaterThan(0.998);
    expect(__proof.mse).toBeLessThan(0.0005);
    expect(createHash("sha256").update(Buffer.from(__texture.data, "base64")).digest("hex")).toBe(__proof.sha256);
    expect(__manifest.asset).toMatchObject({
      bytes: Buffer.byteLength(__raw),
      mesh_count: 10,
      texture_count: 1,
      triangle_count: 1545,
      vertex_count: 2885
    });
    expect(createHash("sha256").update(__raw).digest("hex")).toBe(__manifest.asset.scene_sha256);

  });

});
