import { act, cleanup, fireEvent, render, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { auth_state } from "../../../../src/lib/bridge/__auth";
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

const __bridge = vi.hoisted(() => ({ invoke_backend: vi.fn() }));
const __auth   = vi.hoisted(() => ({ get_auth_state: vi.fn(), listen_auth_state: vi.fn(), sign_out: vi.fn() }));

vi.mock("../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => "app",
  invoke_backend: __bridge.invoke_backend
}));

vi.mock("../../../../src/lib/bridge/__auth", async () => {

  const actual = await vi.importActual<typeof import("../../../../src/lib/bridge/__auth")>(
    "../../../../src/lib/bridge/__auth"
  );

  return {
    ...actual,
    get_auth_state: __auth.get_auth_state,
    listen_auth_state: __auth.listen_auth_state,
    sign_out: __auth.sign_out
  };

});

function state(): app_state {

  const affinity = { affinity: 0, applied: false, error: null, requested: false };

  return {
    state_epoch: "settings-profile-test",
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

function auth(overrides: Partial<auth_state> = {}): auth_state {

  return {
    build_id: "test-build",
    device_id: "test-device",
    expires_at_s: "1700000090",
    failure_code: null,
    generation: "1",
    release_id: "test-release",
    retryable: false,
    session_id: "session-a",
    status: "active",
    ...overrides
  };

}

function profile(overrides: Record<string, unknown> = {}) {

  return {
    account_created_at_s: "1600000000",
    discord_avatar_url: null,
    discord_display_name: "Profile User",
    discord_id: "123456789012345678",
    discord_username: "profile_user",
    identity_available: true,
    license_available: true,
    license_expires_at_s: "1800000000",
    license_key: "REAL-PROFILE-KEY",
    profile_available: true,
    session_since_s: "1700000000",
    streak_days: null,
    ...overrides
  };

}

function render_profile(hidden = false) {

  const current = state();
  current.settings.application.security.hide_account_details = hidden;

  const port: settings_port = {

    get_state: vi.fn(async () => current),
    subscribe: vi.fn(async () => () => undefined),
    update_settings: vi.fn(async () => current)

  };
  const store = create_settings_store(port);
  const view  = render(
    <__Settings
      hotkey_list_visible
      on_close              = {vi.fn()}
      on_hotkey_list_change = {vi.fn()}
      on_notify             = {vi.fn()}
      store                 = {store}
    />
  );

  return { store, view };

}

let emit_auth: ((next: auth_state) => void) | null;

beforeEach(() => {

  emit_auth = null;
  __bridge.invoke_backend.mockReset();
  __auth.get_auth_state.mockReset();
  __auth.listen_auth_state.mockReset();
  __auth.sign_out.mockReset();
  __auth.get_auth_state.mockResolvedValue(auth());
  __auth.listen_auth_state.mockImplementation(async (callback: (next: auth_state) => void) => {

    emit_auth = callback;
    return () => undefined;

  });
  __auth.sign_out.mockResolvedValue({ ...auth(), status: "signed_out", session_id: null });
  __bridge.invoke_backend.mockImplementation((command: string) => {

    if (command === "get_profile_state") return Promise.resolve(profile());
    return Promise.resolve(undefined);

  });

});

afterEach(() => {

  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllEnvs();

});

describe("settings profile contracts", () => {

  it("uses the requested development identity without claiming a real license", async () => {

    __auth.get_auth_state.mockResolvedValue(
      auth({ build_id: "a7mc-dev-bypass", release_id: "00000000-0000-4000-8000-00000000d003" })
    );
    __bridge.invoke_backend.mockResolvedValue(profile({ profile_available: false, discord_id: null }));
    const { view } = render_profile();
    const page     = await within(view.container).findByRole("region", { name: "Account profile" });

    await waitFor(() => expect(page).toHaveTextContent("1118453649727823974"));
    expect(page).toHaveTextContent("@shangenbao");
    expect(page).toHaveTextContent("Development bypass");
    expect(page).toHaveTextContent("Waiting for account data from the backend");
    expect(page).not.toHaveTextContent("REAL-PROFILE-KEY");
    expect(page).not.toHaveTextContent("Lifetime");
    expect(__bridge.invoke_backend).toHaveBeenCalledWith("get_profile_state");

  });

  it("never substitutes the development identity in a production frontend", async () => {

    vi.stubEnv("DEV", false);
    __auth.get_auth_state.mockResolvedValue(
      auth({ build_id: "a7mc-dev-bypass", release_id: "00000000-0000-4000-8000-00000000d003" })
    );
    const { view } = render_profile();
    const page     = await within(view.container).findByRole("region", { name: "Account profile" });

    await waitFor(() => expect(page).toHaveTextContent("@profile_user"));
    expect(page).not.toHaveTextContent("1118453649727823974");

  });

  it("drops the development identity when the auth source changes", async () => {

    __auth.get_auth_state.mockResolvedValue(
      auth({ build_id: "a7mc-dev-bypass", release_id: "00000000-0000-4000-8000-00000000d003" })
    );
    __bridge.invoke_backend.mockResolvedValueOnce(profile({ profile_available: false, discord_id: null }));
    const { view } = render_profile();
    const page     = await within(view.container).findByRole("region", { name: "Account profile" });

    await waitFor(() => expect(page).toHaveTextContent("1118453649727823974"));
    act(() => emit_auth?.(auth()));
    await waitFor(() => expect(page).toHaveTextContent("@profile_user"));
    expect(page).not.toHaveTextContent("1118453649727823974");
    expect(page).not.toHaveTextContent("Development bypass");

  });

  it("loads the target account metadata and key while development bypass stays active", async () => {

    __auth.get_auth_state.mockResolvedValue(
      auth({ build_id: "a7mc-dev-bypass", release_id: "00000000-0000-4000-8000-00000000d003" })
    );
    __bridge.invoke_backend.mockResolvedValue(
      profile({ discord_id: "1118453649727823974", discord_username: "current_name", streak_days: 7 })
    );
    const { view } = render_profile();
    const page     = await within(view.container).findByRole("region", { name: "Account profile" });

    await waitFor(() => expect(page).toHaveTextContent("@current_name"));
    expect(page).toHaveTextContent("Account data loaded from the backend");
    expect(page.querySelector('[data-profile-field="License expires"]')).not.toHaveTextContent("Unavailable");
    expect(page.querySelector('[data-profile-field="Account created"]')).not.toHaveTextContent("Unavailable");
    expect(page.querySelector('[data-profile-field="Streak"]')).toHaveTextContent("7");
    fireEvent.click(within(page).getByRole("button", { name: "Show key" }));
    expect(page).toHaveTextContent("REAL-PROFILE-KEY");
    expect(page).toHaveTextContent("Development bypass");

  });

  it("rejects another account instead of mixing its license with the bypass identity", async () => {

    __auth.get_auth_state.mockResolvedValue(
      auth({ build_id: "a7mc-dev-bypass", release_id: "00000000-0000-4000-8000-00000000d003" })
    );
    const { view } = render_profile();

    await within(view.container).findByText("The backend returned a different Discord account.");
    expect(view.container).not.toHaveTextContent("@profile_user");
    expect(view.container).not.toHaveTextContent("REAL-PROFILE-KEY");

  });

  it("redacts the development identity when account details are hidden", async () => {

    __auth.get_auth_state.mockResolvedValue(
      auth({ build_id: "a7mc-dev-bypass", release_id: "00000000-0000-4000-8000-00000000d003" })
    );
    const { view } = render_profile(true);
    const page     = await within(view.container).findByRole("region", { name: "Account profile" });

    await waitFor(() => expect(page).toHaveTextContent("Account details hidden"));
    expect(page).not.toHaveTextContent("1118453649727823974");
    expect(page).not.toHaveTextContent("shangenbao");

  });

  it("keeps paid license expiry separate from the short session expiry", async () => {

    const { view }     = render_profile();
    const page         = within(view.container);
    const profile_page = await page.findByRole("region", { name: "Account profile" });

    await waitFor(() => expect(within(profile_page).getByText("Profile User")).toBeTruthy());
    expect(within(profile_page).getByText("@profile_user", { exact: true })).toBeTruthy();
    const session_expires = profile_page.querySelector('[data-profile-field="Session expires"]');
    const license_expires = profile_page.querySelector('[data-profile-field="License expires"]');
    const account_created = profile_page.querySelector('[data-profile-field="Account created"]');

    expect(session_expires).toHaveTextContent("Session expires");
    expect(license_expires).toHaveTextContent("License expires");
    expect(session_expires?.textContent).not.toBe(license_expires?.textContent);
    expect(account_created).toHaveTextContent("Account created");
    expect(profile_page).not.toHaveTextContent("Lifetime");

  });

  it("renders Lifetime only for verified profile metadata and keeps unknown expiry unavailable", async () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_profile_state") return Promise.resolve(profile({ license_expires_at_s: null }));
      return Promise.resolve(undefined);

    });
    const { view }     = render_profile();
    const page         = within(view.container);
    const profile_page = await page.findByRole("region", { name: "Account profile" });

    await waitFor(() =>
      expect(profile_page.querySelector('[data-profile-field="License expires"]')).toHaveTextContent("Lifetime")
    );

    cleanup();
    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_profile_state")
        return Promise.resolve(profile({ profile_available: false, license_expires_at_s: null }));
      return Promise.resolve(undefined);

    });
    const unknown         = render_profile();
    const unknown_page    = within(unknown.view.container);
    const unknown_profile = await unknown_page.findByRole("region", { name: "Account profile" });

    await waitFor(() =>
      expect(unknown_profile.querySelector('[data-profile-field="License expires"]')).toHaveTextContent("Unavailable")
    );
    expect(unknown_profile).not.toHaveTextContent("Lifetime");

  });

  it("does not invent Discord identity or streak data when the verified profile lacks them", async () => {

    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command === "get_profile_state")
        return Promise.resolve(
          profile({
            identity_available: false,
            discord_display_name: null,
            discord_username: null,
            discord_id: null,
            streak_days: null
          })
        );
      return Promise.resolve(undefined);

    });
    const { view }     = render_profile();
    const page         = within(view.container);
    const profile_page = await page.findByRole("region", { name: "Account profile" });

    await waitFor(() => expect(within(profile_page).getByText("Discord not linked")).toBeTruthy());
    expect(profile_page).not.toHaveTextContent("Profile User");
    expect(profile_page).not.toHaveTextContent("profile_user");
    expect(profile_page.querySelector('[data-profile-field="Discord ID"]')).toHaveTextContent("Not linked");
    expect(profile_page.querySelector('[data-profile-field="Streak"]')).toBeNull();
    expect(profile_page).toHaveTextContent("Discord identity is not linked.");

  });

  it("updates and clears profile data on auth events while rejecting stale requests", async () => {

    let finish_a!: (value: unknown) => void;
    let finish_b!: (value: unknown) => void;
    const request_a = new Promise((resolve) => {

      finish_a = resolve;

    });
    const request_b = new Promise((resolve) => {

      finish_b = resolve;

    });
    let profile_calls = 0;
    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command !== "get_profile_state") return Promise.resolve(undefined);
      profile_calls += 1;
      return profile_calls === 1 ? request_a : request_b;

    });
    const { view }     = render_profile();
    const page         = within(view.container);
    const profile_page = await page.findByRole("region", { name: "Account profile" });

    await waitFor(() => expect(profile_calls).toBe(1));
    act(() => emit_auth?.(auth({ session_id: "session-b", generation: "2", expires_at_s: "1700000180" })));
    await waitFor(() => expect(profile_calls).toBe(2));
    expect(within(profile_page).queryByText("Profile User")).toBeNull();

    act(() =>
      finish_a(profile({ discord_display_name: "Old User", discord_username: "old_user", license_key: "OLD-KEY" }))
    );
    await waitFor(() => expect(within(profile_page).queryByText("Old User")).toBeNull());
    act(() =>
      finish_b(profile({ discord_display_name: "New User", discord_username: "new_user", license_key: "NEW-KEY" }))
    );
    expect(await within(profile_page).findByText("New User")).toBeTruthy();

    act(() => emit_auth?.({ ...auth(), status: "signed_out", session_id: null, expires_at_s: null, generation: null }));
    await waitFor(() => expect(within(profile_page).queryByText("New User")).toBeNull());
    expect(within(profile_page).getByText("Profile unavailable")).toBeTruthy();

  });

  it("resets a failed avatar when an accepted auth refresh supplies a new URL", async () => {

    let finish_refresh!: (value: unknown) => void;
    const refresh = new Promise((resolve) => {

      finish_refresh = resolve;

    });
    let profile_calls = 0;
    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command !== "get_profile_state") return Promise.resolve(undefined);
      profile_calls += 1;
      return profile_calls === 1
        ? Promise.resolve(profile({ discord_avatar_url: "https://cdn.example.test/avatar-one.png" }))
        : refresh;

    });
    const { view }     = render_profile();
    const page         = within(view.container);
    const profile_page = await page.findByRole("region", { name: "Account profile" });
    const avatar       = await within(profile_page).findByRole("img", { name: "Profile User avatar" });

    await act(async () => {

      fireEvent.error(avatar);

    });
    expect(within(profile_page).getByRole("img", { name: "Profile User default avatar" })).toBeTruthy();
    act(() => emit_auth?.(auth({ expires_at_s: "1700000180" })));
    await waitFor(() => expect(profile_calls).toBe(2));
    act(() => finish_refresh(profile({ discord_avatar_url: "https://cdn.example.test/avatar-two.png" })));

    await waitFor(() =>
      expect(within(profile_page).getByRole("img", { name: "Profile User avatar" })).toHaveAttribute(
        "src",
        "https://cdn.example.test/avatar-two.png"
      )
    );

  });

  it("keeps profile load failures visible and retries the current auth session", async () => {

    let profile_calls = 0;
    __bridge.invoke_backend.mockImplementation((command: string) => {

      if (command !== "get_profile_state") return Promise.resolve(undefined);
      profile_calls += 1;
      return profile_calls === 1 ? Promise.reject(new Error("profile service offline")) : Promise.resolve(profile());

    });
    const { view }     = render_profile();
    const page         = within(view.container);
    const profile_page = await page.findByRole("region", { name: "Account profile" });

    await waitFor(() => expect(profile_calls).toBe(1));
    expect(await page.findByText("Profile state unavailable")).toBeTruthy();
    expect(page.getByText("profile service offline")).toBeTruthy();
    fireEvent.click(page.getByRole("button", { name: "Dismiss Profile state unavailable" }));
    await waitFor(() => expect(profile_calls).toBe(2));
    expect(await within(profile_page).findByText("Profile User")).toBeTruthy();

  });

});
