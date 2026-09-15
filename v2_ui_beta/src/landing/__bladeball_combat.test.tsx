import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Profiler } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
  __ability_trigger_defaults,
  __auto_parry_defaults,
  __auto_spam_defaults,
  __ball_stats_defaults,
  __esp_defaults,
  __manual_spam_defaults,
  __trigger_defaults,
} from "../lib/__bladeball";
import type { settings_snapshot, settings_store } from "../lib/__settings_state";
import { __BladeBallBallStats } from "./__bladeball_ball_stats";
import { __BladeBallCombat } from "./__bladeball_combat";
import { __BladeBallSpam } from "./__bladeball_spam";
import { __BladeBallVisuals } from "./__bladeball_visuals";

function make_store(error: string | null = null) {

  const flush_slider = vi.fn().mockResolvedValue(undefined);
  const queue_slider = vi.fn();
  const update       = vi.fn().mockResolvedValue(undefined);
  let snapshot = {

    error,
    loading: false,
    pending_fields: [],
    revision: 1,
    save_state: "idle",
    state: {

      error: null,
      settings: {

        ability_triggerbot: { ...structuredClone(__ability_trigger_defaults), reaction_time_ms: 30 },
        auto_parry: {

          ...structuredClone(__auto_parry_defaults),
          auto_curve_enabled: false,
          backwards_y: 42,
          curve_mode: "random",

        },
        auto_spam: {

          ...structuredClone(__auto_spam_defaults),
          max_spam_distance: 30,
          min_spam_distance: 95,
          min_spam_distance_speed_divisor: 6,
          spam_threshold: 1.8,

        },
        ball_stats: structuredClone(__ball_stats_defaults),
        esp: { ...structuredClone(__esp_defaults), ability_esp_color: "#AABBCC" },
        fastflags: {},
        manual_spam: { ...structuredClone(__manual_spam_defaults), target_cps: 240 },
        player_bindings: {},
        player_mods: {},
        ranked_tracker: {},
        triggerbot: { ...structuredClone(__trigger_defaults), reaction_time_ms: 18 },

      },
      state_revision: 1,

    },

  } as unknown as settings_snapshot;
  const listeners = new Set<() => void>();
  const store = {

    flush_slider,
    get_snapshot: () => snapshot,
    queue_slider,
    subscribe: (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener); }; },
    update,

  } as unknown as settings_store;

  function publish(next: settings_snapshot) {

    snapshot = next;
    for (const listener of listeners) listener();

  }

  return { flush_slider, publish, queue_slider, store, update };

}

