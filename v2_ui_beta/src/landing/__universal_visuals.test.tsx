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

  it("keeps controls unavailable when authenticated settings cannot be loaded", async () => {

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state") throw new Error("authentication expired");
      if (command === "update_settings") return app_state();
      throw new Error(`unexpected command ${command}`);

    });

    render_visuals();
    await waitFor(() => expect(screen.getByText("Visual settings could not be loaded")).not.toBeNull());

    const __toggle = screen.getByRole("switch", { name: "ESP enabled" });

    expect(__toggle.matches(":disabled")).toBe(true);
    fireEvent.click(__toggle);
    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "update_settings")).toHaveLength(0);

  });

  it("flushes the latest pending distance patch before unmount", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      throw new Error(`unexpected command ${command}`);

    });

    const view = render_visuals();

    await waitFor(() => expect(screen.getByLabelText("ESP maximum distance")).not.toBeNull());
    __bridge.invoke.mockClear();
    fireEvent.change(screen.getByLabelText("ESP maximum distance"), { target: { value: "3225" } });
    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "update_settings")).toHaveLength(0);
    view.unmount();

    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {

      patch: { universal: { esp: { max_distance: 3225 } } },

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

  it("persists Advanced Player ESP controls through scoped patches", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      throw new Error(`unexpected command ${command}`);

    });

    render_visuals();
    await waitFor(() => expect(screen.getByRole("switch", { name: "Player skeleton" })).not.toBeNull());
    __bridge.invoke.mockClear();

    for (const __label of ["Player skeleton", "Player tracers", "Player offscreen indicator", "ESP render bots"]) {

      fireEvent.click(screen.getByRole("switch", { name: __label }));
      const __count = ["Player skeleton", "Player tracers", "Player offscreen indicator", "ESP render bots"].indexOf(__label) + 1;

      await waitFor(() => expect(__bridge.invoke.mock.calls.filter(([command]) => command === "update_settings")).toHaveLength(__count));

    }

    expect(__bridge.invoke.mock.calls
      .filter(([command]) => command === "update_settings")
      .map(([, args]) => args)).toEqual([

      { patch: { universal: { esp: { skeleton: true } } } },
      { patch: { universal: { esp: { tracers: true } } } },
      { patch: { universal: { esp: { indicator: true } } } },
      { patch: { universal: { esp: { render_bots: false } } } },

    ]);

  });

  it("keeps the complete ESP surface grouped without an alternate style mode", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state") return structuredClone(__state);
      throw new Error(`unexpected command ${command}`);

    });

    const { container } = render_visuals();
    await waitFor(() => expect(screen.getByRole("switch", { name: "ESP enabled" })).not.toBeNull());

    const __layout = container.querySelector<HTMLElement>("[data-layout='grouped-rows']");
    const __groups = Array.from(__layout?.querySelectorAll(":scope > fieldset > section") ?? []);
    const __labels = __groups.map((group) => group.querySelector("p")?.textContent);

    expect(__labels).toEqual([

      "General",
      "Elements",
      "Advanced Player ESP",
      "Appearance",

    ]);
    expect(screen.queryByRole("button", { name: "ESP style" })).toBeNull();
    expect(screen.getByRole("switch", { name: "ESP wall check" })).not.toBeNull();
    expect(screen.getByRole("button", { name: "Player name" })).not.toBeNull();
    expect(screen.getByRole("button", { name: "Player health" })).not.toBeNull();
    expect(screen.getByLabelText("Local 3D avatar preview")).not.toBeNull();
    expect(screen.getByTestId("preview-frame").contains(screen.getByLabelText("Local 3D avatar preview"))).toBe(true);
    expect(__layout?.contains(screen.getByLabelText("Local 3D avatar preview"))).toBe(false);
    expect(screen.getByRole("switch", { name: "Player skeleton" })).not.toBeNull();
    expect(screen.getByRole("switch", { name: "Player tracers" })).not.toBeNull();
    expect(screen.getByRole("switch", { name: "Player offscreen indicator" })).not.toBeNull();
    expect(screen.getByRole("switch", { name: "ESP render bots" })).not.toBeNull();
    expect(__layout?.classList.contains("flex")).toBe(true);
    expect(__layout?.classList.contains("grid")).toBe(false);

  });

});
