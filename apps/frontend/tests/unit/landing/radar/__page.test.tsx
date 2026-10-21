import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { __radar_defaults, type radar_actor, type radar_packet } from "../../../../src/lib/__vd_radar";
import { __universal_radar_page as __UniversalRadarPage } from "../../../../src/landing/radar/__page";

const __mock = vi.hoisted(() => ({ invoke: vi.fn(), buffer: vi.fn(), draw: vi.fn(), drag: vi.fn() }));
vi.mock("../../../../src/lib/bridge/__bridge", () => ({
  invoke_backend: __mock.invoke,
  invoke_backend_buffer: __mock.buffer
}));
vi.mock("../../../../src/lib/__radar_canvas", () => ({ draw_radar: __mock.draw }));
vi.mock("../../../../src/lib/__vd_radar_schema", () => ({ parse_radar_packet: (value: unknown) => value }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ startDragging: __mock.drag }) }));

function frame_buffer(packet: radar_packet): ArrayBuffer {

  return new TextEncoder().encode(JSON.stringify(packet)).buffer;

}

function map_calls(): number {

  return __mock.buffer.mock.calls.filter(([command]) => command === "get_vd_radar_map").length;

}

afterEach(() => {

  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.clearAllMocks();

});

describe("radar page recovery", () => {

  function local_actor(sampled_at_ms: number): radar_actor {

    return {
      id: "local",
      source: "abc",
      generation: 1,
      sampled_at_ms,
      name: "Local",
      role: "survivor",
      position: [0, 3, 0],
      forward: null,
      life: "alive",
      item: null,
      bones: [],
      head: null
    };

  }

  it("starts native window dragging from the unlocked map surface", async () => {

    vi.stubGlobal("requestAnimationFrame", () => 1);
    vi.stubGlobal("cancelAnimationFrame", vi.fn());
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        disconnect() {}
      }
    );
    vi.stubGlobal(
      "Worker",
      class {
        postMessage() {}
        terminate() {}
      }
    );

    const packet = {

      settings: { ...__radar_defaults, enabled: true, locked: false },
      window: { visible: true, capture: { requested: false, applied: false, affinity: 0, error: null }, error: null },
      refresh_hz: 480,
      metrics: null,
      frame: {
        sequence: 0,
        epoch: 0,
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
        note: "",
        dropped_requests: 0
      }

    };
    __mock.drag.mockResolvedValue(undefined);
    __mock.buffer.mockResolvedValue(frame_buffer(packet as radar_packet));
    await act(async () => {

      render(<__UniversalRadarPage />);

    });
    await waitFor(() => expect(screen.getByRole("main")).toHaveClass("cursor-move"));

    fireEvent(
      screen.getByLabelText("Observed map and current player positions"),
      new MouseEvent("pointerdown", { bubbles: true, button: 0 })
    );
    expect(__mock.drag).toHaveBeenCalledOnce();

    fireEvent(
      screen.getByRole("button", { name: "Lock radar" }),
      new MouseEvent("pointerdown", { bubbles: true, button: 0 })
    );
    expect(__mock.drag).toHaveBeenCalledOnce();

  });

  it("uses three ring controls on each side and writes rapid layer changes without dropping them", async () => {

    vi.stubGlobal("requestAnimationFrame", () => 1);
    vi.stubGlobal("cancelAnimationFrame", vi.fn());
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        disconnect() {}
      }
    );
    vi.stubGlobal(
      "Worker",
      class {
        postMessage() {}
        terminate() {}
      }
    );
    const packet = {

      settings: { ...__radar_defaults, enabled: true, locked: false },
      window: { visible: true, capture: { requested: false, applied: false, affinity: 0, error: null }, error: null },
      refresh_hz: 480,
      metrics: null,
      frame: {
        sequence: 0,
        epoch: 0,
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
        note: "",
        dropped_requests: 0
      }

    };
    const finish: (() => void)[] = [];
    __mock.invoke.mockImplementation((command: string) =>
      command === "update_settings" ? new Promise<void>((resolve) => finish.push(resolve)) : Promise.resolve(packet)
    );
    __mock.buffer.mockResolvedValue(frame_buffer(packet as radar_packet));
    await act(async () => {

      render(<__UniversalRadarPage />);

    });
    const view = screen.getByRole("button", { name: "Switch map view" });
    expect(view.tagName.toLowerCase()).toBe("g");
    expect(view.querySelector("path")?.getAttribute("d")).toContain(" A");
    expect(view).toHaveTextContent("2D");
    expect(screen.getAllByRole("button")).toHaveLength(6);
    expect(screen.queryByRole("button", { name: "Higher floor" })).toBeNull();
    expect(screen.queryByText("CHASE / N")).toBeNull();
    await act(async () => {

      fireEvent.click(view);

    });
    expect(view).toHaveTextContent("3D");
    await act(async () => {

      fireEvent.click(screen.getByRole("button", { name: "Toggle players" }));

    });
    expect(__mock.invoke.mock.calls.filter((call) => call[0] === "update_settings")).toHaveLength(1);
    await act(async () => {

      finish.shift()?.();

    });
    expect(__mock.invoke).toHaveBeenLastCalledWith("update_settings", {
      patch: { universal: { radar: { players: false } } }
    });
    await act(async () => {

      finish.shift()?.();

    });
    await act(async () => {

      fireEvent.click(screen.getByRole("button", { name: "Lock radar" }));

    });
    await act(async () => {

      finish.shift()?.();

    });
    expect(view).not.toHaveAttribute("aria-disabled", "true");
    await act(async () => {

      fireEvent.click(view);

    });
    expect(__mock.invoke.mock.calls.filter((call) => call[0] === "update_settings")).toHaveLength(4);
    await act(async () => {

      finish.shift()?.();

    });

  });

  it("uses a quiet players-only state when the current player has no observed floor", async () => {

    let tick: FrameRequestCallback = () => {};
    vi.spyOn(Date, "now").mockReturnValue(1000);
    vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {

      tick = callback;
      return 1;

    });
    vi.stubGlobal("cancelAnimationFrame", vi.fn());
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        disconnect() {}
      }
    );
    vi.stubGlobal(
      "Worker",
      class {
        postMessage() {}
        terminate() {}
      }
    );
    const packet: radar_packet = {

      settings: __radar_defaults,
      window: { visible: true, capture: { requested: true, applied: true, affinity: 17, error: null }, error: null },
      refresh_hz: 480,
      metrics: null,
      frame: {
        sequence: 1,
        epoch: 1,
        sampled_at_ms: 1000,
        map_key: "map",
        camera_forward: null,
        floor_y: null,
        levels: [],
        geometry_revision: 0,
        geometry_cache_key: "",
        geometry_age_ms: 20,
        geometry_cached: false,
        local: {
          id: "local",
          source: "abc",
          generation: 1,
          sampled_at_ms: 1000,
          name: "Local",
          role: "survivor",
          life: "alive",
          position: [0, 3, 0],
          forward: null,
          item: null,
          bones: [],
          head: null
        },
        actors: [],
        objectives: [],
        specials: [],
        note: "No observed floor",
        dropped_requests: 0
      }

    };
    __mock.invoke.mockResolvedValue(packet);
    __mock.buffer.mockResolvedValue(frame_buffer(packet));
    await act(async () => {

      render(<__UniversalRadarPage />);

    });
    await act(async () => {

      tick(1000);

    });
    expect(screen.getByText("Live markers")).toHaveAttribute(
      "title",
      "Live markers are available. No floor geometry is observed here."
    );
    expect(screen.queryByText("Floor unavailable")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(map_calls()).toBe(0);

  });

  it("keeps the last fresh presentation through a transient missing local frame", async () => {

    let tick: FrameRequestCallback = () => {};
    let time                       = 1000;
    vi.spyOn(performance, "now").mockImplementation(() => time);
    vi.spyOn(Date, "now").mockImplementation(() => time);
    vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {

      tick = callback;
      return 1;

    });
    vi.stubGlobal("cancelAnimationFrame", vi.fn());
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        disconnect() {}
      }
    );
    vi.stubGlobal(
      "Worker",
      class {
        postMessage() {}
        terminate() {}
      }
    );
    const current: radar_packet = {

      settings: __radar_defaults,
      window: { visible: true, capture: { requested: true, applied: true, affinity: 17, error: null }, error: null },
      refresh_hz: 480,
      metrics: null,
      frame: {
        sequence: 1,
        epoch: 1,
        sampled_at_ms: time,
        map_key: "map",
        camera_forward: null,
        floor_y: null,
        levels: [],
        geometry_revision: 0,
        geometry_cache_key: "",
        geometry_age_ms: null,
        geometry_cached: false,
        local: local_actor(time),
        actors: [],
        objectives: [],
        specials: [],
        note: "",
        dropped_requests: 0
      }

    };
    const next = structuredClone(current);
    next.frame.sequence = 2;
    next.frame.sampled_at_ms = 1004;
    next.frame.local = local_actor(1004);
    next.frame.local.position = [1, 3, 0];
    const missing = structuredClone(next);
    missing.frame.sequence = 3;
    missing.frame.sampled_at_ms = 0;
    missing.frame.local = null;
    missing.frame.note = "Waiting for a fresh shared player snapshot";
    const frames = [current, next, missing];
    __mock.invoke.mockResolvedValue(current);
    __mock.buffer.mockImplementation(async (command: string) =>
      command === "get_vd_radar_frame_bytes" ? frame_buffer(frames.shift() ?? missing) : new ArrayBuffer(1)
    );
    await act(async () => {

      render(<__UniversalRadarPage />);

    });
    time += 4;
    await act(async () => {

      tick(time);

    });
    time += 4;
    await act(async () => {

      tick(time);

    });
    time += 4;
    await act(async () => {

      tick(time);

    });

    const presented = __mock.draw.mock.calls.at(-1)?.[1] as radar_packet;
    expect(presented.frame.local, "a one-packet source gap must not blank a still-current radar").not.toBeNull();
    expect(presented.frame.local?.position).toEqual([1, 3, 0]);
    expect(__mock.draw.mock.calls.at(-1)?.[5], "the retained frame still needs its preceding motion sample").toEqual(
      current
    );
    expect(screen.queryByText("Waiting for players")).toBeNull();
    time = 1755;
    await act(async () => {

      tick(time);

    });
    expect((__mock.draw.mock.calls.at(-1)?.[1] as radar_packet).frame.local).toBeNull();
    expect(screen.getByText("Waiting for players")).not.toHaveAttribute("hidden");

  });

  it("keeps the drawable floor until an advanced worker map matches the frame", async () => {

    let tick: FrameRequestCallback = () => {};
    let time                       = 1000;
    vi.spyOn(performance, "now").mockImplementation(() => time);
    vi.spyOn(Date, "now").mockImplementation(() => time);
    vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {

      tick = callback;
      return 1;

    });
    vi.stubGlobal("cancelAnimationFrame", vi.fn());
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        disconnect() {}
      }
    );
    const workers: worker_stub[] = [];
    class worker_stub {
      onmessage: ((event: { data: unknown }) => void) | null = null;
      onerror: ((event: { message: string }) => void) | null = null;
      onmessageerror: (() => void) | null = null;
      postMessage = vi.fn();
      terminate = vi.fn();
      constructor() {

        workers.push(this);

      }
    }
    vi.stubGlobal("Worker", worker_stub);
    const packet = {

      settings: __radar_defaults,
      window: { visible: true, capture: { requested: true, applied: true, affinity: 17, error: null }, error: null },
      refresh_hz: 480,
      metrics: null,
      frame: {
        sequence: 1,
        epoch: 1,
        sampled_at_ms: time,
        map_key: "map",
        camera_forward: null,
        local: local_actor(time),
        actors: [],
        objectives: [],
        specials: [],
        note: "",
        dropped_requests: 0,
        floor_y: 0,
        levels: [0, 12],
        geometry_revision: 8,
        geometry_cache_key: "floor-0",
        geometry_age_ms: 0,
        geometry_cached: false
      }

    } as radar_packet;
    __mock.invoke.mockImplementation(async () => structuredClone(packet));
    __mock.buffer.mockImplementation(async (command: string) =>
      command === "get_vd_radar_frame_bytes" ? frame_buffer(structuredClone(packet)) : new ArrayBuffer(1)
    );
    await act(async () => {

      render(<__UniversalRadarPage />);

    });
    const worker  = workers[1]!;
    const current = { close: vi.fn() };
    await act(async () => {

      worker.onmessage?.({
        data: {
          epoch: 1,
          resolution: 512,
          bitmap: current,
          geometry: {
            epoch: 1,
            revision: 8,
            sampled_at_ms: time,
            map_key: "map",
            cache_key: "floor-0",
            cached: false,
            floor_y: 0,
            levels: [0, 12]
          }
        }
      });
      tick(time);

    });
    expect(__mock.draw.mock.calls.at(-1)?.[2]?.image).toBe(current);
    packet.frame.geometry_revision = 9;
    packet.frame.geometry_cache_key = "floor-pending";
    await act(async () => {

      tick(time);

    });
    const advanced = { close: vi.fn() };
    await act(async () => {

      worker.onmessage?.({
        data: {
          epoch: 1,
          resolution: 512,
          bitmap: advanced,
          geometry: {
            epoch: 1,
            revision: 10,
            sampled_at_ms: time,
            map_key: "map",
            cache_key: "floor-12",
            cached: false,
            floor_y: 12,
            levels: [0, 12]
          }
        }
      });
      tick(time);

    });
    expect(current.close).not.toHaveBeenCalled();
    expect(advanced.close).not.toHaveBeenCalled();
    expect(__mock.draw.mock.calls.at(-1)?.[2]?.image).toBe(current);
    packet.frame.local = null;
    await act(async () => {

      tick(time);

    });
    await act(async () => {

      tick(time);

    });
    expect(advanced.close).not.toHaveBeenCalled();
    packet.frame.local = local_actor(time);
    packet.frame.geometry_revision = 10;
    packet.frame.floor_y = 12;
    packet.frame.geometry_cache_key = "floor-12";
    await act(async () => {

      tick(time);

    });
    await act(async () => {

      tick(time);

    });
    expect(current.close).toHaveBeenCalledOnce();
    expect(__mock.draw.mock.calls.at(-1)?.[2]?.image).toBe(advanced);

  });

  it("accepts an advanced map, retries a failed unchanged revision, and retires old workers on reconnect", async () => {

    let tick: FrameRequestCallback = () => {};
    let time                       = 1000;
    vi.spyOn(performance, "now").mockImplementation(() => time);
    vi.spyOn(Date, "now").mockImplementation(() => time);
    vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {

      tick = callback;
      return 1;

    });
    vi.stubGlobal("cancelAnimationFrame", vi.fn());
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        disconnect() {}
      }
    );
    const workers: worker_stub[] = [];
    class worker_stub {
      onmessage: ((event: { data: unknown }) => void) | null = null;
      onerror: ((event: { message: string }) => void) | null = null;
      onmessageerror: (() => void) | null = null;
      postMessage = vi.fn();
      terminate = vi.fn();
      constructor() {

        workers.push(this);

      }
    }
    vi.stubGlobal("Worker", worker_stub);
    const packet = {

      settings: __radar_defaults,
      window: { visible: true, capture: { requested: true, applied: true, affinity: 17, error: null }, error: null },
      refresh_hz: 480,
      metrics: null,
      frame: {
        sequence: 1,
        epoch: 1,
        sampled_at_ms: time,
        map_key: "map",
        camera_forward: null,
        local: local_actor(time),
        actors: [],
        objectives: [],
        specials: [],
        note: "",
        dropped_requests: 0,
        floor_y: 0,
        levels: [0],
        geometry_revision: 8,
        geometry_cache_key: "slice",
        geometry_age_ms: 0,
        geometry_cached: false
      }

    } as radar_packet;
    __mock.invoke.mockImplementation(async () => structuredClone(packet));
    __mock.buffer.mockImplementation(async (command: string) =>
      command === "get_vd_radar_frame_bytes" ? frame_buffer(structuredClone(packet)) : new ArrayBuffer(1)
    );
    await act(async () => {

      render(<__UniversalRadarPage />);

    });
    const first = workers[1]!;
    expect(first.postMessage).toHaveBeenCalledOnce();
    const image = { close: vi.fn() };
    await act(async () => {

      first.onmessage?.({
        data: {
          epoch: 1,
          resolution: 512,
          bitmap: image,
          geometry: {
            epoch: 1,
            revision: 9,
            sampled_at_ms: time,
            map_key: "map",
            cache_key: "slice",
            cached: false,
            floor_y: 0,
            levels: [0]
          }
        }
      });
      tick(time);

    });
    expect(image.close).not.toHaveBeenCalled();
    expect(map_calls()).toBe(1);
    vi.spyOn(console, "warn").mockImplementation(() => {});
    await act(async () => {

      workers[0]!.onerror?.({ message: "metrics crashed" });

    });
    expect(screen.queryByRole("alert")).toBeNull();
    expect(first.terminate).not.toHaveBeenCalled();
    packet.frame.geometry_revision = 10;
    packet.frame.geometry_cache_key = "slice-10";
    await act(async () => {

      tick(time);

    });
    await act(async () => {

      first.onerror?.({ message: "worker crashed" });

    });
    expect(first.terminate).toHaveBeenCalledOnce();
    const calls = map_calls();
    await act(async () => {

      tick(time);

    });
    expect(map_calls()).toBe(calls);
    time += 251;
    packet.frame.sampled_at_ms = time;
    await act(async () => {

      tick(time);

    });
    expect(workers).toHaveLength(3);
    expect(map_calls()).toBe(calls + 1);
    packet.frame.epoch = 2;
    packet.frame.geometry_cache_key = "slice";
    await act(async () => {

      tick(time);

    });
    expect(workers[2]!.terminate).toHaveBeenCalledOnce();
    const obsolete = { close: vi.fn() };
    await act(async () => {

      workers[2]!.onmessage?.({ data: { epoch: 1, resolution: 512, bitmap: obsolete } });

    });
    expect(obsolete.close).toHaveBeenCalledOnce();
    expect(image.close).not.toHaveBeenCalled();
    expect(__mock.draw.mock.calls.at(-1)?.[2]?.image).toBe(image);
    time += 2001;
    packet.frame.sampled_at_ms = time;
    await act(async () => {

      tick(time);

    });
    expect(screen.queryByRole("alert")).toBeNull();

  });

  it("keeps a slow valid map job in the waiting state instead of reporting it unavailable", async () => {

    let tick: FrameRequestCallback = () => {};
    let time                       = 1000;
    vi.spyOn(performance, "now").mockImplementation(() => time);
    vi.spyOn(Date, "now").mockImplementation(() => time);
    vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {

      tick = callback;
      return 1;

    });
    vi.stubGlobal("cancelAnimationFrame", vi.fn());
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        disconnect() {}
      }
    );
    const workers: worker_stub[] = [];
    class worker_stub {
      onmessage: ((event: { data: unknown }) => void) | null = null;
      onerror: ((event: { message: string }) => void) | null = null;
      onmessageerror: (() => void) | null = null;
      postMessage = vi.fn();
      terminate = vi.fn();
      constructor() {

        workers.push(this);

      }
    }
    vi.stubGlobal("Worker", worker_stub);
    const packet = {

      settings: __radar_defaults,
      window: { visible: true, capture: { requested: true, applied: true, affinity: 17, error: null }, error: null },
      refresh_hz: 480,
      metrics: null,
      frame: {
        sequence: 1,
        epoch: 1,
        sampled_at_ms: time,
        map_key: "map",
        camera_forward: null,
        local: local_actor(time),
        actors: [],
        objectives: [],
        specials: [],
        note: "",
        dropped_requests: 0,
        floor_y: 28,
        levels: [28],
        geometry_revision: 41,
        geometry_cache_key: "slice",
        geometry_age_ms: 0,
        geometry_cached: false
      }

    } as radar_packet;
    __mock.invoke.mockImplementation(async () => structuredClone(packet));
    __mock.buffer.mockImplementation(async (command: string) =>
      command === "get_vd_radar_frame_bytes" ? frame_buffer(structuredClone(packet)) : new ArrayBuffer(2_500_000)
    );
    await act(async () => {

      render(<__UniversalRadarPage />);

    });
    expect(workers[1]!.postMessage).toHaveBeenCalledOnce();
    time += 2001;
    packet.frame.sampled_at_ms = time;
    await act(async () => {

      tick(time);

    });

    expect(screen.queryByRole("alert")).toBeNull();
    expect(workers[1]!.terminate).not.toHaveBeenCalled();

  });

  it("requests each valid avatar once while repeated frames are pending", async () => {

    let tick: FrameRequestCallback = () => {};
    vi.spyOn(Date, "now").mockReturnValue(1000);
    vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {

      tick = callback;
      return 1;

    });
    vi.stubGlobal("cancelAnimationFrame", vi.fn());
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        disconnect() {}
      }
    );
    vi.stubGlobal(
      "Worker",
      class {
        postMessage() {}
        terminate() {}
      }
    );
    const local = { ...local_actor(1000), user_id: "123" };
    const packet: radar_packet = {

      settings: __radar_defaults,
      window: { visible: true, capture: { requested: true, applied: true, affinity: 17, error: null }, error: null },
      refresh_hz: 480,
      metrics: null,
      frame: {
        sequence: 1,
        epoch: 1,
        sampled_at_ms: 1000,
        map_key: "",
        camera_forward: null,
        geometry_revision: 0,
        geometry_cache_key: "",
        geometry_age_ms: null,
        geometry_cached: false,
        floor_y: null,
        levels: [],
        local,
        actors: [
          { ...local, id: "same-user" },
          { ...local, id: "other-user", user_id: "456" },
          { ...local, id: "invalid-user", user_id: "abc" }
        ],
        objectives: [],
        specials: [],
        note: "",
        dropped_requests: 0
      }

    };
    __mock.invoke.mockResolvedValue(packet);
    __mock.buffer.mockImplementation((command: string) =>
      command === "get_vd_radar_frame_bytes"
        ? Promise.resolve(frame_buffer(packet))
        : new Promise<ArrayBuffer>(() => {})
    );

    await act(async () => {

      render(<__UniversalRadarPage />);

    });
    const avatar_requests = () => __mock.buffer.mock.calls.filter(([command]) => command === "get_vd_radar_avatar");
    expect(avatar_requests()).toEqual([
      ["get_vd_radar_avatar", { userId: "123" }],
      ["get_vd_radar_avatar", { userId: "456" }]
    ]);

    await act(async () => {

      tick(1004);

    });
    expect(avatar_requests()).toHaveLength(2);

  });

});