describe("Blade Ball settings", () => {

  afterEach(cleanup);

  it("ignores unrelated runtime revisions while applying top-level Blade Ball readback", () => {

    const { publish, store } = make_store();
    let commits = 0;

    render(<Profiler id="blade" onRender={() => { commits += 1; }}><__BladeBallCombat page="blade_auto_parry" store={store} /></Profiler>);
    commits = 0;
    for (let index = 0; index < 20; index += 1) {

      act(() => {

        const current = store.get_snapshot();

        publish({ ...current, revision: index + 2, state: { ...current.state!, state_revision: index + 2, error: "runtime " + index } });

      });

    }
    expect(commits).toBe(0);
    const current = store.get_snapshot();
    const settings = structuredClone(current.state!.settings) as Record<string, Record<string, unknown>>;

    settings.auto_parry!.enabled = true;
    act(() => publish({ ...current, state: { ...current.state!, settings } as never }));
    expect(screen.getByRole("switch", { name: "Auto Parry enabled" })).toBeChecked();

  });

  it("writes Auto Parry and Auto Curve through the native top-level schema", async () => {

    const { queue_slider, store, update } = make_store();
    const view = render(<__BladeBallCombat page="blade_auto_parry" store={store} />);

    fireEvent.click(screen.getByRole("button", { name: "Auto Parry notifications" }));
    await waitFor(() => expect(update).toHaveBeenCalledWith({ auto_parry: { notify: false } }));
    fireEvent.click(screen.getByRole("switch", { name: "Auto Parry enabled" }));
    await waitFor(() => expect(update).toHaveBeenLastCalledWith({ auto_parry: { enabled: true } }));
    fireEvent.change(screen.getByRole("slider", { name: "Parry accuracy" }), { target: { value: "92" } });
    expect(queue_slider).toHaveBeenLastCalledWith({ auto_parry: { accuracy: 92 } });

    view.rerender(<__BladeBallCombat page="blade_auto_curve" store={store} />);
    expect(screen.getByRole("button", { name: "Curve mode" }).textContent).toContain("Random");
    expect(screen.getByRole("slider", { name: "Backwards Y" })).toHaveValue("42");
    fireEvent.click(screen.getByRole("switch", { name: "Auto Curve enabled" }));
    await waitFor(() => expect(update).toHaveBeenLastCalledWith({ auto_parry: { auto_curve_enabled: true } }));
    fireEvent.click(screen.getByRole("switch", { name: "Auto Curve hotkey mode" }));
    expect(update).toHaveBeenLastCalledWith({ auto_parry: { hotkey_mode: true } });

  });

  it("wires recovered protections and keeps unsupported detectors unavailable", async () => {

    const { publish, store, update } = make_store();

    render(<__BladeBallCombat page="blade_ability_detection" store={store} />);
    for (const label of ["Dribble Detection", "Bounty Detection", "Telekinesis Detection", "Freeze Detection", "Martyrdom Detection"]) {

      expect(screen.getByRole("switch", { name: label + " unavailable" })).toBeDisabled();

    }
    expect(screen.getByLabelText("Singularity Check binding controls")).toBeInTheDocument();
    expect(screen.getByLabelText("Cooldown Protection binding controls")).toBeInTheDocument();
    expect(screen.getByLabelText("Aerodynamic Slash Detection binding controls")).toBeInTheDocument();
    expect(screen.getByLabelText("Anti Phantom binding controls")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Anti Phantom protection" })).toBeDisabled();

    fireEvent.click(screen.getByRole("switch", { name: "Aerodynamic Slash Detection enabled" }));
    await waitFor(() => expect(update).toHaveBeenLastCalledWith({ auto_parry: { aerodynamic_slash_detection: { enabled: true } } }));
    fireEvent.click(screen.getByRole("switch", { name: "Anti Phantom enabled" }));
    await waitFor(() => expect(update).toHaveBeenLastCalledWith({ auto_parry: { anti_phantom: { enabled: true } } }));

    const current  = store.get_snapshot();
    const settings = structuredClone(current.state!.settings) as Record<string, Record<string, unknown>>;

    settings.auto_parry!.anti_phantom = { ...structuredClone(__auto_parry_defaults.anti_phantom), enabled: true };
    act(() => publish({ ...current, state: { ...current.state!, settings } as never }));
    fireEvent.click(screen.getByRole("button", { name: "Anti Phantom protection" }));
    fireEvent.click(screen.getByRole("option", { name: "Use Ability" }));
    await waitFor(() => expect(update).toHaveBeenLastCalledWith({ auto_parry: { anti_phantom_mode: "use_ability" } }));

  });

  it("routes spam, trigger, ESP, and flat Ball Stats patches to their real fields", async () => {

    const { queue_slider, store, update } = make_store();
    const view = render(<__BladeBallSpam manual={false} store={store} />);

    expect(screen.getByRole("slider", { name: "Spam threshold" })).toHaveValue("1.8");
    fireEvent.change(screen.getByRole("slider", { name: "Maximum spam distance" }), { target: { value: "44" } });
    expect(queue_slider).toHaveBeenLastCalledWith({ auto_spam: { max_spam_distance: 44 } });
    fireEvent.click(screen.getByRole("switch", { name: "Auto Spam enabled" }));
    expect(update).toHaveBeenLastCalledWith({ auto_spam: { enabled: true } });

    view.rerender(<__BladeBallSpam manual store={store} />);
    fireEvent.change(screen.getByRole("slider", { name: "Target CPS" }), { target: { value: "300" } });
    expect(queue_slider).toHaveBeenLastCalledWith({ manual_spam: { target_cps: 300 } });

    view.rerender(<__BladeBallCombat page="blade_triggerbot" store={store} />);
    expect(screen.getByRole("slider", { name: "Triggerbot reaction time" })).toHaveValue("18");
    expect(screen.getByRole("switch", { name: "No Double Click is always enforced" })).toBeChecked();
    expect(screen.getByRole("switch", { name: "No Double Click is always enforced" })).toBeDisabled();
    fireEvent.click(screen.getByRole("switch", { name: "Triggerbot enabled" }));
    expect(update).toHaveBeenLastCalledWith({ triggerbot: { enabled: true } });

    view.rerender(<__BladeBallCombat page="blade_ability_triggerbot" store={store} />);
    expect(screen.getByRole("slider", { name: "Ability Triggerbot reaction time" })).toHaveValue("30");
    fireEvent.click(screen.getByRole("switch", { name: "Singularity Detection enabled" }));
    expect(update).toHaveBeenLastCalledWith({ ability_triggerbot: { singularity_detection: { enabled: true } } });

    view.rerender(<__BladeBallVisuals store={store} />);
    fireEvent.click(screen.getByRole("switch", { name: "Ability ESP enabled" }));
    expect(update).toHaveBeenLastCalledWith({ esp: { ability_esp: true, enabled: true } });
    fireEvent.click(screen.getByRole("switch", { name: "Blade Ball player names enabled" }));
    expect(update).toHaveBeenLastCalledWith({ esp: { enabled: true, names: true } });

    view.rerender(<__BladeBallBallStats store={store} />);
    fireEvent.click(screen.getByRole("switch", { name: "Ball Targeting enabled" }));
    expect(update).toHaveBeenLastCalledWith({ ball_stats: { targeting: true } });

  });

  it("keeps controls disabled without native settings and surfaces store errors", () => {

    const view = render(<__BladeBallSpam manual={false} />);

    expect(screen.getByRole("switch", { name: "Auto Spam enabled" })).toBeDisabled();
    const { store } = make_store("settings write rejected");

    view.rerender(<__BladeBallSpam manual={false} store={store} />);
    expect(screen.getByText("settings write rejected")).toBeInTheDocument();

  });

});
