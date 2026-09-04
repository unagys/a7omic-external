import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __application_defaults, __violence_district_defaults, type app_state } from "../lib/__settings_state";
import { __universal_defaults } from "../lib/__universal";

const __tauri = vi.hoisted(() => ({

  invoke: vi.fn(),
  listen: vi.fn(),

}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: __tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: __tauri.listen }));

function backend_state(menu_open = true): app_state {

  const __affinity = { affinity: 0, applied: true, error: null, requested: false };

  return {

    state_epoch: "test",
    state_revision: 1,
    connection: "attached",
    error: null,
    menu_open,
    notification_receipt: {

      focused: false,
      notification_id: null,
      observed_at_ms: null,
      reason: null,
      source_key: null,
      source_sequence: null,
      status: "idle",
      visible: false,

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
      writes: 0,

    },
    profile_error: null,
    profile_status: "active",
    selected_game: "universal",
    settings: {

      application: structuredClone(__application_defaults),
      universal: structuredClone(__universal_defaults),
      violence_district: structuredClone(__violence_district_defaults),

    },
    settings_revision: 1,
    streamproof: {

      menu: { ...__affinity },
      notifications: { ...__affinity },
      overlay: { ...__affinity },

    },
    target_identity_verified: true,
    target_path: null,
    target_pid: 217,
    target_place_id: null,
    target_universe_id: null,
    target_version: null,

  };

}

vi.mock("../components/__dock", () => ({

  __Dock: ({ on_navigate, on_ready }: { on_navigate: (id: "features" | "home" | "settings") => void; on_ready: () => void }) => (

    <>
      <button data-testid="v2-dock" onClick={on_ready} type="button" />
      <button onClick={() => on_navigate("features")} type="button">Open features</button>
      <button onClick={() => on_navigate("settings")} type="button">Open settings</button>
      <button onClick={() => on_navigate("home")} type="button">Open home</button>
    </>

  ),

}));

vi.mock("../components/__home", () => ({

  __Home: () => <input aria-label="Home interface" defaultValue="cached snapshot" />,

}));

vi.mock("../components/__hotkey_list", () => ({

  __HotkeyList: () => <div aria-label="Persistent hotkeys" />,

}));

vi.mock("../components/__live_metrics", () => ({

  __LiveMetrics: () => <div aria-label="Persistent stats" />,

}));

vi.mock("../components/__notifications", () => ({

  __NotificationHost: () => <div aria-label="Desktop notification host" />,
  __NotificationStack: () => null,

}));

vi.mock("../components/__notification_v2_glassed", () => ({

  __NotificationV2Glassed: () => null,

}));

vi.mock("../components/__request_modal", () => ({

  __RequestModal: () => null,

}));

vi.mock("./__explorer", () => ({

  __Explorer: () => null,

}));

vi.mock("./__features", () => ({

  __Features: ({ preview_active }: { preview_active: boolean }) => (

    <>
      <input aria-label="Feature profile" defaultValue="universal" />
      {preview_active && <div aria-label="Active preview resources" />}
    </>

  ),

}));

vi.mock("./__settings", () => ({

  __Settings: () => <div aria-label="Settings interface" />,

}));

