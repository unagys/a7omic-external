import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const __invoke = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({
  invoke: __invoke
}));

describe("v2 window sizing", () => {

  beforeEach(() => {

    __invoke.mockReset();
    __invoke.mockResolvedValue(undefined);
    document.body.replaceChildren();

  });

  afterEach(() => {

    vi.restoreAllMocks();
    vi.unstubAllGlobals();

  });

  it("fits and centers the native window around measured content", async () => {

    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {}
    });
    const { fit_window } = await import("../../../src/lib/__window");

    await fit_window(600, 320, "bootstrap", 24);

    expect(__invoke).toHaveBeenCalledWith("sync_v2_window", {
      height: 368,
      mode: "bootstrap",
      width: 648
    });

  });

  it("scales the bootstrap frame inside a smaller viewport", async () => {

    const { get_frame_fit } = await import("../../../src/lib/__window");

    expect(get_frame_fit(600, 320, 500, 360, 12)).toEqual({
      height: 254,
      scale: 0.7933333333333333,
      width: 476
    });

  });

  it("registers visible frames without covering transparent gaps", async () => {

    const __frame        = document.createElement("div");
    const __empty        = document.createElement("div");
    const __hidden_shell = document.createElement("div");
    const __hidden_frame = document.createElement("div");

    __frame.dataset.v2Frame = "waiting";
    __empty.dataset.v2Frame = "empty";
    __hidden_shell.setAttribute("aria-hidden", "true");
    __hidden_frame.dataset.v2Frame = "closed-dock";
    vi.spyOn(__frame, "getBoundingClientRect").mockReturnValue({
      bottom: 92,
      height: 62,
      left: 20,
      right: 295,
      toJSON: () => ({}),
      top: 30,
      width: 275,
      x: 20,
      y: 30
    });
    vi.spyOn(__empty, "getBoundingClientRect").mockReturnValue({
      bottom: 0,
      height: 0,
      left: 0,
      right: 0,
      toJSON: () => ({}),
      top: 0,
      width: 0,
      x: 0,
      y: 0
    });
    vi.spyOn(__hidden_frame, "getBoundingClientRect").mockReturnValue({
      bottom: 1040,
      height: 56,
      left: 710,
      right: 1210,
      toJSON: () => ({}),
      top: 984,
      width: 500,
      x: 710,
      y: 984
    });
    __hidden_shell.append(__hidden_frame);

    document.body.append(__frame, __empty, __hidden_shell);

    const { get_hit_regions } = await import("../../../src/lib/__window");

    expect(get_hit_regions()).toEqual([{ height: 62, width: 275, x: 20, y: 30 }]);

  });

  it("reuses frame observers during animation and updates membership on the next frame", async () => {

    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    const __observe    = vi.fn();
    const __unobserve  = vi.fn();
    const __disconnect = vi.fn();
    const __callbacks  = new Map<number, FrameRequestCallback>();
    let __next_id      = 0;

    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe = __observe;
        unobserve = __unobserve;
        disconnect = __disconnect;
      }
    );
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) => {

      const __id = ++__next_id;

      __callbacks.set(__id, callback);
      return __id;

    });
    vi.spyOn(window, "cancelAnimationFrame").mockImplementation((id) => {

      __callbacks.delete(id);

    });

    async function flush_frame() {

      await act(async () => {

        const __pending = [...__callbacks.values()];

        __callbacks.clear();
        __pending.forEach((callback) => callback(performance.now()));

      });

    }

    function make_frame() {

      const node = document.createElement("div");

      node.dataset.v2Frame = "preview";
      vi.spyOn(node, "getBoundingClientRect").mockReturnValue({
        bottom: 60,
        height: 50,
        left: 10,
        right: 110,
        toJSON: () => ({}),
        top: 10,
        width: 100,
        x: 10,
        y: 10
      });
      return node;

    }

    const __first = make_frame();

    document.body.append(__first);
    const __query             = vi.spyOn(document, "querySelectorAll");
    const { use_hit_regions } = await import("../../../src/lib/__window");
    const { unmount }         = renderHook(() => use_hit_regions());

    await flush_frame();
    expect(__observe).toHaveBeenCalledExactlyOnceWith(__first);
    const __scans = __query.mock.calls.filter(([selector]) => selector === "[data-v2-frame]").length;

    for (let index = 0; index < 10; index += 1) {
      await act(async () => {

        __first.style.transform = `translateX(${index}px)`;

      });
    }
    expect(__callbacks.size).toBe(1);
    await flush_frame();
    expect(__query.mock.calls.filter(([selector]) => selector === "[data-v2-frame]")).toHaveLength(__scans);
    expect(__observe).toHaveBeenCalledTimes(1);
    expect(__disconnect).not.toHaveBeenCalled();
    expect(__invoke.mock.calls.filter(([command]) => command === "sync_v2_hit_regions")).toHaveLength(1);

    const __second = make_frame();

    await act(async () => {

      __first.remove();
      document.body.append(__second);

    });
    await flush_frame();
    expect(__unobserve).toHaveBeenCalledExactlyOnceWith(__first);
    expect(__observe).toHaveBeenLastCalledWith(__second);
    expect(__observe).toHaveBeenCalledTimes(2);

    await act(async () => {

      __second.setAttribute("aria-hidden", "true");

    });
    await flush_frame();
    expect(__invoke).toHaveBeenLastCalledWith("sync_v2_hit_regions", { regions: [] });

    await act(async () => {

      __second.removeAttribute("aria-hidden");

    });
    expect(__callbacks.size).toBe(1);
    unmount();
    expect(__callbacks.size).toBe(0);
    expect(__disconnect).toHaveBeenCalledTimes(1);

  });

});
