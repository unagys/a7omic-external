import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __Home } from "./__home";

const __bridge = vi.hoisted(() => ({

  invoke_backend: vi.fn(),

}));

vi.mock("@tauri-apps/api/event", () => ({

  listen: vi.fn().mockResolvedValue(() => undefined),

}));

vi.mock("../lib/__bridge", () => ({

  get_runtime_mode: () => "native",
  has_backend: () => true,
  invoke_backend: __bridge.invoke_backend,

}));

const __home_state = {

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
  roblox_version: "version-owner-test",
  server_capacity: 8,
  server_players: [

    { avatar_url: null, display_name: "Nova", name: "nova", user_id: 245 },

  ],
  thumbnail_url: null,

};

describe("v2 home", () => {

  afterEach(cleanup);

  beforeEach(() => {

    __bridge.invoke_backend.mockReset();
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
      player: { name: "nova", user_id: 245 },

    }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Spectate Nova" }).getAttribute("aria-pressed")).toBe("true"));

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

});
