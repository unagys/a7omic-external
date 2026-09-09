import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { settings_store } from "../lib/__settings_state";
import { __UniversalWorld } from "./__universal_world";

vi.mock("../lib/__bridge", () => ({

  get_runtime_mode: () => "native",

}));

function create_store(active = true, profile_error: string | null = null) {

  const update       = vi.fn().mockResolvedValue(undefined);
  const queue_slider = vi.fn();
  const snapshot     = {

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

            camera_fov: { binding: { enabled: false }, value: 70 },

          },
          world: {

            ambient: { color: "#808080", enabled: false },
            brightness: { enabled: false, value: 2 },
            fog: { enabled: false, end: 1000, start: 0 },
            time: { enabled: false, value: 12 },

          },

        },

      },

    },

  };
  const store        = {

    flush_slider: vi.fn().mockResolvedValue(undefined),
    get_snapshot: () => snapshot,
    queue_slider,
    subscribe: () => () => undefined,
    update,

  } as unknown as settings_store;

  return { queue_slider, store, update };

}

describe("Universal World controls", () => {

  afterEach(cleanup);

  it("writes camera and lighting changes through their existing settings owners", () => {

    const { queue_slider, store, update } = create_store();

    render(<__UniversalWorld store={store} />);
    fireEvent.click(screen.getByRole("switch", { name: "Camera FOV enabled" }));
    fireEvent.click(screen.getByRole("switch", { name: "Time control enabled" }));
    fireEvent.change(screen.getByRole("slider", { name: "Clock time" }), { target: { value: "18" } });

    expect(update).toHaveBeenNthCalledWith(1, { universal: { player_mods: { camera_fov: { binding: { enabled: true } } } } });
    expect(update).toHaveBeenNthCalledWith(2, { universal: { world: { time: { enabled: true } } } });
    expect(queue_slider).toHaveBeenCalledWith({ universal: { world: { time: { value: 18 } } } });

  });

  it("keeps mutations disabled and shows the authoritative runtime error", () => {

    const { queue_slider, store, update } = create_store(true, "world read-back failed");

    render(<__UniversalWorld store={store} />);
    expect(screen.getByText("World controls unavailable")).not.toBeNull();
    expect(screen.getByText("world read-back failed")).not.toBeNull();

    const toggle = screen.getByRole("switch", { name: "Camera FOV enabled" });

    expect(toggle.matches(":disabled")).toBe(true);
    fireEvent.click(toggle);
    expect(update).not.toHaveBeenCalled();
    expect(queue_slider).not.toHaveBeenCalled();

  });

});
