import { describe, expect, it } from "vitest";
import { Vector3 } from "three";
import { build_mesh, mesh_camera } from "../../../src/lib/__radar_mesh";
import {
  __radar_height_scale,
  isometric_point,
  type radar_geometry,
  type radar_point
} from "../../../src/lib/__vd_radar";

describe("observed mesh projection", () => {

  it("keeps elevated roof vertices inside the shared camera without hiding the floor", () => {

    const source = {

      bounds: [-10, -10, 10, 10],
      floor_y: 130,
      mesh_vertices: [
        [-10, 130, -10],
        [10, 130, -10],
        [10, 130, 10]
      ],
      mesh_indices: [0, 1, 2],
      roof_vertices: [
        [-10, 170, -10],
        [10, 170, -10],
        [10, 170, 10]
      ],
      roof_indices: [0, 1, 2],
      ghost_levels: [
        { floor_y: 114, walls: [[-10, -10, 10, -10]], truncated: false },
        { floor_y: 146, walls: [[-10, 10, 10, 10]], truncated: false }
      ]

    } as radar_geometry;
    const view = build_mesh(source);
    for (const layer of view.layers) {
      const points = layer.geometry.getAttribute("position");
      for (let index = 0; index < points.count; index++) {
        const point     = new Vector3().fromBufferAttribute(points, index);
        const actual    = new Vector3(
          point.x + view.origin[0],
          point.y / __radar_height_scale + view.origin[1],
          point.z + view.origin[2]
        );
        const expected  = isometric_point([actual.x, actual.y, actual.z]);
        const projected = point.project(view.camera);
        expect(Math.abs(projected.x)).toBeLessThanOrEqual(1);
        expect(Math.abs(projected.y)).toBeLessThanOrEqual(1);
        expect(view.bounds[0] + ((projected.x + 1) / 2) * (view.bounds[2] - view.bounds[0])).toBeCloseTo(
          expected[0],
          7
        );
        expect(view.bounds[1] + ((1 - projected.y) / 2) * (view.bounds[3] - view.bounds[1])).toBeCloseTo(
          expected[1],
          7
        );
      }
    }
    expect(view.layers[0]!.material.color.getHexString()).toBe("23394a");
    expect(view.layers[0]!.material.opacity).toBe(1);
    expect(view.layers[1]!.geometry.getAttribute("position").getY(0)).toBe(40 * __radar_height_scale);
    expect(view.layers[1]!.material.depthWrite).toBe(false);
    expect(view.layers[1]!.material.opacity).toBeLessThan(0.1);
    expect(view.layers[1]!.outline.opacity).toBeLessThan(0.5);
    expect(view.ghosts).toHaveLength(2);
    expect(view.ghosts[0]!.floor_y).toBe(82);
    expect(view.ghosts[1]!.floor_y).toBe(178);
    expect(view.ghosts[0]!.outline.opacity).toBeLessThan(0.5);
    for (const layer of view.layers) {
      layer.geometry.dispose();
      layer.edges.dispose();
      layer.material.dispose();
      layer.halo.dispose();
      layer.outline.dispose();
    }
    for (const ghost of view.ghosts) {
      ghost.edges.dispose();
      ghost.halo.dispose();
      ghost.outline.dispose();
    }

  });

  it("aligns the real orthographic camera with markers for walls, slopes and translated floors", () => {

    const bounds: [number, number, number, number] = [-80, -120, 160, 120];
    const camera                                   = mesh_camera(bounds, 600);
    const points: radar_point[] = [

      [0, 0, 0],
      [30, 0, 10],
      [30, 16, 10],
      [-60, -8, 30],
      [4, 3, 8]

    ];
    for (const point of points) {
      const projected = new Vector3(point[0], point[1] * __radar_height_scale, point[2]).project(camera);
      const pixel_x   = bounds[0] + ((projected.x + 1) / 2) * (bounds[2] - bounds[0]);
      const pixel_y   = bounds[1] + ((1 - projected.y) / 2) * (bounds[3] - bounds[1]);
      const expected  = isometric_point(point);
      expect(pixel_x).toBeCloseTo(expected[0], 8);
      expect(pixel_y).toBeCloseTo(expected[1], 8);
      expect(projected.z).toBeGreaterThan(-1);
      expect(projected.z).toBeLessThan(1);
      const offset: radar_point = [-50000, 130, -70000];
      const absolute            = isometric_point([point[0] + offset[0], point[1] + offset[1], point[2] + offset[2]]);
      const origin              = isometric_point(offset);
      expect(absolute[0] - origin[0]).toBeCloseTo(pixel_x, 8);
      expect(absolute[1] - origin[1]).toBeCloseTo(pixel_y, 8);
    }

  });

});
