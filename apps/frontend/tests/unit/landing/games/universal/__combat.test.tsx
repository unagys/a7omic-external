import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  create_settings_port,
  create_settings_store,
  type app_state as settings_app_state,
  type settings_store
} from "../../../../../src/lib/settings/__store";
import { __universal_defaults, type universal_state } from "../../../../../src/lib/__universal";
import { __universal_combat as __UniversalCombat } from "../../../../../src/landing/games/universal/__combat";

const __bridge = vi.hoisted(() => ({
  invoke: vi.fn(),
  mode: "native" as "app" | "native" | "template"
}));

const __events = vi.hoisted(() => ({
  errors: new Map<string, Error>(),
  listeners: new Map<string, (event: { payload: unknown }) => void>()
}));

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => __bridge.mode,
  invoke_backend: __bridge.invoke
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, callback: (event: { payload: unknown }) => void) => {

    const error = __events.errors.get(name);

    if (error) throw error;

    __events.listeners.set(name, callback);

    return () => __events.listeners.delete(name);

  })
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
    visibility: true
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
  wallcheck_supported: true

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

  return structuredClone({
    connection: "attached",
    profile_error: null,
    profile_status: "active",
    selected_game: "universal",
    settings: { universal: __universal_defaults },
    settings_revision: 1,
    state_epoch: "test",
    state_revision: 1,
    target_generation: "combat-session-one",
    target_pid: 7
  }) as settings_app_state;

}

