import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Profiler } from "react";
import { __universal_defaults } from "../../../../src/lib/__universal";
import { get_player_key } from "../../../../src/lib/players/__roster";

import type {
  app_state,
  settings_patch,
  settings_snapshot,
  settings_store
} from "../../../../src/lib/settings/__store";
import { __application_defaults } from "../../../../src/lib/settings/__store";
import { __home as __Home } from "../../../../src/landing/home/__home";
import { __player_panel as __PlayerPanel } from "../../../../src/landing/home/__player_panels";
import * as __home_model from "../../../../src/landing/home/__model";

const __bridge = vi.hoisted(() => ({
  has_backend: true,
  runtime_mode: "native" as "native" | "app",
  invoke_backend: vi.fn(),
  listeners: new Map<string, (event: { payload: unknown }) => void>()
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn((name: string, listener: (event: { payload: unknown }) => void) => {

    __bridge.listeners.set(name, listener);

    return Promise.resolve(() => {

      __bridge.listeners.delete(name);

    });

  })
}));

vi.mock("../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => __bridge.runtime_mode,
  has_backend: () => __bridge.has_backend,
  invoke_backend: __bridge.invoke_backend
}));

const __home_state = {

  target_generation: "session-one",
  a7mc_version: "1.0.0",
  auth_active: true,
  game_name: "Owner test arena",
  ping_ms: 32,
  player: {
    avatar_url: null,
    created_at: "2024-01-01T00:00:00Z",
    display_name: "Owner",
    friends: 3,
    friends_joined: 1,
    friends_online: 2,
    name: "owner",
    user_id: 100
  },
  player_actions: { spectate: null, track: null },
  player_count: 2,
  player_mods: {
    camera_fov_degrees: 70,
    camera_fov_enabled: false,
    fly_enabled: false,
    fly_speed: 50,
    jump_power: 50,
    jump_power_enabled: false,
    noclip_enabled: false,
    spinbot_enabled: false,
    spinbot_speed: 1,
    walkspeed: 32,
    walkspeed_enabled: false
  },
  player_roster: {
    error: null,
    generation: 1,
    players: [
      { avatar_url: null, display_name: "Nova", name: "nova", player_generation: "2", user_id: 245 },
      {
        avatar_url: null,
        display_name: "Sirius",
        distance: 18.6,
        friend: true,
        health: 75,
        life_state: "injured",
        max_health: 100,
        name: "nightorbit",
        player_generation: "2",
        team_name: "Blue",
        teammate: true,
        user_id: 246
      }
    ],
    status: "ready",
    updated_at_ms: 1
  },
  roblox_version: "version-owner-test",
  server_capacity: 8,
  thumbnail_url: null

};

