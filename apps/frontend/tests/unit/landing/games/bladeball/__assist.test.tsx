import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { __assist_defaults } from "../../../../../src/lib/__bladeball";
import { create_settings_port, create_settings_store } from "../../../../../src/lib/settings/__store";
import { __blade_ball_assist as __BladeBallAssist } from "../../../../../src/landing/games/bladeball/combat/__assist";
import { __blade_ball_combat as __BladeBallCombat } from "../../../../../src/landing/games/bladeball/combat/__combat";
import { __blade_ball_spam as __BladeBallSpam } from "../../../../../src/landing/games/bladeball/combat/__spam";

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => "template",
  invoke_backend: vi.fn()
}));

async function owner() {

  const port  = create_settings_port();
  const store = create_settings_store(port);
  await store.start();

  return { port, store };

}

describe("Blade Ball Assist", () => {

  afterEach(cleanup);

  it("shows Assist disabled when a legacy settings snapshot has no Assist field", async () => {

    const port = create_settings_port();
    const old  = await port.get_state();
    Reflect.deleteProperty(old.settings, "assist");
    const store = create_settings_store({ ...port, get_state: async () => old });
    await store.start();
    render(<__BladeBallAssist store={store} />);
    expect(screen.getByRole("switch", { name: "Assist enabled" })).not.toBeChecked();
    expect(screen.getByRole("button", { name: "Assist Timing Cue" })).toHaveTextContent("Visual + Sound");
    store.stop();

  });

  it("loads the manual defaults and persists each cue dropdown choice", async () => {

    const { port, store } = await owner();
    render(<__BladeBallAssist store={store} />);
    expect(screen.getByRole("switch", { name: "Assist enabled" })).not.toBeChecked();
    expect(screen.getByRole("switch", { name: "Assist Cooldown Protection enabled" })).toBeChecked();
    expect(screen.getByRole("slider", { name: "Assist Cue Advance" })).toHaveValue("100");
    expect(screen.getByRole("slider", { name: "Assist Rescue Lead" })).toHaveValue("180");
    expect(screen.getByRole("slider", { name: "Assist Sound Volume" })).toHaveValue("30");
    for (const [label, mode] of [
      ["Off", "off"],
      ["Visual", "visual"],
      ["Sound", "sound"],
      ["Visual + Sound", "both"]
    ] as const) {
      fireEvent.click(screen.getByRole("button", { name: "Assist Timing Cue" }));
      fireEvent.click(screen.getByRole("option", { name: label }));
      await waitFor(() => expect(store.get_snapshot().state?.settings.assist.cue_mode).toBe(mode));
      expect((await port.get_state()).settings.assist.cue_mode).toBe(mode);
    }
    store.stop();

  });

  it("saves activation mode, physical keybind, and slider tuning", async () => {

    const { port, store } = await owner();
    render(<__BladeBallAssist store={store} />);
    fireEvent.click(screen.getByRole("button", { name: "Assist keybind settings" }));
    fireEvent.click(screen.getByRole("button", { name: "Assist activation mode" }));
    fireEvent.click(screen.getByRole("option", { name: "Hold" }));
    await waitFor(() => expect(store.get_snapshot().state?.settings.assist.binding.mode).toBe("hold"));
    fireEvent.click(screen.getByRole("button", { name: /Assist keybind:/ }));
    fireEvent.keyDown(window, { key: "h", code: "KeyH", keyCode: 72 });
    await waitFor(() => expect(store.get_snapshot().state?.settings.assist.binding.keybind).toBe(72));
    fireEvent.change(screen.getByRole("slider", { name: "Assist Rescue Lead" }), { target: { value: "225" } });
    await act(() => store.flush_slider());
    expect((await port.get_state()).settings.assist.rescue_lead_ms).toBe(225);
    store.stop();

  });

  it("persists ability detectors and each Singularity response without enabling always-on parry", async () => {

    const { port, store } = await owner();
    await store.update({ assist: { cue_mode: "off" } });
    render(<__BladeBallAssist store={store} />);
    expect(screen.getByRole("switch", { name: "Assist Singularity Detection enabled" })).not.toBeChecked();
    expect(screen.getByRole("button", { name: "Assist Singularity Response" })).toBeDisabled();
    expect(screen.getByRole("slider", { name: "Assist Sound Volume" })).toBeDisabled();
    fireEvent.click(screen.getByRole("switch", { name: "Assist Singularity Detection enabled" }));
    await waitFor(() => expect(store.get_snapshot().state?.settings.assist.singularity_detection).toBe(true));
    expect(screen.getByRole("slider", { name: "Assist Sound Volume" })).not.toBeDisabled();
    for (const [label, response] of [
      ["White Flash (0.3s)", "white_flash"],
      ["Auto Parry", "auto_parry"],
      ["Sound", "sound"]
    ] as const) {
      fireEvent.click(screen.getByRole("button", { name: "Assist Singularity Response" }));
      fireEvent.click(screen.getByRole("option", { name: label }));
      await waitFor(() => expect(store.get_snapshot().state?.settings.assist.singularity_response).toBe(response));
      expect((await port.get_state()).settings.assist.singularity_response).toBe(response);
      expect((await port.get_state()).settings.auto_parry).toMatchObject({ enabled: false });
    }
    fireEvent.click(screen.getByRole("switch", { name: "Assist Dribble Detection enabled" }));
    await waitFor(() => expect(store.get_snapshot().state?.settings.assist.dribble_detection).toBe(true));
    expect((await port.get_state()).settings.assist.dribble_detection).toBe(true);
    store.stop();

  });

  it("turns off automatic input, blocks reactivation, and retains tuning after Assist is off", async () => {

    const { port, store } = await owner();
    await store.update({ auto_parry: { enabled: true, accuracy: 1.25 }, auto_spam: { enabled: true, rps: 250 } });
    const view = render(<__BladeBallAssist store={store} />);
    fireEvent.click(screen.getByRole("switch", { name: "Assist enabled" }));
    await waitFor(() => expect(store.get_snapshot().state?.settings.assist.binding.enabled).toBe(true));
    expect((await port.get_state()).settings.auto_parry).toMatchObject({ enabled: false, accuracy: 1.25 });
    await expect(port.update_settings({ triggerbot: { enabled: true } })).rejects.toThrow("Turn off Assist");
    view.rerender(<__BladeBallCombat page="blade_auto_parry" store={store} />);
    expect(screen.getByRole("switch", { name: "Auto Parry enabled" })).toBeDisabled();
    view.rerender(<__BladeBallSpam manual={false} store={store} />);
    expect(screen.getByRole("switch", { name: "Auto Spam enabled" })).toBeDisabled();
    view.rerender(<__BladeBallSpam manual store={store} />);
    expect(screen.getByRole("switch", { name: "Manual Spam enabled" })).toBeDisabled();
    view.rerender(<__BladeBallCombat page="blade_triggerbot" store={store} />);
    expect(screen.getByRole("switch", { name: "Triggerbot enabled" })).toBeDisabled();
    view.rerender(<__BladeBallAssist store={store} />);
    fireEvent.click(screen.getByRole("switch", { name: "Assist enabled" }));
    await waitFor(() => expect(store.get_snapshot().state?.settings.assist.binding.enabled).toBe(false));
    expect((await port.get_state()).settings.auto_spam).toMatchObject({ enabled: false, rps: 250 });
    expect((await port.get_state()).settings.assist).toEqual(__assist_defaults);
    store.stop();

  });

});
