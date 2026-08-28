import { beforeEach, describe, expect, it, vi } from "vitest";

const __invoke = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({

  invoke: __invoke,

}));

describe("v2 window sizing", () => {

  beforeEach(() => {

    __invoke.mockReset();
    __invoke.mockResolvedValue(undefined);
    document.body.replaceChildren();

  });

  it("fits and centers the native window around measured content", async () => {

    Object.defineProperty(window, "__TAURI_INTERNALS__", {

      configurable: true,
      value: {},

    });
    const { fit_window } = await import("./__window");

    await fit_window(600, 320, "bootstrap", 24);

    expect(__invoke).toHaveBeenCalledWith("sync_v2_window", {

      height: 368,
      mode: "bootstrap",
      width: 648,

    });

  });

  it("scales the bootstrap frame inside a smaller viewport", async () => {

    const { get_frame_fit } = await import("./__window");

    expect(get_frame_fit(600, 320, 500, 360, 12)).toEqual({

      height: 254,
      scale: 0.7933333333333333,
      width: 476,

    });

  });

  it("registers visible frames without covering transparent gaps", async () => {

    const __frame = document.createElement("div");
    const __empty = document.createElement("div");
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
      y: 30,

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
      y: 0,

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
      y: 984,

    });
    __hidden_shell.append(__hidden_frame);
    document.body.append(__frame, __empty, __hidden_shell);

    const { get_hit_regions } = await import("./__window");

    expect(get_hit_regions()).toEqual([

      { height: 62, width: 275, x: 20, y: 30 },

    ]);

  });

});