function deferred<value_type>() {

  let resolve!: (value: value_type) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<value_type>((next, fail) => {

    resolve = next;
    reject = fail;

  });

  return { promise, reject, resolve };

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
    __events.errors.clear();
    __events.listeners.clear();

  });

  it("keeps every core control editable for the active Universal session", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    const on_hotkey_change = vi.fn();
    const { rerender }     = render(
      <__UniversalCombat on_hotkey_change={on_hotkey_change} store={shared_store()} page="universal_aimbot" />
    );
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("get_app_state"));

    const __aimbot_binding = screen.getByLabelText("Aimbot binding controls");

    expect(screen.queryByRole("button", { name: /Aimbot keybind:/ })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Aimbot keybind settings" }));
    expect(__aimbot_binding.contains(screen.getByRole("button", { name: /Aimbot keybind:/ }))).toBe(true);
    expect(__aimbot_binding.contains(screen.getByRole("button", { name: "Aimbot activation" }))).toBe(true);
    expect(__aimbot_binding.contains(screen.getByRole("button", { name: "Aimbot notifications" }))).toBe(true);
    expect(__aimbot_binding.contains(screen.getByRole("switch", { name: "Aimbot enabled" }))).toBe(true);
    expect(screen.getByRole("button", { name: "Aimbot notifications" })).toHaveClass("size-8", "rounded-lg");
    expect(screen.getByRole("button", { name: "Aimbot activation" })).toHaveClass("rounded-lg");
    expect(screen.getByRole("button", { name: /Aimbot keybind:/ })).toHaveClass("rounded-l-lg");
    expect(screen.getByRole("button", { name: "Clear Aimbot keybind" })).toHaveClass("rounded-r-lg");
    expect((screen.getByRole("button", { name: /Aimbot keybind:/ }) as HTMLButtonElement).disabled).toBe(false);
    expect((screen.getByRole("switch", { name: "Aimbot team check" }) as HTMLButtonElement).disabled).toBe(false);
    expect((screen.getByLabelText("Aimbot sensitivity") as HTMLInputElement).disabled).toBe(false);
    expect((screen.getByLabelText("Aimbot smoothness X") as HTMLInputElement).disabled).toBe(false);
    expect((screen.getByLabelText("Aimbot FOV radius") as HTMLInputElement).disabled).toBe(false);
    expect((screen.getByRole("switch", { name: "Aimbot ignore friends" }) as HTMLButtonElement).disabled).toBe(false);
    expect((screen.getByLabelText("Aimbot FOV thickness") as HTMLInputElement).disabled).toBe(false);
    expect(screen.queryByRole("switch", { name: "Aimbot deadzone" })).toBeNull();
    const __prediction_group = screen.getByText("Prediction").closest("section")!;

    expect(within(__prediction_group).getByText("Enabled")).not.toBeNull();
    expect(__prediction_group.querySelector(":scope > div > [role='switch']")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: /Aimbot keybind:/ }));
    fireEvent.keyDown(window, { code: "KeyK", key: "k" });
    expect(on_hotkey_change).toHaveBeenCalledWith("aimbot", 75);
    expect(__bridge.invoke.mock.calls.some(([command]) => command === "update_settings")).toBe(false);

    rerender(<__UniversalCombat store={shared_store()} page="universal_silent_aim" />);

    expect(
      screen
        .getByLabelText("Silent Aim binding controls")
        .contains(screen.getByRole("switch", { name: "Silent Aim enabled" }))
    ).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Silent Aim keybind settings" }));
    expect((screen.getByRole("button", { name: /Silent Aim keybind:/ }) as HTMLButtonElement).disabled).toBe(false);
    expect((screen.getByRole("switch", { name: "Silent Aim team check" }) as HTMLButtonElement).disabled).toBe(false);
    expect((screen.getByRole("switch", { name: "Silent Aim prediction" }) as HTMLButtonElement).disabled).toBe(false);
    expect((screen.getByRole("switch", { name: "Silent Aim ignore friends" }) as HTMLButtonElement).disabled).toBe(
      false
    );
    expect((screen.getByLabelText("Silent Aim FOV thickness") as HTMLInputElement).disabled).toBe(false);
    expect((screen.getByLabelText("Silent Aim hit chance") as HTMLInputElement).disabled).toBe(false);

    rerender(<__UniversalCombat store={shared_store()} page="universal_trigger_bot" />);

    expect(
      screen
        .getByLabelText("Trigger Bot binding controls")
        .contains(screen.getByRole("switch", { name: "Trigger Bot enabled" }))
    ).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Trigger Bot keybind settings" }));
    expect((screen.getByRole("button", { name: /Trigger Bot keybind:/ }) as HTMLButtonElement).disabled).toBe(false);
    expect((screen.getByLabelText("Trigger Bot delay") as HTMLInputElement).disabled).toBe(false);
    expect((screen.getByLabelText("Trigger Bot FOV") as HTMLInputElement).disabled).toBe(false);
    expect((screen.getByRole("switch", { name: "Trigger Bot ignore friends" }) as HTMLButtonElement).disabled).toBe(
      false
    );
    expect(screen.queryByRole("switch", { name: "Trigger Bot require ADS" })).toBeNull();

  });

  it.each([
    ["native", false],
    ["app", true]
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
    await waitFor(() =>
      expect(screen.getByRole("switch", { name: "Aimbot enabled" }).getAttribute("aria-checked")).toBe(String(enabled))
    );
    __bridge.invoke.mockClear();
    fireEvent.click(screen.getByRole("switch", { name: "Aimbot enabled" }));

    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: {
          universal: {
            combat_v2: {
              aimbot: { binding: { enabled: !enabled } },
              runtime_mode: "v2"
            }
          }
        }
      })
    );

  });

  it.each([
    ["get_app_state", "Combat settings could not be loaded", "authentication expired"],
    ["get_universal_state", "Universal runtime is unavailable", "runtime state failed"]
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

  it("invalidates combat immediately when panic clears the active profile", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat store={shared_store()} />);
    const controls = screen.getByLabelText("Universal combat controls");

    await waitFor(() => expect(controls).not.toBeDisabled());
    await waitFor(() => expect(__events.listeners.has("app://universal-state")).toBe(true));
    const old_runtime_listener = __events.listeners.get("app://universal-state");
    const stopped              = app_state();

    stopped.connection = "stopped";
    stopped.profile_status = "idle";
    stopped.selected_game = null;
    stopped.state_revision = 2;
    stopped.target_generation = null;
    stopped.target_pid = null;
    act(() => __events.listeners.get("app://state")?.({ payload: stopped }));
    expect(controls).toBeDisabled();

    act(() => old_runtime_listener?.({ payload: __runtime_ready }));
    expect(controls).toBeDisabled();

  });

  it("rejects retired fetches and events after the target generation changes", async () => {

    const __state        = app_state();
    const first_request  = deferred<universal_state>();
    const next_request   = deferred<universal_state>();
    let runtime_requests = 0;

    __bridge.invoke.mockImplementation((command: string) => {

      if (command === "get_app_state") return Promise.resolve(structuredClone(__state));
      if (command === "get_universal_state")
        return ++runtime_requests === 1 ? first_request.promise : next_request.promise;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat store={shared_store()} />);
    const controls = screen.getByLabelText("Universal combat controls");

    await waitFor(() => expect(runtime_requests).toBe(1));
    await waitFor(() => expect(__events.listeners.has("app://universal-state")).toBe(true));
    const old_runtime_listener = __events.listeners.get("app://universal-state");
    const next                 = app_state();

    next.state_revision = 2;
    next.target_generation = "combat-session-two";
    act(() => __events.listeners.get("app://state")?.({ payload: next }));
    await waitFor(() => expect(runtime_requests).toBe(2));
    expect(controls).toBeDisabled();

    await act(async () => {

      first_request.resolve(__runtime_ready);
      await first_request.promise;

    });
    act(() => old_runtime_listener?.({ payload: __runtime_ready }));
    expect(controls).toBeDisabled();

    await act(async () => {

      next_request.resolve(__runtime_ready);
      await next_request.promise;

    });
    await waitFor(() => expect(controls).not.toBeDisabled());

  });

  it("keeps a newer runtime event when the initial same-session fetch resolves late", async () => {

    const __state = app_state();
    const request = deferred<universal_state>();

    __bridge.invoke.mockImplementation((command: string) => {

      if (command === "get_app_state") return Promise.resolve(structuredClone(__state));
      if (command === "get_universal_state") return request.promise;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat page="universal_silent_aim" store={shared_store()} />);
    await waitFor(() => expect(__events.listeners.has("app://universal-state")).toBe(true));
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("get_universal_state"));

    act(() =>
      __events.listeners.get("app://universal-state")?.({ payload: { ...__runtime_ready, updated_at_ms: 20 } })
    );
    await screen.findByText("Ready");

    await act(async () => {

      request.resolve({ ...__runtime_ready, active: false, silent_aim_status: "disabled", updated_at_ms: 10 });
      await request.promise;

    });
    expect(screen.getByText("Ready")).toBeInTheDocument();
    expect(screen.queryByText("Off")).toBeNull();

  });

  it("keeps a newer runtime event when the initial same-session fetch rejects late", async () => {

    const __state = app_state();
    const request = deferred<universal_state>();

    __bridge.invoke.mockImplementation((command: string) => {

      if (command === "get_app_state") return Promise.resolve(structuredClone(__state));
      if (command === "get_universal_state") return request.promise;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat page="universal_silent_aim" store={shared_store()} />);
    const controls = screen.getByLabelText("Universal combat controls");

    await waitFor(() => expect(__events.listeners.has("app://universal-state")).toBe(true));
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("get_universal_state"));
    act(() =>
      __events.listeners.get("app://universal-state")?.({ payload: { ...__runtime_ready, updated_at_ms: 20 } })
    );
    await waitFor(() => expect(controls).not.toBeDisabled());

    await act(async () => {

      request.reject(new Error("old runtime fetch failed"));
      await request.promise.catch(() => undefined);

    });
    expect(controls).not.toBeDisabled();
    expect(screen.getByText("Ready")).toBeInTheDocument();
    expect(screen.queryByText("Universal runtime is unavailable")).toBeNull();

  });

  it("starts bounded runtime polling when the native listener cannot register", async () => {

    vi.useFakeTimers();
    const __state = app_state();

    __events.errors.set("app://universal-state", new Error("runtime listener unavailable"));
    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat store={shared_store()} />);
    await act(async () => undefined);
    const initial = __bridge.invoke.mock.calls.filter(([command]) => command === "get_universal_state").length;

    expect(initial).toBeGreaterThan(0);
    await act(async () => {

      await vi.advanceTimersByTimeAsync(1_000);

    });
    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "get_universal_state").length).toBeGreaterThan(
      initial
    );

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
    await waitFor(() =>
      expect(screen.getByRole("switch", { name: "Aimbot enabled" }).getAttribute("aria-checked")).toBe("true")
    );

    fireEvent.change(screen.getByLabelText("Aimbot sensitivity"), { target: { value: "1.8" } });
    fireEvent.click(screen.getByRole("switch", { name: "Aimbot team check" }));

    await waitFor(
      () => expect(__bridge.invoke.mock.calls.filter(([command]) => command === "update_settings")).toHaveLength(1),
      { timeout: 3_000 }
    );
    const __update = __bridge.invoke.mock.calls.find(([command]) => command === "update_settings");

    expect(__update?.[1]).toEqual({
      patch: {
        universal: {
          combat_v2: {
            aimbot: {
              output: { sensitivity: 1.8 },
              targeting: { team_check: false }
            },
            runtime_mode: "v2"
          }
        }
      }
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

    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: { universal: { combat_v2: { aimbot: { output: { sensitivity: 2.4 } }, runtime_mode: "v2" } } }
      })
    );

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
    await waitFor(() =>
      expect(screen.getByRole("switch", { name: "Aimbot team check" }).getAttribute("aria-checked")).toBe("true")
    );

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
    const __initial_runtime  = __bridge.invoke.mock.calls.filter(
      ([command]) => command === "get_universal_state"
    ).length;

    await act(async () => {

      vi.advanceTimersByTime(1_000);
      await Promise.resolve();

    });

    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "get_app_state").length).toBeGreaterThan(
      __initial_settings
    );
    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "get_universal_state").length).toBeGreaterThan(
      __initial_runtime
    );

  });

  it.each([
    [
      "universal_aimbot",
      [
        "Aimbot aim type",
        "Aimbot target part",
        "Aimbot distance",
        "Aimbot sensitivity",
        "Aimbot team check",
        "Aimbot visibility check",
        "Aimbot alive check",
        "Aimbot sticky aim",
        "Aimbot FOV",
        "Aimbot FOV radius",
        "Aimbot show FOV",
        "Aimbot smoothing",
        "Aimbot smoothness X",
        "Aimbot smoothness Y",
        "Aimbot prediction",
        "Aimbot auto prediction",
        "Aimbot prediction X",
        "Aimbot prediction Y"
      ]
    ],
    [
      "universal_silent_aim",
      [
        "Silent Aim target part",
        "Silent Aim target priority",
        "Silent Aim max distance",
        "Silent Aim FOV",
        "Silent Aim FOV radius",
        "Silent Aim show FOV",
        "Silent Aim FOV thickness",
        "Silent Aim FOV opacity",
        "Silent Aim team check",
        "Silent Aim visibility check",
        "Silent Aim alive check",
        "Silent Aim ignore friends",
        "Silent Aim prediction",
        "Silent Aim auto prediction",
        "Silent Aim prediction X",
        "Silent Aim prediction Y",
        "Silent Aim velocity compensation",
        "Silent Aim ping compensation",
        "Silent Aim lock target",
        "Silent Aim target switch delay",
        "Silent Aim prediction point"
      ]
    ],
    [
      "universal_trigger_bot",
      [
        "Trigger Bot delay",
        "Trigger Bot click duration",
        "Trigger Bot hit chance",
        "Trigger Bot max distance",
        "Trigger Bot target part",
        "Trigger Bot FOV",
        "Trigger Bot team check",
        "Trigger Bot visibility check",
        "Trigger Bot alive check",
        "Trigger Bot ignore friends"
      ]
    ]
  ] as const)("renders the complete %s control inventory", async (page, labels) => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat page={page} store={shared_store()} />);
    await waitFor(() => expect(screen.getByLabelText(labels[0])).not.toBeNull());

    for (const label of labels) expect(screen.getByLabelText(label)).not.toBeNull();

  });

  it("keeps the approved Aimbot dropdown options exact", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat page="universal_aimbot" store={shared_store()} />);
    await waitFor(() => expect(screen.getByRole("button", { name: "Aimbot aim type" })).not.toBeNull());

    for (const [label, options] of [
      ["Aimbot aim type", ["Camera", "Mouse"]],
      ["Aimbot target part", ["Closest Part", "Head", "Root", "Lower Torso", "Upper Torso"]]
    ] as const) {
      fireEvent.click(screen.getByRole("button", { name: label }));
      const __menu = screen.getByRole("listbox", { name: `${label} options` });

      expect(
        within(__menu)
          .getAllByRole("option")
          .map((option) => option.getAttribute("aria-label"))
      ).toEqual(options);
      if (label === "Aimbot aim type") {
        expect((within(__menu).getByRole("option", { name: "Camera" }) as HTMLButtonElement).disabled).toBe(false);
        expect((within(__menu).getByRole("option", { name: "Mouse" }) as HTMLButtonElement).disabled).toBe(false);
        expect(within(__menu).queryByText(/capabilit.*unavailable/i)).toBeNull();
      }
      fireEvent.pointerDown(document.body);
    }

  });

  it.each([
    ["universal_aimbot", "Aimbot", "aimbot", false],
    ["universal_silent_aim", "Silent Aim", "silent", true]
  ] as const)(
    "shows existing out-of-menu values without rewriting %s",
    async (page, feature, feature_key, priority_visible) => {

      const __state = app_state();

      __state.settings.universal.combat_v2[feature_key].targeting.fixed_part = "left_hand";
      __state.settings.universal.combat_v2[feature_key].targeting.hit_part_mode = "fixed";
      __state.settings.universal.combat_v2[feature_key].targeting.priority = "composite";
      __bridge.invoke.mockImplementation(async (command: string) => {

        if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
        if (command === "get_universal_state") return __runtime_ready;
        throw new Error(`unexpected command ${command}`);

      });

      render(<__UniversalCombat page={page} store={shared_store()} />);
      await waitFor(() =>
        expect(screen.getByRole("button", { name: `${feature} target part` }).textContent).toContain(
          "Left Hand (Existing)"
        )
      );
      if (priority_visible)
        expect(screen.getByRole("button", { name: `${feature} target priority` }).textContent).toContain(
          "Composite (Existing)"
        );
      else expect(screen.queryByRole("button", { name: `${feature} target priority` })).toBeNull();
      expect(__bridge.invoke.mock.calls.filter(([command]) => command === "update_settings")).toHaveLength(0);

    }
  );

  it.each([
    ["closest_visible_part", "Closest Visible Part (Existing)"],
    ["random_locked", "Random Locked (Existing)"]
  ] as const)("shows the existing %s mode instead of a different target part", async (hit_part_mode, value) => {

    const __state = app_state();

    __state.settings.universal.combat_v2.aimbot.targeting.fixed_part = "left_hand";
    __state.settings.universal.combat_v2.aimbot.targeting.hit_part_mode = hit_part_mode;
    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat page="universal_aimbot" store={shared_store()} />);
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Aimbot target part" }).textContent).toContain(value)
    );
    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "update_settings")).toHaveLength(0);

  });

  it.each([
    [
      "universal_aimbot",
      "Aimbot distance",
      [
        "Aimbot deadzone",
        "Aimbot dynamic FOV",
        "Aimbot reaction time",
        "Aimbot prediction strength",
        "Aimbot reacquire previous target",
        "Aimbot target priority",
        "Aimbot closest part",
        "Aimbot stickiness",
        "Aimbot target retention",
        "Aimbot target switch delay",
        "Aimbot grace period",
        "Aimbot aim speed",
        "Aimbot acceleration",
        "Aimbot easing",
        "Aimbot velocity compensation",
        "Aimbot ping compensation",
        "Aimbot airborne compensation",
        "Aimbot reacquire target",
        "Aimbot target retention radius"
      ]
    ],
    [
      "universal_silent_aim",
      "Silent Aim max distance",
      ["Silent Aim target indicator", "Silent Aim target part indicator"]
    ],
    ["universal_trigger_bot", "Trigger Bot delay", ["Trigger Bot require ADS"]]
  ] as const)("omits inactive %s placeholder controls", async (page, ready_label, labels) => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat page={page} store={shared_store()} />);
    await waitFor(() => expect(screen.getByLabelText(ready_label)).not.toBeNull());
    for (const label of labels) expect(screen.queryByLabelText(label)).toBeNull();

  });

  it("persists supported Aimbot controls through one merged combat patch", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat page="universal_aimbot" store={shared_store()} />);
    await waitFor(() => expect(screen.getByLabelText("Aimbot distance")).not.toBeNull());
    __bridge.invoke.mockClear();

    fireEvent.click(screen.getByRole("switch", { name: "Aimbot ignore friends" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: { universal: { combat_v2: { aimbot: { targeting: { ignore_friends: true } }, runtime_mode: "v2" } } }
      })
    );
    __bridge.invoke.mockClear();

    fireEvent.change(screen.getByLabelText("Aimbot distance"), { target: { value: "2400" } });
    fireEvent.change(screen.getByLabelText("Aimbot sensitivity"), { target: { value: "1.4" } });
    fireEvent.change(screen.getByLabelText("Aimbot FOV radius"), { target: { value: "300" } });
    fireEvent.change(screen.getByLabelText("Aimbot FOV thickness"), { target: { value: "2.5" } });
    fireEvent.change(screen.getByLabelText("Aimbot FOV opacity"), { target: { value: "55" } });
    fireEvent.change(screen.getByLabelText("Aimbot smoothness X"), { target: { value: "120" } });
    fireEvent.click(screen.getByRole("switch", { name: "Aimbot team check" }));

    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: {
          universal: {
            combat_v2: {
              aimbot: {
                output: {
                  sensitivity: 1.4,
                  smoothing: { response_x_ms: 120 }
                },
                targeting: {
                  fov: { opacity: 0.55, radius: 300, thickness: 2.5 },
                  range: 2400,
                  team_check: false
                }
              },
              runtime_mode: "v2"
            }
          }
        }
      })
    );

  });

  it("persists supported Silent Aim controls through one merged combat patch", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat page="universal_silent_aim" store={shared_store()} />);
    await waitFor(() => expect(screen.getByLabelText("Silent Aim target switch delay")).not.toBeNull());
    __bridge.invoke.mockClear();

    fireEvent.change(screen.getByLabelText("Silent Aim target switch delay"), { target: { value: "125" } });
    fireEvent.change(screen.getByLabelText("Silent Aim FOV thickness"), { target: { value: "2.5" } });
    fireEvent.change(screen.getByLabelText("Silent Aim FOV opacity"), { target: { value: "55" } });
    fireEvent.click(screen.getByRole("switch", { name: "Silent Aim ignore friends" }));
    fireEvent.click(screen.getByRole("switch", { name: "Silent Aim prediction point" }));

    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: {
          universal: {
            combat_v2: {
              runtime_mode: "v2",
              silent: {
                targeting: {
                  fov: { opacity: 0.55, thickness: 2.5 },
                  ignore_friends: true,
                  switch_dwell_ms: 125
                }
              }
            }
          }
        }
      })
    );
    expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
      patch: {
        universal: { combat_v2: { runtime_mode: "v2", silent: { targeting: { prediction: { debug_point: true } } } } }
      }
    });

  });

  it("persists supported Trigger Bot controls through one merged combat patch", async () => {

    const __state = app_state();

    __bridge.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state" || command === "update_settings") return structuredClone(__state);
      if (command === "get_universal_state") return __runtime_ready;
      throw new Error(`unexpected command ${command}`);

    });

    render(<__UniversalCombat page="universal_trigger_bot" store={shared_store()} />);
    await waitFor(() => expect(screen.getByLabelText("Trigger Bot delay")).not.toBeNull());
    __bridge.invoke.mockClear();

    fireEvent.change(screen.getByLabelText("Trigger Bot delay"), { target: { value: "120" } });
    fireEvent.change(screen.getByLabelText("Trigger Bot hit chance"), { target: { value: "75" } });
    fireEvent.change(screen.getByLabelText("Trigger Bot max distance"), { target: { value: "1600" } });
    fireEvent.click(screen.getByRole("switch", { name: "Trigger Bot ignore friends" }));
    fireEvent.click(screen.getByRole("switch", { name: "Trigger Bot team check" }));

    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
        patch: {
          universal: {
            combat_v2: {
              runtime_mode: "v2",
              trigger: {
                delay_max_ms: 120,
                delay_min_ms: 120,
                delay_mode: "fixed",
                fire_chance: 75,
                targeting: {
                  range: 1600,
                  ignore_friends: true
                }
              }
            }
          }
        }
      })
    );
    expect(__bridge.invoke).toHaveBeenCalledWith("update_settings", {
      patch: { universal: { combat_v2: { runtime_mode: "v2", trigger: { targeting: { team_check: false } } } } }
    });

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
    expect(screen.queryByRole("button", { name: "Show Aimbot Targeting Details" })).toBeNull();
    expect(screen.queryByLabelText("Aimbot switch threshold")).toBeNull();
    expect(screen.queryByLabelText("Aimbot horizontal lead")).toBeNull();
    expect(screen.queryByLabelText("Aimbot confidence gate")).toBeNull();

  });

});
