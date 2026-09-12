import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { app_state, settings_snapshot, settings_store } from "../lib/__settings_state";
import { __universal_defaults } from "../lib/__universal";
import { __UniversalPlayer } from "./__universal_player";

const __bridge = vi.hoisted(() => ({

  invoke_backend: vi.fn(),
  mode: "template" as "app" | "native" | "template",

}));

const __events = vi.hoisted(() => ({

  listeners: new Map<string, (event: { payload: unknown }) => void>(),

}));

vi.mock("../lib/__bridge", () => ({

  get_runtime_mode: () => __bridge.mode,
  invoke_backend: __bridge.invoke_backend,

}));

vi.mock("@tauri-apps/api/event", () => ({

  listen: vi.fn(async (name: string, callback: (event: { payload: unknown }) => void) => {

    __events.listeners.set(name, callback);

    return () => __events.listeners.delete(name);

  }),

}));

const __home_state = {

  auth_active: true,
  character: { health: 82.5, humanoid: true, max_health: 100, rig: "R15", root_part: true, state: "alive" },
  player_actions: { spectate: null, track: null },
  player_roster: {

    error: null,
    generation: 8,
    players: [

      { avatar_url: null, display_name: "Zulu", distance: 90, friend: true, health: 75, life_state: "alive", max_health: 100, name: "zulu", player_generation: "41", team_name: "Blue", teammate: true, user_id: null },
      { avatar_url: null, display_name: "Alpha", distance: 30, friend: false, health: 25, life_state: "alive", max_health: 100, name: "alpha", player_generation: "40", team_name: "Red", teammate: false, user_id: 245 },

    ],
    status: "ready",
    updated_at_ms: 10,

  },
  target_generation: "session-one",

};

function settings_snapshot(): settings_snapshot {

  return {

    error: null,
    loading: false,
    pending_fields: [],
    revision: 1,
    save_state: "idle",
    state: {

      connection: "attached",
      player_mods_state: {

        camera_fov_applied: false,
        fall_guard_ready: false,
        fly_applied: false,
        foreground: true,
        jump_applied: false,
        jump_power_applied: false,
        last_error: null,
        noclip_applied: false,
        requested_jump: "disabled",
        spinbot_applied: false,
        status: "ready",
        stun_applied: false,
        updated_at_ms: 1,
        walkspeed_applied: false,
        writes: 0,

      },
      profile_error: null,
      profile_status: "active",
      selected_game: "universal",
      settings: { universal: structuredClone(__universal_defaults) },
      target_generation: "session-one",

    } as app_state,

  };

}