describe("v2 application shell", () => {

  afterEach(cleanup);

  beforeEach(() => {

    vi.resetModules();
    __tauri.invoke.mockReset();
    __tauri.invoke.mockImplementation(async (command: string) => command === "get_app_state" ? backend_state() : undefined);
    __tauri.listen.mockReset();
    __tauri.listen.mockResolvedValue(() => undefined);
    Object.defineProperty(window, "__TAURI_INTERNALS__", {

      configurable: true,
      value: {},

    });
    delete (window as Window & { __A7MC_V2_SHELL_OPEN__?: boolean }).__A7MC_V2_SHELL_OPEN__;
    window.history.replaceState(null, "", "/");

  });

  it("renders the desktop notification host in the native notification window", async () => {

    window.history.replaceState(null, "", "/?view=notifications");
    const { __App } = await import("./__app");

    render(<__App />);

    expect(screen.getByLabelText("Desktop notification host")).not.toBeNull();
    expect(screen.queryByTestId("v2-dock")).toBeNull();
    expect(__tauri.invoke).not.toHaveBeenCalled();
    expect(__tauri.listen).not.toHaveBeenCalled();

  });

  it("starts hidden until the native menu state explicitly opens the shell", async () => {

    const { __App } = await import("./__app");
    const { container } = render(<__App />);
    const __shell = container.querySelector("main > div");

    expect(__shell?.getAttribute("aria-hidden")).toBe("true");
    await waitFor(() => expect(__shell?.getAttribute("aria-hidden")).toBe("false"));

  });

  it("restores a stale closed shell from the native menu state", async () => {

    (window as Window & { __A7MC_V2_SHELL_OPEN__?: boolean }).__A7MC_V2_SHELL_OPEN__ = false;
    const { __App } = await import("./__app");
    const { container } = render(<__App />);
    const __shell = container.querySelector("main > div");

    expect(__shell?.getAttribute("aria-hidden")).toBe("true");
    await waitFor(() => expect(__shell?.getAttribute("aria-hidden")).toBe("false"));

  });

  it("keeps the full-surface shell hidden while the native menu state loads", async () => {

    const { __App } = await import("./__app");
    const { container } = render(<__App />);

    expect(container.querySelector("main > div[aria-hidden='true']")).not.toBeNull();
    expect(container.querySelector(".v2-dock-shell")).toBeNull();

  });

  it("keeps stats and hotkeys visible while the native shell closes and reopens", async () => {

    const { __App } = await import("./__app");

    render(<__App />);
    fireEvent.click(screen.getByTestId("v2-dock"));

    act(() => window.dispatchEvent(new Event("a7mc:v2-shell-close")));

    expect(screen.getByLabelText("Home interface").closest("[aria-hidden='true']")).not.toBeNull();
    expect(screen.getByLabelText("Persistent stats").closest("[aria-hidden='true']")).toBeNull();
    expect(screen.getByLabelText("Persistent hotkeys").closest("[aria-hidden='true']")).toBeNull();

    act(() => window.dispatchEvent(new Event("a7mc:v2-shell-open")));

    expect(screen.getByLabelText("Home interface").closest("[aria-hidden='true']")).toBeNull();

  });

  it("toggles the preview shell with semicolon", async () => {

    delete (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
    vi.resetModules();
    const { __App } = await import("./__app");

    render(<__App />);
    await waitFor(() => expect(screen.getByTestId("v2-dock").closest("[aria-hidden='true']")).toBeNull());
    fireEvent.click(screen.getByTestId("v2-dock"));
    fireEvent.keyDown(window, { code: "Semicolon", key: ";" });

    expect(screen.getByLabelText("Home interface").closest("[aria-hidden='true']")).not.toBeNull();
    expect(screen.getByLabelText("Persistent stats").closest("[aria-hidden='true']")).toBeNull();
    expect(screen.getByLabelText("Persistent hotkeys").closest("[aria-hidden='true']")).toBeNull();

  });

  it("keeps the home snapshot mounted while another tab is open", async () => {

    const { __App } = await import("./__app");

    render(<__App />);
    await screen.findByRole("button", { name: "Open settings" });
    fireEvent.click(screen.getByTestId("v2-dock"));

    const __home = screen.getByLabelText<HTMLInputElement>("Home interface");

    fireEvent.change(__home, { target: { value: "persistent snapshot" } });
    fireEvent.click(screen.getByRole("button", { name: "Open settings" }));

    await screen.findByLabelText("Settings interface");
    expect(__home.isConnected).toBe(true);

    fireEvent.click(screen.getByRole("button", { name: "Open home" }));

    expect(screen.getByLabelText("Home interface")).toBe(__home);
    expect(__home.value).toBe("persistent snapshot");

  });

  it("keeps the Universal feature profile mounted across dock pages", async () => {

    const { __App } = await import("./__app");

    render(<__App />);
    await screen.findByRole("button", { name: "Open features" });
    fireEvent.click(screen.getByTestId("v2-dock"));
    fireEvent.click(screen.getByRole("button", { name: "Open features" }));

    const __profile = await screen.findByLabelText<HTMLInputElement>("Feature profile");

    fireEvent.change(__profile, { target: { value: "universal active" } });
    fireEvent.click(screen.getByRole("button", { name: "Open settings" }));

    await screen.findByLabelText("Settings interface");
    expect(__profile.isConnected).toBe(true);

    fireEvent.click(screen.getByRole("button", { name: "Open features" }));

    expect(screen.getByLabelText("Feature profile")).toBe(__profile);
    expect(__profile.value).toBe("universal active");

  });

  it("releases hidden preview resources without clearing the feature profile", async () => {

    const { __App } = await import("./__app");

    render(<__App />);
    await screen.findByRole("button", { name: "Open features" });
    fireEvent.click(screen.getByTestId("v2-dock"));
    fireEvent.click(screen.getByRole("button", { name: "Open features" }));

    const __profile = await screen.findByLabelText<HTMLInputElement>("Feature profile");

    await screen.findByLabelText("Active preview resources");
    fireEvent.change(__profile, { target: { value: "unchanged settings" } });
    fireEvent.click(screen.getByRole("button", { name: "Open settings" }));

    await waitFor(() => expect(screen.queryByLabelText("Active preview resources")).toBeNull());
    expect(__profile.isConnected).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Open features" }));
    await screen.findByLabelText("Active preview resources");

    act(() => window.dispatchEvent(new Event("a7mc:v2-shell-close")));

    await waitFor(() => expect(screen.queryByLabelText("Active preview resources")).toBeNull());
    expect(screen.getByLabelText("Persistent stats")).toBeInTheDocument();
    expect(screen.getByLabelText("Persistent hotkeys")).toBeInTheDocument();

    act(() => window.dispatchEvent(new Event("a7mc:v2-shell-open")));

    await screen.findByLabelText("Active preview resources");
    expect(screen.getByLabelText("Feature profile")).toBe(__profile);
    expect(__profile.value).toBe("unchanged settings");

  });

});
