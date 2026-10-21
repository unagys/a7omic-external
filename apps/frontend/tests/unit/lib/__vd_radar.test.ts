import { describe, expect, it } from "vitest";

import {
  __radar_defaults,
  __radar_height_scale,
  adjacent_floor,
  floor_relation,
  frame_fresh,
  map_angle,
  map_fresh,
  map_point,
  predict_direction,
  predict_point,
  radar_point_at,
  actor_visible,
  objective_visible,
  assign_layer,
  parse_radar_geometry,
  parse_radar_packet,
  type radar_actor,
  type radar_objective,
  type radar_frame,
  type radar_geometry
} from "../../../src/lib/__vd_radar";

describe("radar world contract", () => {

  it("shares player heading in 2D and projects actual elevation in the fixed 3D view", () => {

    const local    = { position: [0, 3, 0], forward: [1, 0] } as radar_actor;
    const settings = { ...__radar_defaults, range: 100, orientation: "player" as const };

    const chase = radar_point_at([20, 3, 0], local, 200, 300, settings);
    expect(chase[0]).toBeCloseTo(100);
    expect(chase[1]).toBeCloseTo(130);
    const floor = radar_point_at([0, 3, 20], local, 200, 300, { ...settings, view: "explore" });
    const above = radar_point_at([0, 80, 20], local, 200, 300, { ...settings, view: "explore" });
    expect(floor[0]).toBeCloseTo(100 - 20 / Math.SQRT2);
    expect(floor[1]).toBeCloseTo(150 + 20 / Math.sqrt(6));
    expect(above[0]).toBeCloseTo(floor[0]);
    expect(floor[1] - above[1]).toBeCloseTo(77 * Math.sqrt(2 / 3) * __radar_height_scale);

  });

  it("rotates Chase from the live camera independently of the character heading", () => {

    const local = { position: [0, 3, 0], forward: [1, 0] } as radar_actor;
    expect(map_angle({ ...__radar_defaults, view: "chase", orientation: "camera" }, local, [0, -1])).toBeCloseTo(0);
    expect(map_angle({ ...__radar_defaults, view: "chase", orientation: "camera" }, local, [1, 0])).toBeCloseTo(
      -Math.PI / 2
    );
    expect(map_angle({ ...__radar_defaults, view: "chase", orientation: "player" }, local, [0, -1])).toBeCloseTo(
      -Math.PI / 2
    );

  });

  it("presents sampled motion on each display frame without predicting past the next source frame", () => {

    expect(predict_point([0, 0, 0], [1, 0, 0], 1_000, 1_010, 1_015)).toEqual([1.5, 0, 0]);
    expect(predict_point([0, 0, 0], [1, 0, 0], 1_000, 1_010, 1_050)).toEqual([2, 0, 0]);
    expect(predict_point([0, 0, 0], [1, 0, 0], 1_000, 1_100, 1_150)).toEqual([1.32, 0, 0]);
    expect(predict_point([0, 0, 0], [10, 0, 0], 1_000, 1_010, 1_015)).toEqual([10, 0, 0]);
    expect(predict_point([0, 0, 0], [1, 0, 0], 1_010, 1_010, 1_015)).toEqual([1, 0, 0]);
    expect(predict_point([0, 0, 0], [1, 0, 0], 1_000, 1_010, 1_005)).toEqual([1, 0, 0]);
    const direction = predict_direction([1, 0], [Math.SQRT1_2, Math.SQRT1_2], 1_000, 1_010, 1_015);
    expect(direction?.[1]).toBeGreaterThan(Math.SQRT1_2);
    expect(Math.hypot(...direction!)).toBeCloseTo(1);

  });

  it("keeps selected accounts across respawns and layer switches", () => {

    const settings = { ...__radar_defaults, player_filter: "selected" as const, selected_players: ["42"] };
    const actor    = { id: "new-character", user_id: "42", role: "survivor" } as radar_actor;
    expect(actor_visible(actor, settings)).toBe(true);
    expect(actor_visible({ ...actor, id: "respawned" }, settings)).toBe(true);
    expect(actor_visible({ ...actor, user_id: "43" }, settings)).toBe(false);
    expect(actor_visible(actor, { ...settings, players: false })).toBe(false);
    expect(settings.selected_players).toEqual(["42"]);
    expect(assign_layer(settings.quick_layers, 0, "pallets")).toEqual(["pallets", "generators", "players"]);

  });

  it("filters known object state without treating unknown state as completed or dropped", () => {

    const generator = { kind: "generator", progress: null } as radar_objective;
    const pallet    = { kind: "pallet", dropped: null } as radar_objective;
    const settings  = { ...__radar_defaults, incomplete_only: true, standing_only: true };
    expect(objective_visible(generator, settings)).toBe(true);
    expect(objective_visible({ ...generator, progress: 1 }, settings)).toBe(false);
    expect(objective_visible(pallet, settings)).toBe(true);
    expect(objective_visible({ ...pallet, dropped: true }, settings)).toBe(false);
    expect(objective_visible(pallet, { ...settings, pallets: false })).toBe(false);
    expect(objective_visible(generator, { ...settings, pallets: false })).toBe(true);

  });

  it("withholds malformed optional metrics without rejecting valid map frames", () => {

    const packet = {

      settings: __radar_defaults,
      frame: {
        sequence: 1,
        epoch: 1,
        sampled_at_ms: 0,
        map_key: "",
        camera_forward: null,
        geometry_revision: 0,
        geometry_cache_key: "",
        geometry_age_ms: null,
        geometry_cached: false,
        floor_y: null,
        levels: [],
        local: null,
        actors: [],
        objectives: [],
        specials: [],
        note: "Waiting for player data",
        dropped_requests: 0
      },
      window: { visible: true, error: null, capture: { requested: true, applied: true, affinity: 17, error: null } },
      refresh_hz: 480,
      metrics: { observed_for_ms: 65_000 }

    };
    expect(parse_radar_packet(packet)?.metrics).toBeNull();
    expect(parse_radar_packet(packet)?.frame.epoch).toBe(1);
    expect(parse_radar_packet({ ...packet, frame: { ...packet.frame, epoch: -1 } })).toBeNull();

  });

  it("keeps a confirmed map and swaps revisions without blanking the current floor", () => {

    const frame = {

      epoch: 4,
      sampled_at_ms: 1000,
      map_key: "map",
      local: { id: "current" },
      floor_y: 12,
      geometry_revision: 8,
      geometry_age_ms: 20

    } as radar_frame;
    const geometry = {

      epoch: 4,
      revision: 8,
      map_key: "map",
      cache_key: "slice",
      cached: false,
      floor_y: 12,
      sampled_at_ms: 900

    } as radar_geometry;
    expect(map_fresh(frame, geometry, 1050)).toBe(true);
    expect(map_fresh(frame, { ...geometry, sampled_at_ms: 100 }, 1050)).toBe(true);
    expect(map_fresh(frame, { ...geometry, epoch: 3 }, 1050)).toBe(false);
    expect(map_fresh(frame, { ...geometry, floor_y: 28 }, 1050)).toBe(false);
    expect(map_fresh({ ...frame, geometry_revision: 0 }, geometry, 1050)).toBe(false);
    expect(map_fresh(frame, { ...geometry, revision: 7 }, 1050)).toBe(true);
    expect(map_fresh(frame, { ...geometry, revision: 9 }, 1050)).toBe(false);
    expect(map_fresh({ ...frame, geometry_age_ms: 700 }, geometry, 1050)).toBe(true);
    expect(map_fresh({ ...frame, geometry_age_ms: 1951 }, geometry, 1050)).toBe(false);
    const later = { ...frame, sampled_at_ms: 4000 };
    expect(map_fresh(later, geometry, 4050)).toBe(true);
    expect(map_fresh(later, { ...geometry, revision: 7 }, 4050)).toBe(false);
    expect(map_fresh(later, { ...geometry, sampled_at_ms: 100, cached: true }, 4050)).toBe(true);
    expect(map_fresh(later, { ...geometry, map_key: "other", cached: true }, 4050)).toBe(false);

  });

  it("rejects malformed and nonfinite map payloads", () => {

    const geometry = {

      epoch: 4,
      revision: 8,
      sampled_at_ms: 1000,
      map_key: "0000000000000001-0000000000000002",
      cache_key: "slice",
      cached: false,
      floor_y: 12,
      levels: [12],
      bounds: [-20, -40, 20, 40],
      walls: [[-20, -40, 20, 40]],
      surfaces: [[-20, -40, 20, -40, 20, 40]],
      partial: true,
      truncated: false

    };
    expect(parse_radar_geometry(geometry)).toEqual(geometry);
    const mesh_vertices = [

      [0, 12, 0],
      [8, 12, 0],
      [8, 28, 0]

    ];
    expect(
      parse_radar_geometry({ ...geometry, mesh_vertices, mesh_indices: [0, 1, 2], mesh_top_y: null })?.mesh_vertices
    ).toEqual(mesh_vertices);
    for (const mesh_indices of [
      [0, 1, 3],
      [0, 1, -1],
      [0, 1, 1.5],
      [0, 1],
      [0, 1, Infinity]
    ]) {
      expect(parse_radar_geometry({ ...geometry, mesh_vertices, mesh_indices })).toBeNull();
    }
    expect(parse_radar_geometry({ ...geometry, mesh_vertices })).toBeNull();
    expect(parse_radar_geometry({ ...geometry, mesh_indices: [0, 1, 2] })).toBeNull();
    expect(parse_radar_geometry({ ...geometry, mesh_vertices: [[0, NaN, 0]], mesh_indices: [0, 0, 0] })).toBeNull();
    const roof_vertices = [

      [0, 28, 0],
      [8, 28, 0],
      [8, 28, 8]

    ];
    expect(
      parse_radar_geometry({
        ...geometry,
        mesh_vertices,
        mesh_indices: [0, 1, 2],
        roof_vertices,
        roof_indices: [0, 1, 2]
      })?.roof_vertices
    ).toEqual(roof_vertices);
    expect(parse_radar_geometry({ ...geometry, roof_vertices })).toBeNull();
    expect(parse_radar_geometry({ ...geometry, roof_vertices, roof_indices: [0, 1, 3] })).toBeNull();
    expect(
      parse_radar_geometry({ ...geometry, roof_vertices: [[0, Infinity, 0]], roof_indices: [0, 0, 0] })
    ).toBeNull();
    expect(
      parse_radar_geometry({
        ...geometry,
        mesh_vertices: Array(150_000).fill(mesh_vertices[0]),
        mesh_indices: [],
        roof_vertices,
        roof_indices: [0, 1, 2]
      })
    ).toBeNull();
    expect(
      parse_radar_geometry({
        ...geometry,
        mesh_vertices,
        mesh_indices: Array(300_000).fill(0),
        roof_vertices,
        roof_indices: [0, 1, 2]
      })
    ).toBeNull();
    expect(parse_radar_geometry({ ...geometry, floor_y: Number.NaN })).toBeNull();
    expect(parse_radar_geometry({ ...geometry, bounds: [0, 0, 0, 10] })).toBeNull();
    expect(parse_radar_geometry({ ...geometry, walls: [[0, 0, Number.POSITIVE_INFINITY, 1]] })).toBeNull();
    const raised_surfaces = [[0, 0, 2, 0, 2, 2, 1.5]];
    expect(parse_radar_geometry({ ...geometry, raised_surfaces })?.raised_surfaces).toEqual(raised_surfaces);
    expect(parse_radar_geometry({ ...geometry, raised_surfaces: [[0, 0, 2, 0, 2, 2, Number.NaN]] })).toBeNull();
    expect(parse_radar_geometry({ ...geometry, raised_surfaces: [[0, 0, 2, 0, 2, 2, -1]] })).toBeNull();
    expect(parse_radar_geometry({ ...geometry, raised_surfaces: [[0, 0, 2, 0, 2, 2, 6]] })).toBeNull();
    expect(
      parse_radar_geometry({ ...geometry, raised_surfaces: Array.from({ length: 30_000 }, () => raised_surfaces[0]) })
    ).toBeNull();
    const ghost = { floor_y: 28, walls: [[-10, -10, 10, -10]], truncated: false };
    expect(parse_radar_geometry({ ...geometry, ghost_levels: [ghost] })?.ghost_levels).toEqual([ghost]);
    expect(parse_radar_geometry({ ...geometry, ghost_levels: [{ ...ghost, floor_y: Number.NaN }] })).toBeNull();
    expect(
      parse_radar_geometry({ ...geometry, ghost_levels: [{ ...ghost, walls: [[0, 0, Infinity, 0]] }] })
    ).toBeNull();
    expect(parse_radar_geometry({ ...geometry, ghost_levels: [ghost, ghost, ghost] })).toBeNull();

  });

  it("keeps world X/Z aligned at negative coordinates and across panel aspect ratios", () => {

    const local: [number, number, number] = [-743, 133, -7882];
    expect(map_point(local, local, 400, 300, 100)).toEqual([200, 150]);
    expect(map_point([-733, 149, -7882], local, 400, 300, 100)).toEqual([220, 150]);
    expect(map_point([-743, 133, -7892], local, 400, 300, 100)).toEqual([200, 130]);
    expect(map_point([-733, 133, -7882], local, 300, 400, 100)).toEqual([170, 200]);
    expect(map_point([-733, 133, -7882], local, 400, 300, 50)).toEqual([240, 150]);

  });

  it("keeps upper and lower actors distinct and selects the next observed level", () => {

    expect(floor_relation(-147, -150)).toBe("same");
    expect(floor_relation(-131, -150)).toBe("above");
    expect(floor_relation(-163, -150)).toBe("below");
    expect(adjacent_floor([16, 0, 32, Number.NaN], 0, 1)).toBe(16);
    expect(adjacent_floor([16, 0, 32], 16, -1)).toBe(0);
    expect(adjacent_floor([0, 16], 16, 1)).toBeNull();
    expect(adjacent_floor([], 0, 1)).toBeNull();

  });

  it("drops stale or cleared player generations instead of leaving old actors on the map", () => {

    const frame = { epoch: 4, sampled_at_ms: 1000, local: { id: "current" } } as radar_frame;
    expect(frame_fresh(frame, 1050)).toBe(true);
    expect(frame_fresh(frame, 1250)).toBe(true);
    expect(frame_fresh(frame, 1750)).toBe(true);
    expect(frame_fresh(frame, 1751)).toBe(false);
    expect(frame_fresh(frame, 999)).toBe(false);
    expect(frame_fresh({ ...frame, epoch: 0 }, 1050)).toBe(false);
    expect(frame_fresh({ ...frame, local: null }, 1050)).toBe(false);

  });

});
