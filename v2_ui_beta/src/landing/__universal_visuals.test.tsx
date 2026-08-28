import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __universal_defaults, type universal_app_state } from "../lib/__universal";
import { __UniversalVisuals } from "./__universal_visuals";

const __bridge = vi.hoisted(() => ({

  invoke: vi.fn(),
  mode: "native" as "app" | "native" | "template",

}));

vi.mock("../lib/__bridge", () => ({

  get_runtime_mode: () => __bridge.mode,
  invoke_backend: __bridge.invoke,

}));

vi.mock("@tauri-apps/api/event", () => ({

  listen: vi.fn().mockResolvedValue(() => undefined),

}));

function app_state(): universal_app_state {

  return structuredClone({ settings: { universal: __universal_defaults } });

}

describe("Universal Visuals state wiring", () => {

  afterEach(() => {

    cleanup();

  });

  beforeEach(() => {

    __bridge.invoke.mockReset();
    __bridge.mode = "native";

  });

  it("loads persisted ESP settings and saves a scoped native patch", async () => {

    const __state = app_state();

    __state.settings.universal.esp.enabled = true;
    __state.settings.universal.esp.wallcheck = true;
    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalVisuals />);
    await waitFor(() => expect(screen.getByRole("switch", { name: "ESP enabled" }).getAttribute("aria-checked")).toBe("true"));

    expect(screen.getByRole("switch", { name: "ESP wall check" }).getAttribute("aria-checked")).toBe("true");
    fireEvent.click(screen.getByRole("switch", { name: "Player skeleton" }));

    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {

      patch: { universal: { esp: { skeleton: true } } },

    }));

  });

  it("keeps username and display name as independent settings", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      throw new Error(`unexpected command ${command}`);

    });

    __state.settings.universal.esp.name         = false;
    __state.settings.universal.esp.display_name = false;

    render(<__UniversalVisuals />);
    await waitFor(() => expect(screen.getByRole("switch", { name: "Player display name" })).not.toBeNull());

    expect(screen.getByRole("switch", { name: "Player display name" }).getAttribute("aria-disabled")).toBe("false");
    fireEvent.click(screen.getByRole("switch", { name: "Player display name" }));

    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {

      patch: {

        universal: {

          esp: { display_name: true },

        },

      },

    }));

  });

  it("keeps the complete ESP surface simple and has no alternate style mode", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state") return structuredClone(__state);
      throw new Error(`unexpected command ${command}`);

    });

    const { container } = render(<__UniversalVisuals />);
    await waitFor(() => expect(screen.getByRole("switch", { name: "ESP enabled" })).not.toBeNull());

    const __layout = container.querySelector<HTMLElement>("[data-layout='grouped-rows']");
    const __groups = Array.from(__layout?.children ?? []).filter((node) => node.tagName === "SECTION");
    const __labels = __groups.map((group) => group.querySelector("p")?.textContent);

    expect(__labels).toEqual([

      "Player ESP",
      "Elements",
      "Colors",

    ]);
    expect(screen.queryByRole("button", { name: "ESP style" })).toBeNull();
    expect(screen.getByRole("switch", { name: "ESP wall check" })).not.toBeNull();
    expect(screen.getByRole("switch", { name: "Player username" })).not.toBeNull();
    expect(screen.getByRole("switch", { name: "Player display name" })).not.toBeNull();
    expect(screen.getByRole("switch", { name: "Player health" })).not.toBeNull();
    expect(screen.getByRole("switch", { name: "Player line" })).not.toBeNull();
    expect(__layout?.classList.contains("flex")).toBe(true);
    expect(__layout?.classList.contains("grid")).toBe(false);

  });

});
