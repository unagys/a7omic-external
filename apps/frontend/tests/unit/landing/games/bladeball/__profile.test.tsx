import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  __ability_trigger_defaults,
  __auto_parry_defaults,
  __auto_spam_defaults,
  __ball_stats_defaults,
  __esp_defaults,
  __fastflag_defaults,
  __manual_spam_defaults,
  __player_bindings_defaults,
  __player_mods_defaults,
  __ranked_tracker_defaults,
  __trigger_defaults
} from "../../../../../src/lib/__bladeball";
import {
  __application_defaults,
  type app_state,
  type settings_snapshot,
  type settings_store
} from "../../../../../src/lib/settings/__store";
import { __blade_ball_profile as __BladeBallProfile } from "../../../../../src/landing/games/bladeball/__profile";

const __bridge = vi.hoisted(() => ({
  invoke: vi.fn()
}));

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => "native",
  invoke_backend: __bridge.invoke
}));

function make_state(): app_state {

  return {
    connection: "attached",
    error: null,
    menu_open: true,
    profile_error: null,
    profile_status: "active",
    selected_game: "blade_ball",
    settings: {
      ability_triggerbot: structuredClone(__ability_trigger_defaults),
      application: structuredClone(__application_defaults),
      auto_parry: structuredClone(__auto_parry_defaults),
      auto_spam: structuredClone(__auto_spam_defaults),
      ball_stats: structuredClone(__ball_stats_defaults),
      esp: structuredClone(__esp_defaults),
      fastflags: structuredClone(__fastflag_defaults),
      manual_spam: structuredClone(__manual_spam_defaults),
      player_bindings: structuredClone(__player_bindings_defaults),
      player_mods: structuredClone(__player_mods_defaults),
      ranked_tracker: structuredClone(__ranked_tracker_defaults),
      triggerbot: structuredClone(__trigger_defaults)
    },
    settings_revision: 1,
    state_epoch: "blade-profile",
    state_revision: 1
  } as unknown as app_state;

}

function make_store() {

  const state = make_state();

  const snapshot = {

    error: null,
    loading: false,
    pending_fields: [],
    revision: 1,
    save_state: "idle",
    state

  } as settings_snapshot;
  const barrier      = vi.fn().mockResolvedValue({ error: null, state, status: "saved" });
  const flush_slider = vi.fn().mockResolvedValue(undefined);
  const install      = vi.fn();
  const queue_slider = vi.fn();
  const update       = vi.fn().mockResolvedValue({ error: null, state, status: "saved" });
  const store = {

    barrier,
    flush_slider,
    get_snapshot: () => snapshot,
    install,
    queue_slider,
    subscribe: () => () => undefined,
    update

  } as unknown as settings_store;

  return { barrier, flush_slider, install, queue_slider, state, store, update };

}

describe("Blade Ball profile settings", () => {

  afterEach(cleanup);

  beforeEach(() => {

    __bridge.invoke.mockReset();

  });

  it("writes player bindings, values, FastFlags, and application preferences to native settings", async () => {

    const { queue_slider, store, update } = make_store();
    const view                            = render(<__BladeBallProfile page="blade_player_movement" store={store} />);

    fireEvent.click(screen.getByRole("switch", { name: "Walkspeed enabled" }));
    expect(update).toHaveBeenLastCalledWith({ player_mods: { walkspeed_enabled: true } });
    expect(screen.queryByRole("button", { name: "Walkspeed notifications" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Walkspeed keybind settings" }));
    fireEvent.click(screen.getByRole("button", { name: "Walkspeed notifications" }));
    expect(update).toHaveBeenLastCalledWith({ player_bindings: { walkspeed: { notify: true } } });
    fireEvent.change(screen.getByRole("slider", { name: "Walk speed" }), { target: { value: "1000" } });
    expect(queue_slider).toHaveBeenLastCalledWith({ player_mods: { walkspeed: 1000 } });
    expect(screen.queryByText("Override the local player's movement speed while active")).toBeNull();

    view.rerender(<__BladeBallProfile page="blade_fastflags" store={store} />);
    expect(screen.queryByText("Apply the existing A7OMIC FPS preset")).toBeNull();
    expect(
      screen.getByText(
        "Blade Ball's vendor baseline warns that FastFlags can cause bans and may require a Roblox restart. These controls expose only A7OMIC presets with native restore ownership."
      )
    ).toBeInTheDocument();
    fireEvent.click(screen.getByRole("switch", { name: "FPS Boost enabled" }));
    expect(update).toHaveBeenLastCalledWith({ fastflags: { fps_boost: true } });

    view.rerender(<__BladeBallProfile page="blade_interface" store={store} />);
    expect(screen.queryByText("Dim the game behind the feature window")).toBeNull();
    fireEvent.click(screen.getByRole("switch", { name: "Background dimming enabled" }));
    expect(update).toHaveBeenLastCalledWith({
      application: { preferences: { interface: { background_dimming: false } } }
    });

    view.rerender(<__BladeBallProfile page="blade_application" store={store} />);
    expect(screen.queryByText("Show the live overlay frame rate")).toBeNull();
    expect(screen.getByText("Request native capture exclusion for supported A7OMIC windows")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("switch", { name: "Staff detection enabled" }));
    expect(update).toHaveBeenLastCalledWith({ application: { preferences: { behavior: { staff_detection: true } } } });

    await waitFor(() => expect(update).toHaveBeenCalledTimes(5));

  });

  it("loads, creates, and assigns auto-load through the Blade Ball config service", async () => {

    const { barrier, install, state, store } = make_store();
    const entry = {

      auto_load: false,
      modified_at_ms: 1,
      name: "default",
      profile: "blade_ball",
      scope: "blade_ball",
      size: 128,
      version: 3

    };

    __bridge.invoke.mockImplementation((command) => {

      if (command === "list_configs") return Promise.resolve([entry]);
      if (command === "preview_config") return Promise.resolve({ affected_scopes: ["blade_ball"] });
      if (command === "load_config") return Promise.resolve(state);
      if (command === "save_config" || command === "set_config_auto_load") return Promise.resolve(null);
      throw new Error("unexpected command " + command);

    });
    render(<__BladeBallProfile page="blade_configs" store={store} />);

    const load = await screen.findByRole("button", { name: "Load" });

    await waitFor(() => expect(load).toBeEnabled());
    fireEvent.click(load);
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("preview_config", { name: "default", scope: "blade_ball" })
    );
    expect(__bridge.invoke).toHaveBeenCalledWith("load_config", { name: "default", scope: "blade_ball" });
    expect(install).toHaveBeenCalledWith(state);

    fireEvent.change(screen.getByRole("textbox", { name: "Blade Ball Config Name" }), { target: { value: "ranked" } });
    fireEvent.click(screen.getByRole("button", { name: "Create" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("save_config", { name: "ranked", scope: "blade_ball" })
    );

    fireEvent.click(screen.getByRole("switch", { name: "Blade Ball config auto load" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("set_config_auto_load", { name: "default", scope: "blade_ball" })
    );
    expect(barrier).toHaveBeenCalledTimes(3);

  });

});
