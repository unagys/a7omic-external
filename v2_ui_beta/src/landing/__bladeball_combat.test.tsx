import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Profiler } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { __auto_spam_defaults, __manual_spam_defaults, __trigger_defaults } from "../lib/__bladeball";
import type { settings_snapshot, settings_store } from "../lib/__settings_state";
import { __BladeBallBallStats } from "./__bladeball_ball_stats";
import { __BladeBallCombat } from "./__bladeball_combat";
import { __BladeBallSpam } from "./__bladeball_spam";
import { __BladeBallVisuals } from "./__bladeball_visuals";

const __auto_parry = {

  aerodynamic_slash_detection: true,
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

function make_store(error: string | null = null) {

  const update = vi.fn().mockResolvedValue(undefined);
  let snapshot = {

    error,
    loading: false,
    pending_fields: [],
    revision: 1,
    save_state: "idle",
    state: { settings: { blade_ball: {

      auto_parry: structuredClone(__auto_parry),
      auto_spam: { ...structuredClone(__auto_spam_defaults), spam_threshold: 1.8 },
      manual_spam: { ...structuredClone(__manual_spam_defaults), target_cps: 240 },
      triggerbot: { ...structuredClone(__trigger_defaults), reaction_ms: 18 },
      ability_triggerbot: { ...structuredClone(__trigger_defaults), reaction_ms: 30 },
      trigger_singularity_check: false,
      esp: { enabled: false, ability_esp: true, ability_esp_color: "#AABBCC" },
      ball_stats: Object.fromEntries(["distance", "peak_speed", "speed", "targeting", "dot", "curve_check"].map((key) => [key, { color: "#FFFFFF", enabled: false }])),

    } } },

  } as unknown as settings_snapshot;
  const listeners = new Set<() => void>();
  const store = {

    get_snapshot: () => snapshot,
    subscribe: (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener); }; },
    update,

  } as unknown as settings_store;

  function publish(next: settings_snapshot) {

    snapshot = next;
    for (const listener of listeners) listener();

  }

  return { publish, store, update };

}

