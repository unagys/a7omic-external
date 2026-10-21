import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { settings_store } from "../../../../../src/lib/settings/__store";
import {
  __universal_world as __UniversalWorld,
  type universal_world_page
} from "../../../../../src/landing/games/universal/world/__world";

const __bridge = vi.hoisted(() => ({
  invoke: vi.fn(),
  mode: "native" as "app" | "native" | "template"
}));

const __events = vi.hoisted(() => ({
  listeners: new Map<string, (event: { payload: unknown }) => void>(),
  listen: vi.fn()
}));

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => __bridge.mode,
  invoke_backend: (...args: unknown[]) => __bridge.invoke(...args)
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: (...args: unknown[]) => __events.listen(...args)
}));

type store_options = {
  active?: boolean;
  enabled?: boolean;
  generation?: string | null;
  profile_error?: string | null;
};

function create_store({
  active = true,
  enabled = false,
  generation = "world-session",
  profile_error = null
}: store_options = {}) {

  const update       = vi.fn().mockResolvedValue(undefined);
  const queue_slider = vi.fn();

  const snapshot = {

    error: null,
    loading: false,
    pending_fields: [],
    revision: 1,
    save_state: "idle",
    state: {
      connection: active ? "attached" : "searching",
      profile_error,
      profile_status: profile_error ? "error" : active ? "active" : "idle",
      selected_game: active ? "universal" : null,
      settings: {
        universal: {
          player_mods: {
            camera_fov: { binding: { enabled, keybind: 0, mode: "toggle", notify: false }, value: 70 }
          },
          utilities: {
            freecam: { binding: { enabled, keybind: 0, mode: "toggle", notify: false }, sensitivity: 0.2, speed: 30 }
          },
          world: {
            ambient: { color: "#808080", enabled },
            brightness: { enabled, value: 2 },
            exposure: { enabled, value: 0 },
            fog: { enabled, end: 1000, start: 0 },
            sky: {
              enabled,
              skybox_bk: "162001887",
              skybox_dn: "161998893",
              skybox_ft: "162001897",
              skybox_lf: "162001904",
              skybox_rt: "162001919",
              skybox_up: "162001926"
            },
            time: { enabled, value: 12 }
          }
        }
      },
      target_generation: active ? generation : null
    }

  };
  const store = {

    flush_slider: vi.fn().mockResolvedValue(undefined),
    get_snapshot: () => snapshot,
    queue_slider,
    subscribe: () => () => undefined,
    update

  } as unknown as settings_store;

  return { queue_slider, store, update };

}

function deferred<value_type>() {

  let resolve!: (value: value_type) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<value_type>((next, fail) => {

    resolve = next;
    reject = fail;

  });

  return { promise, reject, resolve };

}

function runtime_state({
  active = true,
  cleanup_pending = false,
  error = null,
  generation = "world-session",
  updated_at_ms = 10
}: {
  active?: boolean;
  cleanup_pending?: boolean;
  error?: string | null;
  generation?: string;
  updated_at_ms?: number;
} = {}) {

  return {
    active,
    freecam: {
      active,
      cleanup_pending,
      error,
      position: { x: 10, y: 20, z: 30 },
      revision: updated_at_ms
    },
    target_generation: generation,
    updated_at_ms
  };

}

function render_world(page: universal_world_page, options?: store_options) {

  const owner = create_store(options);
  const view  = render(<__UniversalWorld page={page} store={owner.store} />);

  return { ...owner, ...view };

}

