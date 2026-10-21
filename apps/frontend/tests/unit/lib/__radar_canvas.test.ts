import { afterEach, describe, expect, it, vi } from "vitest";
import { draw_radar, type radar_bitmap } from "../../../src/lib/__radar_canvas";
import { __radar_defaults, isometric_point, type radar_actor, type radar_packet } from "../../../src/lib/__vd_radar";

afterEach(() => {

  vi.unstubAllGlobals();

});

function canvas_fixture() {

  const gradient = { addColorStop: vi.fn() };
  const methods = [

    "setTransform",
    "clearRect",
    "fill",
    "stroke",
    "save",
    "restore",
    "clip",
    "fillRect",
    "drawImage",
    "beginPath",
    "moveTo",
    "lineTo",
    "closePath",
    "arc",
    "translate",
    "scale",
    "rotate",
    "roundRect",
    "rect",
    "bezierCurveTo",
    "strokeText",
    "fillText"

  ];
  const context: Record<string, any> = Object.fromEntries(methods.map((method) => [method, vi.fn()]));
  context.createLinearGradient = () => gradient;
  context.createRadialGradient = () => gradient;
  context.measureText = (text: string) => ({ width: text.length * 5 });
  vi.stubGlobal(
    "Path2D",
    class {
      arc() {}
      moveTo() {}
      lineTo() {}
      quadraticCurveTo() {}
      closePath() {}
    }
  );
  const canvas = {

    width: 280,
    height: 280,
    clientWidth: 280,
    clientHeight: 280,
    getContext: () => context

  } as unknown as HTMLCanvasElement;
  return { canvas, context };

}

function packet_with_killer(position: [number, number, number]): radar_packet {

  const local: radar_actor = {

    id: "local",
    source: "abc",
    generation: 1,
    sampled_at_ms: 1000,
    name: "Local",
    role: "survivor",
    life: "alive",
    position: [0, 3, 0],
    forward: [0, -1],
    item: null,
    bones: [],
    head: null

  };

  return {
    settings: { ...__radar_defaults, enabled: true, names: false },
    window: { visible: true, error: null, capture: { requested: false, applied: false, affinity: 0, error: null } },
    frame: {
      sequence: 1,
      epoch: 1,
      sampled_at_ms: 1000,
      map_key: "map",
      camera_forward: [0, -1],
      geometry_revision: 0,
      geometry_cache_key: "",
      geometry_age_ms: null,
      geometry_cached: false,
      floor_y: null,
      levels: [],
      local,
      actors: [{ ...local, id: "killer", role: "killer", position }],
      objectives: [],
      specials: [],
      note: "No observed floor",
      dropped_requests: 0
    },
    refresh_hz: 480,
    metrics: null
  };

}

