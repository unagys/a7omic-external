import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { app_state, settings_snapshot, settings_store } from "../lib/__settings_state";
import { __Home } from "./__home";

const __bridge = vi.hoisted(() => ({

  invoke_backend: vi.fn(),
  listeners: new Map<string, (event: { payload: unknown }) => void>(),

}));

vi.mock("@tauri-apps/api/event", () => ({

  listen: vi.fn((name: string, listener: (event: { payload: unknown }) => void) => {

    __bridge.listeners.set(name, listener);
    return Promise.resolve(() => { __bridge.listeners.delete(name); });

  }),

}));

vi.mock("../lib/__bridge", () => ({

  get_runtime_mode: () => "native",
  has_backend: () => true,
  invoke_backend: __bridge.invoke_backend,

}));

const __home_state = {

  target_generation: "session-one",
  a7mc_version: "1.0.0",
  auth_active: true,
  game_name: "Owner test arena",
  ping_ms: 32,
  player: {

    avatar_url: null,
    created_at: "2024-01-01T00:00:00Z",
    display_name: "Owner",
    friends: 3,
    friends_joined: 1,
    friends_online: 2,
    name: "owner",
    user_id: 100,

  },
  player_actions: { spectate: null, track: null },
  player_count: 2,
  player_mods: {

    camera_fov_degrees: 70,
    camera_fov_enabled: false,
    fly_enabled: false,
    fly_speed: 50,
    jump_power: 50,
    jump_power_enabled: false,
    noclip_enabled: false,
    spinbot_enabled: false,
    spinbot_speed: 1,
    walkspeed: 32,
    walkspeed_enabled: false,

  },
  player_roster: {

    error: null,
    generation: 1,
    players: [

      { avatar_url: null, display_name: "Nova", name: "nova", player_generation: "2", user_id: 245 },

    ],
    status: "ready",
    updated_at_ms: 1,

  },
  roblox_version: "version-owner-test",
  server_capacity: 8,
  thumbnail_url: null,

};

