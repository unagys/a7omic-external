import { Profiler } from "react";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  create_settings_port,
  type app_state,
  type settings_snapshot,
  type settings_store
} from "../../../../../src/lib/settings/__store";
import type { universal_state } from "../../../../../src/lib/__universal";
import { __universal_combat as __UniversalCombat } from "../../../../../src/landing/games/universal/__combat";
import { __universal_player as __UniversalPlayer } from "../../../../../src/landing/games/universal/player/__player";
import { __universal_world as __UniversalWorld } from "../../../../../src/landing/games/universal/world/__world";
import { __universal_utilities as __UniversalUtilities } from "../../../../../src/landing/games/universal/__utilities";

const __bridge = vi.hoisted(() => ({
  mode: "template" as "template" | "native",
  invoke: vi.fn(),
  listeners: new Map<string, (event: { payload: unknown }) => void>()
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, listener: (event: { payload: unknown }) => void) => {

    __bridge.listeners.set(name, listener);
    return () => __bridge.listeners.delete(name);

  })
}));

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => __bridge.mode,
  invoke_backend: __bridge.invoke
}));

async function create_store() {

  let snapshot: settings_snapshot = {
    error: null,
    loading: false,
    pending_fields: [],
    revision: 1,
    save_state: "idle",
    state: await create_settings_port().get_state()
  };

  const listeners = new Set<() => void>();
  const store: settings_store = {

    flush_slider: async () => undefined,
    get_snapshot: () => snapshot,
    queue_slider: () => undefined,
    retry: async () => undefined,
    start: async () => undefined,
    stop: () => undefined,
    subscribe(listener) {

      listeners.add(listener);
      return () => {

        listeners.delete(listener);

      };

    },
    update: async () => ({ error: null, state: snapshot.state, status: "saved" })

  };

  function emit(patch: Partial<settings_snapshot>) {

    snapshot = { ...snapshot, ...patch };
    for (const listener of listeners) listener();

  }

  return { emit, store };

}

const __panels = [__UniversalCombat, __UniversalPlayer, __UniversalWorld, __UniversalUtilities];

