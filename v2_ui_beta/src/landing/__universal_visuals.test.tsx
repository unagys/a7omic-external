import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { create_settings_port, create_settings_store, type app_state as settings_app_state, type settings_store } from "../lib/__settings_state";
import { __universal_defaults } from "../lib/__universal";
import { __UniversalVisuals } from "./__universal_visuals";

const __preview = vi.hoisted(() => ({

  dispose: vi.fn(),
  mount: vi.fn(),

}));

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

vi.mock("./__esp_preview", async () => {

  const { useEffect } = await import("react");

  return {

    __EspPreview: () => {

      useEffect(() => {

        __preview.mount();
        return __preview.dispose;

      }, []);

      return <div aria-label="Local 3D avatar preview" />;

    },

  };

});

let __store: settings_store | null = null;

function shared_store() {

  if (!__store) {

    __store = create_settings_store(create_settings_port());
    void __store.start();

  }
  return __store;

}

function app_state(): settings_app_state {

  return structuredClone({ state_epoch: "test", state_revision: 1, settings_revision: 1, settings: { universal: __universal_defaults } }) as settings_app_state;

}

function render_visuals() {

  return render(

    <>
      <aside data-testid="preview-frame" id={__preview_host_id} />
      <__UniversalVisuals preview_host_id={__preview_host_id} store={shared_store()} />
    </>,

  );

}

describe("Universal Visuals state wiring", () => {

  afterEach(() => {

    cleanup();
    __store?.stop();
    __store = null;

  });

  beforeEach(() => {

    __bridge.invoke.mockReset();
    __bridge.mode = "native";
    __preview.mount.mockClear();
    __preview.dispose.mockClear();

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

    expect(screen.getByRole("switch", { name: "ESP occluded fill" }).getAttribute("aria-checked")).toBe("true");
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

  it("disposes only the hidden preview and keeps edited visual settings", async () => {

    __bridge.mode = "template";

    function __View({ active }: { active: boolean }) {

      return (

        <>
          <aside id={__preview_host_id} />
          <__UniversalVisuals preview_active={active} preview_host_id={__preview_host_id} />
        </>

      );

    }

    const { rerender } = render(<__View active />);

    await screen.findByLabelText("Local 3D avatar preview");
    const __toggle = screen.getByRole("switch", { name: "Player box" });

    fireEvent.click(__toggle);
    const __checked = __toggle.getAttribute("aria-checked");

    rerender(<__View active={false} />);

    expect(screen.queryByLabelText("Local 3D avatar preview")).toBeNull();
    expect(__preview.dispose).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("switch", { name: "Player box" })).toBe(__toggle);
    expect(__toggle.getAttribute("aria-checked")).toBe(__checked);

    rerender(<__View active />);

    await screen.findByLabelText("Local 3D avatar preview");
    expect(__preview.mount).toHaveBeenCalledTimes(2);
    expect(__toggle.getAttribute("aria-checked")).toBe(__checked);
    expect(__bridge.invoke).not.toHaveBeenCalled();

  });

  it("exposes every persisted ESP primitive and has no alternate style mode", async () => {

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
      "Map Radar",
      "Elements",
      "Appearance",

    ]);
    expect(screen.queryByRole("button", { name: "ESP style" })).toBeNull();
    expect(screen.getByRole("switch", { name: "Universal Map Radar" })).not.toBeNull();
    expect(screen.getByRole("switch", { name: "ESP occluded fill" })).not.toBeNull();
    expect(screen.getByRole("button", { name: "Player name" })).not.toBeNull();
    expect(screen.getByRole("button", { name: "Player health" })).not.toBeNull();
    expect(screen.getByLabelText("Local 3D avatar preview")).not.toBeNull();
    expect(screen.getByTestId("preview-frame").contains(screen.getByLabelText("Local 3D avatar preview"))).toBe(true);
    expect(__layout?.contains(screen.getByLabelText("Local 3D avatar preview"))).toBe(false);
    expect(screen.getByRole("switch", { name: "Player skeleton" })).not.toBeNull();
    expect(screen.getByRole("switch", { name: "Player line" })).not.toBeNull();
    expect(screen.getByRole("switch", { name: "Player offscreen indicator" })).not.toBeNull();
    expect(screen.getByRole("switch", { name: "ESP render bots" })).not.toBeNull();
    expect(__layout?.classList.contains("flex")).toBe(true);
    expect(__layout?.classList.contains("grid")).toBe(false);

  });

});