function create_store(initial = settings_snapshot()) {

  let snapshot       = initial;
  const listeners    = new Set<() => void>();
  const update       = vi.fn().mockResolvedValue({ error: null, state: snapshot.state, status: "saved" });
  const queue_slider = vi.fn();
  const store        = {

    flush_slider: vi.fn().mockResolvedValue(undefined),
    get_snapshot: () => snapshot,
    queue_slider,
    retry: vi.fn().mockResolvedValue(undefined),
    start: vi.fn().mockResolvedValue(undefined),
    stop: vi.fn(),
    subscribe: (listener: () => void) => {

      listeners.add(listener);

      return () => listeners.delete(listener);

    },
    update,

  } satisfies settings_store;

  function set_snapshot(next: settings_snapshot) {

    snapshot = next;
    listeners.forEach((listener) => listener());

  }

  return { queue_slider, set_snapshot, store, update };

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

describe("Universal Player", () => {

  afterEach(() => {

    cleanup();
    vi.useRealTimers();

  });

  beforeEach(() => {

    __bridge.mode = "template";
    __bridge.invoke_backend.mockReset();
    __events.listeners.clear();
    const actions = { spectate: null as string | null, track: null as string | null };

    __bridge.invoke_backend.mockImplementation((command: string, args?: { action?: "spectate" | "track"; enabled?: boolean; player?: { name: string; user_id: number | null } }) => {

      if (command === "get_v2_home_state") return Promise.resolve(__home_state);
      if (command === "set_v2_player_action" && args?.action) {

        actions[args.action] = args.enabled ? String(args.player?.user_id ?? args.player?.name) : null;

        return Promise.resolve({ ...actions });

      }

      return Promise.reject(new Error(`unexpected command ${command}`));

    });
    Object.defineProperty(navigator, "clipboard", {

      configurable: true,
      value: { writeText: vi.fn().mockResolvedValue(undefined) },

    });

  });

  it("restores every supported movement override with one atomic settings patch", () => {

    const snapshot = settings_snapshot();

    snapshot.state!.settings.universal.player_mods.walkspeed.binding.enabled  = true;
    snapshot.state!.settings.universal.player_mods.jump_power.binding.enabled = true;
    snapshot.state!.settings.universal.player_mods.fly.binding.enabled        = true;
    snapshot.state!.settings.universal.player_mods.noclip.enabled             = true;
    const { store, update } = create_store(snapshot);

    render(<__UniversalPlayer page="universal_movement" store={store} />);
    const restore = screen.getByRole("button", { name: "Restore Movement" });

    expect(restore).toBeEnabled();
    fireEvent.click(restore);
    expect(update).toHaveBeenCalledTimes(1);
    expect(update).toHaveBeenCalledWith({

      universal: {

        player_mods: {

          fly: { binding: { enabled: false } },
          jump_power: { binding: { enabled: false } },
          noclip: { enabled: false },
          walkspeed: { binding: { enabled: false } },

        },

      },

    });

  });

  it("persists the working movement controls", () => {

    const on_hotkey_change                = vi.fn();
    const { queue_slider, store, update } = create_store();

    render(<__UniversalPlayer on_hotkey_change={on_hotkey_change} page="universal_movement" store={store} />);

    for (const feature of ["Speed", "Jump Power", "Fly", "Noclip"]) {

      expect(screen.getByRole("switch", { name: `${feature} enabled` })).toBeEnabled();
      expect(screen.getByRole("button", { name: `${feature} notifications` })).toBeEnabled();
      expect(screen.getByRole("button", { name: new RegExp(`^${feature} keybind:`) })).toBeEnabled();

    }
    for (const label of ["Sprint enabled", "Sprint activation", "Infinite Jump activation", "Fly boost speed", "Anti Void enabled"]) expect(screen.queryByLabelText(label)).toBeNull();
    expect(screen.getByRole("button", { name: "Restore Movement" })).toBeDisabled();

    fireEvent.click(screen.getByRole("switch", { name: "Speed enabled" }));
    fireEvent.click(screen.getByRole("switch", { name: "Jump Power enabled" }));
    fireEvent.click(screen.getByRole("button", { name: /^Jump Power keybind:/ }));
    fireEvent.keyDown(window, { code: "KeyK", key: "k" });
    fireEvent.change(screen.getByRole("slider", { name: "Speed value" }), { target: { value: "64" } });

    expect(update).toHaveBeenCalledWith({ universal: { player_mods: { walkspeed: { binding: { enabled: true } } } } });
    expect(update).toHaveBeenCalledWith({ universal: { player_mods: { jump_power: { binding: { enabled: true } } } } });
    expect(on_hotkey_change).toHaveBeenCalledWith("jump_power", 75);
    expect(queue_slider).toHaveBeenCalledWith({ universal: { player_mods: { walkspeed: { value: 64 } } } });

  });

  it("reports a pending restore while a disabled modifier is still applied", () => {

    __bridge.mode = "native";
    const snapshot = settings_snapshot();

    snapshot.state!.settings.universal.player_mods.walkspeed.binding.enabled = false;
    snapshot.state!.player_mods_state.walkspeed_applied = true;
    render(<__UniversalPlayer page="universal_movement" store={create_store(snapshot).store} />);

    expect(screen.getByText("Waiting for a verified restore")).toBeInTheDocument();

  });

  it("shows the published character telemetry", async () => {

    __bridge.mode = "native";
    const { store } = create_store();

    render(<__UniversalPlayer page="universal_character" store={store} />);
    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("get_v2_home_state"));

    for (const label of ["Character Rig", "Humanoid", "Root Part", "Health", "Max Health", "Character State"]) {

      expect(screen.getByText(label, { exact: true })).toBeTruthy();

    }
    expect(screen.getByText("R15")).toBeInTheDocument();
    expect(screen.getAllByText("Resolved")).toHaveLength(2);
    expect(screen.getByText("82.5")).toBeInTheDocument();
    expect(screen.getByText("100.0")).toBeInTheDocument();
    expect(screen.getByText("Alive")).toBeInTheDocument();

  });

  it("uses only real roster entries for search, sorting, spectate, and copy actions", async () => {

    __bridge.mode = "native";
    const { store } = create_store();

    render(<__UniversalPlayer page="universal_player_list" store={store} />);

    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("get_v2_home_state"));
    const __players = await screen.findAllByRole("button", { name: /^Select / });
    expect(__players.map((button) => button.getAttribute("aria-label"))).toEqual(["Select Alpha", "Select Zulu"]);

    fireEvent.change(screen.getByRole("searchbox", { name: "Search players" }), { target: { value: "alp" } });
    expect(screen.getByRole("button", { name: "Select Alpha" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Select Zulu" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Select Alpha" }));
    fireEvent.click(screen.getByRole("switch", { name: "Spectate selected player" }));

    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("set_v2_player_action", {

      action: "spectate",
      enabled: true,
      player: {

        name: "alpha",
        player_generation: "40",
        target_generation: "session-one",
        user_id: 245,

      },

    }));
    await waitFor(() => expect(screen.getByRole("switch", { name: "Spectate selected player" })).toHaveAttribute("aria-checked", "true"));

    fireEvent.click(screen.getByRole("button", { name: "Copy Username" }));
    fireEvent.click(screen.getByRole("button", { name: "Copy User ID" }));
    await waitFor(() => expect(navigator.clipboard.writeText).toHaveBeenCalledWith("alpha"));
    expect(navigator.clipboard.writeText).toHaveBeenCalledWith("245");

  });

  it("enables and disables Highlight through exact generation-checked track receipts", async () => {

    __bridge.mode = "native";
    const { store } = create_store();

    render(<__UniversalPlayer page="universal_player_list" store={store} />);
    fireEvent.click(await screen.findByRole("button", { name: "Select Alpha" }));
    fireEvent.click(screen.getByRole("switch", { name: "Highlight selected player" }));

    const player = {

      name: "alpha",
      player_generation: "40",
      target_generation: "session-one",
      user_id: 245,

    };

    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("set_v2_player_action", { action: "track", enabled: true, player }));
    await waitFor(() => expect(screen.getByRole("switch", { name: "Highlight selected player" })).toHaveAttribute("aria-checked", "true"));
    fireEvent.click(screen.getByRole("switch", { name: "Highlight selected player" }));
    await waitFor(() => expect(__bridge.invoke_backend).toHaveBeenCalledWith("set_v2_player_action", { action: "track", enabled: false, player }));
    await waitFor(() => expect(screen.getByRole("switch", { name: "Highlight selected player" })).toHaveAttribute("aria-checked", "false"));

  });

  it("applies and clears only current-generation player action events", async () => {

    __bridge.mode = "native";
    const { store } = create_store();

    render(<__UniversalPlayer page="universal_player_list" store={store} />);
    fireEvent.click(await screen.findByRole("button", { name: "Select Alpha" }));
    await waitFor(() => expect(__events.listeners.has("app://player-actions")).toBe(true));

    act(() => __events.listeners.get("app://player-actions")?.({ payload: ["session-one", { spectate: "245", track: null }] }));
    expect(screen.getByRole("switch", { name: "Spectate selected player" })).toHaveAttribute("aria-checked", "true");
    act(() => __events.listeners.get("app://player-actions")?.({ payload: ["old-session", { spectate: null, track: null }] }));
    expect(screen.getByRole("switch", { name: "Spectate selected player" })).toHaveAttribute("aria-checked", "true");
    act(() => __events.listeners.get("app://player-actions")?.({ payload: ["session-one", { spectate: null, track: null }] }));
    expect(screen.getByRole("switch", { name: "Spectate selected player" })).toHaveAttribute("aria-checked", "false");

  });

  it("preserves a newer player action event when an older roster poll resolves late", async () => {

    vi.useFakeTimers();
    __bridge.mode = "native";
    const late_roster = deferred<typeof __home_state>();
    let roster_calls  = 0;

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return ++roster_calls === 1 ? Promise.resolve(__home_state) : late_roster.promise;
      return Promise.reject(new Error(`unexpected command ${command}`));

    });
    const { store } = create_store();

    render(<__UniversalPlayer page="universal_player_list" store={store} />);
    await act(async () => undefined);
    fireEvent.click(screen.getByRole("button", { name: "Select Alpha" }));
    act(() => vi.advanceTimersByTime(10_000));
    expect(roster_calls).toBe(2);
    act(() => __events.listeners.get("app://player-actions")?.({ payload: ["session-one", { spectate: null, track: "245" }] }));
    expect(screen.getByRole("switch", { name: "Highlight selected player" })).toHaveAttribute("aria-checked", "true");
    await act(async () => {

      late_roster.resolve(__home_state);
      await late_roster.promise;

    });
    expect(screen.getByRole("switch", { name: "Highlight selected player" })).toHaveAttribute("aria-checked", "true");

  });

  it("disables player actions when the settings store rolls to a new target generation", async () => {

    __bridge.mode = "native";
    const { set_snapshot, store } = create_store();

    render(<__UniversalPlayer page="universal_player_list" store={store} />);
    fireEvent.click(await screen.findByRole("button", { name: "Select Alpha" }));
    expect(screen.getByRole("switch", { name: "Spectate selected player" })).toBeEnabled();
    const next = settings_snapshot();

    next.revision = 2;
    next.state!.target_generation = "session-two";
    act(() => set_snapshot(next));
    expect(screen.getByRole("switch", { name: "Spectate selected player" })).toBeDisabled();
    expect(screen.getByRole("switch", { name: "Highlight selected player" })).toBeDisabled();

  });

  it("rechecks the settings-store generation immediately before a player action", async () => {

    __bridge.mode = "native";
    const snapshot = settings_snapshot();
    const { store } = create_store(snapshot);

    render(<__UniversalPlayer page="universal_player_list" store={store} />);
    fireEvent.click(await screen.findByRole("button", { name: "Select Alpha" }));
    const spectate = screen.getByRole("switch", { name: "Spectate selected player" });

    expect(spectate).toBeEnabled();
    spectate.addEventListener("click", () => {

      snapshot.state!.target_generation = "session-two";

    }, { capture: true, once: true });
    fireEvent.click(spectate);
    expect(__bridge.invoke_backend.mock.calls.filter(([command]) => command === "set_v2_player_action")).toHaveLength(0);

  });

  it("disables native player actions when a refresh fails after a ready roster", async () => {

    vi.useFakeTimers();
    __bridge.mode = "native";
    let roster_calls = 0;

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return ++roster_calls === 1 ? Promise.resolve(__home_state) : Promise.reject(new Error("refresh failed"));

      return Promise.reject(new Error(`unexpected command ${command}`));

    });
    const { store } = create_store();

    render(<__UniversalPlayer page="universal_player_list" store={store} />);
    await act(async () => undefined);
    fireEvent.click(screen.getByRole("button", { name: "Select Alpha" }));
    expect(screen.getByRole("switch", { name: "Spectate selected player" })).toBeEnabled();
    expect(screen.getByRole("switch", { name: "Highlight selected player" })).toBeEnabled();
    await act(async () => {

      await vi.advanceTimersByTimeAsync(10_000);

    });
    expect(screen.getByText(/refresh failed/)).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Spectate selected player" })).toBeDisabled();
    expect(screen.getByRole("switch", { name: "Highlight selected player" })).toBeDisabled();

  });

  it("sorts, filters, and renders published player telemetry", async () => {

    __bridge.mode = "native";
    const { store } = create_store();

    render(<__UniversalPlayer page="universal_player_list" store={store} />);
    await screen.findByRole("button", { name: "Select Alpha" });
    fireEvent.click(screen.getByRole("button", { name: "Player sort" }));

    const __sort_menu = screen.getByRole("listbox", { name: "Player sort options" });
    for (const label of ["Name", "Distance", "Health", "Team"]) expect(within(__sort_menu).getByRole("option", { name: label })).toBeEnabled();
    fireEvent.click(within(__sort_menu).getByRole("option", { name: "Team" }));
    expect(screen.getAllByRole("button", { name: /^Select / }).map((button) => button.getAttribute("aria-label"))).toEqual(["Select Zulu", "Select Alpha"]);

    fireEvent.click(screen.getByRole("button", { name: "Player filter" }));
    const __filter_menu = screen.getByRole("listbox", { name: "Player filter options" });
    for (const label of ["All", "Enemy", "Team", "Friends"]) expect(within(__filter_menu).getByRole("option", { name: label })).toBeEnabled();
    fireEvent.click(within(__filter_menu).getByRole("option", { name: "Friends" }));
    expect(screen.getAllByRole("button", { name: /^Select / }).map((button) => button.getAttribute("aria-label"))).toEqual(["Select Zulu"]);

    fireEvent.click(screen.getByRole("button", { name: "Select Zulu" }));
    const __selected = screen.getByText("Selected Player").closest("section");
    expect(__selected).toBeTruthy();
    expect(within(__selected as HTMLElement).getByText("75.0 / 100.0")).toBeInTheDocument();
    expect(within(__selected as HTMLElement).getByText("90.0 studs")).toBeInTheDocument();
    expect(within(__selected as HTMLElement).getByText("Friend")).toBeInTheDocument();
    expect(within(__selected as HTMLElement).getByText("Alive")).toBeInTheDocument();
    for (const label of ["Priority Target enabled", "Ignore Aimbot enabled", "Ignore Silent Aim enabled", "Ignore ESP enabled"]) expect(screen.queryByRole("switch", { name: label })).toBeNull();

  });

  it("keeps actions disabled when the roster is stale", async () => {

    __bridge.mode = "native";
    __bridge.invoke_backend.mockResolvedValue({

      ...__home_state,
      player_roster: { ...__home_state.player_roster, error: "player generation changed", status: "stale" },

    });
    const { store } = create_store();

    render(<__UniversalPlayer page="universal_player_list" store={store} />);
    fireEvent.click(await screen.findByRole("button", { name: "Select Alpha" }));

    expect(screen.getByRole("switch", { name: "Spectate selected player" })).toBeDisabled();
    expect(__bridge.invoke_backend).toHaveBeenCalledTimes(1);

  });

  it("does not fabricate template player data", () => {

    render(<__UniversalPlayer page="universal_player_list" />);

    expect(screen.getByRole("status")).toHaveTextContent("Player list unavailable in template mode.");
    expect(screen.queryByRole("button", { name: /^Select / })).toBeNull();
    expect(__bridge.invoke_backend).not.toHaveBeenCalled();

  });

});