describe("Universal World leaf pages", () => {

  afterEach(() => {

    cleanup();
    vi.useRealTimers();

  });

  beforeEach(() => {

    __bridge.invoke.mockReset();
    __bridge.mode = "native";
    __events.listeners.clear();
    __events.listen.mockReset();
    __events.listen.mockImplementation(async (name: string, callback: (event: { payload: unknown }) => void) => {

      __events.listeners.set(name, callback);

      return () => __events.listeners.delete(name);

    });
    __bridge.invoke.mockImplementation((command: string, args?: { ticket?: string | null }) => {

      if (command === "get_universal_state") return Promise.resolve(runtime_state());
      if (command === "set_freecam_teleport")
        return Promise.resolve({
          applied: Boolean(args?.ticket),
          position: { x: 10, y: 20, z: 30 },
          target_generation: "world-session",
          ticket: "camera-ticket"
        });

      return Promise.reject(new Error(`unexpected command ${command}`));

    });

  });

  it("renders Lighting only and persists every native override", () => {

    const { container, queue_slider, update } = render_world("universal_lighting");
    const page                                = container.querySelector<HTMLElement>("[data-world-page='lighting']")!;

    expect(
      Array.from(page.querySelectorAll(":scope > section")).map((section) => section.querySelector("p")?.textContent)
    ).toEqual(["World Lighting"]);
    expect(within(page).queryByRole("switch", { name: "Fullbright unavailable" })).toBeNull();
    expect(screen.queryByRole("switch", { name: "Camera FOV enabled" })).toBeNull();
    expect(within(page).getByRole<HTMLInputElement>("slider", { name: "Fog start" }).value).toBe("0");
    expect(within(page).getByRole<HTMLInputElement>("slider", { name: "Fog start" }).max).toBe("1000");

    fireEvent.click(within(page).getByRole("switch", { name: "Ambient override enabled" }));
    fireEvent.click(within(page).getByRole("switch", { name: "Brightness override enabled" }));
    fireEvent.click(within(page).getByRole("switch", { name: "Fog override enabled" }));
    fireEvent.click(within(page).getByRole("switch", { name: "Time override enabled" }));
    fireEvent.click(within(page).getByRole("switch", { name: "Exposure override enabled" }));
    fireEvent.click(within(page).getByRole("switch", { name: "Custom Sky enabled" }));
    fireEvent.click(within(page).getByRole("button", { name: "Sky preset" }));
    fireEvent.click(screen.getByRole("option", { name: "Purple Nebula" }));
    fireEvent.change(within(page).getByRole("textbox", { name: "Sky back asset id" }), {
      target: { value: "323494035" }
    });
    fireEvent.blur(within(page).getByRole("textbox", { name: "Sky back asset id" }));
    fireEvent.change(within(page).getByRole("slider", { name: "World brightness" }), { target: { value: "4.5" } });
    fireEvent.change(within(page).getByRole("slider", { name: "Fog start" }), { target: { value: "250" } });
    fireEvent.change(within(page).getByRole("slider", { name: "Fog distance" }), { target: { value: "5000" } });
    fireEvent.change(within(page).getByRole("slider", { name: "Time of day" }), { target: { value: "18" } });
    fireEvent.change(within(page).getByRole("slider", { name: "World exposure" }), { target: { value: "1.5" } });

    expect(update).toHaveBeenNthCalledWith(1, { universal: { world: { ambient: { enabled: true } } } });
    expect(update).toHaveBeenNthCalledWith(2, { universal: { world: { brightness: { enabled: true } } } });
    expect(update).toHaveBeenNthCalledWith(3, { universal: { world: { fog: { enabled: true } } } });
    expect(update).toHaveBeenNthCalledWith(4, { universal: { world: { time: { enabled: true } } } });
    expect(update).toHaveBeenNthCalledWith(5, { universal: { world: { exposure: { enabled: true } } } });
    expect(update).toHaveBeenCalledWith({ universal: { world: { sky: { enabled: true } } } });
    expect(update).toHaveBeenCalledWith({
      universal: {
        world: {
          sky: {
            skybox_bk: "159454299",
            skybox_dn: "159454296",
            skybox_ft: "159454293",
            skybox_lf: "159454286",
            skybox_rt: "159454300",
            skybox_up: "159454288"
          }
        }
      }
    });
    expect(update).toHaveBeenCalledWith({ universal: { world: { sky: { skybox_bk: "323494035" } } } });
    expect(queue_slider).toHaveBeenCalledWith({ universal: { world: { brightness: { value: 4.5 } } } });
    expect(queue_slider).toHaveBeenCalledWith({ universal: { world: { fog: { start: 250 } } } });
    expect(queue_slider).toHaveBeenCalledWith({ universal: { world: { fog: { end: 5000 } } } });
    expect(queue_slider).toHaveBeenCalledWith({ universal: { world: { time: { value: 18 } } } });
    expect(queue_slider).toHaveBeenCalledWith({ universal: { world: { exposure: { value: 1.5 } } } });

  });

  it("maps every working Camera FOV and Freecam setting", async () => {

    const hotkey        = vi.fn();
    const owner         = create_store();
    const { container } = render(
      <__UniversalWorld on_hotkey_change={hotkey} page="universal_camera" store={owner.store} />
    );
    const page          = container.querySelector<HTMLElement>("[data-world-page='camera']")!;

    await screen.findByText("Freecam active");
    expect(
      Array.from(page.querySelectorAll(":scope > section, :scope > fieldset > section")).map(
        (section) => section.querySelector("p")?.textContent
      )
    ).toEqual(["Camera", "Freecam"]);
    fireEvent.click(within(page).getByRole("switch", { name: "Camera FOV enabled" }));
    fireEvent.change(within(page).getByRole("slider", { name: "Camera FOV value" }), { target: { value: "90" } });
    fireEvent.click(within(page).getByRole("switch", { name: "Freecam enabled" }));
    fireEvent.change(within(page).getByRole("slider", { name: "Freecam speed" }), { target: { value: "75" } });
    fireEvent.change(within(page).getByRole("slider", { name: "Freecam sensitivity" }), { target: { value: "0.65" } });
    fireEvent.click(within(page).getByRole("button", { name: "Freecam keybind settings" }));
    fireEvent.click(within(page).getByRole("button", { name: "Freecam keybind: Unbound" }));
    fireEvent.keyDown(window, { code: "KeyK", key: "k" });

    expect(owner.update).toHaveBeenNthCalledWith(1, {
      universal: { player_mods: { camera_fov: { binding: { enabled: true } } } }
    });
    expect(owner.queue_slider).toHaveBeenCalledWith({ universal: { player_mods: { camera_fov: { value: 90 } } } });
    expect(owner.update).toHaveBeenNthCalledWith(2, {
      universal: { utilities: { freecam: { binding: { enabled: true } } } }
    });
    expect(owner.queue_slider).toHaveBeenCalledWith({ universal: { utilities: { freecam: { speed: 75 } } } });
    expect(owner.queue_slider).toHaveBeenCalledWith({ universal: { utilities: { freecam: { sensitivity: 0.65 } } } });
    expect(hotkey).toHaveBeenCalledWith("freecam", 75);

    for (const label of [
      "Camera zoom unavailable",
      "Camera shake unavailable",
      "Camera zoom amount unavailable",
      "Freecam boost speed unavailable",
      "Freecam smoothness unavailable",
      "Camera offset X unavailable",
      "Camera offset Y unavailable"
    ])
      expect(within(page).queryByLabelText(label)).toBeNull();

  });

  it("reviews, cancels, and confirms an exact generation-bound Freecam destination", async () => {

    render_world("universal_camera");
    const review = await screen.findByRole("button", { name: "Review destination" });

    await waitFor(() => expect(review).toBeEnabled());
    fireEvent.click(review);
    await screen.findByRole("button", { name: "Confirm teleport" });
    expect(__bridge.invoke).toHaveBeenCalledWith("set_freecam_teleport", {
      targetGeneration: "world-session",
      ticket: null
    });
    expect(screen.getByText("X 10.0 · Y 20.0 · Z 30.0")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Cancel teleport" }));
    expect(screen.queryByRole("button", { name: "Confirm teleport" })).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Review destination" }));
    fireEvent.click(await screen.findByRole("button", { name: "Confirm teleport" }));
    await screen.findByText("Position written and read back");
    expect(__bridge.invoke).toHaveBeenCalledWith("set_freecam_teleport", {
      targetGeneration: "world-session",
      ticket: "camera-ticket"
    });

  });

  it("reports teleport command errors without exposing an unverified confirmation", async () => {

    __bridge.invoke.mockImplementation((command: string) => {

      if (command === "get_universal_state") return Promise.resolve(runtime_state());
      if (command === "set_freecam_teleport") return Promise.reject(new Error("teleport review failed"));

      return Promise.reject(new Error(`unexpected command ${command}`));

    });
    render_world("universal_camera");
    await waitFor(() => expect(screen.getByRole("button", { name: "Review destination" })).toBeEnabled());
    fireEvent.click(screen.getByRole("button", { name: "Review destination" }));

    await screen.findByRole("alert");
    expect(screen.getByText("teleport review failed")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Confirm teleport" })).toBeNull();
    expect(screen.getByRole("button", { name: "Review destination" })).toBeEnabled();

  });

  it("rejects a teleport receipt returned for another target generation", async () => {

    __bridge.invoke.mockImplementation((command: string) => {

      if (command === "get_universal_state") return Promise.resolve(runtime_state());
      if (command === "set_freecam_teleport")
        return Promise.resolve({
          applied: false,
          position: { x: 1, y: 2, z: 3 },
          target_generation: "old-session",
          ticket: "stale-ticket"
        });

      return Promise.reject(new Error(`unexpected command ${command}`));

    });
    render_world("universal_camera");
    await waitFor(() => expect(screen.getByRole("button", { name: "Review destination" })).toBeEnabled());
    fireEvent.click(screen.getByRole("button", { name: "Review destination" }));

    await screen.findByText("Teleport response did not match the current target generation.");
    expect(screen.queryByRole("button", { name: "Confirm teleport" })).toBeNull();

  });

  it("rejects a runtime receipt returned for another target generation", async () => {

    __bridge.invoke.mockImplementation((command: string) =>
      command === "get_universal_state"
        ? Promise.resolve(runtime_state({ generation: "old-session" }))
        : Promise.reject(new Error(`unexpected command ${command}`))
    );
    render_world("universal_camera");

    await screen.findByText("Universal runtime response did not match the current target generation.");
    expect(screen.getByRole("switch", { name: "Freecam enabled" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Review destination" })).toBeDisabled();

  });

  it("disables Freecam actions after a runtime error or stale receipt", async () => {

    __bridge.invoke.mockRejectedValue(new Error("runtime read failed"));
    const first = render_world("universal_camera");

    await screen.findByText("runtime read failed");
    expect(screen.getByRole("switch", { name: "Freecam enabled" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Review destination" })).toBeDisabled();
    first.unmount();

    vi.useFakeTimers();
    __bridge.invoke.mockReset();
    __bridge.invoke.mockResolvedValue(runtime_state());
    render_world("universal_camera");
    await act(async () => undefined);
    expect(__bridge.invoke).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: "Review destination" })).toBeEnabled();
    await act(async () => {

      await vi.advanceTimersByTimeAsync(3_000);

    });
    expect(screen.getByText("Universal runtime receipt is stale.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Review destination" })).toBeDisabled();
    await act(async () => {

      await vi.advanceTimersByTimeAsync(1_000);

    });
    expect(__bridge.invoke).toHaveBeenCalledTimes(2);
    expect(screen.getByText("Freecam active")).toBeInTheDocument();

  });

  it("reports cleanup state and blocks teleport until camera restoration finishes", async () => {

    __bridge.invoke.mockResolvedValue(runtime_state({ cleanup_pending: true }));
    render_world("universal_camera");

    await screen.findByText("Camera restoration pending");
    expect(screen.getByRole("button", { name: "Review destination" })).toBeDisabled();
    expect(__bridge.invoke).not.toHaveBeenCalledWith("set_freecam_teleport", expect.anything());

  });

  it("surfaces the native Freecam error receipt and keeps teleport blocked", async () => {

    __bridge.invoke.mockResolvedValue(runtime_state({ error: "camera restore failed" }));
    render_world("universal_camera");

    await screen.findByText("camera restore failed");
    expect(screen.getByRole("button", { name: "Review destination" })).toBeDisabled();

  });

  it("waits for the native listener before requesting the initial runtime snapshot", async () => {

    const ready    = deferred<() => void>();
    const unlisten = vi.fn();

    __events.listen.mockReturnValue(ready.promise);
    render_world("universal_camera");

    expect(__events.listen).toHaveBeenCalledWith("app://universal-state", expect.any(Function));
    expect(__bridge.invoke).not.toHaveBeenCalled();
    await act(async () => {

      ready.resolve(unlisten);
      await ready.promise;

    });
    expect(__bridge.invoke).toHaveBeenCalledWith("get_universal_state");
    expect(unlisten).not.toHaveBeenCalled();

  });

  it("fetches immediately and starts bounded polling when the native listener fails", async () => {

    vi.useFakeTimers();
    __events.listen.mockRejectedValue(new Error("listener unavailable"));
    render_world("universal_camera");

    await act(async () => undefined);
    expect(__bridge.invoke).toHaveBeenCalledTimes(1);
    expect(__bridge.invoke).toHaveBeenLastCalledWith("get_universal_state");
    await act(async () => {

      await vi.advanceTimersByTimeAsync(1_000);

    });
    expect(__bridge.invoke).toHaveBeenCalledTimes(2);

  });

  it("removes the native runtime listener on unmount", async () => {

    const unlisten = vi.fn();

    __events.listen.mockResolvedValue(unlisten);
    const view = render_world("universal_camera");

    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("get_universal_state"));
    view.unmount();
    expect(unlisten).toHaveBeenCalledTimes(1);

  });

  it("keeps the newer native event when an older runtime request resolves late", async () => {

    const initial = deferred<ReturnType<typeof runtime_state>>();

    __bridge.invoke.mockImplementation((command: string) =>
      command === "get_universal_state" ? initial.promise : Promise.reject(new Error(`unexpected command ${command}`))
    );
    render_world("universal_camera");
    await waitFor(() => expect(__events.listeners.has("app://universal-state")).toBe(true));
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("get_universal_state"));
    act(() => {

      __events.listeners.get("app://universal-state")?.({
        payload: runtime_state({ cleanup_pending: true, updated_at_ms: 20 })
      });

    });
    expect(screen.getByText("Camera restoration pending")).toBeInTheDocument();
    await act(async () => {

      initial.resolve(runtime_state({ updated_at_ms: 10 }));
      await initial.promise;

    });
    expect(screen.getByText("Camera restoration pending")).toBeInTheDocument();

  });

  it("drops a deferred teleport response after the target generation changes", async () => {

    const request  = deferred<{
      applied: boolean;
      position: { x: number; y: number; z: number };
      target_generation: string;
      ticket: string;
    }>();
    let generation = "world-session";

    __bridge.invoke.mockImplementation((command: string) => {

      if (command === "get_universal_state") return Promise.resolve(runtime_state({ generation }));
      if (command === "set_freecam_teleport") return request.promise;

      return Promise.reject(new Error(`unexpected command ${command}`));

    });
    const first = create_store();
    const view  = render(<__UniversalWorld page="universal_camera" store={first.store} />);

    await waitFor(() => expect(screen.getByRole("button", { name: "Review destination" })).toBeEnabled());
    fireEvent.click(screen.getByRole("button", { name: "Review destination" }));
    generation = "next-session";
    view.rerender(<__UniversalWorld page="universal_camera" store={create_store({ generation }).store} />);
    await waitFor(() =>
      expect(__bridge.invoke.mock.calls.filter(([command]) => command === "get_universal_state")).toHaveLength(2)
    );
    await act(async () => {

      request.resolve({
        applied: false,
        position: { x: 1, y: 2, z: 3 },
        target_generation: "world-session",
        ticket: "old-ticket"
      });
      await request.promise;

    });
    expect(screen.queryByRole("button", { name: "Confirm teleport" })).toBeNull();

  });

  it("coalesces bounded app fallback polling and stops it after unmount", async () => {

    vi.useFakeTimers();
    __bridge.mode = "app";
    const first  = deferred<ReturnType<typeof runtime_state>>();
    const second = deferred<ReturnType<typeof runtime_state>>();
    const queue  = [first, second];

    __bridge.invoke.mockImplementation((command: string) => {

      if (command !== "get_universal_state") return Promise.reject(new Error(`unexpected command ${command}`));
      const next = queue.shift();

      if (!next) throw new Error("unexpected extra runtime request");
      return next.promise;

    });
    const view = render_world("universal_camera");

    await act(async () => undefined);
    expect(__bridge.invoke).toHaveBeenCalledTimes(1);
    act(() => vi.advanceTimersByTime(4_000));
    expect(__bridge.invoke).toHaveBeenCalledTimes(1);
    await act(async () => {

      first.resolve(runtime_state());
      await first.promise;

    });
    expect(__bridge.invoke).toHaveBeenCalledTimes(2);
    act(() => vi.advanceTimersByTime(4_000));
    expect(__bridge.invoke).toHaveBeenCalledTimes(2);
    view.unmount();
    await act(async () => {

      second.resolve(runtime_state({ updated_at_ms: 20 }));
      await second.promise;

    });
    act(() => vi.advanceTimersByTime(4_000));
    expect(__bridge.invoke).toHaveBeenCalledTimes(2);

  });

  it("keeps mutations disabled after runtime failure and can disable every saved override", async () => {

    const { queue_slider, store, update } = create_store({ enabled: true, profile_error: "world read-back failed" });

    render(<__UniversalWorld page="universal_camera" store={store} />);
    expect(screen.getByText("World controls unavailable")).not.toBeNull();
    expect(screen.getByText("world read-back failed")).not.toBeNull();
    expect(screen.getByRole("switch", { name: "Camera FOV enabled" }).matches(":disabled")).toBe(true);
    const disable = await screen.findByRole("button", { name: "Disable world controls" });

    fireEvent.click(disable);
    expect(update).toHaveBeenCalledWith({
      universal: {
        player_mods: { camera_fov: { binding: { enabled: false } } },
        utilities: { freecam: { binding: { enabled: false } } },
        world: {
          ambient: { enabled: false },
          brightness: { enabled: false },
          exposure: { enabled: false },
          fog: { enabled: false },
          sky: { enabled: false },
          time: { enabled: false }
        }
      }
    });
    expect(queue_slider).not.toHaveBeenCalled();

    await waitFor(() => expect(screen.getByRole("button", { name: "Disable world controls" })).not.toBeNull());

  });

});
