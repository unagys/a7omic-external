import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Profiler } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { app_state, settings_snapshot, settings_store } from "../../../../../src/lib/settings/__store";
import { __universal_defaults, type fastflag_state } from "../../../../../src/lib/__universal";
import { __universal_fastflags as __UniversalFastFlags } from "../../../../../src/landing/games/universal/__fastflags";

const __bridge = vi.hoisted(() => ({
  mode: "template" as "app" | "native" | "template"
}));

const __events = vi.hoisted(() => ({
  listeners: new Map<string, (event: { payload: unknown }) => void>()
}));

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => __bridge.mode
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, callback: (event: { payload: unknown }) => void) => {

    __events.listeners.set(name, callback);

    return () => __events.listeners.delete(name);

  })
}));

function settings_snapshot(fps_boost = false): settings_snapshot {

  const universal = structuredClone(__universal_defaults);

  universal.fastflags.fps_boost = fps_boost;

  return {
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
      settings: { universal },
      target_generation: "fastflag-test-session",
      target_version: "version-test"
    } as app_state
  };

}

function create_store(snapshot: settings_snapshot) {

  const update       = vi.fn().mockResolvedValue({ error: null, state: snapshot.state, status: "saved" });
  const queue_slider = vi.fn();
  const listeners    = new Set<() => void>();
  const store = {

    flush_slider: vi.fn().mockResolvedValue(undefined),
    get_snapshot: () => snapshot,
    queue_slider,
    retry: vi.fn().mockResolvedValue(undefined),
    start: vi.fn().mockResolvedValue(undefined),
    stop: vi.fn(),
    subscribe: (listener: () => void) => {

      listeners.add(listener);
      return () => {

        listeners.delete(listener);

      };

    },
    update

  } satisfies settings_store;

  function publish(next: settings_snapshot) {

    snapshot = next;
    for (const listener of listeners) listener();

  }

  return { publish, queue_slider, store, update };

}

function runtime_state(overrides: Partial<fastflag_state> = {}): fastflag_state {

  return {
    actions: [],
    assets_ready: true,
    last_error: null,
    live_supported: true,
    presets: [],
    rollback_status: "idle",
    status: "idle",
    target_version: "version-test",
    updated_at_ms: 1,
    ...overrides
  };

}

describe("Universal FastFlags", () => {

  it("skips runtime-only store commits and applies settings and errors immediately", () => {

    const { publish, store } = create_store(settings_snapshot());
    let commits              = 0;

    render(
      <Profiler
        id="fastflags"
        onRender={() => {

          commits += 1;

        }}
      >
        <__UniversalFastFlags store={store} />
      </Profiler>
    );
    commits = 0;
    for (let index = 0; index < 100; index += 1) {
      act(() => {

        const current = store.get_snapshot();

        publish({
          ...current,
          revision: index + 2,
          state: { ...current.state!, state_revision: index + 2, error: `runtime ${index}` }
        });

      });
    }
    expect(commits).toBe(0);
    act(() => publish(settings_snapshot(true)));
    expect(screen.getByRole("switch", { name: "FPS Boost enabled" })).toBeChecked();
    act(() => publish({ ...store.get_snapshot(), error: "save failed" }));
    expect(screen.getByText("save failed")).toBeInTheDocument();

  });

  afterEach(cleanup);

  beforeEach(() => {

    __bridge.mode = "template";
    __events.listeners.clear();

  });

  it("writes every Universal preset and dynamic value through the shared settings owner", () => {

    const { queue_slider, store, update } = create_store(settings_snapshot());

    render(<__UniversalFastFlags store={store} />);

    for (const label of [
      "FPS Boost",
      "Gray Sky",
      "Lag Ball",
      "Disable Shadows",
      "Ping Boost",
      "Low Quality",
      "Display Roblox FPS",
      "FPS + Ping Boost Streamable"
    ])
      fireEvent.click(screen.getByRole("switch", { name: `${label} enabled` }));

    expect(update).toHaveBeenCalledTimes(8);
    expect(update).toHaveBeenCalledWith({ universal: { fastflags: { fps_boost: true } } });
    expect(update).toHaveBeenCalledWith({ universal: { fastflags: { fps_ping_boost_streamable: true } } });

    fireEvent.change(screen.getByRole("slider", { name: "Disable Shadows Value" }), { target: { value: "7" } });
    fireEvent.change(screen.getByRole("slider", { name: "Low Quality Value" }), { target: { value: "88" } });

    expect(queue_slider).toHaveBeenCalledWith({ universal: { fastflags: { disable_shadows_value: 7 } } });
    expect(queue_slider).toHaveBeenCalledWith({ universal: { fastflags: { low_quality_value: 88 } } });

  });

  it("locks unsupported presets but still lets an enabled preset be restored", async () => {

    __bridge.mode = "native";
    const { store, update } = create_store(settings_snapshot(true));

    render(<__UniversalFastFlags store={store} />);
    await waitFor(() => expect(__events.listeners.has("app://fastflags-state")).toBe(true));

    act(() =>
      __events.listeners.get("app://fastflags-state")?.({
        payload: runtime_state({
          live_supported: false,
          status: "unsupported_version"
        })
      })
    );

    expect(screen.getByRole("switch", { name: "Gray Sky enabled" })).toBeDisabled();
    expect(screen.getByRole("switch", { name: "FPS Boost enabled" })).toBeEnabled();
    fireEvent.click(screen.getByRole("switch", { name: "FPS Boost enabled" }));
    expect(update).toHaveBeenCalledWith({ universal: { fastflags: { fps_boost: false } } });

  });

  it("shows verified runtime application status", async () => {

    __bridge.mode = "native";
    const { store } = create_store(settings_snapshot(true));

    render(<__UniversalFastFlags store={store} />);
    await waitFor(() => expect(__events.listeners.has("app://fastflags-state")).toBe(true));

    act(() =>
      __events.listeners.get("app://fastflags-state")?.({
        payload: runtime_state({
          presets: [
            {
              applied: true,
              enabled: true,
              error: null,
              file: "fps.json",
              key: "fps_boost",
              name: "FPS Boost",
              preset: "fps_boost"
            }
          ],
          status: "applied"
        })
      })
    );

    expect(screen.getByText("Applied")).toBeInTheDocument();
    expect(screen.getByText(/Apply the bundled frame-rate preset\. Applied and verified/)).toBeInTheDocument();

  });

});
