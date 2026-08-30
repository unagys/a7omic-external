import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __universal_defaults, type universal_app_state } from "../lib/__universal";
import { __UniversalVisuals } from "./__universal_visuals";

const __bridge = vi.hoisted(() => ({

  invoke: vi.fn(),
  mode: "native" as "app" | "native" | "template",

}));

const __preview_host_id = "universal-visuals-preview-test";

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

function app_state(): universal_app_state {

  return structuredClone({ settings: { universal: __universal_defaults } });

}

function render_visuals() {

  return render(

    <>
      <aside data-testid="preview-frame" id={__preview_host_id} />
      <__UniversalVisuals preview_host_id={__preview_host_id} />
    </>,

  );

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

    render_visuals();
    await waitFor(() => expect(screen.getByRole("switch", { name: "ESP enabled" }).getAttribute("aria-checked")).toBe("true"));

    expect(screen.getByRole("switch", { name: "ESP wall check" }).getAttribute("aria-checked")).toBe("true");
    fireEvent.click(screen.getByRole("switch", { name: "Player box" }));

    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {

      patch: { universal: { esp: { box_enabled: false } } },

    }));

  });

  it("keeps name choices in one simple setting", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      throw new Error(`unexpected command ${command}`);

    });

    __state.settings.universal.esp.name         = false;
    __state.settings.universal.esp.display_name = false;

    render_visuals();
    await waitFor(() => expect(screen.getByRole("button", { name: "Player name" })).not.toBeNull());

    fireEvent.click(screen.getByRole("button", { name: "Player name" }));
    fireEvent.click(screen.getByRole("option", { name: "Display Name" }));

    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {

      patch: {

        universal: {

          esp: { display_name: true, name: false },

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

    const { container } = render_visuals();
    await waitFor(() => expect(screen.getByRole("switch", { name: "ESP enabled" })).not.toBeNull());

    const __layout = container.querySelector<HTMLElement>("[data-layout='grouped-rows']");
    const __groups = Array.from(__layout?.children ?? []).filter((node) => node.tagName === "SECTION");
    const __labels = __groups.map((group) => group.querySelector("p")?.textContent);

    expect(__labels).toEqual([

      "General",
      "Elements",
      "Appearance",

    ]);
    expect(screen.queryByRole("button", { name: "ESP style" })).toBeNull();
    expect(screen.getByRole("switch", { name: "ESP wall check" })).not.toBeNull();
    expect(screen.getByRole("button", { name: "Player name" })).not.toBeNull();
    expect(screen.getByRole("button", { name: "Player health" })).not.toBeNull();
    expect(screen.getByLabelText("Local 3D avatar preview")).not.toBeNull();
    expect(screen.getByTestId("preview-frame").contains(screen.getByLabelText("Local 3D avatar preview"))).toBe(true);
    expect(__layout?.contains(screen.getByLabelText("Local 3D avatar preview"))).toBe(false);
    expect(screen.queryByRole("switch", { name: "Player skeleton" })).toBeNull();
    expect(screen.queryByRole("switch", { name: "Player line" })).toBeNull();
    expect(screen.queryByRole("switch", { name: "Player offscreen indicator" })).toBeNull();
    expect(screen.queryByRole("switch", { name: "ESP render bots" })).toBeNull();
    expect(__layout?.classList.contains("flex")).toBe(true);
    expect(__layout?.classList.contains("grid")).toBe(false);

  });

});
