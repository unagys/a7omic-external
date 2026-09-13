import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Profiler } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __application_defaults, type app_state, type settings_snapshot, type settings_store } from "../lib/__settings_state";
import { __universal_defaults, type universal_state } from "../lib/__universal";
import { __UniversalSettings, type universal_settings_page } from "./__universal_settings";

const __bridge = vi.hoisted(() => ({

  invoke: vi.fn(),
  mode: "template" as "app" | "native" | "template",

}));

const __events = vi.hoisted(() => ({

  listen: vi.fn(),
  listeners: new Map<string, (event: { payload: unknown }) => void>(),

}));

vi.mock("../lib/__bridge", () => ({

  get_runtime_mode: () => __bridge.mode,
  invoke_backend: (...args: unknown[]) => __bridge.invoke(...args),

}));

vi.mock("@tauri-apps/api/event", () => ({

  listen: (...args: unknown[]) => __events.listen(...args),

}));

function create_store(state_patch: Partial<app_state> = {}) {

  let state = {

    connection: "attached",
    profile_error: null,
    profile_status: "active",
    selected_game: "universal",
    settings: {

      application: structuredClone(__application_defaults),
      universal: structuredClone(__universal_defaults),

    },
    state_epoch: "settings-test",
    state_revision: 1,
    target_generation: "settings-session-one",
    target_pid: 7,
    ...state_patch,

  } as app_state;
  let snapshot: settings_snapshot = {

    error: null,
    loading: false,
    pending_fields: [],
    revision: 1,
    save_state: "idle",
    state,

  };
  const listeners = new Set<() => void>();
  const update = vi.fn().mockResolvedValue({ error: null, state, status: "saved" });
  const store  = {

    flush_slider: vi.fn().mockResolvedValue(undefined),
    get_snapshot: () => snapshot,
    queue_slider: vi.fn(),
    retry: vi.fn().mockResolvedValue(undefined),
    start: vi.fn().mockResolvedValue(undefined),
    stop: vi.fn(),
    subscribe(listener: () => void) {

      listeners.add(listener);
      return () => listeners.delete(listener);

    },
    update,

  } satisfies settings_store;

  function install(patch: Partial<app_state>) {

    state = { ...state, ...patch, state_revision: state.state_revision + 1 };
    snapshot = { ...snapshot, revision: snapshot.revision + 1, state };
    for (const listener of listeners) listener();

  }

  return { install, store, update };

}

function render_page(page: universal_settings_page) {

  const result = create_store();

  render(<__UniversalSettings page={page} store={result.store} />);

  return result;

}

function deferred<value_type>() {

  let resolve!: (value: value_type) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<value_type>((next, fail) => {

    resolve = next;
    reject  = fail;

  });

  return { promise, reject, resolve };

}

function performance_sample(present_fps: number) {

  return {

    control: { deadline_misses: 0, p50_us: 1, p95_us: 2, p99_us: 3, samples: 1 },
    dropped_frames: 0,
    maintenance: { deadline_misses: 0, p50_us: 1, p95_us: 2, p99_us: 3, samples: 1 },
    ping_ms: 25,
    present_fps,
    present_interval: { deadline_misses: 0, p50_us: 4_166, p95_us: 4_200, p99_us: 4_300, samples: 1 },
    process_cpu: { available: true, value: 2.5 },
    process_memory_mb: { available: true, value: 120 },
    refresh_hz: 240,
    render: { deadline_misses: 0, p50_us: 1, p95_us: 2, p99_us: 3, samples: 1 },
    roblox_fps: 239.5,
    trace_enabled: false,
    updated_at_ms: present_fps,

  };

}

