import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __Features } from "./__features";
import type { settings_store } from "../lib/__settings_state";

const __bridge = vi.hoisted(() => ({

  invoke: vi.fn(),
  mode: "template" as "native" | "template",

}));

vi.mock("../lib/__bridge", () => ({

  get_runtime_mode: () => __bridge.mode,
  invoke_backend: __bridge.invoke,

}));

vi.mock("@tauri-apps/api/event", () => ({

  listen: vi.fn().mockResolvedValue(() => undefined),

}));

vi.mock("./__esp_preview", () => ({

  __UniversalPreview: () => <div aria-label="Local 3D avatar preview" />,

}));

describe("Universal v2 Combat", () => {

  afterEach(cleanup);

  beforeEach(() => {

    __bridge.invoke.mockReset();
    __bridge.mode = "template";

  });

  it("shows the game select notification before any game-specific navigation", () => {

    render(<__Features on_close={vi.fn()} />);

    expect(screen.getByRole("complementary", { name: "Blade Ball supported game" })).not.toBeNull();
    expect(screen.getByRole("button", { name: "Run" })).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Ability ESP" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Violence District Combat" })).toBeNull();

  });

  it("opens Universal World through the template game prompt", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {

      configurable: true,
      value: vi.fn(),

    });
    const __previous_url = `${window.location.pathname}${window.location.search}${window.location.hash}`;

    window.history.replaceState({}, "", "/?game=universal");
    try {

      render(<__Features on_close={vi.fn()} />);
      const __prompt = screen.getByRole("complementary", { name: "Universal supported game" });

      expect(__prompt.querySelector("img")).toBeNull();
      fireEvent.click(screen.getByRole("button", { name: "Run" }));
      fireEvent.click(screen.getByRole("button", { name: "World" }));

      await waitFor(() => expect(screen.getByRole("group", { name: "Universal world controls" })).not.toBeNull());

    } finally {

      window.history.replaceState({}, "", __previous_url);

    }

  });

  it("writes Universal crosshair settings from the Utilities page", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {

      configurable: true,
      value: vi.fn(),

    });
    const __previous_url = `${window.location.pathname}${window.location.search}${window.location.hash}`;
    const update         = vi.fn().mockResolvedValue(undefined);
    const queue_slider   = vi.fn();
    const snapshot       = {

      error: null,
      loading: false,
      pending_fields: [],
      revision: 1,
      save_state: "idle",
      state: {

        connection: "attached",
        profile_error: null,
        profile_status: "active",
        selected_game: "universal",
        settings: {

          universal: {

            utilities: {

              crosshair: { color: "#FFFFFF", enabled: false, gap: 3, size: 6, thickness: 1 },

            },

          },

        },

      },

    } as const;
    const store          = {

      get_snapshot: () => snapshot,
      queue_slider,
      subscribe: () => () => undefined,
      update,

    } as unknown as settings_store;

    window.history.replaceState({}, "", "/?game=universal");
    try {

      render(<__Features on_close={vi.fn()} store={store} />);
      fireEvent.click(screen.getByRole("button", { name: "Run" }));
      fireEvent.click(screen.getByRole("button", { name: "Crosshair" }));

      await waitFor(() => expect(screen.getByRole("group", { name: "Universal utility controls" })).not.toBeNull());
      fireEvent.click(screen.getByRole("switch", { name: "Crosshair enabled" }));
      fireEvent.change(screen.getByRole("slider", { name: "Crosshair size" }), { target: { value: "10" } });

      expect(update).toHaveBeenCalledWith({ universal: { utilities: { crosshair: { enabled: true } } } });
      expect(queue_slider).toHaveBeenCalledWith({ universal: { utilities: { crosshair: { size: 10 } } } });

    } finally {

      window.history.replaceState({}, "", __previous_url);

    }

  });

  it("opens Violence District World through the template game prompt", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {

      configurable: true,
      value: vi.fn(),

    });
    const __previous_url = `${window.location.pathname}${window.location.search}${window.location.hash}`;

    window.history.replaceState({}, "", "/?game=violence_district");
    try {

      const { container } = render(<__Features on_close={vi.fn()} />);

      expect(screen.getByRole("complementary", { name: "Violence District supported game" })).not.toBeNull();
      fireEvent.click(screen.getByRole("button", { name: "Run" }));
      fireEvent.click(screen.getByRole("button", { name: "Violence District World" }));

      await waitFor(() => expect(container.querySelector("[data-vd-page='world']")).not.toBeNull());

    } finally {

      window.history.replaceState({}, "", __previous_url);

    }

  });

  it("reveals only the detected Blade Ball profile after Run", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {

      configurable: true,
      value: vi.fn(),

    });
    const { container } = render(<__Features on_close={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: "Run" }));

    expect(screen.getByRole("button", { name: "Ability ESP" })).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Aimbot" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Violence District Combat" })).toBeNull();
    await waitFor(() => expect(container.querySelector("[data-v2-frame='game-notice']")).toBeNull());

  });

  it("renders the parented Blade Ball combat navigation", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {

      configurable: true,
      value: vi.fn(),

    });
    const update = vi.fn().mockResolvedValue(undefined);
    const snapshot = {

      error: null,
      loading: false,
      pending_fields: [],
      revision: 1,
      save_state: "idle",
      state: {

        settings: {

          blade_ball: {

            ball_stats: {

              curve_check: { color: "#FFFFFF", enabled: false },
              distance: { color: "#FFFFFF", enabled: false },
              dot: { color: "#FFFFFF", enabled: false },
              peak_speed: { color: "#00FFFF", enabled: false },
              speed: { color: "#FFFFFF", enabled: false },
              targeting: { color: "#FFFFFF", enabled: false },

            },

          },

        },

      },

    } as const;
    const store = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update,

    } as unknown as settings_store;
    const { container } = render(<__Features on_close={vi.fn()} store={store} />);

    fireEvent.click(screen.getByRole("button", { name: "Run" }));

    expect(screen.getByRole("button", { expanded: true, name: "Auto Parry" })).not.toBeNull();
    expect(screen.getByRole("button", { name: "Ability Detection" })).not.toBeNull();
    fireEvent.click(screen.getByRole("button", { expanded: false, name: "Triggerbot" }));
    expect(screen.getByRole("button", { name: "Ability Triggerbot" })).not.toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Ability Triggerbot" }));
    expect(screen.getByRole("heading", { name: "Ability Triggerbot" })).not.toBeNull();
    await waitFor(() => expect(container.querySelector("[data-blade-ball-page='ability-triggerbot']")).not.toBeNull());
    fireEvent.click(screen.getByRole("button", { name: "Ball Stats" }));
    await waitFor(() => expect(container.querySelector("[data-blade-ball-page='ball-stats']")).not.toBeNull());
    expect(container.querySelector("[data-blade-ball-page='ability-triggerbot']")).toBeNull();
    for (const label of ["Ball Targeting", "Ball Speed", "Ball Peak Speed", "Ball Distance", "Ball Dot", "Ball Curve Check"]) {

      expect(screen.getByRole("switch", { name: `${label} enabled` }).getAttribute("aria-checked")).toBe("false");

    }
    fireEvent.click(screen.getByRole("switch", { name: "Ball Targeting enabled" }));
    await waitFor(() => expect(update).toHaveBeenCalledWith({ blade_ball: { ball_stats: { targeting: { enabled: true } } } }));
    fireEvent.click(screen.getByRole("button", { expanded: false, name: "Spam" }));
    fireEvent.click(screen.getByRole("button", { name: "Auto Spam" }));
    expect(screen.getByRole("switch", { name: "Auto Spam dribble detection enabled" })).toBeDisabled();

  });

  it("keeps the game prompt closed over the profile when selection fails", async () => {

    __bridge.mode = "native";
    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_v2_home_state") return { game_name: "Blade Ball", thumbnail_url: null };
      if (command === "select_game_profile") throw new Error("profile switch failed");
      throw new Error(`unexpected command ${command}`);

    });

    render(<__Features on_close={vi.fn()} />);
    await waitFor(() => expect(screen.getByRole("button", { name: "Run" })).not.toBeNull());

    fireEvent.click(screen.getByRole("button", { name: "Run" }));

    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("profile switch failed"));
    expect(screen.getByRole("complementary", { name: "Blade Ball supported game" })).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Ability ESP" })).toBeNull();

  });

  it("does not expose Universal visuals for a Blade Ball selection", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {

      configurable: true,
      value: vi.fn(),

    });
    const { container } = render(<__Features on_close={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    expect(container.querySelector("[data-v2-frame='universal-visuals-preview']")).toBeNull();
    expect(screen.queryByRole("button", { name: "Visuals" })).toBeNull();

  });

  it("keeps Blade Ball Ability ESP as a V2-only feature", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {

      configurable: true,
      value: vi.fn(),

    });
    const update = vi.fn().mockResolvedValue(undefined);
    const snapshot = {

      error: null,
      loading: false,
      pending_fields: [],
      revision: 1,
      save_state: "idle",
      state: {

        settings: {

          blade_ball: {

            esp: { ability_esp: false, ability_esp_color: "#FFFFFF", enabled: false },

          },

        },

      },

    } as const;
    const store = {

      get_snapshot: () => snapshot,
      subscribe: () => () => undefined,
      update,

    } as unknown as settings_store;

    render(<__Features on_close={vi.fn()} store={store} />);

    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    fireEvent.click(screen.getByRole("button", { name: "Ability ESP" }));

    expect(screen.getByRole("heading", { name: "Ability ESP" })).not.toBeNull();
    await waitFor(() => {

      expect(screen.getByRole("switch", { name: "Blade Ball Ability ESP enabled" })).not.toBeNull();

    });
    fireEvent.click(screen.getByRole("switch", { name: "Blade Ball Ability ESP enabled" }));
    await waitFor(() => expect(update).toHaveBeenCalledWith({ blade_ball: { esp: { ability_esp: true, enabled: true } } }));
    expect(screen.queryByRole("button", { name: "Combat" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Automation" })).toBeNull();

  });

  it("shows only the selected Blade Ball navigation after Run", async () => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {

      configurable: true,
      value: vi.fn(),

    });
    render(<__Features on_close={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: "Run" }));

    await waitFor(() => {

      expect(screen.getByRole("button", { name: "Ability ESP" })).not.toBeNull();
      expect(screen.queryByRole("button", { name: "Violence District Combat" })).toBeNull();
      expect(screen.queryByRole("button", { name: "Aimbot" })).toBeNull();

    });

  });

});
