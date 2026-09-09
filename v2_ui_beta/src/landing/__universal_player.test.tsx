import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { app_state, settings_snapshot, settings_store } from "../lib/__settings_state";
import { __universal_defaults } from "../lib/__universal";
import { __UniversalPlayer } from "./__universal_player";

const __bridge = vi.hoisted(() => ({

  mode: "template" as "native" | "template",

}));

vi.mock("../lib/__bridge", () => ({

  get_runtime_mode: () => __bridge.mode,

}));

function settings_snapshot(): settings_snapshot {

  return {

    error: null,
    loading: false,
    pending_fields: [],
    revision: 1,
    save_state: "idle",
    state: {

      connection: "attached",
      player_mods_state: {

        camera_fov_applied: false,
        fall_guard_ready: false,
        fly_applied: false,
        foreground: true,
        jump_applied: false,
        jump_power_applied: false,
        last_error: null,
        noclip_applied: false,
        requested_jump: "disabled",
        spinbot_applied: false,
        status: "ready",
        stun_applied: false,
        updated_at_ms: 1,
        walkspeed_applied: false,
        writes: 0,

      },
      profile_error: null,
      profile_status: "active",
      selected_game: "universal",
      settings: { universal: structuredClone(__universal_defaults) },
      target_generation: "player-mods-test-session",

    } as app_state,

  };

}

function create_store() {

  const snapshot     = settings_snapshot();
  const update       = vi.fn().mockResolvedValue({ error: null, state: snapshot.state, status: "saved" });
  const queue_slider = vi.fn();
  const store        = {

    flush_slider: vi.fn().mockResolvedValue(undefined),
    get_snapshot: () => snapshot,
    queue_slider,
    retry: vi.fn().mockResolvedValue(undefined),
    start: vi.fn().mockResolvedValue(undefined),
    stop: vi.fn(),
    subscribe: () => () => undefined,
    update,

  } satisfies settings_store;

  return { queue_slider, store, update };

}

describe("Universal Player Mods", () => {

  afterEach(cleanup);

  beforeEach(() => {

    __bridge.mode = "template";

  });

  it("exposes every modifier and persists binding, notification, and value changes", () => {

    const on_hotkey_change                 = vi.fn();
    const { queue_slider, store, update } = create_store();

    render(<__UniversalPlayer on_hotkey_change={on_hotkey_change} store={store} />);

    for (const feature of ["Walkspeed", "Jump Power", "Fly", "Noclip", "Spinbot", "Camera FOV"]) {

      expect(screen.getByRole("switch", { name: `${feature} enabled` })).toBeEnabled();
      expect(screen.getByRole("button", { name: `${feature} notifications` })).toBeEnabled();
      expect(screen.getByRole("button", { name: new RegExp(`^${feature} keybind:`) })).toBeEnabled();

    }

    fireEvent.click(screen.getByRole("switch", { name: "Walkspeed enabled" }));
    fireEvent.click(screen.getByRole("button", { name: "Walkspeed notifications" }));
    fireEvent.click(screen.getByRole("button", { name: "Walkspeed activation" }));
    fireEvent.click(screen.getByRole("option", { name: "Hold" }));
    fireEvent.change(screen.getByRole("slider", { name: "Walkspeed value" }), { target: { value: "64" } });

    expect(update).toHaveBeenCalledWith({ universal: { player_mods: { walkspeed: { binding: { enabled: true } } } } });
    expect(update).toHaveBeenCalledWith({ universal: { player_mods: { walkspeed: { binding: { notify: true } } } } });
    expect(update).toHaveBeenCalledWith({ universal: { player_mods: { walkspeed: { binding: { mode: "hold" } } } } });
    expect(queue_slider).toHaveBeenCalledWith({ universal: { player_mods: { walkspeed: { value: 64 } } } });

  });

});