function runtime_state(updated_at_ms = 1): universal_state & { esp_players: number; exact_players: number; updated_at_ms: number; world_snapshot: { age_ms: number; generation: number; player_count: number; sampled_at_ms: number } } {

  return {

    active: true,
    combat_v2_capabilities: {

      camera_read: false,
      camera_write: false,
      precise_parts: false,
      primitive_read: false,
      primitive_write: false,
      relative_mouse: false,
      trajectory: false,
      visibility: false,

    },
    combat_v2_dispatch: null,
    combat_v2_drop_reason: null,
    combat_v2_mode: "shadow",
    combat_v2_shadow: null,
    combat_v2_telemetry: null,
    esp_players: 3,
    exact_players: 2,
    input_allowed: true,
    silent_aim_restore_error: null,
    silent_aim_status: "disabled",
    triggerbot_status: "disabled",
    updated_at_ms,
    visibility_capability: "unsupported",
    wallcheck_supported: false,
    world_snapshot: { age_ms: 2, generation: 4, player_count: 5, sampled_at_ms: updated_at_ms - 2 },

  };

}

function expect_value(label: string, value: string) {

  const row = screen.getByText(label).parentElement?.parentElement;

  expect(row).not.toBeNull();
  expect(within(row!).getByText(value)).toBeInTheDocument();

}

