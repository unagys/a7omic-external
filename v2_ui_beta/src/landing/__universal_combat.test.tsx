import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { create_settings_port, create_settings_store, type app_state as settings_app_state, type settings_store } from "../lib/__settings_state";
import { __universal_defaults, type universal_state } from "../lib/__universal";
import { __UniversalCombat } from "./__universal_combat";

const __bridge = vi.hoisted(() => ({

  invoke: vi.fn(),
  mode: "native" as "app" | "native" | "template",

}));

const __events = vi.hoisted(() => ({

  listeners: new Map<string, (event: { payload: unknown }) => void>(),

}));

vi.mock("../lib/__bridge", () => ({

  get_runtime_mode: () => __bridge.mode,
  invoke_backend: __bridge.invoke,

}));

vi.mock("@tauri-apps/api/event", () => ({

  listen: vi.fn(async (name: string, callback: (event: { payload: unknown }) => void) => {

    __events.listeners.set(name, callback);

    return () => __events.listeners.delete(name);

  }),

}));

const __runtime_ready: universal_state = {

  active: true,
  combat_v2_capabilities: {

    camera_read: true,
    camera_write: true,
    precise_parts: true,
    primitive_read: true,
    primitive_write: true,
    relative_mouse: true,
    trajectory: true,
    visibility: true,

  },
  combat_v2_dispatch: null,
  combat_v2_drop_reason: null,
  combat_v2_mode: "shadow",
  combat_v2_shadow: null,
  combat_v2_telemetry: null,
  input_allowed: true,
  silent_aim_restore_error: null,
  silent_aim_status: "armed",
  triggerbot_status: "armed",
  visibility_capability: "ready",
  wallcheck_supported: true,

};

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

