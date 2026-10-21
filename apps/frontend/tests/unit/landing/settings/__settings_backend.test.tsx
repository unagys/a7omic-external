import { act, fireEvent, render, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
  __application_defaults,
  __violence_district_defaults,
  create_settings_store,
  merge_settings,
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
    state_epoch: "settings-backend-test",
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
    settings_revision: 1,
    streamproof: { menu: affinity, notifications: affinity, overlay: affinity },
    target_pid: null,
    target_place_id: null,
    target_universe_id: null,
    target_version: null
  };

}

function backend_profile() {

  return {
    account_created_at_s: "1700000000",
    profile_available: true,
    session_since_s: "1777000000",
    identity_available: true,
    license_expires_at_s: "1779000000",
    license_available: true,
    discord_avatar_url: "https://cdn.example.test/avatar.png",
    discord_display_name: "Fixture User",
    discord_id: "123456789012345678",
    discord_username: "fixture_user",
    license_key: "REAL-FIXTURE-LICENSE-KEY",
    streak_days: 12
  };

}

function mock_backend(overrides: Record<string, unknown> = {}) {

  __invoke_backend.mockImplementation((command: string, args?: unknown) => {

    if (command in overrides) {
      const value = overrides[command];
      return typeof value === "function" ? (value as (args?: unknown) => unknown)(args) : value;
    }
    if (command === "get_auth_state")
      return Promise.resolve({
        build_id: "test-build",
        device_id: "test-device",
        expires_at_s: "1779000000",
        failure_code: null,
        generation: "test-generation",
        release_id: "test-release",
        retryable: false,
        session_id: "test-session",
        status: "active"
      });
    if (command === "get_profile_state") return Promise.resolve(backend_profile());
    return Promise.resolve(undefined);

  });

}

function create_harness(initial = state(), update_settings?: settings_port["update_settings"]) {

  let current                            = initial;
  let publish: (next: app_state) => void = () => undefined;
  const port: settings_port = {

    get_state: vi.fn(async () => current),
    subscribe: vi.fn(async (listener) => {

      publish = listener;
      return () => undefined;

    }),
    update_settings:
      update_settings ??
      vi.fn(async (patch) => {

        current = {
          ...current,
          settings: merge_settings(current.settings, patch),
          settings_revision: current.settings_revision + 1,
          state_revision: current.state_revision + 1
        };
        return current;

      })

  };
  const store     = create_settings_store(port);
  const on_notify = vi.fn();
  const view      = render(
    <__Settings
      hotkey_list_visible
      on_close              = {vi.fn()}
      on_hotkey_change      = {vi.fn()}
      on_hotkey_list_change = {vi.fn()}
      on_notify             = {on_notify}
      store                 = {store}
    />
  );

  return { emit: (next: app_state) => publish(next), on_notify, port, store, view };

}

afterEach(() => {

  __invoke_backend.mockReset();
  vi.restoreAllMocks();

});