describe("Blade Ball settings", () => {

  it.each(["combat", "visuals", "stats"] as const)("skips irrelevant runtime events on %s without delaying settings or errors", (page) => {

    const { publish, store } = make_store();
    let commits = 0;
    const panel = page_component();

    function page_component() {

      if (page === "combat") return <__BladeBallCombat page="blade_auto_parry" store={store} />;
      if (page === "visuals") return <__BladeBallVisuals store={store} />;
      return <__BladeBallBallStats store={store} />;

    }

    render(<Profiler id={page} onRender={() => { commits += 1; }}>{panel}</Profiler>);
    commits = 0;
    for (let index = 0; index < 100; index += 1) {
      act(() => {
        const current = store.get_snapshot();

        publish({ ...current, revision: index + 2, state: { ...current.state!, state_revision: index + 2, error: `runtime ${index}` } });
      });
    }
    expect(commits).toBe(0);
    const current = store.get_snapshot();
    const blade = structuredClone(current.state!.settings.blade_ball) as Record<string, Record<string, unknown>>;

    if (page === "combat") blade.auto_parry!.enabled = true;
    else if (page === "visuals") blade.esp!.enabled = true;
    else blade.ball_stats!.speed = { color: "#FFFFFF", enabled: true };
    act(() => publish({ ...current, state: { ...current.state!, settings: { ...current.state!.settings, blade_ball: blade } } }));
    const label = page === "combat" ? "Auto Parry enabled" : page === "visuals" ? "Blade Ball Ability ESP enabled" : "Ball Speed enabled";

    expect(screen.getByRole("switch", { name: label })).toBeChecked();
    act(() => publish({ ...store.get_snapshot(), loading: true, error: "settings unavailable" }));
    expect(screen.getByRole("switch", { name: label })).toBeDisabled();
    expect(screen.getByText("settings unavailable")).toBeInTheDocument();

  });

  afterEach(cleanup);

  it("loads the complete binding layout and persists the main toggle", async () => {

    const { store, update } = make_store();

    render(<__BladeBallCombat page="blade_auto_parry" store={store} />);

    await waitFor(() => expect(screen.getByRole("switch", { name: "Auto Parry enabled" }).getAttribute("aria-checked")).toBe("false"));

    const __binding = screen.getByLabelText("Auto Parry binding controls");

    expect(__binding.contains(screen.getByRole("button", { name: "Auto Parry activation mode" }))).toBe(true);
    expect(__binding.contains(screen.getByRole("button", { name: /Auto Parry keybind:/ }))).toBe(true);
    expect(__binding.contains(screen.getByRole("button", { name: "Auto Parry notifications" }))).toBe(true);
    expect(screen.getByText("Singularity Check")).not.toBeNull();
    expect(screen.getByText("Cooldown Protection")).not.toBeNull();
    expect(screen.getByText("Randomized Curve Multiplier")).not.toBeNull();

    update.mockClear();
    fireEvent.click(screen.getByRole("button", { name: "Auto Parry notifications" }));

    await waitFor(() => expect(update).toHaveBeenCalledWith({ blade_ball: { auto_parry: { notify: true } } }));

    update.mockClear();
    fireEvent.click(screen.getByRole("switch", { name: "Auto Parry enabled" }));

    await waitFor(() => expect(update).toHaveBeenCalledWith({ blade_ball: { auto_parry: { enabled: true } } }));

    cleanup();
    update.mockClear();
    render(<__BladeBallCombat page="blade_ability_detection" store={store} />);

    await waitFor(() => expect(screen.getByRole("switch", { name: "Anti Phantom enabled" }).getAttribute("aria-checked")).toBe("false"));
    expect(screen.getByRole("switch", { name: "Stationary Ball Protection enabled" }).getAttribute("aria-checked")).toBe("false");
    expect(screen.queryByText("Telekinesis Detection")).toBeNull();
    expect(screen.queryByText("Freeze Detection")).toBeNull();
    expect(screen.queryByText("Martyrdom Detection")).toBeNull();
    expect(screen.getByRole("switch", { name: "Dribble Detection enabled" })).toBeDisabled();
    expect(screen.getByRole("switch", { name: "Bounty Detection enabled" })).toBeDisabled();

    const aerodynamic = screen.getByRole("switch", { name: "Aerodynamic Slash Detection enabled" });
    expect(aerodynamic).not.toBeDisabled();
    expect(aerodynamic.getAttribute("aria-checked")).toBe("true");
    update.mockClear();
    fireEvent.click(aerodynamic);
    await waitFor(() => expect(update).toHaveBeenLastCalledWith({ blade_ball: { auto_parry: { aerodynamic_slash_detection: false } } }));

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

    const { store, update } = make_store();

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

  });

  it("routes persisted spam, trigger, and visual controls to their own store fields", async () => {

    const { store, update } = make_store();
    const view = render(<__BladeBallSpam manual={false} store={store} />);

    expect(screen.getByRole("slider", { name: "Spam threshold" })).toHaveValue("1.8");
    expect(screen.getByRole("slider", { name: "Minimum distance speed divisor" })).toHaveValue("6");
    expect(screen.getByRole("slider", { name: "Minimum spam distance" })).toHaveValue("95");
    expect(screen.getByRole("slider", { name: "Maximum speed divisor" })).toHaveValue("5");
    expect(screen.getByRole("slider", { name: "Maximum spam distance" })).toHaveValue("30");
    fireEvent.change(screen.getByRole("slider", { name: "Maximum spam distance" }), { target: { value: "44" } });
    expect(update).toHaveBeenLastCalledWith({ blade_ball: { auto_spam: { max_spam_distance: 44 } } });
    fireEvent.click(screen.getByRole("switch", { name: "Auto Spam enabled" }));
    expect(update).toHaveBeenLastCalledWith({ blade_ball: { auto_spam: { binding: { enabled: true } } } });

    view.rerender(<__BladeBallSpam manual store={store} />);
    expect(screen.getByRole("slider", { name: "Target CPS" })).toHaveValue("240");
    fireEvent.change(screen.getByRole("slider", { name: "Target CPS" }), { target: { value: "300" } });
    expect(update).toHaveBeenLastCalledWith({ blade_ball: { manual_spam: { target_cps: 300 } } });

    view.rerender(<__BladeBallCombat page="blade_triggerbot" store={store} />);
    expect(screen.getByRole("slider", { name: "Reaction time" })).toHaveValue("18");
    fireEvent.click(screen.getByRole("switch", { name: "Triggerbot enabled" }));
    expect(update).toHaveBeenLastCalledWith({ blade_ball: { triggerbot: { binding: { enabled: true } } } });

    view.rerender(<__BladeBallCombat page="blade_ability_triggerbot" store={store} />);
    expect(screen.getByRole("slider", { name: "Ability reaction time" })).toHaveValue("30");
    fireEvent.click(screen.getByRole("switch", { name: "Ability Triggerbot enabled" }));
    expect(update).toHaveBeenLastCalledWith({ blade_ball: { ability_triggerbot: { binding: { enabled: true } } } });
    fireEvent.click(screen.getByRole("switch", { name: "Singularity Detection enabled" }));
    expect(update).toHaveBeenLastCalledWith({ blade_ball: { trigger_singularity_check: true } });

    view.rerender(<__BladeBallVisuals store={store} />);
    fireEvent.click(screen.getByRole("switch", { name: "Blade Ball Ability ESP enabled" }));
    await waitFor(() => expect(update).toHaveBeenLastCalledWith({ blade_ball: { esp: { ability_esp: true, enabled: true } } }));

  });

  it("keeps missing backend controls disabled and shows the store error", () => {

    const view = render(<__BladeBallSpam manual={false} />);

    expect(screen.getByRole("switch", { name: "Auto Spam enabled" })).toBeDisabled();
    view.rerender(<__BladeBallCombat page="blade_triggerbot" />);
    expect(screen.getByRole("switch", { name: "Triggerbot enabled" })).toBeDisabled();

    const { store } = make_store("settings write rejected");

    view.rerender(<__BladeBallSpam manual={false} store={store} />);
    expect(screen.getByText("settings write rejected")).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Auto Spam enabled" })).toHaveAttribute("aria-checked", "false");

  });

});
