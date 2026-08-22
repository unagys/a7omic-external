import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { __App, __default_settings, __default_streamproof } from "./__app";

const { __invoke, __start_dragging } = vi.hoisted(() => ({ __invoke: vi.fn(), __start_dragging: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: __invoke,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn().mockResolvedValue(() => undefined),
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
  fireEvent.click(await screen.findByRole("button", { name: "Enter license key" }));
  fireEvent.change(await screen.findByLabelText("License key"), { target: { value: "test-license" } });
  fireEvent.click(await screen.findByRole("button", { name: "Continue" }));
  await screen.findByLabelText("Workspace canvas");
  await waitFor(() => expect(document.querySelector("[data-login-page]")).not.toBeInTheDocument());

}

describe("app", () => {

  beforeEach(() => {

    __invoke.mockReset();
    __invoke.mockResolvedValue(undefined);
    __start_dragging.mockReset();
    __start_dragging.mockResolvedValue(undefined);

  });

  it("shows the login gate and validates the license key", async () => {

    render(<__App />);

    expect(screen.getByRole("heading", { name: "Atomic" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Get started" })).toBeInTheDocument();
    expect(document.querySelector("[data-login-page]")).toHaveClass("bg-transparent");
    expect(document.querySelector("[data-login-card]")).toBeInTheDocument();
    expect(document.querySelector("[data-login-backdrop]")).not.toBeInTheDocument();
    fireEvent.mouseDown(document.querySelector("[data-login-card]")!, { button: 0 });
    await waitFor(() => expect(__start_dragging).toHaveBeenCalledTimes(1));
    fireEvent.click(screen.getByRole("button", { name: "Get started" }));
    expect(await screen.findByRole("button", { name: "Continue with Discord" })).toBeInTheDocument();
    fireEvent.click(await screen.findByRole("button", { name: "Enter license key" }));
    fireEvent.click(await screen.findByRole("button", { name: "Continue" }));
    expect(await screen.findByText("Enter a license key to continue.")).toBeInTheDocument();

  });

  it("shows Auto Parry by default and settings only on the settings tab", async () => {

    render(<__App />);
    await unlock();

    expect(screen.getByRole("heading", { name: "Auto Parry", level: 1 })).toBeInTheDocument();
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
    expect(screen.getByRole("heading", { name: "Game" })).toBeInTheDocument();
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
    expect(screen.getByText("Copyright © 2026 Atomic LancarJaya")).toBeInTheDocument();
    expect(screen.getByText("Made with love by 7Kim")).toBeInTheDocument();
    expect(screen.queryByText("Authorized test target")).not.toBeInTheDocument();
    for (const tab of ["Autoparry", "External 2 Logic", "Triggerbot", "Ability Triggerbot", "Auto Spam", "Manual Spam", "Ball Stats", "ESP", "Player Mods", "FastFlags", "Ranked Tracker", "Settings", "Configs", "Workspace Debug", "Design Playground"]) {
      expect(screen.getByRole("button", { name: tab })).toBeInTheDocument();
    }
    for (const unfinished of ["Player", "Cloud"]) {
      expect(screen.queryByRole("button", { name: unfinished })).not.toBeInTheDocument();
    }
    expect(screen.getByRole("button", { name: "Settings" })).toHaveClass("h-8");
    expect(screen.getByRole("button", { name: "Account" })).toBeInTheDocument();
    expect(screen.getByAltText("Account avatar")).toBeInTheDocument();
    expect(screen.getAllByText("{Display_Name}")).toHaveLength(2);
    expect(screen.getAllByText("Expire until...")).toHaveLength(2);

  });

  it("matches the reference Auto Parry settings surface", async () => {

    render(<__App />);
    await unlock();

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

  it("renders and patches the original combat panels", async () => {

    render(<__App />);
    await unlock();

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
    await unlock();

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

  it("starts and stops the native gameplay recorder", async () => {

    const idle = {
      status: "idle",
      session_id: null,
      directory: null,
      started_at_ms: null,
      elapsed_ms: 0,
      sample_count: 0,
      event_count: 0,
      death_count: 0,
      bytes_written: 0,
      video_running: false,
      error: null,
    };

    __invoke.mockImplementation((command: string) => {

      if (command === "get_gameplay_recorder_state") return Promise.resolve(idle);
      if (command === "start_gameplay_recording") return Promise.resolve({
        ...idle,
        status: "recording",
        session_id: "session-42",
        directory: "C:\\recordings\\session-42",
        started_at_ms: 42,
        sample_count: 120,
        video_running: true,
      });
      if (command === "stop_gameplay_recording") return Promise.resolve({
        ...idle,
        status: "ready",
        session_id: "session-42",
        directory: "C:\\recordings\\session-42",
      });
      return Promise.resolve(undefined);

    });
    render(<__App />);
    await unlock();

    fireEvent.click(screen.getByRole("button", { name: "Workspace Debug" }));
    fireEvent.click(screen.getByRole("button", { name: "Start gameplay recording" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("start_gameplay_recording"));
    expect(await screen.findByText("Recording diagnostics")).toBeInTheDocument();
    expect(screen.getByText(/no screen capture/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Stop gameplay recording" }));
    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("stop_gameplay_recording"));
    expect(await screen.findByText("Diagnostics ready")).toBeInTheDocument();

  });

  it("enters the dashboard from the local Discord login action", async () => {

    render(<__App />);
    fireEvent.click(screen.getByRole("button", { name: "Get started" }));
    fireEvent.click(await screen.findByRole("button", { name: "Continue with Discord" }));

    expect(await screen.findByLabelText("Workspace canvas")).toBeInTheDocument();
    await waitFor(() => expect(document.querySelector("[data-login-page]")).not.toBeInTheDocument());
    expect(screen.getByRole("heading", { name: "Auto Parry", level: 1 })).toBeInTheDocument();

  });

  it("shows Ability ESP in the ESP panel and updates native settings", async () => {

    render(<__App />);
    await unlock();

    fireEvent.click(screen.getByRole("button", { name: "ESP" }));

    expect(screen.getByRole("heading", { name: "ESP", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Players" })).toBeInTheDocument();
    const ability_esp = screen.getByRole("switch", { name: "Ability ESP" });
    const color_picker = screen.getByRole("button", { name: "Ability ESP color: #FFFFFF" });
    const names_picker = screen.getByRole("button", { name: "Names color: #4E8CFF" });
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
    await unlock();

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
    render(<__App />);
    await unlock();

    fireEvent.click(screen.getByRole("button", { name: "Workspace Debug" }));
    expect(await screen.findByRole("heading", { name: "Workspace Debug", level: 1 })).toBeInTheDocument();
    expect(await screen.findByText("17,846 nodes")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Balls/ })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Export dump" }));
    expect(await screen.findByText(/workspace-42\.json/)).toBeInTheDocument();

  });

  it("shows the reusable components in the design playground", async () => {

    render(<__App />);
    await unlock();

    fireEvent.click(screen.getByRole("button", { name: "Design Playground" }));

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

    const brand_mark = screen.getByText("Atomic").previousElementSibling;
    const sidebar    = screen.getByRole("navigation", { name: "Feature sections" }).closest("aside");

    expect(brand_mark).not.toHaveClass("border");
    expect(sidebar).not.toHaveClass("border-r");

  });

  it("navigates and filters settings", async () => {

    render(<__App />);
    await unlock();

    fireEvent.click(screen.getByRole("button", { name: "Next section" }));
    expect(screen.getByRole("heading", { name: "External 2 Logic", level: 1 })).toBeInTheDocument();

    fireEvent.change(screen.getByRole("searchbox", { name: "Search settings" }), { target: { value: "configs" } });
    expect(screen.getByRole("button", { name: "Configs" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Autoparry" })).not.toBeInTheDocument();

  });

  it("applies the latest backend state when refreshed", async () => {

    render(<__App />);
    await unlock();
    await waitFor(() => expect(__invoke.mock.calls.filter(([command]) => command === "get_app_state")).toHaveLength(1));

    __invoke.mockImplementation((command: string) => {

      if (command === "get_app_state") {
        return Promise.resolve({
          connection: "attached",
          error: null,
          menu_open: true,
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
