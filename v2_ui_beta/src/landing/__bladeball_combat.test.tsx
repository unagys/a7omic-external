import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { settings_store } from "../lib/__settings_state";
import { __BladeBallCombat } from "./__bladeball_combat";

const __auto_parry = {

  anti_phantom: {

    binding: { enabled: false, keybind: 0x77, mode: "toggle", notify: false },
    protection_type: "use_ability",

  },
  auto_curve: {

    accelerated_y: 510,
    backwards_y: 420,
    binding: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    camera_sensitivity: 0.75,
    customize_angle: true,
    mode: "randomized",

  },
  cooldown_protection: { enabled: false, keybind: 0, mode: "hold", notify: false },
  curve_multiplier: 1,
  dot_protection: false,
  enabled: false,
  keybind: 0,
  max_curve_multiplier: 1,
  min_curve_multiplier: 0.65,
  mode: "hold",
  notify: false,
  parry_key: 0x46,
  parry_type: "keyboard",
  randomized_curve_multiplier: { enabled: false, keybind: 0, mode: "hold", notify: false },
  singularity_check: { enabled: true, keybind: 0, mode: "hold", notify: false },
  stationary_ball_protection: false,

} as const;

function make_store() {

  const queue_slider = vi.fn();
  const update       = vi.fn().mockResolvedValue(undefined);
  const snapshot = {

    error: null,
    loading: false,
    pending_fields: [],
    revision: 1,
    save_state: "idle",
    state: { settings: { blade_ball: { auto_parry: structuredClone(__auto_parry) } } },

  };
  const store = {

    get_snapshot: () => snapshot,
    queue_slider,
    subscribe: () => () => undefined,
    update,

  } as unknown as settings_store;

  return { queue_slider, store, update };

}

describe("Blade Ball Auto Parry settings", () => {

  afterEach(cleanup);

  it("loads the complete binding layout and persists the main toggle", async () => {

    const { store, update } = make_store();

    render(<__BladeBallCombat page="blade_auto_parry" store={store} />);

    await waitFor(() => expect(screen.getByRole("switch", { name: "Auto Parry enabled" }).getAttribute("aria-checked")).toBe("false"));

    const __binding = screen.getByLabelText("Auto Parry binding controls");

    expect(__binding.contains(screen.getByRole("button", { name: "Auto Parry activation mode" }))).toBe(true);
    expect(__binding.contains(screen.getByRole("button", { name: /Auto Parry keybind:/ }))).toBe(true);
    expect(screen.getByText("Singularity Check")).not.toBeNull();
    expect(screen.getByText("Cooldown Protection")).not.toBeNull();
    expect(screen.getByText("Randomized Curve Multiplier")).not.toBeNull();

    update.mockClear();
    fireEvent.click(screen.getByRole("switch", { name: "Auto Parry enabled" }));

    await waitFor(() => expect(update).toHaveBeenCalledWith({ blade_ball: { auto_parry: { enabled: true } } }));

    cleanup();
    update.mockClear();
    render(<__BladeBallCombat page="blade_ability_detection" store={store} />);

    await waitFor(() => expect(screen.getByRole("switch", { name: "Anti Phantom enabled" }).getAttribute("aria-checked")).toBe("false"));
    expect(screen.queryByLabelText("Ability Detection binding controls")).toBeNull();
    expect(screen.getByRole("switch", { name: "Stationary Ball Protection enabled" }).getAttribute("aria-checked")).toBe("false");
    expect(screen.queryByText("Telekinesis Detection")).toBeNull();
    expect(screen.queryByText("Freeze Detection")).toBeNull();
    expect(screen.queryByText("Martyrdom Detection")).toBeNull();
    expect(screen.getByRole("switch", { name: "Dribble Detection enabled" })).toBeDisabled();
    expect(screen.getByRole("switch", { name: "Bounty Detection enabled" })).toBeDisabled();

    const __anti_phantom_binding = screen.getByLabelText("Anti Phantom binding controls");

    expect(__anti_phantom_binding.contains(screen.getByRole("button", { name: "Anti Phantom activation mode" }))).toBe(true);
    expect(__anti_phantom_binding.contains(screen.getByRole("button", { name: /Anti Phantom keybind:/ }))).toBe(true);
    expect(screen.getByRole("button", { name: "Anti Phantom protection" }).textContent).toContain("Use Ability");

    update.mockClear();
    fireEvent.click(screen.getByRole("switch", { name: "Stationary Ball Protection enabled" }));

    await waitFor(() => expect(update).toHaveBeenCalledWith({ blade_ball: { auto_parry: { stationary_ball_protection: true } } }));

    update.mockClear();
    fireEvent.click(screen.getByRole("switch", { name: "Anti Phantom enabled" }));

    await waitFor(() => expect(update).toHaveBeenCalledWith({ blade_ball: { auto_parry: { anti_phantom: { binding: { enabled: true } } } } }));

    cleanup();
    render(<__BladeBallCombat page="blade_triggerbot" />);

    expect(screen.getByRole("switch", { name: "Dribble Detection enabled" })).toBeDisabled();

  });

  it("loads persisted Auto Curve controls and sends the nested binding patch", async () => {

    const { queue_slider, store, update } = make_store();

    render(<__BladeBallCombat page="blade_auto_curve" store={store} />);

    await waitFor(() => expect(screen.getByRole("switch", { name: "Auto Curve enabled" }).getAttribute("aria-checked")).toBe("false"));

    const __binding = screen.getByLabelText("Auto Curve binding controls");

    expect(__binding.contains(screen.getByRole("button", { name: "Auto Curve activation mode" }))).toBe(true);
    expect(__binding.contains(screen.getByRole("button", { name: /Auto Curve keybind:/ }))).toBe(true);
    expect(screen.getByRole("button", { name: "Curve mode" }).textContent).toContain("Randomized");
    expect((screen.getByRole("slider", { name: "Backwards Y" }) as HTMLInputElement).value).toBe("420");
    expect(screen.queryByText("Hotkey Mode")).toBeNull();
    expect(screen.queryByText("Automatic")).toBeNull();
    expect(screen.queryByText("Normal")).toBeNull();
    expect(screen.queryByText("Use Ability")).toBeNull();

    update.mockClear();
    fireEvent.click(screen.getByRole("switch", { name: "Auto Curve enabled" }));

    await waitFor(() => expect(update).toHaveBeenCalledWith({ blade_ball: { auto_parry: { auto_curve: { binding: { enabled: true } } } } }));

    fireEvent.change(screen.getByRole("slider", { name: "Backwards Y" }), { target: { value: "421" } });

    expect(queue_slider).toHaveBeenCalledWith({ blade_ball: { auto_parry: { auto_curve: { backwards_y: 421 } } } });

  });

});