describe("minimap threat visibility", () => {

  it("aligns cached 3D pixels to world elevation and never substitutes the flat map", () => {

    const { canvas, context } = canvas_fixture();
    const packet              = packet_with_killer([20, 12, 0]);
    packet.settings.view = "explore";
    Object.assign(packet.frame, { geometry_revision: 2, geometry_age_ms: 0, floor_y: 0 });
    const bitmap: radar_bitmap = {

      image: {} as ImageBitmap,
      explore: {} as ImageBitmap,
      explore_bounds: [-100, -100, 100, 100],
      epoch: 1,
      resolution: 512,
      geometry: {
        epoch: 1,
        revision: 2,
        sampled_at_ms: 1000,
        map_key: "map",
        cache_key: "slice",
        cached: false,
        floor_y: 0,
        levels: [0],
        bounds: [-160, -160, 160, 160],
        partial: true,
        truncated: false
      }

    };
    draw_radar(canvas, packet, bitmap, 1000);
    const [x, y] = isometric_point(packet.frame.local!.position);
    const scale  = 280 / 320;
    expect(context.drawImage).toHaveBeenCalledWith(
      bitmap.explore,
      (-100 - x) * scale,
      (-100 - y) * scale,
      200 * scale,
      200 * scale
    );
    expect(context.scale).not.toHaveBeenCalled();
    context.drawImage.mockClear();
    draw_radar(canvas, packet, { ...bitmap, explore: undefined }, 1000);
    expect(context.drawImage).not.toHaveBeenCalled();
    draw_radar(canvas, packet, { ...bitmap, epoch: 2 }, 1000);
    expect(context.drawImage).toHaveBeenCalledWith(
      bitmap.explore,
      (-100 - x) * scale,
      (-100 - y) * scale,
      200 * scale,
      200 * scale
    );

  });

  it("moves the 3D map on every display frame from consecutive live samples", () => {

    const { canvas, context } = canvas_fixture();
    const previous            = packet_with_killer([20, 12, 0]);
    const packet              = packet_with_killer([20, 12, 0]);
    previous.settings.view = "explore";
    packet.settings.view = "explore";
    previous.frame.local!.position = [0, 3, 0];
    packet.frame.local!.position = [1, 3, 0];
    packet.frame.sampled_at_ms = 1_010;
    packet.frame.local!.sampled_at_ms = 1_010;
    Object.assign(packet.frame, { geometry_revision: 2, geometry_age_ms: 0, floor_y: 0 });
    const bitmap: radar_bitmap = {

      image: {} as ImageBitmap,
      explore: {} as ImageBitmap,
      explore_bounds: [-100, -100, 100, 100],
      epoch: 1,
      resolution: 512,
      geometry: {
        epoch: 1,
        revision: 2,
        sampled_at_ms: 1_010,
        map_key: "map",
        cache_key: "slice",
        cached: false,
        floor_y: 0,
        levels: [0],
        bounds: [-160, -160, 160, 160],
        partial: true,
        truncated: false
      }

    };
    draw_radar(canvas, packet, bitmap, 1_015, undefined, previous);
    const [x, y] = isometric_point([1.5, 3, 0]);
    const scale  = 280 / 320;
    expect(context.drawImage).toHaveBeenCalledWith(
      bitmap.explore,
      (-100 - x) * scale,
      (-100 - y) * scale,
      200 * scale,
      200 * scale
    );

  });

  it("keeps a current killer visible beyond the circle even without floor geometry or names", () => {

    const { canvas, context } = canvas_fixture();
    draw_radar(canvas, packet_with_killer([300, 3, 0]), null, 1000);
    const label = context.fillText.mock.calls.find((call: unknown[]) => call[0] === "KILLER · 300 st");
    expect(label, "off-map killers must become edge bearings, not silently disappear").toBeDefined();
    expect(label[1]).toBeGreaterThan(20);
    expect(label[1]).toBeLessThan(260);
    const ring = context.arc.mock.calls.find((call: number[]) => call[2] === 10);
    expect(Math.abs(label[1] - ring[0])).toBeGreaterThanOrEqual((String(label[0]).length * 5 + 10) / 2 + 10);
    expect(context.drawImage).not.toHaveBeenCalled();

  });

  it("gives the killer priority over overlapping teammate labels while keeping fresh objectives without terrain", () => {

    const { canvas, context } = canvas_fixture();
    const packet              = packet_with_killer([20, 3, 0]);
    packet.settings.names = true;
    packet.frame.actors.push({ ...packet.frame.actors[0]!, id: "teammate", role: "survivor", name: "Teammate" });
    packet.frame.objectives.push({
      id: "generator",
      source: "abc",
      generation: 1,
      sampled_at_ms: 1000,
      number: 1,
      kind: "generator",
      position: [20, 3, 0],
      progress: 0.5,
      repairing: null,
      kicks: null,
      paused: null,
      trend: null,
      dropped: null
    });
    draw_radar(canvas, packet, null, 1000);
    expect(context.fillText.mock.calls.at(-1)?.[0]).toBe("KILLER · 20 st");
    expect(context.fillText.mock.calls.some((call: unknown[]) => String(call[0]).startsWith("Gen "))).toBe(true);

  });

  it("draws a known nearby killer independently of floor availability", () => {

    const { canvas, context } = canvas_fixture();
    draw_radar(canvas, packet_with_killer([20, 3, 0]), null, 1000);
    expect(context.fillText).toHaveBeenCalledWith("KILLER · 20 st", expect.any(Number), expect.any(Number));

  });

  it("uses cached player headshots with the central killer icon", () => {

    const { canvas, context } = canvas_fixture();
    const packet              = packet_with_killer([20, 3, 0]);
    packet.frame.actors[0]!.user_id = "42";
    const avatar = {} as ImageBitmap;
    const sword  = {} as ImageBitmap;
    draw_radar(canvas, packet, null, 1000, { icons: { killer: sword }, avatars: new Map([["42", avatar]]) });
    expect(context.drawImage.mock.calls.some((call: unknown[]) => call[0] === avatar)).toBe(true);
    expect(context.drawImage.mock.calls.some((call: unknown[]) => call[0] === sword)).toBe(true);

  });

  it("does not substitute stale or unknown-role players for a missing killer", () => {

    const { canvas, context } = canvas_fixture();
    const packet              = packet_with_killer([20, 3, 0]);
    packet.frame.actors[0]!.sampled_at_ms = 499;
    draw_radar(canvas, packet, null, 1000);
    expect(context.fillText).not.toHaveBeenCalled();
    packet.frame.actors[0]!.sampled_at_ms = 1000;
    packet.frame.actors[0]!.role = "unknown";
    draw_radar(canvas, packet, null, 1000);
    expect(context.fillText).not.toHaveBeenCalled();

  });

});
