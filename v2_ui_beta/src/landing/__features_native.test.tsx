import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __Features } from "./__features";

const __bridge = vi.hoisted(() => ({

  get_runtime_mode: vi.fn(),
  invoke_backend: vi.fn(),

}));

vi.mock("../lib/__bridge", () => ({

  get_runtime_mode: __bridge.get_runtime_mode,
  invoke_backend: __bridge.invoke_backend,

}));

vi.mock("@tauri-apps/api/event", () => ({

  listen: vi.fn().mockResolvedValue(() => undefined),

}));

describe("v2 feature profile wiring", () => {

  beforeEach(() => {

    Object.defineProperty(HTMLElement.prototype, "scrollTo", {

      configurable: true,
      value: vi.fn(),

    });
    __bridge.get_runtime_mode.mockReset();
    __bridge.get_runtime_mode.mockReturnValue("native");
    __bridge.invoke_backend.mockReset();
    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") {

        return Promise.resolve({ game_name: null, thumbnail_url: null });

      }
      if (command === "select_game_profile") return Promise.resolve({});

      return Promise.reject(new Error("not needed for this test"));

    });

  });

  afterEach(cleanup);

  it("activates Universal when its default Combat page opens", async () => {

    render(<__Features on_close={vi.fn()} />);

    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("select_game_profile", {

      profile: "universal",

    }));

  });

  it("activates Universal through the local browser bridge too", async () => {

    __bridge.get_runtime_mode.mockReturnValue("app");

    render(<__Features on_close={vi.fn()} />);

    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("select_game_profile", {

      profile: "universal",

    }));

  });

  it("persists the Blade Ball ability ESP toggle through native settings", async () => {

    const __state = {

      settings: {

        esp: {

          ability_esp: false,
          ability_esp_color: "#FFFFFF",
          enabled: true,
          names: true,
          names_color: "#FFFFFF",

        },

      },

    };

    __bridge.invoke_backend.mockImplementation(async (command: string, payload?: unknown) => {

      if (command === "get_v2_home_state") return { game_name: "Blade Ball", thumbnail_url: null };
      if (command === "select_game_profile") return {};
      if (command === "get_app_state") return structuredClone(__state);
      if (command === "update_settings") {

        const __ability = (payload as { patch: { esp: { ability_esp: boolean } } }).patch.esp.ability_esp;

        __state.settings.esp.ability_esp = __ability;
        return structuredClone(__state);

      }

      throw new Error(`unexpected command ${command}`);

    });

    render(<__Features on_close={vi.fn()} />);

    fireEvent.click(await screen.findByRole("button", { name: "Run" }));
    fireEvent.click(screen.getByRole("button", { name: "Visuals" }));
    fireEvent.click(await screen.findByRole("switch", { name: "Blade Ball ability" }));

    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("update_settings", {

      patch: { esp: { ability_esp: true } },

    }));

  });

});
