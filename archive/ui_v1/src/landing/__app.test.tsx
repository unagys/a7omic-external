import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { __App, __default_streamproof, __get_test_settings } from "./__app";
import { __DesignPlayground } from "./debug/__design_playground";
import { __WorkspaceDebugPanel } from "./debug/__workspace_debug_panel";

const { __invoke, __listeners, __start_dragging } = vi.hoisted(() => ({
  __invoke: vi.fn(),
  __listeners: new Map<string, (event: { payload: unknown }) => void>(),
  __start_dragging: vi.fn(),
}));

const __default_settings = __get_test_settings();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: __invoke,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn((event: string, callback: (event: { payload: unknown }) => void) => {

    __listeners.set(event, callback);
    return Promise.resolve(() => __listeners.delete(event));

  }),
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    minimize: vi.fn().mockResolvedValue(undefined),
    startDragging: __start_dragging,
    toggleMaximize: vi.fn().mockResolvedValue(undefined),
  }),
}));

async function unlock() {

  fireEvent.click(await screen.findByRole("button", { name: "Get started" }));
  fireEvent.change(await screen.findByLabelText("License key"), { target: { value: "test-license" } });
  fireEvent.click(await screen.findByRole("button", { name: "Continue" }));
  await screen.findByLabelText("Workspace canvas");
  await waitFor(() => expect(document.querySelector("[data-login-page]")).not.toBeInTheDocument());

}

function profile_app_state(profile: "blade_ball" | "universal" | "violence_district" | null) {

  return {
    connection: profile ? "attached" : "searching",
    error: null,
    menu_open: true,
    profile_error: null,
    profile_status: profile ? "active" : "idle",
    selected_game: profile,
    settings: __default_settings,
    streamproof: __default_streamproof,
    target_pid: profile ? 7421 : null,
    target_version: profile ? "version-test" : null,
  };

}

function auth_state(
  status: "active" | "denied" | "expired" | "signed_out" | "unavailable",
  failure_code: string | null = status === "expired" ? "lease_expired" : null,
) {

  return {
    status,
    session_id: status === "active" ? "22222222-2222-4222-8222-222222222222" : null,
    device_id: status === "active" ? "33333333-3333-4333-8333-333333333333" : null,
    release_id: status === "active" ? "44444444-4444-4444-8444-444444444444" : null,
    build_id: status === "active" ? "a7mc-test" : null,
    generation: status === "active" ? "1" : null,
    expires_at_s: status === "active" ? "1787418090" : null,
    failure_code,
    retryable: false,
  };

}

const __profile_catalog = [

  { availability: "available", label: "Blade Ball", profile: "blade_ball", reason: null },
  { availability: "available", label: "Universal", profile: "universal", reason: null },
  { availability: "available", label: "Violence District", profile: "violence_district", reason: null },
  { availability: "unavailable", label: "Hypershoot", profile: "hypershoot", reason: "runtime is not implemented yet" },

] as const;

async function choose_blade_ball() {

  fireEvent.click(screen.getByRole("button", { name: "Select Blade Ball" }));
  await waitFor(() => expect(__invoke).toHaveBeenCalledWith("select_game_profile", { profile: "blade_ball" }));
  const autoparry = await screen.findByRole("button", { name: "Autoparry" });

  fireEvent.click(autoparry);
  await screen.findByRole("heading", { name: "Auto Parry", level: 1 });

}

async function unlock_blade_ball() {

  await unlock();
  await choose_blade_ball();

}