describe("Universal Combat state wiring", () => {

  afterEach(() => {

    cleanup();
    __store?.stop();
    __store = null;
    vi.useRealTimers();

  });

  beforeEach(() => {

    __bridge.invoke.mockReset();
    __bridge.mode = "native";
    __events.listeners.clear();

  });

  it("keeps every core control editable before activation", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    const on_hotkey_change = vi.fn();
    const { container, rerender } = render(<__UniversalCombat on_hotkey_change={on_hotkey_change} store={shared_store()} page="universal_aimbot" />);
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("get_app_state"));

    const __aimbot_binding = screen.getByLabelText("Aimbot binding controls");

    expect(__aimbot_binding.contains(screen.getByRole("button", { name: /Aimbot keybind:/ }))).toBe(true);
    expect(__aimbot_binding.contains(screen.getByRole("button", { name: "Aimbot activation" }))).toBe(true);
    expect(__aimbot_binding.contains(screen.getByRole("button", { name: "Aimbot notifications" }))).toBe(true);
    expect(__aimbot_binding.contains(screen.getByRole("switch", { name: "Aimbot enabled" }))).toBe(true);
    expect((screen.getByRole("button", { name: /Aimbot keybind:/ }) as HTMLButtonElement).disabled).toBe(false);
    expect((screen.getByRole("switch", { name: "Aimbot team check" }) as HTMLButtonElement).disabled).toBe(false);
    expect((screen.getByLabelText("Aimbot sensitivity") as HTMLInputElement).disabled).toBe(false);
    expect((screen.getByLabelText("Aimbot smoothness") as HTMLInputElement).disabled).toBe(false);
    expect((screen.getByLabelText("Aimbot FOV radius") as HTMLInputElement).disabled).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: /Aimbot keybind:/ }));
    fireEvent.keyDown(window, { code: "KeyK", key: "k" });
    expect(on_hotkey_change).toHaveBeenCalledWith("aimbot", 75);
    expect(__bridge.invoke.mock.calls.some(([command]) => command === "update_settings")).toBe(false);

    rerender(<__UniversalCombat store={shared_store()} page="universal_silent_aim" />);

    expect(screen.getByLabelText("Silent Aim binding controls").contains(screen.getByRole("switch", { name: "Silent Aim enabled" }))).toBe(true);
    expect((screen.getByRole("button", { name: /Silent Aim keybind:/ }) as HTMLButtonElement).disabled).toBe(false);
    expect((screen.getByRole("switch", { name: "Silent Aim team check" }) as HTMLButtonElement).disabled).toBe(false);
    expect((screen.getByRole("switch", { name: "Silent Aim prediction" }) as HTMLButtonElement).disabled).toBe(false);

    rerender(<__UniversalCombat store={shared_store()} page="universal_trigger_bot" />);

    expect(screen.getByLabelText("Trigger Bot binding controls").contains(screen.getByRole("switch", { name: "Trigger Bot enabled" }))).toBe(true);
    expect((screen.getByRole("button", { name: /Trigger Bot keybind:/ }) as HTMLButtonElement).disabled).toBe(false);
    expect((screen.getByLabelText("Trigger Bot delay") as HTMLInputElement).disabled).toBe(false);
    expect((screen.getByLabelText("Trigger Bot FOV radius") as HTMLInputElement).disabled).toBe(false);
    expect(screen.queryByRole("switch", { name: "Trigger Bot sticky target" })).toBeNull();

    const __locked = Array.from(container.querySelectorAll<HTMLElement>("[disabled], [aria-disabled='true']"))
      .map((control) => control.getAttribute("aria-label") ?? control.textContent?.trim() ?? control.tagName);

    expect(__locked).toEqual([]);

  });

  it.each([

    ["native", false],
    ["app", true],

  ] as const)("sends binding changes with the v2 runtime mode through the %s backend", async (mode, enabled) => {

    const __state = app_state();

    __bridge.mode = mode;
    __state.settings.universal.combat_v2.aimbot.binding.enabled = enabled;
    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat store={shared_store()} />);
    await waitFor(() => expect(screen.getByRole("switch", { name: "Aimbot enabled" }).getAttribute("aria-checked")).toBe(String(enabled)));
    __bridge.invoke.mockClear();
    fireEvent.click(screen.getByRole("switch", { name: "Aimbot enabled" }));

    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {

      patch: {

        universal: {

          combat_v2: {

            aimbot: { binding: { enabled: !enabled } },
            runtime_mode: "v2",

          },

        },

      },

    }));

  });

  it.each([

    ["get_app_state", "Combat settings could not be loaded", "authentication expired"],
    ["get_universal_state", "Universal runtime is unavailable", "runtime state failed"],

  ])("keeps controls unavailable when %s fails", async (failed_command, title, detail) => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === failed_command) throw new Error(detail);
      if (command === "get_app_state") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      if (command === "update_settings") return structuredClone(__state);
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat store={shared_store()} />);
    await waitFor(() => expect(screen.getByText(title)).not.toBeNull());

    const __toggle = screen.getByRole("switch", { name: "Aimbot enabled" });

    expect(__toggle.matches(":disabled")).toBe(true);
    fireEvent.click(__toggle);
    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "update_settings")).toHaveLength(0);

  });

  it("flushes a pending slider together with the next immediate patch", async () => {

    const __state = app_state();

    __state.settings.universal.combat_v2.aimbot.binding.enabled = true;
    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat store={shared_store()} />);
    await waitFor(() => expect(screen.getByRole("switch", { name: "Aimbot enabled" }).getAttribute("aria-checked")).toBe("true"));

    fireEvent.change(screen.getByLabelText("Aimbot sensitivity"), { target: { value: "1.8" } });
    fireEvent.click(screen.getByRole("switch", { name: "Aimbot team check" }));

    await waitFor(() => expect(__bridge.invoke.mock.calls.filter(([command]) => command === "update_settings")).toHaveLength(1));
    const __update = __bridge.invoke.mock.calls.find(([command]) => command === "update_settings");

    expect(__update?.[1]).toEqual({

      patch: {

        universal: {

          combat_v2: {

            aimbot: {

              output: { sensitivity: 1.8 },
              targeting: { team_check: false },

            },

          },

        },

      },

    });

  });

  it("flushes the latest pending slider patch before unmount", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    const view = render(<__UniversalCombat store={shared_store()} />);

    await waitFor(() => expect(screen.getByLabelText("Aimbot sensitivity")).not.toBeNull());
    __bridge.invoke.mockClear();
    fireEvent.change(screen.getByLabelText("Aimbot sensitivity"), { target: { value: "2.4" } });
    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "update_settings")).toHaveLength(0);
    view.unmount();

    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {

      patch: { universal: { combat_v2: { aimbot: { output: { sensitivity: 2.4 } } } } },

    }));

  });

  it("observes authoritative settings from the shared owner", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      if (command === "update_settings") return structuredClone(__state);
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat store={shared_store()} />);
    await waitFor(() => expect(__events.listeners.has("app://state")).toBe(true));

    const __next = app_state();

    __next.state_revision = 2;
    __next.settings_revision = 2;
    __next.settings.universal.combat_v2.aimbot.binding.enabled = true;
    act(() => __events.listeners.get("app://state")?.({ payload: __next }));

    expect(screen.getByRole("switch", { name: "Aimbot enabled" }).getAttribute("aria-checked")).toBe("true");

  });

  it("reloads the backend snapshot and shows a notice after the latest save fails", async () => {

    const __state = app_state();

    __state.settings.universal.combat_v2.aimbot.binding.enabled = true;
    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      if (command === "update_settings") throw new Error("disk is read-only");
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat store={shared_store()} />);
    await waitFor(() => expect(screen.getByRole("switch", { name: "Aimbot team check" }).getAttribute("aria-checked")).toBe("true"));

    fireEvent.click(screen.getByRole("switch", { name: "Aimbot team check" }));

    await waitFor(() => expect(screen.getByText("Combat settings were not saved")).not.toBeNull());
    expect(screen.getByRole("switch", { name: "Aimbot team check" }).getAttribute("aria-checked")).toBe("true");

  });

  it("polls settings and runtime state in browser app mode", async () => {

    vi.useFakeTimers();
    __bridge.mode = "app";
    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state") return app_state();
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat store={shared_store()} />);
    await act(async () => undefined);
    const __initial_settings = __bridge.invoke.mock.calls.filter(([command]) => command === "get_app_state").length;
    const __initial_runtime = __bridge.invoke.mock.calls.filter(([command]) => command === "get_universal_state").length;

    await act(async () => {

      vi.advanceTimersByTime(1_000);
      await Promise.resolve();

    });

    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "get_app_state").length).toBeGreaterThan(__initial_settings);
    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "get_universal_state").length).toBeGreaterThan(__initial_runtime);

  });

  it("sends each preset as one atomic backend patch", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat store={shared_store()} />);
    await waitFor(() => expect(screen.getByRole("button", { name: "Aimbot profile" })).not.toBeNull());
    expect(screen.queryByRole("button", { name: "Legit Mouse" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Aimbot profile" }));
    fireEvent.click(screen.getByRole("option", { name: "Legit Mouse" }));

    await waitFor(() => expect(__bridge.invoke.mock.calls.filter(([command]) => command === "update_settings")).toHaveLength(1));
    const __update = __bridge.invoke.mock.calls.find(([command]) => command === "update_settings");

    expect(__update?.[1]).toEqual({

      patch: {

        universal: {

          combat_v2: {

            aimbot: {

              output: {

                mode: "mouse_relative",
                smoothing: {

                  max_angular_acceleration_degrees_per_second_squared: 6000,
                  max_angular_rate_degrees_per_second: 720,
                  method: "exponential",
                  response_x_ms: 90,
                  response_y_ms: 110,

                },

              },
              targeting: {

                prediction: {

                  enabled: true,
                  lead_mode: "auto_latency",
                  motion_model: "constant_velocity",
                  network_model: "unknown",
                  network_ratio: 0,
                  user_bias_ms: 0,

                },

              },

            },

          },

        },

      },

    });

  });

  it.each([

    ["universal_aimbot", "Aimbot", "aimbot"],
    ["universal_silent_aim", "Silent Aim", "silent"],

  ] as const)("exposes and persists the full %s sticky targeting contract", async (page, feature, feature_key) => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat page={page} store={shared_store()} />);
    await waitFor(() => expect(screen.getByRole("switch", { name: `${feature} sticky target` }).getAttribute("aria-checked")).toBe("true"));
    __bridge.invoke.mockClear();
    fireEvent.click(screen.getByRole("switch", { name: `${feature} sticky target` }));

    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {

      patch: { universal: { combat_v2: { [feature_key]: { targeting: { sticky: false } } } } },

    }));

    __bridge.invoke.mockClear();
    expect(screen.queryByLabelText(`${feature} switch threshold`)).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: `Show ${feature} Targeting Details` }));
    expect(screen.getByLabelText(`${feature} switch threshold`)).not.toBeNull();
    expect(screen.getByLabelText(`${feature} switch delay`)).not.toBeNull();
    expect(screen.getByLabelText(`${feature} FOV break delay`)).not.toBeNull();
    expect(screen.getByLabelText(`${feature} occlusion break delay`)).not.toBeNull();

    fireEvent.change(screen.getByLabelText(`${feature} switch threshold`), { target: { value: "30" } });
    fireEvent.change(screen.getByLabelText(`${feature} switch delay`), { target: { value: "125" } });
    fireEvent.change(screen.getByLabelText(`${feature} FOV break delay`), { target: { value: "180" } });
    fireEvent.change(screen.getByLabelText(`${feature} occlusion break delay`), { target: { value: "90" } });
    fireEvent.click(screen.getByRole("switch", { name: `${feature} don't reacquire` }));

    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {

      patch: {

        universal: {

          combat_v2: {

            [feature_key]: {

              targeting: {

                break_dwell_ms: 180,
                dont_reacquire: true,
                occlusion_break_ms: 90,
                switch_dwell_ms: 125,
                switch_margin: 0.3,

              },

            },

          },

        },

      },

    }));

    fireEvent.click(screen.getByRole("button", { name: `Hide ${feature} Targeting Details` }));
    expect(screen.getByRole("button", { name: `Show ${feature} Targeting Details` }).getAttribute("aria-expanded")).toBe("false");

  });

  it("keeps runtime and unrelated tuning internals hidden", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat store={shared_store()} />);
    await waitFor(() => expect(screen.getByRole("switch", { name: "Aimbot enabled" })).not.toBeNull());
    expect(screen.queryByText("Runtime")).toBeNull();
    expect(screen.getByRole("button", { name: "Show Aimbot Targeting Details" })).not.toBeNull();
    expect(screen.queryByLabelText("Aimbot switch threshold")).toBeNull();
    expect(screen.queryByLabelText("Aimbot horizontal lead")).toBeNull();
    expect(screen.queryByLabelText("Aimbot confidence gate")).toBeNull();

  });

});