describe("Universal panel subscriptions", () => {

  beforeEach(() => {

    __bridge.mode = "template";
    __bridge.listeners.clear();
    __bridge.invoke.mockReset();

  });

  afterEach(cleanup);

  it.each(__panels.map((panel) => [panel.name, panel] as const))(
    "%s skips 100 unrelated state events and immediately renders errors, epoch changes, and resets",
    async (_name, __Panel) => {

      const { emit, store } = await create_store();
      const commits         = vi.fn();

      await act(async () =>
        render(
          <Profiler id="panel" onRender={commits}>
            <__Panel store={store} />
          </Profiler>
        )
      );
      commits.mockClear();
      for (let index = 0; index < 100; index += 1) {
        const state = store.get_snapshot().state!;
        act(() => emit({ state: { ...state, state_revision: state.state_revision + 1, menu_open: !state.menu_open } }));
      }
      expect(commits).toHaveBeenCalledTimes(0);
      act(() => emit({ error: "Subscription test error" }));
      expect(screen.getByText("Subscription test error")).toBeInTheDocument();
      expect(commits.mock.calls.length).toBeGreaterThan(0);
      commits.mockClear();
      act(() => emit({ state: { ...store.get_snapshot().state!, state_epoch: "new-epoch" } }));
      expect(commits.mock.calls.length).toBeGreaterThan(0);
      commits.mockClear();
      act(() => emit({ state: null }));
      expect(commits.mock.calls.length).toBeGreaterThan(0);

    }
  );

  it.each(__panels.map((panel) => [panel.name, panel] as const))(
    "%s renders its settings branch immediately",
    async (_name, __Panel) => {

      const { emit, store } = await create_store();
      const commits         = vi.fn();

      await act(async () =>
        render(
          <Profiler id="panel" onRender={commits}>
            <__Panel store={store} />
          </Profiler>
        )
      );
      commits.mockClear();
      const state     = store.get_snapshot().state!;
      const universal = state.settings.universal;
      const next      =
        __Panel === __UniversalCombat
          ? { ...universal, combat_v2: { ...universal.combat_v2, runtime_mode: "shadow" as const } }
          : __Panel === __UniversalPlayer
            ? {
                ...universal,
                player_mods: { ...universal.player_mods, walkspeed: { ...universal.player_mods.walkspeed, value: 30 } }
              }
            : __Panel === __UniversalWorld
              ? { ...universal, world: { ...universal.world, time: { ...universal.world.time, value: 10 } } }
              : {
                  ...universal,
                  utilities: { ...universal.utilities, target_hud_enabled: !universal.utilities.target_hud_enabled }
                };

      act(() => emit({ state: { ...state, settings: { ...state.settings, universal: next } } as app_state }));
      expect(commits.mock.calls.length).toBeGreaterThan(0);

    }
  );

  it("publishes Player runtime errors without a settings revision", async () => {

    const { emit, store } = await create_store();

    await act(async () => render(<__UniversalPlayer store={store} />));
    const state = store.get_snapshot().state!;
    act(() =>
      emit({
        state: { ...state, player_mods_state: { ...state.player_mods_state, last_error: "Movement write failed" } }
      })
    );
    expect(screen.getByText("Movement write failed")).toBeInTheDocument();

  });

  it.each(["combat", "world", "utilities"])(
    "%s consumes 100 fresh runtime receipts without timestamp-only commits",
    async (kind) => {

      const { emit, store } = await create_store();
      const state           = store.get_snapshot().state!;
      emit({
        state: {
          ...state,
          connection: "attached",
          selected_game: "universal",
          profile_status: "active",
          target_generation: "runtime-test"
        }
      });
      __bridge.mode = "native";
      const receipt = {

        active: true,
        combat_v2_capabilities: { camera_read: true, camera_write: true, relative_mouse: true },
        silent_aim_restore_error: null,
        silent_aim_status: "armed",
        freecam: { active: true, cleanup_pending: false, error: null, position: { x: 1, y: 2, z: 3 }, revision: 1 },
        session_tools: {
          auto_clicker: { error: null, status: "waiting", submitted: 0, sequence: 1 },
          anti_afk: { error: null, status: "waiting", submitted: 0, sequence: 1 },
          macro_recorder: { error: null, status: "empty", events: 0, duration_ms: 0, submitted: 0 }
        },
        updated_at_ms: 1

      } as universal_state;
      __bridge.invoke.mockResolvedValue(receipt);
      const commits = vi.fn();

      await act(async () =>
        render(
          <Profiler id="runtime" onRender={commits}>
            {kind === "combat" ? (
              <__UniversalCombat page="universal_silent_aim" store={store} />
            ) : kind === "world" ? (
              <__UniversalWorld page="universal_camera" store={store} />
            ) : (
              <__UniversalUtilities page="universal_automation" store={store} />
            )}
          </Profiler>
        )
      );
      const receive = __bridge.listeners.get("app://universal-state")!;
      expect(receive).toBeDefined();
      commits.mockClear();
      for (let index = 0; index < 100; index += 1) {
        const next = structuredClone(receipt);
        next.updated_at_ms = index + 2;
        next.freecam!.position!.x = index + 10;
        next.freecam!.revision = index + 2;
        next.session_tools!.auto_clicker.sequence = index + 2;
        act(() => receive({ payload: next }));
      }
      expect(commits).toHaveBeenCalledTimes(0);
      const changed = {

        ...structuredClone(receipt),
        updated_at_ms: 100,
        silent_aim_restore_error: "Runtime receipt changed",
        input_block_reason: "Runtime receipt changed",
        freecam: { ...receipt.freecam!, error: "Runtime receipt changed" },
        session_tools: {
          ...receipt.session_tools!,
          auto_clicker: { ...receipt.session_tools!.auto_clicker, error: "Runtime receipt changed" }
        }

      };
      act(() => receive({ payload: changed }));
      expect(commits).toHaveBeenCalledTimes(0);
      expect(screen.queryByText("Runtime receipt changed")).not.toBeInTheDocument();
      act(() => receive({ payload: { ...changed, updated_at_ms: 102 } }));
      expect(commits.mock.calls.length).toBeGreaterThan(0);
      if (kind === "utilities") expect(screen.getByTitle("Runtime receipt changed")).toBeInTheDocument();
      else expect(screen.getAllByText("Runtime receipt changed").length).toBeGreaterThan(0);

    }
  );

});