describe("Universal Settings", () => {

  it.each(["general", "appearance", "overlay", "diagnostics"] as const)("skips irrelevant store commits on %s", (suffix) => {

    const { install, store } = create_store();
    let commits = 0;

    render(<Profiler id={suffix} onRender={() => { commits += 1; }}><__UniversalSettings page={`universal_settings_${suffix}`} store={store} /></Profiler>);
    commits = 0;
    for (let index = 0; index < 100; index += 1) act(() => install({ error: `runtime ${index}` }));
    expect(commits).toBe(0);
    if (suffix === "general") {
      const settings = structuredClone(store.get_snapshot().state!.settings);

      settings.application.launch.auto_attach = false;
      act(() => install({ settings }));
      expect(screen.getByRole("switch", { name: "Auto Attach" })).not.toBeChecked();
    }

  });

  it("copies current revision metadata after skipped store events", async () => {

    const { install, store } = create_store();
    const write = vi.fn().mockResolvedValue(undefined);

    vi.stubGlobal("navigator", { clipboard: { writeText: write } });
    render(<__UniversalSettings page="universal_settings_diagnostics" store={store} />);
    act(() => install({ error: "latest runtime" }));
    fireEvent.click(screen.getByRole("button", { name: "Copy Debug Info" }));
    await waitFor(() => expect(write).toHaveBeenCalledTimes(1));
    expect(JSON.parse(write.mock.calls[0]![0]).application.state_revision).toBe(store.get_snapshot().state!.state_revision);

  });

  afterEach(() => {

    cleanup();
    vi.useRealTimers();
    vi.unstubAllGlobals();

  });

  beforeEach(() => {

    __bridge.invoke.mockReset();
    __bridge.mode = "template";
    __events.listen.mockReset();
    __events.listen.mockImplementation(async (name: string, callback: (event: { payload: unknown }) => void) => {

      __events.listeners.set(name, callback);
      return () => __events.listeners.delete(name);

    });
    __events.listeners.clear();

  });

  it("renders every General control and persists supported values", () => {

    const { update } = render_page("universal_settings_general");

    for (const label of ["Menu Key", "Panic Key", "Auto Attach", "Start Minimized", "Auto Reconnect", "Performance Mode"]) {
      expect(screen.getByText(label)).toBeInTheDocument();
    }
    expect(screen.queryByRole("button", { name: /Menu Key:/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /Panic Key:/ })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Menu Key keybind settings" }));
    fireEvent.click(screen.getByRole("button", { name: "Panic Key keybind settings" }));
    expect(screen.getByRole("button", { name: /Menu Key:/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Panic Key:/ })).toBeInTheDocument();
    for (const label of ["Auto Update", "Remember Window Position", "Auto Save Settings"]) expect(screen.queryByText(label)).toBeNull();
    fireEvent.click(screen.getByRole("switch", { name: "Auto Attach" }));
    expect(update).toHaveBeenCalledWith({ application: { launch: { auto_attach: false } } });
    fireEvent.click(screen.getByRole("switch", { name: "Auto Reconnect" }));
    expect(update).toHaveBeenCalledWith({ application: { preferences: { behavior: { auto_reconnect: true } } } });

  });

  it("renders the working Appearance and Overlay controls", () => {

    const appearance = render_page("universal_settings_appearance");

    for (const label of ["UI Scale", "UI Opacity", "Motion"]) expect(screen.getAllByText(label).length).toBeGreaterThan(0);
    for (const label of ["Theme", "Accent Color", "Compact Mode"]) expect(screen.queryByText(label)).toBeNull();
    expect(screen.getByRole("button", { name: "Motion" })).toHaveTextContent("Full");
    fireEvent.click(screen.getByRole("button", { name: "Motion" }));
    fireEvent.click(screen.getByRole("option", { name: "Reduced" }));
    expect(appearance.update).toHaveBeenCalledWith({ application: { preferences: { interface: { motion: false } } } });
    const settings = structuredClone(appearance.store.get_snapshot().state!.settings);

    settings.application.preferences.interface.motion = false;
    act(() => appearance.install({ settings }));
    expect(screen.getByRole("button", { name: "Motion" })).toHaveTextContent("Reduced");
    fireEvent.click(screen.getByRole("button", { name: "Motion" }));
    fireEvent.click(screen.getByRole("option", { name: "Full" }));
    expect(appearance.update).toHaveBeenCalledWith({ application: { preferences: { interface: { motion: true } } } });
    cleanup();
    const overlay = render_page("universal_settings_overlay");

    for (const label of ["Keybind List", "FPS Counter", "Ping", "Notifications", "Target HUD", "Array List", "Damage Reticles", "Lag Notifier", "Music Player"]) expect(screen.getByText(label)).toBeInTheDocument();
    for (const label of ["Watermark", "Player Count", "Current Target", "Current Config", "Watermark Position", "Keybind List Position", "Notification Position"]) expect(screen.queryByText(label)).toBeNull();
    for (const label of ["Target HUD enabled", "Array List enabled", "Damage Reticles enabled", "Lag Notifier enabled", "Music Player enabled"]) fireEvent.click(screen.getByRole("switch", { name: label }));
    expect(overlay.update).toHaveBeenCalledWith({ universal: { utilities: { target_hud_enabled: true } } });
    expect(overlay.update).toHaveBeenCalledWith({ universal: { utilities: { array_list_enabled: true } } });
    expect(overlay.update).toHaveBeenCalledWith({ universal: { utilities: { damage_reticles_enabled: true } } });
    expect(overlay.update).toHaveBeenCalledWith({ universal: { utilities: { lag_notifier_enabled: true } } });
    expect(overlay.update).toHaveBeenCalledWith({ universal: { utilities: { music_player_enabled: true } } });

  });

  it("loads diagnostics once and exposes only published metrics", async () => {

    __bridge.mode = "native";
    const runtime = runtime_state();

    runtime.combat_v2_telemetry = {

      score: { distance: 0.25, fov: 0.5, health: 0.75, total: 1.5 },

    } as NonNullable<universal_state["combat_v2_telemetry"]>;
    __bridge.invoke.mockImplementation(async (command: string) => command === "get_runtime_performance" ? performance_sample(240) : runtime);

    render_page("universal_settings_diagnostics");
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("get_runtime_performance"));
    expect(__bridge.invoke).toHaveBeenCalledWith("get_universal_state");
    expect(screen.getByText("239.5 FPS")).toBeInTheDocument();
    expect(screen.getByText("240.0 FPS")).toBeInTheDocument();
    expect_value("CPU Usage", "2.5%");
    expect_value("Memory Usage", "120.0 MB");
    expect_value("Players Tracked", "5.0");
    expect_value("Current Target", "No target");
    expect_value("Target Part", "No target");
    for (const label of ["Visibility", "FOV Distance", "Velocity", "Prediction"]) expect_value(label, "Waiting");
    expect_value("Distance Score", "0.3");
    expect_value("ESP Eligible Players", "3.0");
    expect_value("Exact Players", "2.0");
    for (const label of ["Entities Tracked", "Objects Tracked", "Distance", "ESP Tracked", "ESP Rendered", "Objects Rendered", "Debug Mode"]) expect(screen.queryByText(label)).toBeNull();
    expect(screen.getByRole("button", { name: "Copy Debug Info" })).toBeEnabled();
    expect(screen.queryByRole("button", { name: "Open Logs" })).toBeNull();

  });

  it("keeps newer native events when the initial diagnostics request resolves late and removes listeners", async () => {

    __bridge.mode = "native";
    const performance_request = deferred<ReturnType<typeof performance_sample>>();
    const runtime_request     = deferred<universal_state>();

    __bridge.invoke.mockImplementation((command: string) => command === "get_runtime_performance" ? performance_request.promise : runtime_request.promise);
    const latest_runtime = runtime_state(241);

    latest_runtime.combat_v2_capabilities.camera_read  = true;
    latest_runtime.combat_v2_capabilities.camera_write = true;
    const view = render(<__UniversalSettings page="universal_settings_diagnostics" store={create_store().store} />);

    await waitFor(() => expect(__events.listeners.size).toBe(2));
    act(() => {

      __events.listeners.get("app://runtime-performance")?.({ payload: performance_sample(241) });
      __events.listeners.get("app://universal-state")?.({ payload: latest_runtime });

    });
    await act(async () => {

      performance_request.resolve(performance_sample(120));
      runtime_request.resolve(runtime_state(120));
      await Promise.all([performance_request.promise, runtime_request.promise]);

    });
    expect(screen.getByText("241.0 FPS")).toBeInTheDocument();
    view.unmount();
    await act(async () => undefined);
    expect(__events.listeners.size).toBe(0);

  });

  it("rejects old diagnostics fetches and events after the target generation changes", async () => {

    __bridge.mode = "native";
    const first_request  = deferred<universal_state>();
    const next_request   = deferred<universal_state>();
    let runtime_requests = 0;

    __bridge.invoke.mockImplementation((command: string) => {

      if (command === "get_runtime_performance") return Promise.resolve(performance_sample(240 + runtime_requests));
      if (command === "get_universal_state") return ++runtime_requests === 1 ? first_request.promise : next_request.promise;
      throw new Error(`unexpected command ${command}`);

    });
    const owner = create_store();

    render(<__UniversalSettings page="universal_settings_diagnostics" store={owner.store} />);
    await waitFor(() => expect(runtime_requests).toBe(1));
    await waitFor(() => expect(__events.listeners.has("app://universal-state")).toBe(true));
    const old_runtime_listener = __events.listeners.get("app://universal-state");
    const stale                = runtime_state(241);

    stale.world_snapshot.player_count = 41;
    act(() => owner.install({ target_generation: "settings-session-two" }));
    await waitFor(() => expect(runtime_requests).toBe(2));
    expect_value("Players Tracked", "Waiting");

    await act(async () => {

      first_request.resolve(stale);
      await first_request.promise;

    });
    act(() => old_runtime_listener?.({ payload: stale }));
    expect_value("Players Tracked", "Waiting");

    const current = runtime_state(242);

    current.world_snapshot.player_count = 42;
    await act(async () => {

      next_request.resolve(current);
      await next_request.promise;

    });
    await waitFor(() => expect_value("Players Tracked", "42.0"));

  });

  it("registers native listeners before taking the diagnostics snapshot", async () => {

    __bridge.mode = "native";
    const performance_listener = deferred<() => void>();
    const runtime_listener     = deferred<() => void>();

    __events.listen.mockReset();
    __events.listen
      .mockImplementationOnce(() => performance_listener.promise)
      .mockImplementationOnce(() => runtime_listener.promise);
    __bridge.invoke.mockImplementation(async (command: string) => command === "get_runtime_performance" ? performance_sample(240) : runtime_state(240));
    render_page("universal_settings_diagnostics");
    await act(async () => undefined);
    expect(__events.listen).toHaveBeenCalledTimes(2);
    expect(__bridge.invoke).not.toHaveBeenCalled();
    await act(async () => {

      performance_listener.resolve(() => undefined);
      runtime_listener.resolve(() => undefined);
      await Promise.all([performance_listener.promise, runtime_listener.promise]);

    });
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledTimes(2));

  });

  it("rejects older native diagnostics events by timestamp", async () => {

    __bridge.mode = "native";
    __bridge.invoke.mockImplementation(async (command: string) => command === "get_runtime_performance" ? performance_sample(240) : runtime_state(240));
    render_page("universal_settings_diagnostics");
    await waitFor(() => expect(screen.getByText("240.0 FPS")).toBeInTheDocument());
    act(() => {

      __events.listeners.get("app://runtime-performance")?.({ payload: performance_sample(300) });
      __events.listeners.get("app://runtime-performance")?.({ payload: performance_sample(250) });

    });
    expect(screen.getByText("300.0 FPS")).toBeInTheDocument();
    expect(screen.queryByText("250.0 FPS")).toBeNull();

  });

  it("falls back to polling when either native listener fails", async () => {

    vi.useFakeTimers();
    __bridge.mode = "native";
    __events.listen.mockReset();
    __events.listen
      .mockRejectedValueOnce(new Error("performance events unavailable"))
      .mockResolvedValueOnce(() => undefined);
    __bridge.invoke.mockImplementation(async (command: string) => command === "get_runtime_performance" ? performance_sample(240) : runtime_state(240));
    render_page("universal_settings_diagnostics");
    await act(async () => undefined);
    expect(__bridge.invoke).toHaveBeenCalledTimes(2);
    await act(async () => vi.advanceTimersByTime(1_000));
    expect(__bridge.invoke).toHaveBeenCalledTimes(4);

  });

  it("coalesces app polling while diagnostics requests are pending and stops after unmount", async () => {

    vi.useFakeTimers();
    __bridge.mode = "app";
    const first_performance  = deferred<ReturnType<typeof performance_sample>>();
    const second_performance = deferred<ReturnType<typeof performance_sample>>();
    const first_runtime      = deferred<universal_state>();
    const second_runtime     = deferred<universal_state>();
    const performance_queue  = [first_performance, second_performance];
    const runtime_queue      = [first_runtime, second_runtime];

    __bridge.invoke.mockImplementation((command: string) => {

      const next = command === "get_runtime_performance" ? performance_queue.shift() : runtime_queue.shift();

      if (!next) throw new Error(`unexpected extra diagnostics request: ${command}`);
      return next.promise;

    });
    const view = render(<__UniversalSettings page="universal_settings_diagnostics" store={create_store().store} />);

    await act(async () => undefined);
    expect(__bridge.invoke).toHaveBeenCalledTimes(2);
    act(() => vi.advanceTimersByTime(4_000));
    expect(__bridge.invoke).toHaveBeenCalledTimes(2);
    await act(async () => {

      first_performance.resolve(performance_sample(240));
      first_runtime.resolve(runtime_state());
      await Promise.all([first_performance.promise, first_runtime.promise]);

    });
    expect(__bridge.invoke).toHaveBeenCalledTimes(4);
    act(() => vi.advanceTimersByTime(4_000));
    expect(__bridge.invoke).toHaveBeenCalledTimes(4);
    view.unmount();
    await act(async () => {

      second_performance.resolve(performance_sample(241));
      second_runtime.resolve(runtime_state());
      await Promise.all([second_performance.promise, second_runtime.promise]);

    });
    act(() => vi.advanceTimersByTime(4_000));
    expect(__bridge.invoke).toHaveBeenCalledTimes(4);

  });

});