describe("v2 home", () => {

  it("keeps an instance key across fallback and cached roster generations", () => {

    const fallback = {

      avatar_url: null,
      display_name: "Actor",
      name: "actor",
      user_id: null,
      player_address: "10",
      character_address: "20",
      player_generation: "20"

    };
    const cached = { ...fallback, player_generation: "7" };

    expect(get_player_key(fallback)).toBe(get_player_key(cached));
    expect(get_player_key({ ...cached, character_address: "30" })).not.toBe(get_player_key(fallback));

  });

  it("accepts native widget settings without a freecam capability", async () => {

    const universal = structuredClone(__universal_defaults);

    Reflect.deleteProperty(universal.utilities, "freecam");
    const snapshot = {

      error: null,
      loading: false,
      pending_fields: [],
      revision: 1,
      save_state: "idle",
      state: { settings: { application: __application_defaults, universal }, state_epoch: "native", state_revision: 1 }

    } as unknown as settings_snapshot;
    const store = { get_snapshot: () => snapshot, subscribe: () => () => undefined } as unknown as settings_store;

    render(<__Home store={store} />);
    expect(await screen.findByText("Owner")).toBeTruthy();

  });

  it("masks existing player details as soon as streamer mode changes", async () => {

    let snapshot: settings_snapshot = {
      error: null,
      loading: false,
      pending_fields: [],
      revision: 1,
      save_state: "idle",
      state: {
        settings: {
          application: structuredClone(__application_defaults),
          universal: structuredClone(__universal_defaults)
        },
        state_epoch: "privacy",
        state_revision: 1
      } as app_state
    };
    const listeners                 = new Set<() => void>();
    const store = {

      get_snapshot: () => snapshot,
      subscribe: (listener: () => void) => {

        listeners.add(listener);
        return () => listeners.delete(listener);

      }

    } as unknown as settings_store;

    render(<__Home store={store} />);
    await screen.findByText("Owner");
    act(() => {

      const next = structuredClone(snapshot.state!);

      next.settings.application.security.streamer_mode = true;
      snapshot = { ...snapshot, state: next };
      for (const listener of listeners) listener();

    });
    expect(screen.queryByText("Owner")).toBeNull();
    expect(screen.queryByText("Nova")).toBeNull();
    expect(screen.queryByText("Sirius")).toBeNull();

  });

  it("ignores 100 unrelated runtime snapshots without a hidden home commit", async () => {

    let snapshot: settings_snapshot = {
      error: null,
      loading: false,
      pending_fields: [],
      revision: 1,
      save_state: "idle",
      state: { settings: { universal: __universal_defaults }, state_epoch: "home", state_revision: 1 } as app_state
    };
    const listeners                 = new Set<() => void>();
    const store = {

      get_snapshot: () => snapshot,
      subscribe: (listener: () => void) => {

        listeners.add(listener);
        return () => listeners.delete(listener);

      }

    } as unknown as settings_store;
    const commits = vi.fn();

    const { rerender } = render(
      <Profiler id="home" onRender={commits}>
        <__Home active={false} store={store} />
      </Profiler>
    );
    commits.mockClear();
    for (let index = 0; index < 100; index += 1) {
      act(() => {

        snapshot = { ...snapshot, state: { ...snapshot.state!, state_revision: index + 2 } };
        for (const listener of listeners) listener();

      });
    }
    console.info("settings runtime commits", { component: "home", commits: commits.mock.calls.length });
    expect(commits.mock.calls.length).toBe(0);
    rerender(
      <Profiler id="home" onRender={commits}>
        <__Home active store={store} />
      </Profiler>
    );
    await screen.findByText("Owner");
    const flight = screen.getByRole("slider", { name: "Flight value" }) as HTMLInputElement;

    expect(flight.value).toBe("50");
    act(() => {

      const next = structuredClone(snapshot.state!);

      next.settings.universal.player_mods.fly.value = 77;
      snapshot = { ...snapshot, state: next };
      for (const listener of listeners) listener();

    });
    expect(flight.value).toBe("77");

  });

  afterEach(() => {

    cleanup();
    vi.useRealTimers();
    vi.unstubAllGlobals();

  });

  beforeEach(() => {

    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        disconnect() {}
      }
    );
    __bridge.has_backend = true;
    __bridge.runtime_mode = "native";
    __bridge.invoke_backend.mockReset();
    __bridge.listeners.clear();
    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return Promise.resolve(__home_state);
      if (command === "set_v2_player_action") return Promise.resolve({ spectate: "245", track: null });
      return Promise.resolve(undefined);

    });

  });

  it("does not show the current game card", async () => {

    const thumbnail_url = "https://cdn.example.test/blade-ball.png";
    __bridge.invoke_backend.mockImplementation((command: string) =>
      command === "get_v2_home_state"
        ? Promise.resolve({ ...__home_state, game_name: "Blade Ball", thumbnail_url })
        : Promise.resolve(undefined)
    );

    render(<__Home />);
    await screen.findByText("Owner");
    expect(screen.queryByRole("region", { name: "Current game" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Execute game external" })).toBeNull();
    expect(document.querySelector(`img[src="${thumbnail_url}"]`)).toBeNull();

  });

  it("runs server player actions through the backend", async () => {

    render(<__Home />);

    fireEvent.click(await screen.findByRole("button", { name: "Focus Nova" }));
    fireEvent.click(screen.getByRole("button", { name: "Spectate Nova" }));

    await waitFor(() =>
      expect(__bridge.invoke_backend).toHaveBeenCalledWith("set_v2_player_action", {
        action: "spectate",
        enabled: true,
        player: { name: "nova", player_generation: "2", target_generation: "session-one", user_id: 245 }
      })
    );
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Spectate Nova" }).getAttribute("aria-pressed")).toBe("true")
    );
    act(() =>
      __bridge.listeners.get("app://player-actions")?.({ payload: ["old-session", { spectate: null, track: null }] })
    );
    expect(screen.getByRole("button", { name: "Spectate Nova" }).getAttribute("aria-pressed")).toBe("true");
    act(() =>
      __bridge.listeners.get("app://player-actions")?.({ payload: ["session-one", { spectate: null, track: null }] })
    );
    expect(screen.getByRole("button", { name: "Spectate Nova" }).getAttribute("aria-pressed")).toBe("false");

  });

  it("hides player actions until the selected character spawns", async () => {

    const __characterless_state = structuredClone(__home_state);

    Reflect.deleteProperty(__characterless_state.player_roster.players[0]!, "player_generation");
    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return Promise.resolve(__characterless_state);
      return Promise.resolve(undefined);

    });
    render(<__Home />);

    fireEvent.click(await screen.findByRole("button", { name: "Show player details" }));
    const nova = screen.getByRole("button", { name: "Focus Nova" });

    fireEvent.click(nova);
    const selected = screen.getByRole("complementary", { name: "Selected player details" });

    await waitFor(() => expect(selected).toBeVisible());
    expect(within(nova).queryByRole("button", { name: "Teleport Nova" })).toBeNull();
    expect(selected.querySelector("[data-player-actions]")).toBeNull();
    expect(__bridge.invoke_backend).not.toHaveBeenCalledWith("set_v2_player_action", expect.anything());

  });

  it("shows player actions in the UI-only preview", async () => {

    __bridge.has_backend = false;
    render(<__Home />);

    fireEvent.click(await screen.findByRole("button", { name: "Show player details" }));
    fireEvent.click(screen.getByRole("button", { name: "Focus Builderman" }));
    const selected = screen.getByRole("complementary", { name: "Selected player details" });

    await waitFor(() => expect(selected).toBeVisible());
    expect(selected.querySelector("[data-player-actions]")).toBeVisible();
    expect(within(selected).getByRole("button", { name: "Teleport selected Builderman" })).toBeVisible();
    expect(within(selected).getByRole("switch", { name: "Spectate selected Builderman" })).toBeVisible();
    expect(within(selected).getByRole("switch", { name: "Track selected Builderman" })).toBeVisible();
    expect(within(selected).getByRole("button", { name: "Fling selected Builderman" })).toBeVisible();
    expect(within(selected).queryByRole("status")).toBeNull();
    expect(__bridge.invoke_backend).not.toHaveBeenCalledWith("set_v2_player_action", expect.anything());

  });

  it("shows an unconfirmed player action as a runtime error", async () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return Promise.resolve(__home_state);
      if (command === "set_v2_player_action") return Promise.resolve({ spectate: null, track: null });
      return Promise.resolve(undefined);

    });
    render(<__Home />);

    fireEvent.click(await screen.findByRole("button", { name: "Show player details" }));
    fireEvent.click(await screen.findByRole("button", { name: "Focus Nova" }));
    fireEvent.click(screen.getByRole("button", { name: "Spectate Nova" }));
    const selected = screen.getByRole("complementary", { name: "Selected player details" });

    await waitFor(() =>
      expect(within(selected).getByRole("alert")).toHaveTextContent("Spectate was not confirmed by the runtime")
    );

  });

  it("shows the final fling receipt emitted by the runtime", async () => {

    render(<__Home />);

    fireEvent.click(await screen.findByRole("button", { name: "Show player details" }));
    fireEvent.click(await screen.findByRole("button", { name: "Focus Nova" }));
    const selected = screen.getByRole("complementary", { name: "Selected player details" });

    act(() =>
      __bridge.listeners.get("app://player-actions")?.({
        payload: [
          "session-one",
          {
            fling: null,
            fling_error: null,
            fling_sequence: 4,
            fling_status: "succeeded",
            spectate: null,
            track: null
          }
        ]
      })
    );
    await waitFor(() =>
      expect(within(selected).getByRole("status")).toHaveTextContent(
        "Fling completed and restored your position and velocity."
      )
    );

  });

  it("updates player modifiers through the home profile command", async () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return Promise.resolve(__home_state);
      if (command === "update_v2_home_mods") return Promise.resolve({ ...__home_state.player_mods, fly_enabled: true });
      return Promise.resolve(undefined);

    });
    render(<__Home />);

    fireEvent.click(await screen.findByRole("button", { name: "Flight" }));

    await waitFor(() =>
      expect(__bridge.invoke_backend).toHaveBeenCalledWith("update_v2_home_mods", {
        patch: { fly_enabled: true }
      })
    );

  });

  it("uses the same smooth squircle shape for every home frame", async () => {

    const view = render(<__Home />);

    await screen.findByText("Owner");
    for (const frame of ["player", "server", "activity"]) {
      expect(view.container.querySelector(`[data-v2-frame='${frame}']`)).toHaveClass(
        "rounded-[28px]",
        "[corner-shape:squircle]"
      );
    }

  });

  it("expands the existing player roster frame into a detail view", async () => {

    const view = render(<__Home />);

    await screen.findByText("Owner");
    const dashboard = view.container.querySelector('[data-detail-view="false"]');
    const activity  = view.container.querySelector('[data-v2-frame="activity"]');
    const player    = view.container.querySelector('[data-v2-frame="player"]');
    const server    = view.container.querySelector('[data-v2-frame="server"]');
    const title     = screen.getByText("Players in Server");
    const open      = screen.getByRole("button", { name: "Show player details" });

    expect(activity).toBeTruthy();
    expect(view.container.querySelectorAll('[data-v2-frame="activity"]')).toHaveLength(1);
    expect(activity?.querySelector("[aria-live='polite']")).toHaveClass("gap-[2px]");
    expect(open).toHaveClass("ml-auto", "border-0", "bg-transparent");
    expect(title).toHaveClass("font-normal");
    expect(open.querySelector('[data-detail-icon="open"]')).toBeTruthy();
    fireEvent.click(open);
    expect(dashboard).toHaveAttribute("data-detail-view", "true");
    expect(activity).toBe(view.container.querySelector('[data-v2-frame="activity"]'));
    expect(activity).toHaveAttribute("data-expanded", "true");
    await waitFor(() => expect(title).toBeVisible());
    expect(player).toHaveAttribute("aria-hidden", "true");
    expect(player).toHaveAttribute("inert");
    expect(server).toHaveAttribute("aria-hidden", "true");
    expect(server).toHaveAttribute("inert");
    expect(screen.getByRole("button", { name: "Focus Nova" })).toHaveClass("rounded-t-[18px]", "rounded-b-[8px]");
    expect(screen.getByRole("button", { name: "Focus Nova" })).toHaveClass("bg-v2-panel-inset");
    expect(screen.getByRole("button", { name: "Focus Nova" })).toHaveAttribute("data-roster-revision", "1");
    expect(screen.getByRole("button", { name: "Focus Sirius" })).toHaveClass("rounded-t-[8px]", "rounded-b-[18px]");
    const close = screen.getByRole("button", { name: "Close player details" });

    expect(close).not.toHaveClass("ml-auto");
    await waitFor(() => expect(close.querySelector('[data-detail-icon="close"]')).toBeTruthy());
    fireEvent.click(close);
    expect(dashboard).toHaveAttribute("data-detail-view", "false");
    expect(activity).toHaveAttribute("data-expanded", "false");
    expect(player).toHaveAttribute("aria-hidden", "false");
    expect(server).toHaveAttribute("aria-hidden", "false");
    expect(view.container.querySelectorAll('[data-v2-frame="activity"]')).toHaveLength(1);

  });

  it("filters the expanded player roster by display name and username", async () => {

    render(<__Home />);

    fireEvent.click(await screen.findByRole("button", { name: "Show player details" }));
    const search = screen.getByRole("searchbox", { name: "Search Player" });

    expect(search).toHaveClass("bg-transparent");
    expect(search.closest("label")).toHaveClass("ml-auto", "w-[200px]", "rounded-full");
    expect(
      search.closest("label")?.querySelector('[style*="central-icons-reversed/magnifying-glass.svg"]')
    ).not.toBeNull();
    await waitFor(() => expect(screen.getByRole("button", { name: "Focus Nova" })).toBeVisible());
    fireEvent.change(search, { target: { value: "NOVA" } });
    expect(screen.getByRole("button", { name: "Focus Nova" })).toBeVisible();
    expect(screen.getByRole("button", { name: "Focus Nova" })).toHaveClass("rounded-[18px]");
    await waitFor(() => expect(screen.queryByRole("button", { name: "Focus Sirius" })).toBeNull());
    fireEvent.change(search, { target: { value: "night" } });
    await waitFor(() => expect(screen.queryByRole("button", { name: "Focus Nova" })).toBeNull());
    await waitFor(() => expect(screen.getByRole("button", { name: "Focus Sirius" })).toBeVisible());
    fireEvent.change(search, { target: { value: "missing" } });
    await waitFor(() => expect(screen.getByText("No players found")).toBeVisible());
    fireEvent.click(screen.getByRole("button", { name: "Close player details" }));
    await waitFor(() => expect(screen.queryByRole("searchbox", { name: "Search Player" })).toBeNull());
    fireEvent.click(screen.getByRole("button", { name: "Show player details" }));
    expect(screen.getByRole("searchbox", { name: "Search Player" })).toHaveValue("");
    expect(screen.getByRole("button", { name: "Focus Nova" })).toBeVisible();
    expect(screen.getByRole("button", { name: "Focus Sirius" })).toBeVisible();

  });

  it("opens a separate selected-player frame from the full roster", async () => {

    render(<__Home />);

    fireEvent.click(await screen.findByRole("button", { name: "Show player details" }));
    const sirius = screen.getByRole("button", { name: "Focus Sirius" });

    fireEvent.click(sirius);
    const selected = screen.getByRole("complementary", { name: "Selected player details" });

    expect(sirius).toHaveAttribute("aria-pressed", "true");
    await waitFor(() => expect(within(sirius).getByText("@nightorbit")).toBeVisible());
    expect(sirius).not.toHaveClass("border", "shadow-[inset_0_1px_0_rgba(255,255,255,0.025)]");
    expect(sirius.querySelector("[data-player-selected-fill]")).toHaveClass("bg-settings-text-primary");
    await waitFor(() => expect(selected).toBeVisible());
    expect(within(selected).getByText("Sirius")).toHaveClass("font-medium");
    expect(within(selected).getByText("Selected Player")).toHaveClass("font-medium", "text-settings-text-primary");
    expect(selected).toHaveClass(
      "top-0",
      "left-[696px]",
      "h-[622px]",
      "z-10",
      "overflow-hidden",
      "rounded-[28px]",
      "[corner-shape:squircle]"
    );
    expect(within(selected).getByRole("button", { name: "Close selected player" })).toHaveClass(
      "rounded-full",
      "bg-v2-panel-inset",
      "text-settings-text-primary"
    );
    expect(within(selected).getByRole("img", { name: "Sirius fallback avatar" })).toBeVisible();
    expect(selected.querySelector("[data-player-scroll]")).toHaveClass(
      "flex-1",
      "overflow-y-auto",
      "overscroll-contain"
    );
    expect(selected.querySelector("[data-player-fields]")).toHaveClass("grid", "gap-[2px]");
    expect(selected.querySelector('[data-player-field="Username"]')).toHaveTextContent("@nightorbit");
    expect(selected.querySelector('[data-player-field="User ID"]')).toHaveClass(
      "h-[48px]",
      "rounded-t-[18px]",
      "rounded-b-[8px]"
    );
    expect(selected.querySelector('[data-player-field="Health"]')).toHaveClass("rounded-[8px]");
    expect(selected.querySelector('[data-player-field="Team"]')).toHaveClass("rounded-[8px]");
    expect(selected.querySelector('[data-player-field="Relation"]')).toHaveClass("rounded-t-[8px]", "rounded-b-[18px]");
    expect(selected.querySelectorAll("[data-player-icon]")).toHaveLength(6);
    expect(selected.querySelector('[data-player-field="User ID"]')).toHaveTextContent("246");
    expect(selected.querySelector('[data-player-field="Health"]')).toHaveTextContent("75 / 100");
    expect(selected.querySelector('[data-player-field="State"]')).toHaveTextContent("Injured");
    expect(selected.querySelector('[data-player-field="Distance"]')).toHaveTextContent("19 studs");
    expect(selected.querySelector('[data-player-field="Team"]')).toHaveTextContent("Blue");
    expect(selected.querySelector('[data-player-field="Relation"]')).toHaveTextContent("Teammate");
    expect(selected.querySelector("[data-player-scroll]")).toHaveClass(
      "pt-3",
      "pb-7",
      "[mask-image:linear-gradient(to_bottom,transparent_0%,#000_12px,#000_calc(100%-32px),transparent_100%)]",
      "[scrollbar-width:none]",
      "[&::-webkit-scrollbar]:hidden"
    );
    expect(selected.querySelector("[data-player-actions]")).toHaveClass("grid", "gap-[2px]");
    expect(selected.querySelector('[data-player-action="Teleport"]')).toHaveClass(
      "rounded-t-[18px]",
      "rounded-b-[8px]"
    );
    expect(selected.querySelector('[data-player-action="Spectate"]')).toHaveClass("rounded-[8px]");
    expect(selected.querySelector('[data-player-action="Track"]')).toHaveClass("rounded-t-[8px]", "rounded-b-[18px]");
    expect(selected.querySelector('[data-player-action="Fling Player"]')).toBeNull();
    expect(within(selected).getByRole("button", { name: "Teleport selected Sirius" })).toBeVisible();
    expect(within(selected).getByRole("switch", { name: "Spectate selected Sirius" })).not.toBeChecked();
    expect(within(selected).getByRole("switch", { name: "Track selected Sirius" })).not.toBeChecked();
    expect(within(selected).queryByText("Active")).toBeNull();
    fireEvent.click(within(selected).getByRole("button", { name: "Close selected player" }));
    await waitFor(() => expect(screen.queryByRole("complementary", { name: "Selected player details" })).toBeNull());

  });

  it.each([undefined, null])(
    "omits selected-player fields when their data is unavailable (%s distance)",
    async (distance) => {

      __bridge.invoke_backend.mockImplementation((command: string) => {

        if (command === "get_v2_home_state")
          return Promise.resolve({
            ...__home_state,
            player_roster: undefined,
            server_players: __home_state.player_roster.players.map((player, index) =>
              index === 0 ? { ...player, distance } : player
            )
          });
        return Promise.resolve(undefined);

      });

      render(<__Home />);

      fireEvent.click(await screen.findByRole("button", { name: "Show player details" }));
      fireEvent.click(screen.getByRole("button", { name: "Focus Nova" }));
      const selected = screen.getByRole("complementary", { name: "Selected player details" });

      await waitFor(() => expect(selected).toBeVisible());
      expect(selected.querySelector('[data-player-field="User ID"]')).toHaveTextContent("245");
      expect(selected.querySelector('[data-player-field="User ID"]')).toHaveClass("rounded-[18px]");
      expect(selected.querySelector('[data-player-field="Health"]')).toBeNull();
      expect(selected.querySelector('[data-player-field="Distance"]')).toBeNull();
      expect(selected.querySelector('[data-player-field="Team"]')).toBeNull();
      expect(selected.querySelectorAll("[data-player-icon]")).toHaveLength(1);

    }
  );

  it("targets the selected instance when training bots share a name", async () => {

    const bots = ["10", "20"].map((player_address) => ({
      avatar_url: null,
      bot: true,
      character_address: player_address,
      display_name: "Training Bot",
      name: "Training Bot",
      player_address,
      player_generation: "7",
      user_id: null
    }));
    const home = {

      ...__home_state,
      player_roster: undefined,
      player_count: 3,
      server_players: bots

    };
    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return Promise.resolve(home);
      if (command === "set_v2_player_action") return Promise.resolve({ spectate: null, track: null });
      return Promise.resolve(undefined);

    });
    render(<__Home />);

    fireEvent.click(await screen.findByRole("button", { name: "Show player details" }));
    const rows = await screen.findAllByRole("button", { name: "Focus Training Bot" });
    fireEvent.click(rows[1]!);
    expect(rows[0]).toHaveAttribute("aria-pressed", "false");
    expect(rows[1]).toHaveAttribute("aria-pressed", "true");
    expect(screen.queryByRole("switch", { name: "Spectate selected Training Bot" })).toBeNull();
    expect(screen.queryByRole("switch", { name: "Track selected Training Bot" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Teleport selected Training Bot" }));

    await waitFor(() =>
      expect(__bridge.invoke_backend).toHaveBeenCalledWith("set_v2_player_action", {
        action: "teleport",
        enabled: true,
        player: {
          name: "Training Bot",
          player_address: "20",
          bot: true,
          player_generation: "7",
          target_generation: "session-one",
          user_id: null
        }
      })
    );

  });

  it("renders Roblox user IDs as exact raw integers", async () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state")
        return Promise.resolve({
          ...__home_state,
          player_roster: {
            ...__home_state.player_roster,
            players: [{ ...__home_state.player_roster.players[0], user_id: 5_192_667_011 }]
          }
        });
      return Promise.resolve(undefined);

    });
    render(<__Home />);

    fireEvent.click(await screen.findByRole("button", { name: "Show player details" }));
    fireEvent.click(screen.getByRole("button", { name: "Focus Nova" }));
    const user_id = screen
      .getByRole("complementary", { name: "Selected player details" })
      .querySelector('[data-player-field="User ID"]');

    expect(user_id).toHaveTextContent("5192667011");
    expect(user_id).not.toHaveTextContent("5,192,667,011");

  });

  it("closes transient player detail when the home page deactivates", async () => {

    const view = render(<__Home active />);

    fireEvent.click(await screen.findByRole("button", { name: "Show player details" }));
    fireEvent.click(screen.getByRole("button", { name: "Focus Sirius" }));
    await waitFor(() => expect(screen.getByRole("complementary", { name: "Selected player details" })).toBeVisible());

    view.rerender(<__Home active={false} />);

    await waitFor(() => expect(screen.queryByRole("complementary", { name: "Selected player details" })).toBeNull());
    expect(view.container.querySelector('[data-v2-frame="activity"]')).toHaveAttribute("data-expanded", "true");

    view.rerender(<__Home active />);

    expect(screen.queryByRole("complementary", { name: "Selected player details" })).toBeNull();
    expect(screen.getByRole("button", { name: "Close player details" })).toHaveAttribute("aria-expanded", "true");

  });

  it("pauses hidden home work and accepts a changed session when reopened", async () => {

    vi.useFakeTimers();
    const __view = render(<__Home active={false} />);
    await act(async () => vi.advanceTimersByTimeAsync(20_000));
    expect(__bridge.invoke_backend).not.toHaveBeenCalledWith("get_v2_home_state");
    __view.rerender(<__Home active />);
    await act(async () => Promise.resolve());
    expect(screen.getByText("Owner")).toBeTruthy();
    __view.rerender(<__Home active={false} />);
    const __calls = __bridge.invoke_backend.mock.calls.length;
    await act(async () => vi.advanceTimersByTimeAsync(20_000));
    expect(__bridge.invoke_backend).toHaveBeenCalledTimes(__calls);
    __bridge.invoke_backend.mockResolvedValue({
      ...__home_state,
      player: { ...__home_state.player, display_name: "Second owner", name: "second_owner", user_id: 101 },
      target_generation: "session-two"
    });
    __view.rerender(<__Home active />);
    await act(async () => Promise.resolve());
    expect(screen.getByText("Second owner")).toBeTruthy();

  });

  it("accepts browser session changes without native state events", async () => {

    vi.useFakeTimers();
    __bridge.runtime_mode = "app";
    __bridge.invoke_backend
      .mockResolvedValueOnce({ ...__home_state, player: null, target_generation: null })
      .mockResolvedValueOnce(__home_state)
      .mockResolvedValueOnce({
        ...__home_state,
        player: { ...__home_state.player, display_name: "Second owner", name: "second_owner", user_id: 101 },
        target_generation: "session-two"
      });
    render(<__Home active />);
    await act(async () => Promise.resolve());
    expect(screen.queryByText("Owner")).toBeNull();
    expect(__bridge.listeners.size).toBe(0);

    await act(async () => vi.advanceTimersByTimeAsync(2_000));
    expect(screen.getByText("Owner")).toBeTruthy();
    await act(async () => vi.advanceTimersByTimeAsync(2_000));
    expect(screen.getByText("Second owner")).toBeTruthy();
    expect(screen.queryByText("Owner")).toBeNull();

  });

  it("keeps the latest browser refresh when an earlier request resolves last", async () => {

    __bridge.runtime_mode = "app";
    render(<__Home active />);
    await screen.findByText("Owner");
    let __resolve: ((value: typeof __home_state) => void) | undefined;
    const __older = new Promise<typeof __home_state>((resolve) => {

      __resolve = resolve;

    });
    __bridge.invoke_backend.mockResolvedValueOnce(__older).mockResolvedValueOnce({
      ...__home_state,
      player: { ...__home_state.player, display_name: "Second owner", name: "second_owner", user_id: 101 },
      target_generation: "session-two"
    });
    await act(async () => {

      fireEvent.click(screen.getByRole("button", { name: "Refresh data" }));
      fireEvent.click(screen.getByRole("button", { name: "Refresh data" }));
      await Promise.resolve();

    });
    expect(screen.getByText("Second owner")).toBeTruthy();
    await act(async () => {

      __resolve?.(__home_state);
      await Promise.resolve();

    });
    expect(screen.getByText("Second owner")).toBeTruthy();
    expect(screen.queryByText("Owner")).toBeNull();

  });

  it("ignores an earlier browser refresh failure after a successful refresh", async () => {

    __bridge.runtime_mode = "app";
    render(<__Home active />);
    await screen.findByText("Owner");
    let __reject: ((reason: Error) => void) | undefined;
    const __older = new Promise<typeof __home_state>((_, reject) => {

      __reject = reject;

    });
    __bridge.invoke_backend.mockResolvedValueOnce(__older).mockResolvedValueOnce(__home_state);
    await act(async () => {

      fireEvent.click(screen.getByRole("button", { name: "Refresh data" }));
      fireEvent.click(screen.getByRole("button", { name: "Refresh data" }));
      await Promise.resolve();

    });
    await act(async () => {

      __reject?.(new Error("Earlier request failed"));
      await Promise.resolve();

    });
    expect(screen.getByText("Owner")).toBeTruthy();
    expect(screen.queryByText("Error: Earlier request failed")).toBeNull();

  });

  it("keeps the native announced generation when an old refresh resolves late", async () => {

    render(<__Home active />);
    await screen.findByText("Owner");
    let __resolve: ((value: typeof __home_state) => void) | undefined;
    const __older = new Promise<typeof __home_state>((resolve) => {

      __resolve = resolve;

    });
    __bridge.invoke_backend.mockResolvedValueOnce(__older).mockResolvedValueOnce({
      ...__home_state,
      player: { ...__home_state.player, display_name: "Second owner", name: "second_owner", user_id: 101 },
      target_generation: "session-two"
    });
    await act(async () => {

      fireEvent.click(screen.getByRole("button", { name: "Refresh data" }));
      __bridge.listeners.get("app://state")?.({ payload: { target_generation: "session-two" } });
      await Promise.resolve();

    });
    expect(screen.getByText("Second owner")).toBeTruthy();
    await act(async () => {

      __resolve?.(__home_state);
      await Promise.resolve();

    });
    expect(screen.getByText("Second owner")).toBeTruthy();
    expect(screen.queryByText("Owner")).toBeNull();

  });

  it("closes selected player details when the target changes while Home stays active", async () => {

    render(<__Home active />);
    await screen.findByText("Owner");
    fireEvent.click(await screen.findByRole("button", { name: "Show player details" }));
    await waitFor(() =>
      expect(screen.getByRole("region", { name: "Player dashboard" })).toHaveAttribute("data-detail-view", "true")
    );
    fireEvent.change(screen.getByRole("searchbox", { name: "Search Player" }), { target: { value: "Sirius" } });
    fireEvent.click(screen.getByRole("button", { name: "Focus Sirius" }));
    await waitFor(() => expect(document.querySelector('aside[aria-label="Selected player details"]')).not.toBeNull());

    __bridge.invoke_backend.mockImplementation((command: string) =>
      command === "get_v2_home_state"
        ? Promise.resolve({ ...__home_state, target_generation: "session-two" })
        : Promise.resolve(undefined)
    );
    await act(async () => {

      __bridge.listeners.get("app://state")?.({ payload: { target_generation: "session-two" } });
      await Promise.resolve();

    });

    await screen.findByRole("button", { name: "Focus Sirius" });
    await waitFor(() =>
      expect(screen.getByRole("region", { name: "Player dashboard" })).toHaveAttribute("data-detail-view", "false")
    );
    fireEvent.click(screen.getByRole("button", { name: "Show player details" }));
    expect(screen.getByRole("searchbox", { name: "Search Player" })).toHaveValue("");

  });

  it("routes player modifiers through the shared settings owner", async () => {

    const __binding = { enabled: false, keybind: 0, mode: "hold", notify: false } as const;
    let __app_state = {
      state_epoch: "settings-one",
      settings_revision: 1,
      settings: {
        universal: {
          player_mods: {
            camera_fov: { binding: { ...__binding }, value: 70 },
            fly: { binding: { ...__binding }, value: 50 },
            jump_power: { binding: { ...__binding }, value: 50 },
            noclip: { ...__binding },
            spinbot: { binding: { ...__binding }, value: 1 },
            walkspeed: { binding: { ...__binding }, value: 32 }
          },
          utilities: { freecam: structuredClone(__universal_defaults.utilities.freecam) }
        }
      }
    } as unknown as app_state;
    let __snapshot  = {
      error: null,
      loading: false,
      pending_fields: [],
      revision: 1,
      save_state: "idle",
      state: __app_state
    } satisfies settings_snapshot;
    const update = vi.fn(async (patch: settings_patch) => {

      __app_state = structuredClone(__app_state);
      const __flight  = patch.universal?.player_mods?.fly?.binding?.enabled;
      const __freecam = patch.universal?.utilities?.freecam?.binding?.enabled;

      if (__flight !== undefined) __app_state.settings.universal.player_mods.fly.binding.enabled = __flight;
      if (__freecam !== undefined) __app_state.settings.universal.utilities.freecam.binding.enabled = __freecam;
      __app_state.settings_revision += 1;
      __snapshot = { ...__snapshot, revision: __app_state.settings_revision, state: __app_state };
      return { error: null, state: __app_state, status: "saved" as const };

    });
    const store = {

      flush_slider: vi.fn(async () => undefined),
      get_snapshot: () => __snapshot,
      queue_slider: vi.fn(),
      retry: vi.fn(async () => undefined),
      start: vi.fn(async () => undefined),
      stop: vi.fn(),
      subscribe: () => () => undefined,
      update

    } satisfies settings_store;

    render(<__Home store={store} />);
    fireEvent.click(await screen.findByRole("button", { name: "Flight" }));

    await waitFor(() =>
      expect(update).toHaveBeenCalledWith({
        universal: { player_mods: { fly: { binding: { enabled: true } } } }
      })
    );
    expect(__bridge.invoke_backend.mock.calls.some(([command]) => command === "update_v2_home_mods")).toBe(false);

    fireEvent.click(screen.getByRole("button", { name: "Free Cam" }));
    await waitFor(() =>
      expect(update).toHaveBeenCalledWith({
        universal: { utilities: { freecam: { binding: { enabled: true } } } }
      })
    );

  });

  it("shows quick action tooltips on hover and exposes the Free Cam action", async () => {

    render(<__Home />);
    const reset   = await screen.findByRole("button", { name: "Reset modifiers" });
    const freecam = screen.getByRole("button", { name: "Free Cam" });

    expect(screen.queryByRole("tooltip")).toBeNull();
    fireEvent.mouseEnter(reset);
    expect(screen.getByRole("tooltip")).toHaveTextContent("Reset modifiers");
    expect(freecam).toHaveAccessibleName("Free Cam");

  });

  it("does not present an unavailable roster as an empty server", async () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state")
        return Promise.resolve({
          ...__home_state,
          player_roster: {
            error: "game is not attached",
            generation: 0,
            players: [],
            status: "unavailable",
            updated_at_ms: null
          }
        });
      return Promise.resolve(undefined);

    });
    render(<__Home />);

    expect(await screen.findByText("Player list unavailable")).toBeTruthy();
    expect(screen.queryByText("No other players in server")).toBeNull();

  });

  it("accepts the native legacy server_players payload without staying on loading", async () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state")
        return Promise.resolve({
          ...__home_state,
          player_roster: undefined,
          server_players: __home_state.player_roster.players
        });
      return Promise.resolve(undefined);

    });
    render(<__Home />);

    expect(await screen.findByRole("button", { name: "Focus Nova" })).toBeTruthy();
    expect(screen.queryByText("Loading players")).toBeNull();

  });

  it("sweeps the player skeleton left to right with a quiet delay", () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_v2_home_state") return new Promise(() => undefined);
      return Promise.resolve(undefined);

    });
    render(<__Home />);

    const player_skeleton = screen.getByRole("status", { name: "Loading Roblox player" });

    expect(player_skeleton.getAttribute("data-skeleton-animation")).toBe("left-to-right");
    expect(player_skeleton.getAttribute("data-skeleton-repeat-delay")).toBe("0.9");
    expect(player_skeleton.querySelectorAll('[data-skeleton-shimmer="left-to-right"]')).toHaveLength(9);
    expect(player_skeleton.innerHTML).not.toContain("box-shadow");
    expect(screen.getByRole("status", { name: "Loading server details" })).toBeTruthy();
    expect(
      screen.getByRole("status", { name: "Loading server players" }).querySelectorAll('[data-skeleton-shape="true"]')
    ).toHaveLength(9);
    expect(screen.queryByText("Loading players")).toBeNull();
    expect(screen.queryByText("-- / --")).toBeNull();
    expect(screen.queryByText("Reading Roblox...")).toBeNull();
    expect(screen.queryByText("Waiting for player data")).toBeNull();

  });

  it("reuses tracked roster sorting while preserving track and player replacements", async () => {

    const sort  = vi.spyOn(__home_model, "sort_server_players");
    const state = __home_model.normalize_home_state({
      ...__home_state,
      player_actions: { spectate: null, track: "246" },
      player_roster: {
        ...__home_state.player_roster,
        status: "ready"
      }
    });
    const props = {

      control_error: "",
      elapsed: "00:00:00",
      on_commit: async () => {},
      on_refresh: async () => {},
      on_rescan: async () => {},
      on_reset: () => {},
      on_player_action: async () => {},
      on_value: () => {},
      ping: 32,
      player_action_failed: false,
      player_action_message: "",
      state,
      transition: { duration: 0 }

    };
    const order = () =>
      screen.getAllByRole("button", { name: /^Focus / }).map((button) => button.getAttribute("aria-label"));

    try {
      const view = render(<__PlayerPanel {...props} />);
      fireEvent.click(screen.getByRole("button", { name: "Show player details" }));
      await waitFor(() => expect(order()).toEqual(["Focus Sirius", "Focus Nova"]));
      const initial = sort.mock.calls.length;

      view.rerender(<__PlayerPanel {...props} elapsed="00:00:01" />);
      const search = screen.getByRole("searchbox", { name: "Search Player" });
      fireEvent.change(search, { target: { value: "nova" } });
      await waitFor(() => expect(order()).toEqual(["Focus Nova"]));
      fireEvent.change(search, { target: { value: "" } });
      await waitFor(() => expect(order()).toEqual(["Focus Sirius", "Focus Nova"]));
      const unchanged = sort.mock.calls.length;
      console.info("tracked roster sort calls", { initial, unchanged: unchanged - initial });
      expect.soft(unchanged).toBe(initial);

      const tracked = { ...state, player_actions: { spectate: null, track: "245" } };
      view.rerender(<__PlayerPanel {...props} state={tracked} />);
      await waitFor(() => expect(order()).toEqual(["Focus Nova", "Focus Sirius"]));
      expect(sort).toHaveBeenLastCalledWith(state.player_roster.players, "245");
      fireEvent.click(screen.getByRole("button", { name: "Focus Nova" }));
      const selected = screen.getByRole("complementary", { name: "Selected player details" });
      expect(within(selected).getByText("Nova")).toHaveTextContent("Nova");

      const replacement = {

        ...tracked,
        player_roster: {
          ...tracked.player_roster,
          generation: 2,
          players: tracked.player_roster.players.map((player) =>
            player.user_id === 245 ? { ...player, display_name: "Updated Nova" } : player
          )
        }

      };
      view.rerender(<__PlayerPanel {...props} state={replacement} />);
      await waitFor(() => expect(order()).toEqual(["Focus Updated Nova", "Focus Sirius"]));
      expect(sort).toHaveBeenLastCalledWith(replacement.player_roster.players, "245");
      expect(within(selected).getByText("Updated Nova")).toHaveTextContent("Updated Nova");
      expect(within(selected).queryByText("Nova")).toBeNull();

      const untracked = { ...replacement, player_actions: { spectate: null, track: null } };
      view.rerender(<__PlayerPanel {...props} state={untracked} />);
      expect(sort.mock.results.at(-1)?.value).toBe(replacement.player_roster.players);
      expect(order()).toEqual(["Focus Updated Nova", "Focus Sirius"]);
    } finally {
      sort.mockRestore();
    }

  });

});
