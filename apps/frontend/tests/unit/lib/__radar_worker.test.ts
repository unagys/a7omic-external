import { afterEach, describe, expect, it, vi } from "vitest";
import type { map_job } from "../../../src/lib/__radar_worker";
import type { radar_geometry } from "../../../src/lib/__vd_radar";

afterEach(() => {

  vi.unstubAllGlobals();
  vi.resetModules();

});

describe("radar worker transport", () => {

  it("keeps observed walls readable after minimap downsampling without closing doorways", async () => {

    const post                                                                         = vi.fn();
    const strokes: { color: string; width: number; cap: string; points: number[][] }[] = [];
    const fills: string[]                                                              = [];
    let points: number[][]                                                             = [];
    const context = {

      fillStyle: "",
      strokeStyle: "",
      lineWidth: 1,
      lineCap: "butt",
      fillRect: vi.fn(),
      beginPath: () => {

        points = [];

      },
      moveTo: (x: number, y: number) => {

        points.push([x, y]);

      },
      lineTo: (x: number, y: number) => {

        points.push([x, y]);

      },
      closePath: vi.fn(),
      fill: () => {

        fills.push(context.fillStyle);

      },
      stroke: () => {

        strokes.push({
          color: context.strokeStyle,
          width: context.lineWidth,
          cap: context.lineCap,
          points: [...points]
        });

      },
      save: vi.fn(),
      restore: vi.fn(),
      clip: vi.fn(),
      setLineDash: vi.fn()

    };
    vi.stubGlobal("postMessage", post);
    vi.stubGlobal("onmessage", null);
    vi.stubGlobal(
      "OffscreenCanvas",
      class {
        getContext() {

          return context;

        }
        transferToImageBitmap() {

          return { close: vi.fn() };

        }
      }
    );

    await import("../../../src/lib/__radar_worker");
    const host = globalThis as unknown as { onmessage: (event: { data: map_job }) => void };
    const geometry: radar_geometry = {

      epoch: 3,
      revision: 8,
      sampled_at_ms: 1000,
      map_key: "map",
      cache_key: "slice",
      cached: false,
      floor_y: 0,
      levels: [0],
      bounds: [-240, -240, 240, 240],
      walls: [
        [-20, 0, -4, 0],
        [4, 0, 20, 0]
      ],
      surfaces: [
        [-20, -20, 20, -20, 20, 20],
        [-20, -20, 20, 20, -20, 20]
      ],
      raised_surfaces: [
        [-12, -12, -8, -12, -8, -8, 1.5],
        [-12, -12, -8, -8, -12, -8, 1.5]
      ],
      roof_vertices: [
        [-12, 12, -12],
        [-8, 12, -12],
        [-8, 12, -8]
      ],
      roof_indices: [0, 1, 2],
      partial: true,
      truncated: false

    };
    const encoded = new TextEncoder().encode(JSON.stringify(geometry));
    host.onmessage({ data: { buffer: encoded.buffer, epoch: 3, revision: 8, resolution: 840, scale: 280 / 320 } });
    const wall = strokes.find((stroke) => stroke.color === "#707070");
    expect(wall, "walls need a distinct light cut edge, not a dim floor-colored hairline").toBeDefined();
    // a 480-stud bitmap occupies 420 css pixels at the default 280px / 160-stud view.
    expect((wall!.width * 420) / 840).toBeGreaterThanOrEqual(2);
    expect(wall!.cap).toBe("butt");
    const expected = [385, 420, 413, 420, 427, 420, 455, 420];
    expect(wall!.points.flat()).toHaveLength(expected.length);
    wall!.points.flat().forEach((value, index) => expect(value).toBeCloseTo(expected[index]!, 6));
    expect(fills).toContain("#252525");
    expect(fills, "raised tops must not disappear into the floor fill").toContain("#484848");
    expect(post.mock.calls.at(-1)?.[0].geometry.raised_count).toBe(2);
    expect(post.mock.calls.at(-1)?.[0].geometry).not.toHaveProperty("raised_surfaces");
    expect(post.mock.calls.at(-1)?.[0].geometry.roof_count).toBe(1);
    expect(post.mock.calls.at(-1)?.[0].geometry).not.toHaveProperty("roof_vertices");
    expect(post.mock.calls.at(-1)?.[0].geometry).not.toHaveProperty("roof_indices");
    expect(post.mock.calls.at(-1)?.[0]).not.toHaveProperty("explore");

  });

  it("decodes transferred map bytes, returns only bitmap metadata and rejects another generation", async () => {

    const post   = vi.fn();
    const bitmap = { close: vi.fn() };
    const context = {

      fillRect: vi.fn(),
      beginPath: vi.fn(),
      moveTo: vi.fn(),
      lineTo: vi.fn(),
      closePath: vi.fn(),
      fill: vi.fn(),
      stroke: vi.fn()

    };
    vi.stubGlobal("postMessage", post);
    vi.stubGlobal("onmessage", null);
    vi.stubGlobal(
      "OffscreenCanvas",
      class {
        getContext() {

          return context;

        }
        transferToImageBitmap() {

          return bitmap;

        }
      }
    );
    await import("../../../src/lib/__radar_worker");
    const host = globalThis as unknown as { onmessage: (event: { data: map_job }) => void };
    const geometry: radar_geometry = {

      epoch: 3,
      revision: 8,
      sampled_at_ms: 1000,
      map_key: "map",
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
    const encoded = new TextEncoder().encode(JSON.stringify(geometry));
    host.onmessage({ data: { buffer: encoded.buffer, epoch: 3, revision: 7, resolution: 512 } });
    expect(context.moveTo).toHaveBeenCalledWith(0, 0);
    expect(context.lineTo).toHaveBeenCalledWith(512, 512);
    expect(post).toHaveBeenLastCalledWith(
      {
        geometry: {
          epoch: 3,
          revision: 8,
          sampled_at_ms: 1000,
          map_key: "map",
          cache_key: "slice",
          cached: false,
          floor_y: 12,
          levels: [12],
          bounds: [-20, -40, 20, 40],
          partial: true,
          truncated: false,
          wall_count: 1,
          surface_count: 1,
          raised_count: 0,
          mesh_count: 0,
          roof_count: 0,
          ghost_count: 0
        },
        epoch: 3,
        resolution: 512,
        bitmap
      },
      [bitmap]
    );
    post.mockClear();
    context.fillRect.mockClear();
    host.onmessage({ data: { epoch: 4, revision: 8, resolution: 512 } });
    expect(context.fillRect).not.toHaveBeenCalled();
    expect(post).toHaveBeenCalledWith({ epoch: 4, revision: 8, resolution: 512 });
    host.onmessage({ data: { epoch: 3, revision: 9, resolution: 512 } });
    expect(post).toHaveBeenLastCalledWith({ epoch: 3, revision: 9, resolution: 512 });
    expect(context.fillRect).not.toHaveBeenCalled();
    host.onmessage({ data: { epoch: 3, revision: 8, resolution: 1024 } });
    expect(context.fillRect).toHaveBeenCalledWith(0, 0, 1024, 1024);
    expect(post.mock.calls.at(-1)?.[0].geometry.revision).toBe(8);

  });

  it("reports frame timing separately from request latency without changing the recorded generation", async () => {

    const post = vi.fn();
    vi.stubGlobal("postMessage", post);
    vi.stubGlobal("onmessage", null);
    await import("../../../src/lib/__radar_metrics_worker");
    const host = globalThis as unknown as { onmessage: (event: { data: unknown }) => void };
    host.onmessage({
      data: {
        epoch: 8,
        observed_for_ms: 10_000,
        refresh_hz: 480,
        intervals: [2083, 2100, 2070, 4000],
        renders: [90, 100, 110],
        requests: [6000, 9000],
        maintenance: [500, 1500],
        ages: [],
        stale_frames: 2,
        dropped_frames: 1
      }
    });
    expect(post).toHaveBeenCalledWith({
      epoch: 8,
      metrics: {
        observed_for_ms: 10_000,
        refresh_hz: 480,
        raf_fps: 0.4,
        interval_p50_us: 2100,
        interval_p95_us: 4000,
        render_p95_us: 110,
        request_p95_us: 9000,
        present_fps: 0.4,
        present_p50_us: 2100,
        present_p95_us: 4000,
        control_p95_us: 9000,
        maintenance_p95_us: 1500,
        snapshot_age_p95_ms: 0,
        stale_frames: 2,
        dropped_frames: 1
      }
    });

  });

});
