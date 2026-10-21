import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { __violence_district_defaults } from "../../../../../src/lib/settings/__store";
import type { universal_state } from "../../../../../src/lib/__universal";
import { __vd_aim as __VdAim } from "../../../../../src/landing/games/violence_district/__aim";

const __bridge = vi.hoisted(() => ({
  invoke: vi.fn(),
  receive: undefined as ((event: { payload: universal_state }) => void) | undefined
}));

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => "native",
  invoke_backend: __bridge.invoke
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (_name, receive) => {

    __bridge.receive = receive;
    return () => {

      __bridge.receive = undefined;

    };

  })
}));

afterEach(() => {

  cleanup();
  __bridge.invoke.mockReset();
  __bridge.receive = undefined;

});

describe("VD Aim", () => {

  it("keeps manual prediction separate from camera output", async () => {

    __bridge.invoke.mockResolvedValue({});
    const change = vi.fn();
    render(<__VdAim value={__violence_district_defaults.aim} on_change={change} ready />);
    expect(screen.queryByLabelText("VD Aim style")).toBeNull();
    expect(screen.queryByLabelText("VD Aim activation")).toBeNull();
    fireEvent.click(screen.getByRole("switch", { name: "VD Show Prediction" }));
    expect(change).toHaveBeenCalledExactlyOnceWith({ aim: { show_prediction: true } });

  });

  it("switches on camera output and switches off silent aim in one patch", async () => {

    __bridge.invoke.mockResolvedValue({});
    const change = vi.fn();
    render(<__VdAim value={__violence_district_defaults.aim} on_change={change} ready />);
    fireEvent.click(screen.getByRole("button", { name: "VD Camera Aim" }));
    fireEvent.click(screen.getByRole("option", { name: "Aim Assist" }));
    expect(change).toHaveBeenCalledExactlyOnceWith({
      aim: { mode: "assist" },
      silent_aim: { binding: { enabled: false } },
      combat: { flashlight_assist: false }
    });

  });

  it("shows an unbound hold key and replaces unsupported status with the current receipt", async () => {

    __bridge.invoke.mockResolvedValue({ district_aim: { weapon: "Veil Spear", reason: "Charge data is unavailable" } });
    const value = {

      ...__violence_district_defaults.aim,
      mode: "aimbot" as const,
      activation: "weapon_aim_keybind" as const

    };
    const view = render(<__VdAim value={value} on_change={vi.fn()} ready />);
    expect(await screen.findByText("Veil Spear · Set a keybind")).toBeVisible();
    expect(screen.getByRole("button", { name: /^VD Aim hold keybind:/ })).toBeVisible();
    view.rerender(<__VdAim value={{ ...value, keybind: 0x45 }} on_change={vi.fn()} ready />);
    expect(screen.getByText("Veil Spear · Charge data is unavailable")).toBeVisible();
    await act(async () => {

      __bridge.receive?.({
        payload: {
          district_aim: { weapon: "Veil Spear", status: "Manual", reason: "Current trajectory model" }
        } as universal_state
      });

    });
    expect(screen.getByText("Veil Spear · Manual")).toBeVisible();
    expect(screen.queryByText("Veil Spear · Charge data is unavailable")).toBeNull();

  });

});