describe("v2 home", () => {

  afterEach(() => {

    cleanup();
    vi.useRealTimers();

  });

  beforeEach(() => {

    __bridge.invoke_backend.mockReset();
    __bridge.listeners.clear();
    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return Promise.resolve(__home_state);
      if (command === "set_v2_player_action") return Promise.resolve({ spectate: "245", track: null });
      return Promise.resolve(undefined);

    });

  });

  it("runs server player actions through the backend", async () => {

    render(<__Home />);

    fireEvent.click(await screen.findByRole("button", { name: "Focus Nova" }));
    fireEvent.click(screen.getByRole("button", { name: "Spectate Nova" }));

    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("set_v2_player_action", {

      action: "spectate",
      enabled: true,
      player: { name: "nova", player_generation: "2", target_generation: "session-one", user_id: 245 },

    }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Spectate Nova" }).getAttribute("aria-pressed")).toBe("true"));
    act(() => __bridge.listeners.get("app://player-actions")?.({ payload: ["old-session", { spectate: null, track: null }] }));
    expect(screen.getByRole("button", { name: "Spectate Nova" }).getAttribute("aria-pressed")).toBe("true");
    act(() => __bridge.listeners.get("app://player-actions")?.({ payload: ["session-one", { spectate: null, track: null }] }));
    expect(screen.getByRole("button", { name: "Spectate Nova" }).getAttribute("aria-pressed")).toBe("false");

  });

  it("updates player modifiers through the home profile command", async () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return Promise.resolve(__home_state);
      if (command === "update_v2_home_mods") return Promise.resolve({ ...__home_state.player_mods, fly_enabled: true });
      return Promise.resolve(undefined);

    });
    render(<__Home />);

    fireEvent.click(await screen.findByRole("button", { name: "Flight" }));

    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("update_v2_home_mods", {

      patch: { fly_enabled: true },

    }));

  });

  it("pauses hidden home work and accepts a changed session when reopened", async () => {

    vi.useFakeTimers();
    const __view = render(<__Home active={false} />);
    await act(async () => vi.advanceTimersByTimeAsync(20_000));
    expect(__bridge.invoke_backend).not.toHaveBeenCalledWith("get_v2_home_state");
    __view.rerender(<__Home active />);
    await act(async () => Promise.resolve());
    expect(screen.getByText("Owner")).toBeTruthy();
    __view.rerender(<__Home active={false} />);
    const __calls = __bridge.invoke_backend.mock.calls.length;
    await act(async () => vi.advanceTimersByTimeAsync(20_000));
    expect(__bridge.invoke_backend).toHaveBeenCalledTimes(__calls);
    __bridge.invoke_backend.mockResolvedValue({

      ...__home_state,
      player: { ...__home_state.player, display_name: "Second owner", name: "second_owner", user_id: 101 },
      target_generation: "session-two",

    });
    __view.rerender(<__Home active />);
    await act(async () => Promise.resolve());
    expect(screen.getByText("Second owner")).toBeTruthy();

  });

  it("routes player modifiers through the shared settings owner", async () => {

    const __binding = { enabled: false, keybind: 0, mode: "hold", notify: false } as const;
    let __app_state = {

      state_epoch: "settings-one",
      settings_revision: 1,
      settings: {

        universal: {

          player_mods: {

            camera_fov: { binding: { ...__binding }, value: 70 },
            fly: { binding: { ...__binding }, value: 50 },
            jump_power: { binding: { ...__binding }, value: 50 },
            noclip: { ...__binding },
            spinbot: { binding: { ...__binding }, value: 1 },
            walkspeed: { binding: { ...__binding }, value: 32 },

          },

        },

      },

    } as unknown as app_state;
    let __snapshot = {

      error: null,
      loading: false,
      pending_fields: [],
      revision: 1,
      save_state: "idle",
      state: __app_state,

    } satisfies settings_snapshot;
    const update = vi.fn(async () => {

      __app_state = structuredClone(__app_state);
      __app_state.settings.universal.player_mods.fly.binding.enabled = true;
      __app_state.settings_revision += 1;
      __snapshot = { ...__snapshot, revision: __app_state.settings_revision, state: __app_state };
      return { error: null, state: __app_state, status: "saved" as const };

    });
    const store = {

      flush_slider: vi.fn(async () => undefined),
      get_snapshot: () => __snapshot,
      queue_slider: vi.fn(),
      retry: vi.fn(async () => undefined),
      start: vi.fn(async () => undefined),
      stop: vi.fn(),
      subscribe: () => () => undefined,
      update,

    } satisfies settings_store;

    render(<__Home store={store} />);
    fireEvent.click(await screen.findByRole("button", { name: "Flight" }));

    await waitFor(() => expect(update).toHaveBeenCalledWith({

      universal: { player_mods: { fly: { binding: { enabled: true } } } },

    }));
    expect(__bridge.invoke_backend.mock.calls.some(([command]) => command === "update_v2_home_mods")).toBe(false);

  });

  it("does not present an unavailable roster as an empty server", async () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return Promise.resolve({

        ...__home_state,
        player_roster: {

          error: "game is not attached",
          generation: 0,
          players: [],
          status: "unavailable",
          updated_at_ms: null,

        },

      });
      return Promise.resolve(undefined);

    });
    render(<__Home />);

    expect(await screen.findByText("Player list unavailable")).toBeTruthy();
    expect(screen.queryByText("No other players in server")).toBeNull();

  });

  it("shows a glowing player skeleton while Roblox identity is loading", () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return new Promise(() => undefined);
      return Promise.resolve(undefined);

    });
    render(<__Home />);

    expect(screen.getByRole("status", { name: "Loading Roblox player" })).toBeTruthy();
    expect(screen.queryByText("Reading Roblox...")).toBeNull();
    expect(screen.queryByText("Waiting for player data")).toBeNull();

  });

});
