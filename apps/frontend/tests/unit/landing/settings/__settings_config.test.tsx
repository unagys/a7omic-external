import { fireEvent, render, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import {
  __application_defaults,
  __violence_district_defaults,
  create_settings_store,
  type app_state,
  type settings_port
} from "../../../../src/lib/settings/__store";
import { __universal_defaults } from "../../../../src/lib/__universal";
import { __assist_defaults } from "../../../../src/lib/__bladeball";
import { __settings as __Settings } from "../../../../src/landing/settings/__settings";

const { invoke_backend: __invoke_backend } = vi.hoisted(() => ({ invoke_backend: vi.fn() }));

vi.mock("../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => "app",
  invoke_backend: __invoke_backend
}));

function state(): app_state {

  const affinity = { affinity: 0, applied: false, error: null, requested: false };

  return {
    state_epoch: "test",
    state_revision: 1,
    connection: "searching",
    error: null,
    menu_open: true,
    notification_receipt: {
      focused: false,
      notification_id: null,
      observed_at_ms: null,
      reason: null,
      source_key: null,
      source_sequence: null,
      status: "idle",
      visible: false
    },
    player_mods_state: {
      camera_fov_applied: false,
      fall_guard_ready: false,
      fly_applied: false,
      foreground: false,
      jump_applied: false,
      jump_power_applied: false,
      last_error: null,
      noclip_applied: false,
      requested_jump: "disabled",
      spinbot_applied: false,
      status: "",
      stun_applied: false,
      updated_at_ms: 0,
      walkspeed_applied: false,
      writes: 0
    },
    profile_error: null,
    profile_status: "idle",
    selected_game: null,
    settings: {
      application: structuredClone(__application_defaults),
      assist: structuredClone(__assist_defaults),
      universal: structuredClone(__universal_defaults),
      violence_district: structuredClone(__violence_district_defaults)
    },
    settings_revision: 7,
    streamproof: { menu: affinity, notifications: affinity, overlay: affinity },
    target_pid: null,
    target_place_id: null,
    target_universe_id: null,
    target_version: null
  };

}

describe("v2 configuration center", () => {

  it("renders real scoped entries and previews before apply", async () => {

    const current = state();
    const entry = {

      auto_load: false,
      id: "bundle:night setup",
      modified_at_ms: 1_777_000_000_000,
      name: "night setup",
      profile: null,
      scope: "bundle",
      size: 4096,
      version: 3

    };

    __invoke_backend.mockImplementation((command: string) => {

      if (command === "get_auth_state") return Promise.resolve({ status: "active" });
      if (command === "get_profile_state")
        return Promise.resolve({
          active_since_s: "1777000000",
          discord_username: "xxxx",
          license_key: "0123456789ABCDEF0123456789ABCDEF"
        });
      if (command === "list_configs") return Promise.resolve([entry]);
      if (command === "preview_config") return Promise.resolve({ affected_scopes: ["settings", "universal"] });
      if (command === "load_config") return Promise.resolve(current);
      return Promise.resolve(undefined);

    });
    const port: settings_port = {

      get_state: vi.fn().mockResolvedValue(current),
      subscribe: vi.fn(async () => () => undefined),
      update_settings: vi.fn(async () => current)

    };
    vi.spyOn(window, "confirm").mockReturnValue(true);
    const view = render(
      <__Settings
        hotkey_list_visible
        on_close              = {vi.fn()}
        on_hotkey_list_change = {vi.fn()}
        on_notify             = {vi.fn()}
        store                 = {create_settings_store(port)}
      />
    );
    const page = within(view.container);

    await page.findByRole("region", { name: "Account profile" });
    fireEvent.click(page.getByRole("button", { name: "Configuration" }));
    expect(await page.findByText("night setup")).toBeTruthy();
    expect(page.getByText("Saved configurations")).toBeTruthy();
    expect(page.queryByRole("button", { name: "New config" })).toBeNull();
    expect(page.queryByRole("button", { name: "Import" })).toBeNull();
    expect(page.queryByRole("button", { name: "Refresh" })).toBeNull();
    expect(page.queryByRole("textbox", { name: "Search configs" })).toBeNull();
    expect(page.queryByLabelText("Filter by scope")).toBeNull();
    expect(page.queryByLabelText("Sort configs")).toBeNull();
    fireEvent.click(page.getByRole("button", { name: "Load" }));

    await waitFor(() =>
      expect(__invoke_backend).toHaveBeenCalledWith("preview_config", { name: "night setup", scope: "bundle" })
    );
    expect(__invoke_backend).toHaveBeenCalledWith("load_config", { name: "night setup", scope: "bundle" });

  });

  it("routes config load errors through the A7OMIC notification stack", async () => {

    const current   = state();
    const on_notify = vi.fn();

    __invoke_backend.mockImplementation((command: string) => {

      if (command === "get_auth_state") return Promise.resolve({ status: "active" });
      if (command === "get_profile_state")
        return Promise.resolve({
          active_since_s: "1777000000",
          discord_username: "xxxx",
          license_key: "0123456789ABCDEF0123456789ABCDEF"
        });
      if (command === "list_configs") return Promise.reject(new Error("The config service is unavailable."));
      return Promise.resolve(undefined);

    });
    const port: settings_port = {

      get_state: vi.fn().mockResolvedValue(current),
      subscribe: vi.fn(async () => () => undefined),
      update_settings: vi.fn(async () => current)

    };
    const view = render(
      <__Settings
        hotkey_list_visible
        on_close              = {vi.fn()}
        on_hotkey_list_change = {vi.fn()}
        on_notify             = {on_notify}
        store                 = {create_settings_store(port)}
      />
    );
    const page = within(view.container);

    await page.findByRole("region", { name: "Account profile" });
    fireEvent.click(page.getByRole("button", { name: "Configuration" }));

    await waitFor(() =>
      expect(on_notify).toHaveBeenCalledWith({
        description: "The config service is unavailable.",
        kind: "warning",
        title: "Configs could not be loaded"
      })
    );
    expect(page.queryByRole("status", { name: "Configs could not be loaded" })).toBeNull();

  });

});
