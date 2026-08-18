import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { app_state_dto } from "../lib/__types";
import { __App } from "./__app";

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

const __state: app_state_dto = {
  connection: "attached",
  target_pid: 4242,
  target_version: "version-test",
  menu_open: true,
  error: null,
  settings: {
    team_check: false,
    aimbot: { enabled: false, show_fov: false, fov_radius: 100, smoothing: 5, aim_target: 0, aim_method: 0, aimbot_key: 2 },
    esp: { enabled: false, boxes: false, names: false, distance: false, health_bar: false, snaplines: false, snaplines_origin: 3, snaplines_destination: 0, snaplines_style: 0, snaplines_thickness: 1, snaplines_outline: true, skeleton: false, skeleton_thickness: 2, skeleton_outline: true, dead_check: true },
    exploits: { animation_changer: false, idle_animation: 0, run_animation: 0, walk_animation: 0, jump_animation: 0, fall_animation: 0, climb_animation: 0, swim_animation: 0 },
    local: { speed_enabled: false, walk_speed: 16, jump_enabled: false, jump_power: 50, desync_enabled: false },
    misc: { stream_proof: false },
  },
  streamproof: {
    menu: { requested: false, applied: true, affinity: 0, error: null },
    overlay: { requested: false, applied: true, affinity: 0, error: null },
  },
};

async function unlock() {

  fireEvent.click(screen.getByRole("button", { name: "Enter license key" }));
  fireEvent.change(await screen.findByLabelText("License key"), { target: { value: "test-license" } });
  fireEvent.click(await screen.findByRole("button", { name: "Continue" }));
  await screen.findByText("Attached · PID 4242");

}

describe("app", () => {

  beforeEach(() => {

    __invoke.mockReset();
    __invoke.mockResolvedValue(__state);
    __start_dragging.mockReset();
    __start_dragging.mockResolvedValue(undefined);

  });

  it("shows the login gate and validates the license key", async () => {

    render(<__App />);

    expect(screen.getByRole("heading", { name: "Welcome to Fatomic" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Continue with Discord" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Enter license key" }));
    fireEvent.click(await screen.findByRole("button", { name: "Continue" }));
    expect(await screen.findByText("Enter a license key to continue.")).toBeInTheDocument();

  });

  it("shows connection state and all feature tabs", async () => {

    render(<__App />);
    await unlock();

    expect(await screen.findByText("Attached · PID 4242")).toBeInTheDocument();
    for (const tab of ["Aimbot", "Visuals", "Local", "Misc"]) {
      expect(screen.getByRole("button", { name: tab })).toBeInTheDocument();
    }

  });

  it("sends nested settings and shows stream proof diagnostics", async () => {

    render(<__App />);
    await unlock();
    await screen.findByText("Attached · PID 4242");
    fireEvent.click(screen.getByRole("button", { name: "Misc" }));
    fireEvent.click(await screen.findByRole("checkbox", { name: "Stream proof" }));

    await waitFor(() => expect(__invoke).toHaveBeenCalledWith("update_settings", {
      patch: { misc: { stream_proof: true } },
    }));
    expect(screen.getByLabelText("Stream proof diagnostics")).toHaveTextContent("Menu window");
    expect(screen.getByLabelText("Stream proof diagnostics")).toHaveTextContent("Overlay window");

  });

  it("navigates and filters settings", async () => {

    render(<__App />);
    await unlock();
    await screen.findByText("Attached · PID 4242");

    fireEvent.click(screen.getByRole("button", { name: "Next section" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Visuals" })).toBeInTheDocument();

    fireEvent.change(screen.getByRole("searchbox", { name: "Search settings" }), { target: { value: "capture" } });
    expect(screen.getByRole("button", { name: "Capture" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Aimbot" })).not.toBeInTheDocument();

  });

  it("collapses the Board UI sidebar and opens search from the shortcut", async () => {

    render(<__App />);
    await unlock();
    await screen.findByText("Attached · PID 4242");

    fireEvent.click(screen.getByRole("button", { name: "Collapse sidebar" }));
    expect(screen.getByRole("button", { name: "Expand sidebar" })).toBeInTheDocument();

    fireEvent.keyDown(window, { ctrlKey: true, key: "k" });
    await waitFor(() => expect(screen.getByRole("searchbox", { name: "Search settings" })).toHaveFocus());

  });

  it("starts native window dragging from the glass top bar", async () => {

    render(<__App />);
    await unlock();
    await screen.findByText("Attached · PID 4242");

    const top_bar = screen.getByRole("banner", { name: "Window toolbar" });
    expect(top_bar).toHaveAttribute("data-tauri-drag-region");
    fireEvent.mouseDown(top_bar, { button: 0 });

    await waitFor(() => expect(__start_dragging).toHaveBeenCalledTimes(1));

  });

});
