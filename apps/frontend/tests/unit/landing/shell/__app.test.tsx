import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Profiler } from "react";

import type { hotkey_batch_request } from "../../../../src/lib/input/__hotkeys";
import {
  __application_defaults,
  __violence_district_defaults,
  type app_state,
  type settings_patch
} from "../../../../src/lib/settings/__store";
import { __universal_defaults } from "../../../../src/lib/__universal";
import { __assist_defaults } from "../../../../src/lib/__bladeball";
import { get_hit_regions } from "../../../../src/lib/__window";

const __tauri = vi.hoisted(() => ({
  invoke: vi.fn(),
  listen: vi.fn()
}));

const __feature = vi.hoisted(() => ({
  batch: null as hotkey_batch_request | null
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
    profile_status: "active",
    selected_game: "universal",
    settings: {
      application: structuredClone(__application_defaults),
      assist: structuredClone(__assist_defaults),
      universal: structuredClone(__universal_defaults),
      violence_district: structuredClone(__violence_district_defaults)
    },
    settings_revision: 1,
    streamproof: {
      menu: { ...__affinity },
      notifications: { ...__affinity },
      overlay: { ...__affinity }
    },
    target_identity_verified: true,
    target_path: null,
    target_pid: 217,
    target_place_id: null,
    target_universe_id: null,
    target_version: null
  };

}

function merge_patch(target: Record<string, unknown>, patch: Record<string, unknown>) {

  for (const [key, value] of Object.entries(patch)) {
    if (typeof value === "object" && value !== null && !Array.isArray(value)) {
      const current = target[key];

      if (typeof current === "object" && current !== null && !Array.isArray(current)) {
        merge_patch(current as Record<string, unknown>, value as Record<string, unknown>);
        continue;
      }
    }
    target[key] = structuredClone(value);
  }

}

function reset_batch(): hotkey_batch_request {

  const universal = __universal_defaults;

  return {
    changes: [
      { id: "aimbot", keybind: universal.combat_v2.aimbot.binding.keybind },
      { id: "silent", keybind: universal.combat_v2.silent.binding.keybind },
      { id: "trigger", keybind: universal.combat_v2.trigger.binding.keybind },
      { id: "walkspeed", keybind: universal.player_mods.walkspeed.binding.keybind },
      { id: "fly", keybind: universal.player_mods.fly.binding.keybind },
      { id: "noclip", keybind: universal.player_mods.noclip.keybind },
      { id: "freecam", keybind: universal.utilities.freecam.binding.keybind },
      { id: "auto_clicker", keybind: universal.utilities.auto_clicker.binding.keybind }
    ],
    patch: {
      universal: {
        combat_v2: {
          aimbot: { binding: structuredClone(universal.combat_v2.aimbot.binding) },
          runtime_mode: "v2",
          silent: { binding: structuredClone(universal.combat_v2.silent.binding) },
          trigger: { binding: structuredClone(universal.combat_v2.trigger.binding) }
        },
        player_mods: {
          fly: { binding: structuredClone(universal.player_mods.fly.binding) },
          noclip: structuredClone(universal.player_mods.noclip),
          walkspeed: { binding: structuredClone(universal.player_mods.walkspeed.binding) }
        },
        utilities: {
          auto_clicker: { binding: structuredClone(universal.utilities.auto_clicker.binding) },
          freecam: { binding: structuredClone(universal.utilities.freecam.binding) }
        }
      }
    }
  };

}

function deferred<value>() {

  let resolve!: (value: value) => void;
  let reject!: (reason?: unknown) => void;

  const promise = new Promise<value>((next, fail) => {

    resolve = next;
    reject = fail;

  });

  return { promise, reject, resolve };

}

async function open_features() {

  fireEvent.click(await screen.findByTestId("v2-dock"));
  fireEvent.click(await screen.findByRole("button", { name: "Open features" }));
  await screen.findByRole("button", { name: "Apply hotkey batch" });

}

vi.mock("../../../../src/landing/shell/__dock", () => ({
  __dock: ({
    on_navigate,
    on_ready,
    on_waiting_change
  }: {
    on_navigate: (id: "features" | "home" | "settings") => void;
    on_ready: () => void;
    on_waiting_change: (waiting: boolean) => void;
  }) => (
    <>
      <button data-testid="v2-dock" onClick={on_ready} type="button" />
      <button onClick={() => on_waiting_change(true)} type="button">
        Wait for Roblox</button>
      <button onClick={() => on_navigate("features")} type="button">
        Open features</button>
      <button onClick={() => on_navigate("settings")} type="button">
        Open settings</button>
      <button onClick={() => on_navigate("home")} type="button">
        Open home</button>
    </>
  )
}));

vi.mock("../../../../src/landing/home/__home", () => ({
  __home: () => <input aria-label="Home interface" defaultValue="cached snapshot" />
}));

vi.mock("../../../../src/components/controls/__hotkey_list", () => ({
  __hotkey_list: () => <div aria-label="Persistent hotkeys" />
}));

vi.mock("../../../../src/components/feedback/__metrics", () => ({
  __live_metrics: () => <div aria-label="Persistent stats" />
}));

vi.mock("../../../../src/components/feedback/__notifications", () => ({
  __notification_host: () => <div aria-label="Desktop notification host" />,
  __notification_stack: ({ notification }: { notification?: { description: string; title: string } | null }) =>
    notification ? (
      <div aria-label="Notification preview">
        <span>{notification.title}</span>
        <span>{notification.description}</span>
      </div>
    ) : null
}));

vi.mock("../../../../src/components/feedback/__glass", () => ({
  __notification_v2_glassed: () => null
}));

vi.mock("../../../../src/components/layout/__request_modal", () => ({
  __request_modal: () => null
}));

vi.mock("../../../../src/landing/explorer/__explorer", () => ({
  __Explorer: () => null
}));

vi.mock("../../../../src/landing/__features", () => ({
  __features: ({
    on_hotkey_batch_change,
    on_hotkey_change,
    on_prompt_exit_complete,
    preview_active,
    prompt_active = true
  }: {
    on_hotkey_batch_change?: (request: hotkey_batch_request) => void;
    on_hotkey_change?: (id: string, keybind: number) => void;
    on_prompt_exit_complete?: () => void;
    preview_active: boolean;
    prompt_active?: boolean;
  }) => (
    <>
      <input aria-label="Feature profile" defaultValue="universal" />
      <button
        onClick={() => {

          if (__feature.batch) on_hotkey_batch_change?.(__feature.batch);

        }}
        type="button"
      >
        Apply hotkey batch</button>
      <button onClick={() => on_hotkey_change?.("menu", 0)} type="button">
        Clear menu shortcut</button>
      <button onClick={() => on_hotkey_change?.("panic", 0)} type="button">
        Clear panic shortcut</button>
      {!prompt_active && (
        <button onClick={on_prompt_exit_complete} type="button">
          Finish game prompt exit</button>
      )}
      {preview_active && <div aria-label="Active preview resources" />}
    </>
  )
}));

vi.mock("../../../../src/landing/settings/__settings", () => ({
  __settings: () => <div aria-label="Settings interface" />
}));

describe("v2 application shell", () => {

  it("ignores 100 unrelated runtime snapshots without a shell commit", async () => {

    let receive: ((event: { payload: app_state }) => void) | undefined;

    __tauri.listen.mockImplementation(async (name: string, listener: typeof receive) => {

      if (name === "app://state") receive = listener;
      return () => undefined;

    });
    const { __app: __App } = await import("../../../../src/landing/shell/__app");
    const commits          = vi.fn();
    const { container }    = render(
      <Profiler id="shell" onRender={commits}>
        <__App />
      </Profiler>
    );

    await waitFor(() => expect(container.querySelector("main > div")?.getAttribute("aria-hidden")).toBe("false"));
    expect(receive).toBeTypeOf("function");
    commits.mockClear();
    for (let index = 0; index < 100; index += 1) {
      const state = backend_state();

      state.state_revision = index + 2;
      state.player_mods_state.updated_at_ms = index + 1;
      act(() => receive?.({ payload: state }));
    }
    console.info("settings runtime commits", { component: "shell", commits: commits.mock.calls.length });
    expect(commits.mock.calls.length).toBe(0);
    const changed = backend_state();

    changed.state_revision = 102;
    changed.settings_revision = 2;
    changed.settings.application.preferences.interface.menu_opacity = 73;
    changed.settings.application.preferences.interface.theme = "light";
    changed.settings.universal.player_mods.fly.binding.keybind = 88;
    act(() => receive?.({ payload: changed }));
    expect(commits.mock.calls.length).toBeGreaterThan(0);
    expect(container.querySelector("main")?.style.opacity).toBe("0.73");
    expect(document.documentElement.dataset.v2Theme).toBe("light");

  });

  afterEach(cleanup);

  it("shows a confirmed native panic stop without requiring a cleanup DTO", async () => {

    const stopped = backend_state();

    stopped.connection = "stopped";
    stopped.profile_status = "idle";
    stopped.selected_game = null;
    stopped.panic_stopped = true;
    delete stopped.cleanup_receipt;
    __tauri.invoke.mockImplementation(async (command: string) => (command === "get_app_state" ? stopped : undefined));
    const { __app: __App } = await import("../../../../src/landing/shell/__app");

    render(<__App />);
    const status = await screen.findByLabelText("Runtime cleanup");

    expect(within(status).getByText("Panic stop")).toBeTruthy();
    expect(within(status).getByText("Features stopped. Select a profile to resume.")).toBeTruthy();
    expect(within(status).queryByText("Stopping active features…")).toBeNull();

  });

  beforeEach(() => {

    vi.resetModules();
    __tauri.invoke.mockReset();
    __tauri.invoke.mockImplementation(async (command: string) =>
      command === "get_app_state" ? backend_state() : undefined
    );
    __tauri.listen.mockReset();
    __tauri.listen.mockResolvedValue(() => undefined);
    __feature.batch = null;
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {}
    });
    delete (window as Window & { __A7MC_V2_SHELL_OPEN__?: boolean }).__A7MC_V2_SHELL_OPEN__;
    window.history.replaceState(null, "", "/");

  });

  it("renders the desktop notification host in the native notification window", async () => {

    window.history.replaceState(null, "", "/?view=notifications");
    const { __app: __App } = await import("../../../../src/landing/shell/__app");

    render(<__App />);

    expect(screen.getByLabelText("Desktop notification host")).not.toBeNull();
    expect(screen.queryByTestId("v2-dock")).toBeNull();
    expect(__tauri.invoke).not.toHaveBeenCalled();
    expect(__tauri.listen).not.toHaveBeenCalled();

  });

  it("starts hidden until the native menu state explicitly opens the shell", async () => {

    const { __app: __App } = await import("../../../../src/landing/shell/__app");
    const { container }    = render(<__App />);
    const __shell          = container.querySelector("main > div");

    expect(__shell?.getAttribute("aria-hidden")).toBe("true");
    await waitFor(() => expect(__shell?.getAttribute("aria-hidden")).toBe("false"));

  });

  it("restores a stale closed shell from the native menu state", async () => {

    (window as Window & { __A7MC_V2_SHELL_OPEN__?: boolean }).__A7MC_V2_SHELL_OPEN__ = false;
    const { __app: __App } = await import("../../../../src/landing/shell/__app");
    const { container }    = render(<__App />);
    const __shell          = container.querySelector("main > div");

    expect(__shell?.getAttribute("aria-hidden")).toBe("true");
    await waitFor(() => expect(__shell?.getAttribute("aria-hidden")).toBe("false"));

  });

  it("keeps the full-surface shell hidden while the native menu state loads", async () => {

    const { __app: __App } = await import("../../../../src/landing/shell/__app");
    const { container }    = render(<__App />);

    expect(container.querySelector("main > div[aria-hidden='true']")).not.toBeNull();
    expect(container.querySelector(".v2-dock-shell")).toBeNull();

  });

  it("keeps the waiting surface visible while the native menu is closed", async () => {

    __tauri.invoke.mockImplementation(async (command: string) =>
      command === "get_app_state" ? backend_state(false) : undefined
    );
    const { __app: __App } = await import("../../../../src/landing/shell/__app");
    const { container }    = render(<__App />);
    const __shell          = container.querySelector("main > div");

    await waitFor(() => expect(__shell?.getAttribute("aria-hidden")).toBe("true"));
    fireEvent.click(screen.getByText("Wait for Roblox"));

    expect(__shell?.getAttribute("aria-hidden")).toBe("false");

  });

  it("opens the shell when the dock finishes booting", async () => {

    __tauri.invoke.mockImplementation(async (command: string) =>
      command === "get_app_state" ? backend_state(false) : undefined
    );
    const { __app: __App } = await import("../../../../src/landing/shell/__app");
    const { container }    = render(<__App />);
    const __shell          = container.querySelector("main > div");

    await waitFor(() => expect(__tauri.invoke).toHaveBeenCalledWith("get_app_state", {}));
    expect(__shell?.getAttribute("aria-hidden")).toBe("true");
    fireEvent.click(screen.getByTestId("v2-dock"));

    expect(__shell?.getAttribute("aria-hidden")).toBe("false");
    expect(__tauri.invoke).toHaveBeenCalledWith("set_menu_open", { open: true });

  });

  it("keeps the shell mounted when legacy universal settings omit utilities", async () => {

    const __state = backend_state();

    __state.selected_game = "blade_ball";
    delete (__state.settings.universal as Partial<typeof __universal_defaults>).utilities;
    __tauri.invoke.mockImplementation(async (command: string) => (command === "get_app_state" ? __state : undefined));
    const { __app: __App } = await import("../../../../src/landing/shell/__app");

    render(<__App />);
    await waitFor(() => expect(screen.getByTestId("v2-dock")).toBeInTheDocument());

  });

  it("keeps stats and hotkeys visible while the native shell closes and reopens", async () => {

    const { __app: __App } = await import("../../../../src/landing/shell/__app");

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
    const { __app: __App } = await import("../../../../src/landing/shell/__app");

    render(<__App />);
    await waitFor(() => expect(screen.getByTestId("v2-dock").closest("[aria-hidden='true']")).toBeNull());
    fireEvent.click(screen.getByTestId("v2-dock"));
    fireEvent.keyDown(window, { code: "Semicolon", key: ";" });

    expect(screen.getByLabelText("Home interface").closest("[aria-hidden='true']")).not.toBeNull();
    expect(screen.getByLabelText("Persistent stats").closest("[aria-hidden='true']")).toBeNull();
    expect(screen.getByLabelText("Persistent hotkeys").closest("[aria-hidden='true']")).toBeNull();

  });

  it("keeps the home snapshot mounted while another tab is open", async () => {

    const { __app: __App } = await import("../../../../src/landing/shell/__app");

    render(<__App />);
    await screen.findByRole("button", { name: "Open settings" });
    fireEvent.click(screen.getByTestId("v2-dock"));

    const __home = screen.getByLabelText<HTMLInputElement>("Home interface");

    expect(__home.closest(".z-0")).not.toBeNull();
    expect(__home.closest("[data-shell-page='home']")).toHaveAttribute("data-page-motion", "up");
    fireEvent.change(__home, { target: { value: "persistent snapshot" } });
    fireEvent.click(screen.getByRole("button", { name: "Open settings" }));

    await screen.findByLabelText("Settings interface");
    expect(__home.isConnected).toBe(true);

    fireEvent.click(screen.getByRole("button", { name: "Open home" }));

    expect(screen.getByLabelText("Home interface")).toBe(__home);
    expect(__home.value).toBe("persistent snapshot");

  });

  it("keeps the Universal feature profile mounted across dock pages", async () => {

    const { __app: __App } = await import("../../../../src/landing/shell/__app");

    render(<__App />);
    await screen.findByRole("button", { name: "Open features" });
    fireEvent.click(screen.getByTestId("v2-dock"));
    fireEvent.click(screen.getByRole("button", { name: "Open features" }));

    const __profile = await screen.findByLabelText<HTMLInputElement>("Feature profile");

    expect(__profile.closest("[data-shell-page='features']")).toHaveAttribute("data-page-motion", "up");
    fireEvent.change(__profile, { target: { value: "universal active" } });
    fireEvent.click(screen.getByRole("button", { name: "Open settings" }));

    expect(screen.queryByLabelText("Settings interface")).toBeNull();
    expect(__profile.closest("[data-shell-page='features']")).toHaveAttribute("aria-hidden", "false");
    fireEvent.click(screen.getByRole("button", { name: "Finish game prompt exit" }));
    await screen.findByLabelText("Settings interface");
    expect(__profile.isConnected).toBe(true);

    fireEvent.click(screen.getByRole("button", { name: "Open features" }));

    expect(screen.getByLabelText("Feature profile")).toBe(__profile);
    expect(__profile.value).toBe("universal active");

  });

  it("releases hidden preview resources without clearing the feature profile", async () => {

    const { __app: __App } = await import("../../../../src/landing/shell/__app");

    render(<__App />);
    await screen.findByRole("button", { name: "Open features" });
    fireEvent.click(screen.getByTestId("v2-dock"));
    fireEvent.click(screen.getByRole("button", { name: "Open features" }));

    const __profile = await screen.findByLabelText<HTMLInputElement>("Feature profile");

    await screen.findByLabelText("Active preview resources");
    fireEvent.change(__profile, { target: { value: "unchanged settings" } });
    fireEvent.click(screen.getByRole("button", { name: "Open settings" }));
    fireEvent.click(screen.getByRole("button", { name: "Finish game prompt exit" }));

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

  it("applies one exact reset batch when Fly owns the Aimbot default", async () => {

    const current                   = backend_state();
    const patches: settings_patch[] = [];

    current.settings.universal.player_mods.fly.binding.keybind = __universal_defaults.combat_v2.aimbot.binding.keybind;
    current.settings.universal.player_mods.fly.binding.enabled = true;
    __feature.batch = reset_batch();
    __tauri.invoke.mockImplementation(async (command: string, args?: unknown) => {

      if (command === "get_app_state") return structuredClone(current);
      if (command === "update_settings") {
        const patch = (args as { patch: settings_patch }).patch;

        patches.push(structuredClone(patch));
        merge_patch(
          current.settings as unknown as Record<string, unknown>,
          patch as unknown as Record<string, unknown>
        );
        current.settings_revision += 1;
        current.state_revision += 1;
        return structuredClone(current);
      }
      return undefined;

    });
    const { __app: __App } = await import("../../../../src/landing/shell/__app");

    render(<__App />);
    await open_features();
    fireEvent.click(screen.getByRole("button", { name: "Apply hotkey batch" }));
    await waitFor(() => expect(patches).toHaveLength(1));
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(current.settings.universal.combat_v2.aimbot.binding).toEqual(__universal_defaults.combat_v2.aimbot.binding);
    expect(current.settings.universal.player_mods.fly.binding).toEqual(__universal_defaults.player_mods.fly.binding);
    expect(current.settings.universal.utilities.freecam.binding).toEqual(
      __universal_defaults.utilities.freecam.binding
    );
    expect(patches[0]).toMatchObject({
      universal: {
        combat_v2: { aimbot: { binding: __universal_defaults.combat_v2.aimbot.binding }, runtime_mode: "v2" },
        player_mods: { fly: { binding: __universal_defaults.player_mods.fly.binding } }
      }
    });

  });

  it("surfaces one aggregate conflict before clearing a reserved shortcut", async () => {

    const current                   = backend_state();
    const patches: settings_patch[] = [];

    current.settings.application.preferences.keybinds.open_external =
      __universal_defaults.combat_v2.aimbot.binding.keybind;
    __feature.batch = reset_batch();
    __tauri.invoke.mockImplementation(async (command: string, args?: unknown) => {

      if (command === "get_app_state") return structuredClone(current);
      if (command === "update_settings") {
        const patch = (args as { patch: settings_patch }).patch;

        patches.push(structuredClone(patch));
        merge_patch(
          current.settings as unknown as Record<string, unknown>,
          patch as unknown as Record<string, unknown>
        );
        current.settings_revision += 1;
        current.state_revision += 1;
        return structuredClone(current);
      }
      return undefined;

    });
    const { __app: __App } = await import("../../../../src/landing/shell/__app");

    render(<__App />);
    await open_features();
    fireEvent.click(screen.getByRole("button", { name: "Apply hotkey batch" }));
    const dialog = await screen.findByRole("alertdialog");

    expect(within(dialog).getByText(/Open External/)).toBeInTheDocument();
    expect(patches).toHaveLength(0);
    fireEvent.click(within(dialog).getByRole("button", { name: "Reassign shortcut" }));
    await waitFor(() => expect(patches).toHaveLength(1));
    expect(current.settings.application.preferences.keybinds.open_external).toBe(0);
    expect(current.settings.universal.combat_v2.aimbot.binding.keybind).toBe(
      __universal_defaults.combat_v2.aimbot.binding.keybind
    );

  });

  it.each(["Cancel", "Reassign shortcut"])("registers the conflict dialog for native %s clicks", async (action) => {

    const current                   = backend_state();
    const patches: settings_patch[] = [];

    current.settings.application.preferences.keybinds.menu_keybind = 1;
    __feature.batch = {
      changes: [{ id: "aimbot", keybind: 1 }],
      patch: { universal: { combat_v2: { aimbot: { binding: { keybind: 1 } } } } }
    };
    __tauri.invoke.mockImplementation(async (command: string, args?: unknown) => {

      if (command === "get_app_state") return structuredClone(current);
      if (command === "update_settings") {
        const patch = (args as { patch: settings_patch }).patch;

        patches.push(structuredClone(patch));
        merge_patch(
          current.settings as unknown as Record<string, unknown>,
          patch as unknown as Record<string, unknown>
        );
        current.settings_revision += 1;
        current.state_revision += 1;
        return structuredClone(current);
      }
      return undefined;

    });
    const { __app: __App } = await import("../../../../src/landing/shell/__app");

    render(<__App />);
    await open_features();
    fireEvent.click(screen.getByRole("button", { name: "Apply hotkey batch" }));
    const dialog = await screen.findByRole("alertdialog");
    const rect   = { height: 158, width: 360, x: 20, y: 21 };

    vi.spyOn(dialog, "getBoundingClientRect").mockReturnValue(new DOMRect(rect.x, rect.y, rect.width, rect.height));
    expect(within(dialog).getByText(/Mouse1 is assigned to Menu/)).toBeInTheDocument();
    expect(get_hit_regions()).toContainEqual(rect);

    const button = within(dialog).getByRole("button", { name: action });

    fireEvent.pointerDown(button, { button: 0 });
    fireEvent.mouseDown(button, { button: 0 });
    fireEvent.mouseUp(button, { button: 0 });
    fireEvent.click(button, { button: 0 });
    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
    expect(get_hit_regions()).not.toContainEqual(rect);
    if (action === "Reassign shortcut") {
      await waitFor(() => expect(patches).toHaveLength(1));
      expect(current.settings.application.preferences.keybinds.menu_keybind).toBe(0);
      expect(current.settings.universal.combat_v2.aimbot.binding.keybind).toBe(1);
    } else {
      expect(patches).toHaveLength(0);
      expect(current.settings.application.preferences.keybinds.menu_keybind).toBe(1);
    }

  });

  it("routes an exact shortcut failure through the notification stack", async () => {

    const current = backend_state();

    __feature.batch = reset_batch();
    __tauri.invoke.mockImplementation(async (command: string) => {

      if (command === "get_app_state") return structuredClone(current);
      if (command === "update_settings") throw new Error("registry write denied");
      return undefined;

    });
    const { __app: __App } = await import("../../../../src/landing/shell/__app");

    render(<__App />);
    await open_features();
    fireEvent.click(screen.getByRole("button", { name: "Apply hotkey batch" }));
    const notification = await screen.findByLabelText("Notification preview");

    expect(notification).toHaveTextContent("Shortcut could not be saved");
    expect(notification).toHaveTextContent("registry write denied");
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.queryByText("Shortcut change was replaced by a newer request.")).toBeNull();

  });

  it("ignores an older hotkey failure after the latest queued save succeeds", async () => {

    const current                   = backend_state();
    const first_response            = deferred<app_state>();
    const patches: settings_patch[] = [];

    __feature.batch = reset_batch();
    __tauri.invoke.mockImplementation(async (command: string, args?: unknown) => {

      if (command === "get_app_state") return structuredClone(current);
      if (command === "update_settings") {
        const patch = structuredClone((args as { patch: settings_patch }).patch);

        patches.push(patch);
        if (patches.length === 1) return first_response.promise;
        merge_patch(
          current.settings as unknown as Record<string, unknown>,
          patch as unknown as Record<string, unknown>
        );
        current.settings_revision += 1;
        current.state_revision += 1;
        return structuredClone(current);
      }
      return undefined;

    });
    const { __app: __App } = await import("../../../../src/landing/shell/__app");

    render(<__App />);
    await open_features();
    fireEvent.click(screen.getByRole("button", { name: "Apply hotkey batch" }));
    fireEvent.click(screen.getByRole("button", { name: "Clear menu shortcut" }));
    expect(patches).toHaveLength(1);

    await act(async () => first_response.reject(new Error("old batch failed")));
    await waitFor(() => expect(patches).toHaveLength(2));
    await waitFor(() => expect(screen.queryByText("Saving shortcut…")).toBeNull());
    expect(current.settings.application.preferences.keybinds.menu_keybind).toBe(0);
    expect(screen.queryByRole("alert")).toBeNull();

  });

  it("waits through a superseded queue until the merged batch converges", async () => {

    const current                   = backend_state();
    const first_response            = deferred<app_state>();
    const patches: settings_patch[] = [];

    __feature.batch = reset_batch();
    __tauri.invoke.mockImplementation(async (command: string, args?: unknown) => {

      if (command === "get_app_state") return structuredClone(current);
      if (command === "update_settings") {
        const patch = structuredClone((args as { patch: settings_patch }).patch);

        patches.push(patch);
        if (patches.length === 1) return first_response.promise;
        merge_patch(
          current.settings as unknown as Record<string, unknown>,
          patch as unknown as Record<string, unknown>
        );
        current.settings_revision += 1;
        current.state_revision += 1;
        return structuredClone(current);
      }
      return undefined;

    });
    const { __app: __App } = await import("../../../../src/landing/shell/__app");

    render(<__App />);
    await open_features();
    fireEvent.click(screen.getByRole("button", { name: "Clear menu shortcut" }));
    fireEvent.click(screen.getByRole("button", { name: "Apply hotkey batch" }));
    fireEvent.click(screen.getByRole("button", { name: "Clear panic shortcut" }));
    expect(patches).toHaveLength(1);
    merge_patch(
      current.settings as unknown as Record<string, unknown>,
      patches[0] as unknown as Record<string, unknown>
    );
    current.settings_revision += 1;
    current.state_revision += 1;
    first_response.resolve(structuredClone(current));
    await waitFor(() => expect(patches).toHaveLength(2));
    await waitFor(() => expect(screen.queryByText("Saving shortcut…")).toBeNull());
    expect(current.settings.application.preferences.keybinds.menu_keybind).toBe(0);
    expect(current.settings.application.preferences.keybinds.panic_keybind).toBe(0);
    expect(current.settings.universal.combat_v2.aimbot.binding).toEqual(__universal_defaults.combat_v2.aimbot.binding);
    expect(current.settings.universal.player_mods.fly.binding).toEqual(__universal_defaults.player_mods.fly.binding);
    expect(screen.queryByRole("alert")).toBeNull();

  });

});