describe("app", () => {

  beforeEach(() => {

    __invoke.mockReset();
    __listeners.clear();
    __invoke.mockImplementation((command: string, args?: { profile?: "blade_ball" | "universal" | "violence_district" | null }) => {

      if (command === "select_game_profile") return Promise.resolve(profile_app_state(args?.profile ?? null));
      if (command === "get_app_state") return Promise.resolve(profile_app_state(null));
      if (command === "get_auth_state") return Promise.resolve(auth_state("signed_out"));
      if (command === "restore_saved_login") return Promise.resolve(auth_state("signed_out"));
      if (command === "list_game_profiles") return Promise.resolve(__profile_catalog);
      if (command === "login_with_license") return Promise.resolve(auth_state("active"));
      if (command === "sign_out") return Promise.resolve(auth_state("signed_out"));
      return Promise.resolve(undefined);

    });
    __start_dragging.mockReset();
    __start_dragging.mockResolvedValue(undefined);

  });

  it("shows the login gate and validates the license key", async () => {

    render(<__App />);

    expect(screen.getByRole("heading", { name: "A7OMIC" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Get started" })).toBeInTheDocument();
    expect(document.querySelector("[data-login-page]")).toHaveClass("bg-transparent");
    expect(document.querySelector("[data-login-card]")).toBeInTheDocument();
    expect(document.querySelector("[data-login-backdrop]")).not.toBeInTheDocument();
    fireEvent.mouseDown(document.querySelector("[data-login-card]")!, { button: 0 });
    await waitFor(() => expect(__start_dragging).toHaveBeenCalledTimes(1));
    fireEvent.click(screen.getByRole("button", { name: "Get started" }));
    fireEvent.click(await screen.findByRole("button", { name: "Continue" }));
    expect(await screen.findByText("Enter a license key to continue.")).toBeInTheDocument();

  });

  it("restores a remembered device login without asking for the license again", async () => {

    __invoke.mockImplementation((command: string) => {

      if (command === "restore_saved_login") return Promise.resolve(auth_state("active"));
      if (command === "get_app_state") return Promise.resolve(profile_app_state(null));
      if (command === "list_game_profiles") return Promise.resolve(__profile_catalog);
      return Promise.resolve(undefined);

    });
    render(<__App />);

    await screen.findByLabelText("Workspace canvas");
    expect(__invoke).toHaveBeenCalledWith("restore_saved_login");
    expect(__invoke.mock.calls.some(([command]) => command === "login_with_license")).toBe(false);
    expect(document.querySelector("[data-login-page]")).not.toBeInTheDocument();

  });

  it("starts on the game selector and keeps settings available without a profile", async () => {

    render(<__App />);
    await unlock();

    expect(screen.getByRole("heading", { name: "Choose a game profile", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Select Universal" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Select Blade Ball" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Select Violence District" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Hypershoot unavailable" })).toBeDisabled();
    expect(__invoke).not.toHaveBeenCalledWith("select_game_profile", { profile: "violence_district" });
    expect(screen.queryByRole("button", { name: "Autoparry" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Aimbot" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(screen.getByLabelText("Workspace canvas")).not.toBeEmptyDOMElement();
    expect(screen.getByRole("heading", { name: "Settings", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Menu" })).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Streamproof" })).toHaveAttribute("aria-checked", "true");
    fireEvent.click(screen.getByRole("switch", { name: "Streamproof" }));
    const warning_dialog = screen.getByRole("dialog", { name: "Turn off Streamproof?" });
    const app_shell      = screen.getByRole("main");

    expect(warning_dialog).toBeInTheDocument();
    expect(app_shell).toHaveAttribute("data-app-shell");
    expect(app_shell).toContainElement(warning_dialog);
    expect(screen.getByLabelText("Workspace canvas")).not.toContainElement(warning_dialog);
    expect(warning_dialog.parentElement).toHaveClass("absolute", "inset-0");
    expect(warning_dialog.parentElement?.parentElement).toBe(app_shell);
    expect(screen.getByRole("switch", { name: "Streamproof" })).toHaveAttribute("aria-checked", "true");
    fireEvent.click(screen.getByRole("button", { name: "Keep enabled" }));
    fireEvent.click(screen.getByRole("switch", { name: "Streamproof" }));
    fireEvent.click(screen.getByRole("button", { name: "Turn off" }));
    expect(screen.getByRole("switch", { name: "Streamproof" })).toHaveAttribute("aria-checked", "false");
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { misc: { stream_proof: false } },
    }));
    expect(screen.getByRole("button", { name: "Menu Key keybind: Insert" })).toHaveClass("w-fit");
    const display_fps  = screen.getByRole("switch", { name: "Display FPS" });
    const display_ping = screen.getByRole("switch", { name: "Display Ping" });

    expect(display_fps).toHaveAttribute("aria-checked", "false");
    expect(display_ping).toHaveAttribute("aria-checked", "false");
    fireEvent.click(display_fps);
    fireEvent.click(display_ping);
    expect(display_fps).toHaveAttribute("aria-checked", "true");
    expect(display_ping).toHaveAttribute("aria-checked", "true");
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { misc: { display_fps: true } },
    }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { misc: { display_ping: true } },
    }));

    fireEvent.click(screen.getByRole("tab", { name: "Game" }));
    expect(within(screen.getByLabelText("Workspace canvas")).getByRole("heading", { name: "Game" })).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Fast Loading" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("switch", { name: "Auto Select Game" })).toHaveAttribute("aria-checked", "false");
    expect(screen.getByRole("button", { name: "Rescan" })).toHaveClass("h-7", "border-0", "bg-transparent");
    expect(screen.getByRole("button", { name: "Rescan" })).toHaveClass("text-[12px]");
    expect(screen.getByRole("button", { name: "Rescan" }).querySelector("img")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Return" })).toHaveClass("h-7", "border-0", "bg-transparent", "text-[12px]");
    expect(screen.getByText("Current Roblox Version")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("tab", { name: "Miscellaneous" }));
    expect(screen.getByRole("heading", { name: "Miscellaneous" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Eject" })).toHaveClass("h-7", "border-0", "bg-transparent", "text-[12px]");
    expect(screen.getByRole("button", { name: "Eject" }).querySelector("img")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Sign out" })).toHaveClass("h-7", "text-[12px]");
    expect(screen.getByRole("switch", { name: "Staff Detector" })).toHaveAttribute("aria-checked", "false");
    expect(screen.queryByRole("combobox", { name: "Appearance" })).not.toBeInTheDocument();
    expect(screen.getByText("Copyright © 2026 A7OMIC LancarJaya")).toBeInTheDocument();
    expect(screen.getByText("Made with love by 7Kim")).toBeInTheDocument();
    expect(screen.queryByText("Authorized test target")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Game Selector" }));
    await choose_blade_ball();
    for (const tab of ["Game Selector", "Autoparry", "External 2 Logic", "Triggerbot", "Ability Triggerbot", "Auto Spam", "Manual Spam", "Ball Stats", "ESP", "Player Mods", "FastFlags", "Ranked Tracker", "Settings", "Configs"]) {
      expect(screen.getByRole("button", { name: tab })).toBeInTheDocument();
    }
    for (const unfinished of ["Player", "Cloud", "Workspace Debug", "Design Playground"]) {
      expect(screen.queryByRole("button", { name: unfinished })).not.toBeInTheDocument();
    }
    expect(screen.getByRole("button", { name: "Settings" })).toHaveClass("h-8");
    expect(screen.getByRole("button", { name: "Account" })).toBeInTheDocument();
    expect(screen.getByAltText("Account avatar")).toBeInTheDocument();
    expect(screen.getAllByText("{Display_Name}")).toHaveLength(1);
    expect(screen.getAllByText("Expire until...")).toHaveLength(1);

  });

  it("matches the reference Auto Parry settings surface", async () => {

    render(<__App />);
    await unlock_blade_ball();

    expect(screen.getByRole("heading", { name: "General" })).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Auto Parry" })).toHaveAttribute("aria-checked", "false");
    expect(screen.getByRole("button", { name: "Auto Parry activation mode: Toggle" })).toBeInTheDocument();
    const auto_parry_keybind = screen.getByRole("button", { name: "Auto Parry keybind: F6" });

    expect(auto_parry_keybind).toHaveClass("w-fit", "min-w-0");
    expect(auto_parry_keybind.querySelector('[data-slot="cmd-box-icon"]')).toBeInTheDocument();
    expect(screen.getAllByText("Automatically parries the ball.")).toHaveLength(2);
    expect(screen.getByRole("button", { name: "Parry Type: Keyboard" })).toBeInTheDocument();
    expect(screen.queryByText("Parry Accuracy")).not.toBeInTheDocument();
    expect(screen.queryByText("Distance Variation")).not.toBeInTheDocument();
    expect(screen.queryByText("Physics & Timing")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Settings feature tab" }));
    expect(screen.getByRole("switch", { name: "Dot Protection" })).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "Curve Multiplier" })).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Cooldown Protection" })).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Randomized Curve Multiplier" })).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Auto Curve" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Common feature tab" }));

    fireEvent.click(screen.getByRole("switch", { name: "Auto Parry" }));
    expect(screen.getByRole("switch", { name: "Auto Parry" })).toHaveAttribute("aria-checked", "true");
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { auto_parry: { enabled: true } },
    }));

    fireEvent.click(screen.getByRole("button", { name: "Settings feature tab" }));
    fireEvent.click(screen.getByRole("button", { name: "Auto Curve activation mode: Hold" }));
    fireEvent.click(screen.getByRole("option", { name: "Toggle" }));
    expect(screen.getByRole("button", { name: "Auto Curve activation mode: Toggle" })).toBeInTheDocument();

  });

  it("shows the exact safe reason for a denied authentication", async () => {

    __invoke.mockImplementation((command: string) => {

      if (command === "restore_saved_login") return Promise.resolve(auth_state("denied", "AUTH_DENIED"));
      return Promise.resolve(undefined);

    });
    render(<__App />);

    fireEvent.click(await screen.findByRole("button", { name: "Get started" }));
    expect(await screen.findByText("This license is invalid or is not assigned to this client.")).toBeInTheDocument();

  });

  it("does not invent selectable profiles when the catalog fails", async () => {

    __invoke.mockImplementation((command: string) => {

      if (command === "get_app_state") return Promise.resolve(profile_app_state(null));
      if (command === "get_auth_state") return Promise.resolve(auth_state("signed_out"));
      if (command === "restore_saved_login") return Promise.resolve(auth_state("signed_out"));
      if (command === "login_with_license") return Promise.resolve(auth_state("active"));
      if (command === "list_game_profiles") return Promise.reject(new Error("catalog offline"));
      return Promise.resolve(undefined);

    });
    render(<__App />);
    await unlock();

    expect(await screen.findByText("Profile catalog unavailable: catalog offline")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Select Blade Ball" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Select Universal" })).not.toBeInTheDocument();
    expect(__invoke.mock.calls.some(([command]) => command === "select_game_profile")).toBe(false);

  });

  it("passes the exact license to native auth and closes on lease expiry", async () => {

    render(<__App />);
    await unlock();

    expect(__invoke).toHaveBeenCalledWith("login_with_license", { license: "test-license" });
    await waitFor(() => expect(__listeners.has("app://auth-state")).toBe(true));
    __listeners.get("app://auth-state")?.({ payload: auth_state("expired") });

    expect(await screen.findByRole("heading", { name: "A7OMIC" })).toBeInTheDocument();
    expect(document.querySelector("[data-login-page]")).toBeInTheDocument();
    expect(screen.queryByLabelText("Workspace canvas")).not.toBeInTheDocument();

  });

  it("renders and patches the original combat panels", async () => {

    render(<__App />);
    await unlock_blade_ball();

    fireEvent.click(screen.getByRole("button", { name: "Triggerbot" }));
    expect(screen.getByRole("heading", { name: "Triggerbot", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Parry Type: Keyboard" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Triggerbot activation mode: Hold" }));
    fireEvent.click(screen.getByRole("option", { name: "Toggle" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { triggerbot: { mode: "toggle" } },
    }));
    const trigger_key = screen.getByRole("button", { name: "Triggerbot keybind: V" });
    fireEvent.click(trigger_key);
    fireEvent.keyDown(window, { key: "G", keyCode: 71 });
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { triggerbot: { keybind: 71 } },
    }));
    fireEvent.click(screen.getByRole("button", { name: "Enable Triggerbot notifications" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { triggerbot: { notify: true } },
    }));
    fireEvent.click(screen.getByRole("switch", { name: "Triggerbot" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { triggerbot: { enabled: true } },
    }));

    fireEvent.click(screen.getByRole("button", { name: "Auto Spam" }));
    expect(screen.getByRole("heading", { name: "Auto Spam", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Parry Type: Keyboard" })).toBeInTheDocument();
    expect(screen.queryByText("Actual RPS")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Settings feature tab" }));
    const spam_threshold = screen.getByRole("slider", { name: "Spam Threshold" });
    expect(spam_threshold).toHaveValue("1.5");
    fireEvent.change(spam_threshold, { target: { value: "1.8" } });
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { auto_spam: { spam_threshold: 1.8 } },
    }));

    fireEvent.click(screen.getByRole("button", { name: "Manual Spam" }));
    expect(screen.getByRole("heading", { name: "Manual Spam", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Manual Spam activation mode: Hold" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Settings feature tab" }));
    const manual_rps = screen.getByRole("slider", { name: "Target CPS" });
    expect(manual_rps).toHaveValue("300");
    fireEvent.change(manual_rps, { target: { value: "50" } });
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { manual_spam: { target_cps: 50 } },
    }));

  });

  it("wires the recovered Blade Ball panels without faking live support", async () => {

    render(<__App />);
    await unlock_blade_ball();

    fireEvent.click(screen.getByRole("button", { name: "External 2 Logic" }));
    expect(screen.getByRole("heading", { name: "External 2 Logic", level: 1 })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /External 2 Uses the recovered/ }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { combat_logic_mode: "external_2" },
    }));

    fireEvent.click(screen.getByRole("button", { name: "Ability Triggerbot" }));
    expect(screen.getByRole("heading", { name: "Ability Triggerbot", level: 1 })).toBeInTheDocument();
    expect(screen.getByText("Always dispatches Q, matching the recovered worker.")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("switch", { name: "Ability Triggerbot" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { ability_triggerbot: { enabled: true } },
    }));

    fireEvent.click(screen.getByRole("button", { name: "Player Mods" }));
    expect(screen.getByRole("heading", { name: "Player Mods", level: 1 })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("switch", { name: "Walkspeed" }));
    fireEvent.change(screen.getByRole("slider", { name: "Walkspeed Value" }), { target: { value: "64" } });
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { player_mods: { walkspeed_enabled: true } },
    }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { player_mods: { walkspeed: 64 } },
    }));

    fireEvent.click(screen.getByRole("button", { name: "FastFlags" }));
    expect(screen.getByRole("heading", { name: "FastFlags", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "FPS Boost" })).toBeDisabled();
    expect(screen.getByText(/applied state is never faked/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Ranked Tracker" }));
    expect(screen.getByRole("heading", { name: "Ranked Tracker", level: 1 })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("switch", { name: "Enable Ranked Tracker" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { ranked_tracker: { enabled: true } },
    }));
    const webhook = screen.getByLabelText("Ranked Tracker webhook URL");
    fireEvent.change(webhook, { target: { value: "http://example.test/webhook" } });
    fireEvent.blur(webhook);
    expect(screen.getByText("Webhook must use HTTPS.")).toBeInTheDocument();
    fireEvent.change(webhook, { target: { value: "https://example.test/webhook" } });
    fireEvent.blur(webhook);
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { ranked_tracker: { webhook_url: "https://example.test/webhook" } },
    }));

  });

  it("opens Universal only after the backend acknowledges the profile", async () => {

    render(<__App />);
    await unlock();

    fireEvent.click(await screen.findByRole("button", { name: "Select Universal" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("select_game_profile", { profile: "universal" }));
    expect(await screen.findByRole("button", { name: "Aimbot" })).toBeInTheDocument();
    for (const tab of ["Game Selector", "Aimbot", "Triggerbot", "ESP", "Player Mods", "FastFlags", "Configs", "Settings"]) {
      expect(screen.getByRole("button", { name: tab })).toBeInTheDocument();
    }
    expect(screen.queryByRole("button", { name: "Autoparry" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Aimbot" }));
    expect(screen.getByRole("heading", { name: "Universal Aimbot", level: 1 })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("switch", { name: "Aimbot" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { universal: { aimbot: { enabled: true } } },
    }));

  });

  it("wires the Universal External 2 ESP preset", async () => {

    render(<__App />);
    await unlock();
    fireEvent.click(await screen.findByRole("button", { name: "Select Universal" }));
    fireEvent.click(await screen.findByRole("button", { name: "ESP" }));

    expect(screen.getByRole("heading", { name: "Universal ESP", level: 1 })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "ESP Style: Standard" }));
    fireEvent.click(screen.getByRole("option", { name: "External 2" }));

    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { universal: { esp: { style: "external_2" } } },
    }));
    expect(screen.getByRole("button", { name: "External 2 Box Color: #202020" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "External 2 Chams Color: #FF5A63" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "External 2 Glow Color: #FF5A63" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "External 2 Health Bar Color: #35C56B" })).toBeInTheDocument();
    expect(screen.queryByRole("switch", { name: "Box Fill" })).not.toBeInTheDocument();
    expect(screen.queryByRole("switch", { name: "Skeleton" })).not.toBeInTheDocument();

  });

  it("wires the recovered Universal aiming and prediction modes", async () => {

    render(<__App />);
    await unlock();
    fireEvent.click(await screen.findByRole("button", { name: "Select Universal" }));
    fireEvent.click(await screen.findByRole("button", { name: "Aimbot" }));

    const smoothness = screen.getByRole("slider", { name: "Horizontal Smoothness" });
    expect(smoothness).toHaveAttribute("min", "0");
    expect(smoothness).toHaveAttribute("max", "0.99");
    expect(smoothness).toHaveValue("0.8");

    expect(screen.getByRole("slider", { name: "Vertical Smoothness" })).toHaveValue("0.8");
    expect(screen.getByRole("slider", { name: "Sensitivity" })).toHaveValue("1");

    fireEvent.click(screen.getByRole("button", { name: "Output Mode: Mouse" }));
    fireEvent.click(screen.getByRole("option", { name: "Camera Smooth" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { universal: { aimbot: { output_mode: "camera_smooth" } } },
    }));

    fireEvent.click(screen.getByRole("button", { name: "Aim Logic: Closest to FOV" }));
    fireEvent.click(screen.getByRole("option", { name: "Closest Player" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { universal: { aimbot: { aim_logic: "closest_player" } } },
    }));

    fireEvent.click(screen.getByRole("button", { name: "Target Bone: Head" }));
    fireEvent.click(screen.getByRole("option", { name: "Closest Part" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { universal: { aimbot: { target_bone: "closest_part" } } },
    }));

    fireEvent.click(screen.getByRole("button", { name: "Prediction Type: Linear" }));
    fireEvent.click(screen.getByRole("option", { name: "Exponential" }));
    fireEvent.click(screen.getByRole("button", { name: "Prediction Math: Multiply" }));
    fireEvent.click(screen.getByRole("option", { name: "Divide" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { universal: { aimbot: { prediction_type: "exponential" } } },
    }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { universal: { aimbot: { prediction_math_mode: "divide" } } },
    }));

    expect(screen.getByRole("slider", { name: "Horizontal Prediction" })).toHaveAttribute("max", "100");
    expect(screen.getByRole("slider", { name: "Vertical Prediction" })).toHaveAttribute("max", "100");

  });

  it("exposes Silent Aim as a real Universal capability", async () => {

    render(<__App />);
    await unlock();
    fireEvent.click(await screen.findByRole("button", { name: "Select Universal" }));
    fireEvent.click(await screen.findByRole("button", { name: "Silent Aim" }));

    expect(screen.getByRole("heading", { name: "Universal Silent Aim", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "Restore Hold" })).toHaveAttribute("max", "50");
    fireEvent.click(screen.getByRole("switch", { name: "Silent Aim" }));

    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { universal: { silent_aim: { enabled: true } } },
    }));

  });

  it("wires reachable Violence District features and keeps unavailable writes disabled", async () => {

    render(<__App />);
    await unlock();
    fireEvent.click(await screen.findByRole("button", { name: "Select Violence District" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("select_game_profile", { profile: "violence_district" }));

    fireEvent.click(await screen.findByRole("button", { name: "Visuals" }));
    expect(await screen.findByRole("heading", { name: "VD Visuals", level: 1 })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("switch", { name: "Velocity Arrows" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: {
        violence_district: expect.objectContaining({
          world: expect.objectContaining({
            object_esp: expect.objectContaining({ velocity_arrows: true }),
          }),
        }),
      },
    }));

    fireEvent.click(screen.getByRole("button", { name: "Player" }));
    expect(await screen.findByRole("heading", { name: "VD Player", level: 1 })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("switch", { name: "Fullbright" }));
    expect(screen.getByRole("switch", { name: "Hide SkillCheck UI" })).toBeDisabled();
    expect(screen.getByRole("switch", { name: "Shift Lock" })).toBeDisabled();
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: {
        violence_district: expect.objectContaining({
          world: expect.objectContaining({ fullbright: true }),
        }),
      },
    }));

    fireEvent.click(screen.getByRole("button", { name: "External Lab" }));
    expect(await screen.findByRole("heading", { name: "External Lab", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Enable Verified Lab Features" })).toBeDisabled();
    expect(screen.getByRole("switch", { name: "Teleport to Generator" })).toBeDisabled();

  });

  it("keeps selector-only navigation when profile activation fails", async () => {

    __invoke.mockImplementation((command: string) => {

      if (command === "select_game_profile") return Promise.reject(new Error("rollback failed"));
      if (command === "get_app_state") return Promise.resolve(profile_app_state(null));
      if (command === "get_auth_state") return Promise.resolve(auth_state("signed_out"));
      if (command === "restore_saved_login") return Promise.resolve(auth_state("signed_out"));
      if (command === "list_game_profiles") return Promise.resolve(__profile_catalog);
      if (command === "login_with_license") return Promise.resolve(auth_state("active"));
      return Promise.resolve(undefined);

    });
    render(<__App />);
    await unlock();
    fireEvent.click(await screen.findByRole("button", { name: "Select Universal" }));

    expect(await screen.findByText("rollback failed")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Choose a game profile", level: 1 })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Aimbot" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Settings" })).toBeInTheDocument();

  });

  it("deactivates a selected profile and returns to selector-only navigation", async () => {

    render(<__App />);
    await unlock();
    fireEvent.click(await screen.findByRole("button", { name: "Select Universal" }));
    expect(await screen.findByRole("button", { name: "Aimbot" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Game Selector" }));
    fireEvent.click(screen.getByRole("button", { name: "Return to no profile" }));

    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("select_game_profile", { profile: null }));
    expect(await screen.findByRole("heading", { name: "Choose a game profile", level: 1 })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Aimbot" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Settings" })).toBeInTheDocument();

  });

  it("uses the external license flow without a fake Discord action", async () => {

    render(<__App />);
    fireEvent.click(screen.getByRole("button", { name: "Get started" }));

    expect(await screen.findByLabelText("License key")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Continue with Discord" })).not.toBeInTheDocument();
    expect(document.querySelector("[data-login-page]")).toBeInTheDocument();
    expect(screen.queryByLabelText("Workspace canvas")).not.toBeInTheDocument();

  });

  it("shows Ability ESP in the ESP panel and updates native settings", async () => {

    render(<__App />);
    await unlock_blade_ball();

    fireEvent.click(screen.getByRole("button", { name: "ESP" }));

    expect(screen.getByRole("heading", { name: "ESP", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Players" })).toBeInTheDocument();
    const ability_esp = screen.getByRole("switch", { name: "Ability ESP" });
    const color_picker = screen.getByRole("button", { name: "Ability ESP color: #FFFFFF" });
    const names_picker = screen.getByRole("button", { name: "Names color: #FFFFFF" });
    const distance_picker = screen.getByRole("button", { name: "Distance color: #2FD4B1" });
    const controls = ability_esp.closest('[data-slot="toggle-controls"]');

    expect(ability_esp).toHaveAttribute("aria-checked", "false");
    expect(ability_esp).toHaveAttribute("data-slot", "settings-toggle");
    expect(controls?.firstElementChild?.querySelector("button")).toBe(color_picker);
    expect(color_picker).not.toHaveTextContent("#FFFFFF");
    expect(names_picker).not.toHaveTextContent("#FFFFFF");
    expect(distance_picker).not.toHaveTextContent("#FFFFFF");
    expect(screen.getByRole("switch", { name: "Names" }).closest('[data-slot="toggle-controls"]')?.firstElementChild?.querySelector("button")).toBe(names_picker);
    expect(screen.getByRole("switch", { name: "Distance" }).closest('[data-slot="toggle-controls"]')?.firstElementChild?.querySelector("button")).toBe(distance_picker);
    expect(screen.queryByText("Boxes")).not.toBeInTheDocument();
    expect(screen.queryByText("Health bar")).not.toBeInTheDocument();
    expect(screen.queryByText("Dead check")).not.toBeInTheDocument();
    expect(screen.queryByText("Skeleton")).not.toBeInTheDocument();
    expect(screen.queryByText("Snaplines")).not.toBeInTheDocument();
    fireEvent.click(ability_esp);
    expect(ability_esp).toHaveAttribute("aria-checked", "true");
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { esp: { ability_esp: true } },
    }));
    fireEvent.click(color_picker);
    expect(color_picker.parentElement?.parentElement).toHaveClass("z-[100]");
    fireEvent.click(screen.getByRole("button", { name: "Use color #FF6B6B" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { esp: { ability_esp_color: "#FF6B6B" } },
    }));
    fireEvent.keyDown(document, { key: "Escape" });
    fireEvent.click(names_picker);
    fireEvent.click(within(screen.getByRole("dialog", { name: "Names color picker" })).getByRole("button", { name: "Use color #4E8CFF" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { esp: { names_color: "#4E8CFF" } },
    }));
    fireEvent.keyDown(document, { key: "Escape" });
    fireEvent.click(distance_picker);
    fireEvent.click(within(screen.getByRole("dialog", { name: "Distance color picker" })).getByRole("button", { name: "Use color #2FD4B1" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { esp: { distance_color: "#2FD4B1" } },
    }));

  });

  it("controls the top-left Ball Stats overlay", async () => {

    render(<__App />);
    await unlock_blade_ball();

    fireEvent.click(screen.getByRole("button", { name: "Ball Stats" }));
    expect(await screen.findByRole("heading", { name: "Ball Stats", level: 1 })).toBeInTheDocument();
    for (const label of ["Ball Targeting", "Ball Speed", "Ball Peak Speed", "Ball Distance", "Ball Dot", "Ball Curve Check"]) {
      expect(screen.getByRole("switch", { name: label })).toHaveAttribute("aria-checked", "false");
    }
    fireEvent.click(screen.getByRole("switch", { name: "Ball Speed" }));
    fireEvent.click(screen.getByRole("switch", { name: "Ball Curve Check" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { ball_stats: { speed: true } },
    }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { ball_stats: { curve_check: true } },
    }));

  });

  it("scans and exports Workspace diagnostics from the developer page", async () => {

    __invoke.mockImplementation((command: string) => {

      if (command === "scan_workspace") {
        return Promise.resolve({ generation: 42, scanned_at_ms: 42, total_nodes: 17846, direct_children: 24, real_balls: 1, truncated: false, errors: [] });
      }
      if (command === "get_workspace_nodes") {
        return Promise.resolve({
          generation: 42,
          total: 1,
          offset: 0,
          nodes: [{ id: "balls", parent_id: null, name: "Balls", class_name: "Folder", path: "Workspace/Balls", depth: 1, child_count: 2, attributes: [], real_ball: false, position: null, velocity: null }],
        });
      }
      if (command === "export_workspace_dump") return Promise.resolve("C:\\diagnostics\\workspace-42.json");
      return Promise.resolve(undefined);

    });
    render(<__WorkspaceDebugPanel />);
    expect(await screen.findByRole("heading", { name: "Workspace Debug", level: 1 })).toBeInTheDocument();
    expect(await screen.findByText("17,846 nodes")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Balls/ })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Export dump" }));
    expect(await screen.findByText(/workspace-42\.json/)).toBeInTheDocument();

  });

  it("shows the reusable components in the design playground", async () => {

    render(<__DesignPlayground />);

    expect(screen.getByRole("heading", { name: "Design Playground", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Settings rows" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Form controls" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Status feedback" })).not.toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Icon library" })).not.toBeInTheDocument();
    const playground_content = screen.getByRole("heading", { name: "Design Playground", level: 1 }).parentElement;

    expect(playground_content).toHaveClass("w-[82%]", "max-w-[760px]", "pt-10");
    expect(playground_content?.querySelector(".grid-cols-2")).not.toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Standard Toggle" })).toHaveAttribute("data-slot", "settings-toggle");
    const slider        = screen.getByRole("slider", { name: "Slider" });
    const range_minimum = screen.getByRole("slider", { name: "Range Slider minimum" });
    const range_maximum = screen.getByRole("slider", { name: "Range Slider maximum" });
    const select_button = screen.getByRole("button", { name: "Select: Balanced" });

    expect(slider).toBeInTheDocument();
    expect(slider.closest("label")).toHaveClass("min-h-[64px]", "py-2");
    expect(slider.closest("label")?.querySelector('[data-slot="slider-track"]')).toBeInTheDocument();
    expect(slider.closest("label")?.querySelector('[data-slot="slider-thumb"]')).toBeInTheDocument();
    expect(slider.closest("label")?.querySelector('[data-slot="slider-value"]')).toHaveTextContent("64%");
    expect(slider.closest("label")?.querySelector('[data-slot="slider-popover"]')).not.toBeInTheDocument();
    expect(range_minimum).toHaveValue("24");
    expect(range_maximum).toHaveValue("76");
    expect(range_minimum.closest("fieldset")?.querySelector('[data-slot="range-slider-value"]')).toHaveTextContent("24% – 76%");
    expect(range_minimum.closest("fieldset")?.querySelector('[data-slot="range-slider-lower-thumb"]')).toBeInTheDocument();
    expect(range_minimum.closest("fieldset")?.querySelector('[data-slot="range-slider-upper-thumb"]')).toBeInTheDocument();
    expect(range_minimum.closest("fieldset")?.querySelector('[data-slot="range-slider-popover"]')).not.toBeInTheDocument();
    fireEvent.change(range_minimum, { target: { value: "38" } });
    fireEvent.change(range_maximum, { target: { value: "68" } });
    expect(range_minimum).toHaveValue("38");
    expect(range_maximum).toHaveValue("68");
    const color_trigger = screen.getByRole("button", { name: "Color Picker: #2FD4B1" });

    expect(color_trigger).toHaveAttribute("aria-haspopup", "dialog");
    fireEvent.click(color_trigger);
    const color_dialog = screen.getByRole("dialog", { name: "Color Picker picker" });

    expect(color_dialog).toHaveClass("w-[230px]");
    expect(screen.getByRole("slider", { name: "Color Picker hue" })).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "Color Picker saturation" })).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "Color Picker brightness" })).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Color Picker hex value" })).toHaveValue("#2FD4B1");
    fireEvent.click(screen.getByRole("button", { name: "Use color #FF6B6B" }));
    expect(color_trigger).toHaveTextContent("#FF6B6B");
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Color Picker picker" })).not.toBeInTheDocument());
    expect(select_button).toHaveAttribute("aria-haspopup", "listbox");
    fireEvent.click(select_button);
    const select_listbox = screen.getByRole("listbox", { name: "Select" });
    const performance    = screen.getByRole("option", { name: "Performance" });

    expect(select_listbox).toHaveClass("w-[170px]", "gap-1");
    expect(performance).toHaveClass("min-h-8");
    fireEvent.click(performance);
    expect(select_button).toHaveTextContent("Performance");
    expect(screen.queryByText("Attached · PID 7421")).not.toBeInTheDocument();
    expect(screen.queryByLabelText("Stream proof diagnostics")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Open dialog" }));
    expect(screen.getByRole("dialog", { name: "Dialog preview" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Dialog preview" })).not.toBeInTheDocument());

  });

  it("removes the annotated toolbar actions, logo stroke, and sidebar divider", async () => {

    render(<__App />);
    await unlock();

    const top_bar = screen.getByRole("banner", { name: "Window toolbar" });

    expect(within(top_bar).queryByRole("button", { name: "Toggle maximize" })).not.toBeInTheDocument();
    expect(within(top_bar).queryByRole("button", { name: "Send feedback" })).not.toBeInTheDocument();

    const brand_mark = screen.getByText("A7OMIC").previousElementSibling;
    const sidebar    = screen.getByRole("navigation", { name: "Feature sections" }).closest("aside");

    expect(brand_mark).not.toHaveClass("border");
    expect(sidebar).not.toHaveClass("border-r");

  });

  it("navigates and filters settings", async () => {

    render(<__App />);
    await unlock_blade_ball();

    fireEvent.click(screen.getByRole("button", { name: "Next section" }));
    expect(screen.getByRole("heading", { name: "External 2 Logic", level: 1 })).toBeInTheDocument();

    fireEvent.change(screen.getByRole("searchbox", { name: "Search settings" }), { target: { value: "configs" } });
    expect(screen.getByRole("button", { name: "Configs" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Autoparry" })).not.toBeInTheDocument();

  });

  it("applies the latest backend state when refreshed", async () => {

    render(<__App />);
    await unlock_blade_ball();
    await waitFor(() => expect(__invoke.mock.calls.filter(([command]) => command === "get_app_state")).toHaveLength(1));

    __invoke.mockImplementation((command: string) => {

      if (command === "get_app_state") {
        return Promise.resolve({
          connection: "attached",
          error: null,
          menu_open: true,
          profile_error: null,
          profile_status: "active",
          selected_game: "blade_ball",
          settings: {
            ...__default_settings,
            auto_parry: {
              ...__default_settings.auto_parry,
              enabled: true,
            },
          },
          streamproof: __default_streamproof,
          target_pid: 7421,
          target_version: "version-refresh-test",
        });
      }
      return Promise.resolve(undefined);

    });

    fireEvent.click(screen.getByRole("button", { name: "Refresh state" }));

    await waitFor(() => expect(screen.getByRole("switch", { name: "Auto Parry" })).toHaveAttribute("aria-checked", "true"));
    expect(__invoke.mock.calls.filter(([command]) => command === "get_app_state")).toHaveLength(2);

  });

  it("collapses the Board UI sidebar and opens search from the shortcut", async () => {

    render(<__App />);
    await unlock();

    fireEvent.click(screen.getByRole("button", { name: "Collapse sidebar" }));
    expect(screen.getByRole("button", { name: "Expand sidebar" })).toBeInTheDocument();

    fireEvent.keyDown(window, { ctrlKey: true, key: "k" });
    await waitFor(() => expect(screen.getByRole("searchbox", { name: "Search settings" })).toHaveFocus());

  });

  it("starts native window dragging from the glass top bar", async () => {

    render(<__App />);
    await unlock();

    const top_bar = screen.getByRole("banner", { name: "Window toolbar" });
    expect(top_bar).toHaveAttribute("data-tauri-drag-region");
    fireEvent.mouseDown(top_bar, { button: 0 });

    await waitFor(() => expect(__start_dragging).toHaveBeenCalledTimes(1));

  });

  it("insets and rounds the workspace canvas", async () => {

    render(<__App />);
    await unlock();

    const canvas = screen.getByLabelText("Workspace canvas");
    expect(canvas).toHaveClass("border", "rounded-[20px]", "m-[0_4px_4px_0]");
    expect(canvas).not.toHaveClass("rounded-tl-[20px]");

  });

});
