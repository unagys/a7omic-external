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
  __trigger_defaults
} from "../../../../../src/lib/__bladeball";
import type { settings_snapshot, settings_store } from "../../../../../src/lib/settings/__store";
import { __blade_ball_ball_stats as __BladeBallBallStats } from "../../../../../src/landing/games/bladeball/__ball_stats";
import { __blade_ball_combat as __BladeBallCombat } from "../../../../../src/landing/games/bladeball/combat/__combat";
import { __blade_ball_spam as __BladeBallSpam } from "../../../../../src/landing/games/bladeball/combat/__spam";
import { __blade_ball_visuals as BladeBallVisuals } from "../../../../../src/landing/games/bladeball/__visuals";

function make_store(error: string | null = null) {

  const flush_slider = vi.fn().mockResolvedValue(undefined);
  const queue_slider = vi.fn();
  const update       = vi.fn().mockResolvedValue(undefined);

  let snapshot    = {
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
          curve_mode: "random"
        },
        auto_spam: {
          ...structuredClone(__auto_spam_defaults),
          max_spam_distance: 30,
          min_spam_distance: 95,
          min_spam_distance_speed_divisor: 6,
          spam_threshold: 1.8
        },
        ball_stats: structuredClone(__ball_stats_defaults),
        esp: { ...structuredClone(__esp_defaults), ability_esp_color: "#AABBCC" },
        fastflags: {},
        manual_spam: { ...structuredClone(__manual_spam_defaults), kps: 240 },
        player_bindings: {},
        player_mods: {},
        ranked_tracker: {},
        triggerbot: { ...structuredClone(__trigger_defaults), reaction_time_ms: 18 }
      },
      state_revision: 1
    }
  } as unknown as settings_snapshot;
  const listeners = new Set<() => void>();
  const store = {

    flush_slider,
    get_snapshot: () => snapshot,
    queue_slider,
    subscribe: (listener: () => void) => {

      listeners.add(listener);
      return () => {

        listeners.delete(listener);

      };

    },
    update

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
    let commits              = 0;

    render(
      <Profiler
        id="blade"
        onRender={() => {

          commits += 1;

        }}
      >
        <__BladeBallCombat page="blade_auto_parry" store={store} />
      </Profiler>
    );
    commits = 0;
    for (let index = 0; index < 20; index += 1) {
      act(() => {

        const current = store.get_snapshot();

        publish({
          ...current,
          revision: index + 2,
          state: { ...current.state!, state_revision: index + 2, error: "runtime " + index }
        });

      });
    }
    expect(commits).toBe(0);
    const current  = store.get_snapshot();
    const settings = structuredClone(current.state!.settings) as Record<string, Record<string, unknown>>;

    settings.auto_parry!.enabled = true;
    act(() => publish({ ...current, state: { ...current.state!, settings } as never }));
    expect(screen.getByRole("switch", { name: "Auto Parry enabled" })).toBeChecked();

  });

  it("writes Auto Parry and Auto Curve through the native top-level schema", async () => {

    const { publish, queue_slider, store, update } = make_store();
    const view                                     = render(<__BladeBallCombat page="blade_auto_parry" store={store} />);

    expect(screen.queryByRole("button", { name: "Auto Parry notifications" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Auto Parry keybind settings" }));
    fireEvent.click(screen.getByRole("button", { name: "Auto Parry notifications" }));
    await waitFor(() => expect(update).toHaveBeenCalledWith({ auto_parry: { notify: false } }));
    fireEvent.click(screen.getByRole("switch", { name: "Auto Parry enabled" }));
    await waitFor(() => expect(update).toHaveBeenLastCalledWith({ auto_parry: { enabled: true } }));
    expect(screen.getByRole("button", { name: "Set Parry accuracy multiplier custom value" })).toHaveTextContent(
      "0.980"
    );
    fireEvent.change(screen.getByRole("slider", { name: "Parry accuracy multiplier" }), { target: { value: "1.25" } });
    expect(queue_slider).toHaveBeenLastCalledWith({ auto_parry: { accuracy: 1.25 } });
    expect(screen.getByRole("slider", { name: "Legacy humanizer randomness" })).toHaveValue("10");
    expect(screen.getByText("Legacy Randomness")).toBeInTheDocument();
    expect(screen.queryByText("Timing Range")).toBeNull();
    expect(screen.queryByText("Strength")).toBeNull();
    expect(screen.queryByText("Distance Range")).toBeNull();
    expect(screen.queryByText(/studs/)).toBeNull();
    expect(screen.queryByText("Choose the physical input sent when the parry window is confirmed")).toBeNull();
    expect(screen.getByText("Parry Accuracy Multiplier")).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Preparry enabled" })).not.toBeChecked();
    fireEvent.click(screen.getByRole("switch", { name: "Preparry enabled" }));
    await waitFor(() => expect(update).toHaveBeenLastCalledWith({ auto_parry: { preparry_enabled: true } }));
    expect(screen.getByRole("switch", { name: "Kill Pre Parry enabled" })).not.toBeChecked();
    expect(screen.queryByRole("slider", { name: "Kill Pre Parry minimum speed" })).toBeNull();
    fireEvent.click(screen.getByRole("switch", { name: "Kill Pre Parry enabled" }));
    await waitFor(() => expect(update).toHaveBeenLastCalledWith({ auto_parry: { kill_pre_parry: true } }));
    const current  = store.get_snapshot();
    const settings = structuredClone(current.state!.settings) as Record<string, Record<string, unknown>>;

    settings.auto_parry!.kill_pre_parry = true;
    act(() => publish({ ...current, state: { ...current.state!, settings } as never }));
    expect(screen.getByRole("slider", { name: "Kill Pre Parry minimum speed" })).toHaveValue("150");
    fireEvent.change(screen.getByRole("slider", { name: "Kill Pre Parry minimum speed" }), {
      target: { value: "325" }
    });
    expect(queue_slider).toHaveBeenLastCalledWith({ auto_parry: { kill_pre_parry_minimum_speed: 325 } });
    expect(screen.getByRole("button", { name: "Game Parry Key keybind settings" })).toHaveAttribute(
      "aria-expanded",
      "false"
    );
    expect(screen.queryByRole("button", { name: "Game parry key: F" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Game Parry Key keybind settings" }));
    expect(screen.getByRole("button", { name: "Game parry key: F" })).toBeInTheDocument();
    expect(screen.queryByText("Curve Multiplier")).toBeNull();
    expect(screen.queryByText("Curve Randomization")).toBeNull();
    expect(screen.queryByText("Protection")).toBeNull();
    expect(screen.queryByLabelText("Singularity Check binding controls")).toBeNull();
    expect(screen.queryByLabelText("Cooldown Protection binding controls")).toBeNull();

    view.rerender(<__BladeBallCombat page="blade_auto_curve" store={store} />);
    expect(screen.getByRole("button", { name: "Curve mode" }).textContent).toContain("Random");
    expect(screen.getByRole("slider", { name: "Backwards Y" })).toHaveValue("42");
    expect(screen.getByText("Curve Multiplier")).toBeInTheDocument();
    expect(screen.getByText("Curve Randomization")).toBeInTheDocument();
    expect(screen.getByLabelText("Randomized Curve Multiplier binding controls")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("switch", { name: "Auto Curve enabled" }));
    await waitFor(() => expect(update).toHaveBeenLastCalledWith({ auto_parry: { auto_curve_enabled: true } }));
    fireEvent.click(screen.getByRole("switch", { name: "Auto Curve hotkey mode" }));
    expect(update).toHaveBeenLastCalledWith({ auto_parry: { hotkey_mode: true } });

  });

  it("wires ability detections through their native settings", async () => {

    const { publish, store, update } = make_store();

    render(<__BladeBallCombat page="blade_ability_detection" store={store} />);
    for (const label of ["Bounty Detection", "Martyrdom Detection"]) {
      expect(screen.queryByRole("switch", { name: label + " unavailable" })).toBeNull();
      expect(screen.getByLabelText(label + " binding controls")).toBeInTheDocument();
    }
    expect(screen.queryByRole("button", { name: "Ability protection mode" })).toBeNull();
    expect(screen.getByLabelText("Singularity Check binding controls")).toBeInTheDocument();
    expect(screen.getByLabelText("Cooldown Protection binding controls")).toBeInTheDocument();
    expect(screen.getByLabelText("Aerodynamic Slash Detection binding controls")).toBeInTheDocument();
    expect(screen.getByLabelText("Freeze Detection binding controls")).toBeInTheDocument();
    expect(screen.getByLabelText("Telekinesis Detection binding controls")).toBeInTheDocument();
    expect(screen.getByLabelText("Anti Phantom binding controls")).toBeInTheDocument();
    expect(
      screen.queryByText("Suppress normal parry decisions while the verified singularity gate is active")
    ).toBeNull();
    expect(screen.queryByText("Choose the bounded response used for the recovered Phantom marker")).toBeNull();
    expect(screen.getByRole("button", { name: "Anti Phantom protection" })).toBeDisabled();

    fireEvent.click(screen.getByRole("switch", { name: "Aerodynamic Slash Detection enabled" }));
    await waitFor(() =>
      expect(update).toHaveBeenLastCalledWith({ auto_parry: { aerodynamic_slash_detection: { enabled: true } } })
    );
    fireEvent.click(screen.getByRole("switch", { name: "Freeze Detection enabled" }));
    await waitFor(() =>
      expect(update).toHaveBeenLastCalledWith({ auto_parry: { freeze_detection: { enabled: true } } })
    );
    fireEvent.click(screen.getByRole("switch", { name: "Telekinesis Detection enabled" }));
    await waitFor(() =>
      expect(update).toHaveBeenLastCalledWith({ auto_parry: { telekinesis_detection: { enabled: true } } })
    );
    fireEvent.click(screen.getByRole("switch", { name: "Bounty Detection enabled" }));
    await waitFor(() =>
      expect(update).toHaveBeenLastCalledWith({ auto_parry: { bounty_detection: { enabled: true } } })
    );
    fireEvent.click(screen.getByRole("switch", { name: "Martyrdom Detection enabled" }));
    await waitFor(() =>
      expect(update).toHaveBeenLastCalledWith({ auto_parry: { martyrdom_detection: { enabled: true } } })
    );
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

    const { publish, queue_slider, store, update } = make_store();
    const view                                     = render(<__BladeBallSpam manual={false} store={store} />);

    expect(screen.getByRole("slider", { name: "Spam threshold" })).toHaveValue("1.8");
    expect(
      screen.queryByText("Maximum requested actions per second, bounded by the native input dispatcher")
    ).toBeNull();
    expect(screen.queryByText("Minimum shared target counter required before spam can arm")).toBeNull();
    expect(screen.queryByText("Divide ball speed before applying the minimum-distance cap")).toBeNull();
    expect(screen.queryByText("Cap the speed-derived base distance before latency is added")).toBeNull();
    expect(screen.queryByText("Scale the negative-dot distance adjustment from current ball speed")).toBeNull();
    expect(screen.queryByText("Keep local-target clash tracking until both distances pass this value")).toBeNull();
    expect(screen.getByRole("switch", { name: "Slashes of Fury enabled" })).toBeChecked();
    expect(screen.getByRole("slider", { name: "Slashes of Fury KPS" })).toHaveValue("500");
    fireEvent.change(screen.getByRole("slider", { name: "Slashes of Fury KPS" }), { target: { value: "450" } });
    expect(queue_slider).toHaveBeenLastCalledWith({ auto_spam: { slashes_fury_kps: 450 } });
    fireEvent.click(screen.getByRole("switch", { name: "Slashes of Fury enabled" }));
    expect(update).toHaveBeenLastCalledWith({ auto_spam: { slashes_fury: false } });
    fireEvent.change(screen.getByRole("slider", { name: "Maximum spam distance" }), { target: { value: "44" } });
    expect(queue_slider).toHaveBeenLastCalledWith({ auto_spam: { max_spam_distance: 44 } });
    fireEvent.click(screen.getByRole("switch", { name: "Auto Spam enabled" }));
    expect(update).toHaveBeenLastCalledWith({ auto_spam: { enabled: true } });

    view.rerender(<__BladeBallSpam manual store={store} />);
    fireEvent.change(screen.getByRole("slider", { name: "Manual Spam KPS" }), { target: { value: "300" } });
    expect(queue_slider).toHaveBeenLastCalledWith({ manual_spam: { kps: 300 } });

    view.rerender(<__BladeBallCombat page="blade_triggerbot" store={store} />);
    expect(screen.queryByText("React once for each accepted selected-ball target edge")).toBeNull();
    expect(screen.getByRole("slider", { name: "Triggerbot reaction time" })).toHaveValue("18");
    expect(screen.getByRole("slider", { name: "Triggerbot reaction range minimum" })).toHaveValue("0");
    expect(screen.getByRole("slider", { name: "Triggerbot reaction range maximum" })).toHaveValue("100");
    expect(screen.getByText("Reaction Range")).toBeInTheDocument();
    expect(screen.queryByText("Minimum Reaction")).toBeNull();
    expect(screen.queryByText("Maximum Reaction")).toBeNull();
    expect(screen.queryByText("Fixed delay in whole milliseconds")).toBeNull();
    expect(screen.queryByText("Require the ball to pass the configured speed before a trigger is accepted")).toBeNull();
    expect(
      screen.queryByText("Always enforced by the runtime latch: one action per selected ball and target edge")
    ).toBeNull();
    expect(screen.queryByText("Suppress this trigger while the verified Singularity state is active")).toBeNull();
    expect(screen.queryByText("Minimum Speed")).toBeNull();
    expect(screen.queryByRole("slider", { name: "Triggerbot minimum speed" })).toBeNull();
    expect(screen.getByText("Detection")).toBeInTheDocument();
    expect(screen.getByLabelText("Singularity Detection binding controls")).toBeInTheDocument();
    expect(screen.queryByText("Dribble Detection")).toBeNull();
    expect(screen.getByRole("switch", { name: "No Double Click is always enforced" })).toBeChecked();
    expect(screen.getByRole("switch", { name: "No Double Click is always enforced" })).toBeDisabled();
    fireEvent.click(screen.getByRole("switch", { name: "Triggerbot enabled" }));
    expect(update).toHaveBeenLastCalledWith({ triggerbot: { enabled: true } });

    const current  = store.get_snapshot();
    const settings = structuredClone(current.state!.settings) as Record<string, Record<string, unknown>>;

    settings.triggerbot!.no_click_on_spawn = true;
    act(() => publish({ ...current, state: { ...current.state!, settings } as never }));
    expect(screen.getByText("Minimum Speed")).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "Triggerbot minimum speed" })).toBeInTheDocument();

    view.rerender(<__BladeBallCombat page="blade_ability_triggerbot" store={store} />);
    expect(screen.queryByText("Send one bounded Q pulse for each accepted selected-ball target edge")).toBeNull();
    expect(screen.queryByText("Minimum Speed")).toBeNull();
    expect(screen.getByRole("slider", { name: "Ability Triggerbot reaction time" })).toHaveValue("30");
    fireEvent.click(screen.getByRole("switch", { name: "Singularity Detection enabled" }));
    expect(update).toHaveBeenLastCalledWith({ ability_triggerbot: { singularity_detection: { enabled: true } } });

    view.rerender(<BladeBallVisuals store={store} />);
    expect(screen.queryByText("Master gate for every Blade Ball player overlay layer")).toBeNull();
    expect(screen.getByText("Draw each tracked player's equipped ability and recovered icon")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("switch", { name: "Ability ESP enabled" }));
    expect(update).toHaveBeenLastCalledWith({ esp: { ability_esp: true, enabled: true } });
    fireEvent.click(screen.getByRole("switch", { name: "Blade Ball player names enabled" }));
    expect(update).toHaveBeenLastCalledWith({ esp: { enabled: true, names: true } });

    view.rerender(<__BladeBallBallStats store={store} />);
    expect(screen.queryByText("Show the latest measured real-ball speed")).toBeNull();
    expect(
      screen.queryByText("Outline the opponent selected by your cursor. This does not confirm a successful parry.")
    ).toBeNull();
    fireEvent.click(screen.getByRole("switch", { name: "Ball Targeting enabled" }));
    expect(update).toHaveBeenLastCalledWith({ ball_stats: { targeting: true } });
    expect(screen.getByRole("switch", { name: "Parry Visualizer enabled" })).not.toBeChecked();
    fireEvent.click(screen.getByRole("switch", { name: "Parry Visualizer enabled" }));
    expect(update).toHaveBeenLastCalledWith({ ball_stats: { parry_visualizer: true } });
    expect(screen.getByRole("switch", { name: "Debug Target enabled" })).not.toBeChecked();
    fireEvent.click(screen.getByRole("switch", { name: "Debug Target enabled" }));
    expect(update).toHaveBeenLastCalledWith({ ball_stats: { debug_target: true } });

  });

  it("keeps controls disabled without native settings and surfaces store errors", () => {

    const view = render(<__BladeBallSpam manual={false} />);

    expect(screen.getByRole("switch", { name: "Auto Spam enabled" })).toBeDisabled();
    const { store } = make_store("settings write rejected");

    view.rerender(<__BladeBallSpam manual={false} store={store} />);
    expect(screen.getByText("settings write rejected")).toBeInTheDocument();

  });

});