describe("settings backend contracts", () => {

  it("stages a global keybind until Save without invoking the host callback", async () => {

    mock_backend();
    const on_hotkey_change = vi.fn();
    const current          = state();
    const harness          = create_harness(current);
    harness.view.rerender(
      <__Settings
        hotkey_list_visible
        on_close              = {vi.fn()}
        on_hotkey_change      = {on_hotkey_change}
        on_hotkey_list_change = {vi.fn()}
        on_notify             = {harness.on_notify}
        store                 = {harness.store}
      />
    );
    const page = within(harness.view.container);

    await page.findByRole("region", { name: "Account profile" });
    fireEvent.click(page.getByRole("button", { name: "Interface" }));
    fireEvent.click(await page.findByRole("button", { name: "Menu key: ;" }));
    fireEvent.keyDown(window, { code: "KeyK", key: "k" });

    expect(on_hotkey_change).not.toHaveBeenCalled();
    expect(harness.port.update_settings).not.toHaveBeenCalled();
    expect(page.getByRole("button", { name: "Menu key: K" })).toBeTruthy();

    fireEvent.click(
      within(page.getByRole("contentinfo", { name: "Unsaved settings actions" })).getByRole("button", {
        name: "Save settings"
      })
    );
    await waitFor(() =>
      expect(harness.port.update_settings).toHaveBeenCalledWith({
        application: { preferences: { keybinds: { menu_keybind: 75 } } }
      })
    );

  });

  it("keeps the draft and reports an error when the backend ignores a patch", async () => {

    mock_backend();
    const current         = state();
    const update_settings = vi.fn(async () => current);
    const harness         = create_harness(current, update_settings);
    const page            = within(harness.view.container);

    await page.findByRole("region", { name: "Account profile" });
    fireEvent.click(page.getByRole("button", { name: "Security" }));
    const streamproof = await page.findByRole("switch", { name: "Streamproof" });
    fireEvent.click(streamproof);
    expect(streamproof).toHaveAttribute("aria-checked", "true");

    fireEvent.click(
      within(page.getByRole("contentinfo", { name: "Unsaved settings actions" })).getByRole("button", {
        name: "Save settings"
      })
    );
    await waitFor(() =>
      expect(page.getByText("The backend did not confirm these settings. Your changes are still unsaved.")).toBeTruthy()
    );
    expect(streamproof).toHaveAttribute("aria-checked", "true");
    expect(page.getByRole("contentinfo", { name: "Unsaved settings actions" })).toBeTruthy();
    expect(update_settings).toHaveBeenCalledWith({ application: { security: { stream_proof: true } } });

  });

  it("masks a genuine profile fixture as soon as account privacy arrives in state", async () => {

    mock_backend();
    const current = state();
    const harness = create_harness(current);
    const page    = within(harness.view.container);
    const profile = await page.findByRole("region", { name: "Account profile" });

    await waitFor(() => expect(within(profile).getByText("Fixture User")).toBeTruthy());
    fireEvent.click(within(profile).getByRole("button", { name: "Show key" }));
    expect(within(profile).getByText("REAL-FIXTURE-LICENSE-KEY")).toBeTruthy();

    const streamer_hidden = {

      ...current,
      settings: merge_settings(current.settings, { application: { security: { streamer_mode: true } } }),
      settings_revision: current.settings_revision + 1,
      state_revision: current.state_revision + 1

    } as app_state;
    act(() => harness.emit(streamer_hidden));
    await waitFor(() => expect(within(profile).getByText("Private account")).toBeTruthy());
    expect(within(profile).queryByText("REAL-FIXTURE-LICENSE-KEY")).toBeNull();
    expect(within(profile).getByRole("button", { name: "Show key" })).toBeDisabled();

    const account_hidden = {

      ...streamer_hidden,
      settings: merge_settings(streamer_hidden.settings, {
        application: { security: { streamer_mode: false, hide_account_details: true } }
      }),
      settings_revision: streamer_hidden.settings_revision + 1,
      state_revision: streamer_hidden.state_revision + 1

    } as app_state;
    act(() => harness.emit(account_hidden));
    await waitFor(() => expect(within(profile).getByText("Account details hidden")).toBeTruthy());

  });

  it("locks config loading behind pending changes and installs the backend receipt after Save is clear", async () => {

    const current = state();
    const loaded  = state();
    loaded.state_revision = 5;
    loaded.settings_revision = 5;
    loaded.settings.application.client.auto_detect = false;
    const entry = {

      auto_load: false,
      id: "bundle:night setup",
      modified_at_ms: 1_777_000_000_000,
      name: "night setup",
      profile: null,
      scope: "bundle",
      size: 4096,
      version: 3

    } as const;
    mock_backend({
      list_configs: () => Promise.resolve([entry]),
      preview_config: () => Promise.resolve({ affected_scopes: ["settings", "universal"] }),
      load_config: () => Promise.resolve(loaded)
    });
    const harness = create_harness(current);
    const install = vi.spyOn(harness.store, "install");
    vi.spyOn(window, "confirm").mockReturnValue(true);
    const page = within(harness.view.container);

    await page.findByRole("region", { name: "Account profile" });
    fireEvent.click(page.getByRole("button", { name: "Security" }));
    fireEvent.click(await page.findByRole("switch", { name: "Streamproof" }));
    fireEvent.click(page.getByRole("button", { name: "Configuration" }));
    const locked_load = await page.findByRole("button", { name: "Load" });
    expect(locked_load).toBeDisabled();

    fireEvent.click(
      within(page.getByRole("contentinfo", { name: "Unsaved settings actions" })).getByRole("button", {
        name: "Undo unsaved settings"
      })
    );
    await waitFor(() => expect(page.getByRole("button", { name: "Load" })).not.toBeDisabled());
    fireEvent.click(page.getByRole("button", { name: "Load" }));

    await waitFor(() =>
      expect(__invoke_backend).toHaveBeenCalledWith("preview_config", { name: "night setup", scope: "bundle" })
    );
    await waitFor(() =>
      expect(__invoke_backend).toHaveBeenCalledWith("load_config", { name: "night setup", scope: "bundle" })
    );
    await waitFor(() => expect(install).toHaveBeenCalledWith(loaded));

  });

  it("shows the backend failure when a Roblox rescan is rejected", async () => {

    mock_backend({
      rescan_game: () => Promise.reject(new Error("Roblox watcher unavailable"))
    });
    const harness = create_harness();
    const page    = within(harness.view.container);

    await page.findByRole("region", { name: "Account profile" });
    fireEvent.click(page.getByRole("button", { name: "Client" }));
    fireEvent.click(await page.findByRole("button", { name: "Rescan" }));

    const notice = await page.findByRole("status", { name: "Rescan failed" });
    expect(within(notice).getByText("Roblox watcher unavailable")).toBeTruthy();

  });

});
