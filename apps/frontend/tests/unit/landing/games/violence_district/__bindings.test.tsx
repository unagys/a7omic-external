import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
  create_settings_port,
  create_settings_store,
  type settings_store
} from "../../../../../src/lib/settings/__store";
import { __violence_district as __ViolenceDistrict } from "../../../../../src/landing/games/violence_district/__profile";

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => "template",
  invoke_backend: vi.fn()
}));

const __actions = [

  ["vd_world", "repair", "Generator Repair"],
  ["vd_world", "heal", "Heal Teammate"],
  ["vd_world", "self_heal", "Self Heal / Recover"],
  ["vd_world", "rescue", "Unhook Teammate"],
  ["vd_world", "self_rescue", "Self Unhook"],
  ["vd_world", "pallet", "Drop Pallet"],
  ["vd_world", "vault", "Vault / Slide"],
  ["vd_world", "gate", "Open Exit Gate"],
  ["vd_combat", "lunge", "Lunge"],
  ["vd_combat", "carry", "Carry Survivor"],
  ["vd_combat", "hook", "Hook Survivor"],
  ["vd_combat", "kick", "Kick Generator"],
  ["vd_combat", "break_pallet", "Break Pallet"],
  ["vd_player", "wiggle", "Wiggle"]

] as const;
const __stores: settings_store[] = [];

describe("Violence District action binding persistence", () => {

  afterEach(() => {

    cleanup();
    for (const store of __stores.splice(0)) store.stop();
    vi.restoreAllMocks();

  });

  it.each(__actions)("persists %s %s independently across settings reload", async (page, action, label) => {

    const port      = create_settings_port();
    const unchanged = structuredClone((await port.get_state()).settings);
    const update    = vi.spyOn(port, "update_settings");
    const store     = create_settings_store(port);
    __stores.push(store);
    await store.start();
    const view = render(<__ViolenceDistrict page={page} store={store} />);

    fireEvent.click(screen.getByRole("button", { name: (name) => name.startsWith(`Violence District ${label} Key:`) }));
    await act(async () => fireEvent.keyDown(window, { key: "e", keyCode: 69 }));
    fireEvent.click(screen.getByRole("button", { name: `Violence District ${label} input mode` }));
    await act(async () => fireEvent.click(screen.getByRole("option", { name: "Timed Hold" })));
    await act(async () =>
      fireEvent.change(screen.getByRole("slider", { name: `Violence District ${label} hold duration` }), {
        target: { value: "750" }
      })
    );

    expect(update.mock.calls).toEqual([
      [{ violence_district: { bindings: { [action]: { key: 69 } } } }],
      [{ violence_district: { bindings: { [action]: { mode: "timed" } } } }],
      [{ violence_district: { bindings: { [action]: { hold_ms: 750 } } } }]
    ]);
    const expected = structuredClone(unchanged);
    expected.violence_district.bindings[action] = { key: 69, mode: "timed", hold_ms: 750 };
    expect((await port.get_state()).settings).toEqual(expected);

    view.unmount();
    store.stop();
    const reloaded = create_settings_store(port);
    __stores.push(reloaded);
    await reloaded.start();
    render(<__ViolenceDistrict page={page} store={reloaded} />);
    expect(screen.getByRole("button", { name: `Violence District ${label} Key: E` })).toBeEnabled();
    expect(screen.getByRole("button", { name: `Violence District ${label} input mode` })).toHaveTextContent(
      "Timed Hold"
    );
    expect(screen.getByRole("slider", { name: `Violence District ${label} hold duration` })).toHaveValue("750");
    expect(update).toHaveBeenCalledTimes(3);

    fireEvent.click(screen.getByRole("button", { name: `Violence District ${label} input mode` }));
    await act(async () => fireEvent.click(screen.getByRole("option", { name: "Automatic" })));
    expect(update).toHaveBeenLastCalledWith({
      violence_district: { bindings: { [action]: { key: 0, mode: "prompt" } } }
    });
    expected.violence_district.bindings[action] = { key: 0, mode: "prompt", hold_ms: 750 };
    expect((await port.get_state()).settings).toEqual(expected);
    expect(screen.getByRole("button", { name: `Violence District ${label} input mode` })).toHaveTextContent(
      "Automatic"
    );
    expect(screen.queryByRole("slider", { name: `Violence District ${label} hold duration` })).toBeNull();

  });

  it.each([
    ["Press", "press"],
    ["Hold", "hold"]
  ] as const)("persists a mouse self-heal binding with %s", async (label, mode) => {

    const port      = create_settings_port();
    const unchanged = structuredClone((await port.get_state()).settings);
    const store     = create_settings_store(port);
    __stores.push(store);
    await store.start();
    render(<__ViolenceDistrict page="vd_world" store={store} />);
    fireEvent.click(
      screen.getByRole("button", { name: (name) => name.startsWith("Violence District Self Heal / Recover Key:") })
    );
    await act(async () => fireEvent.mouseDown(window, { button: 2 }));
    fireEvent.click(screen.getByRole("button", { name: "Violence District Self Heal / Recover input mode" }));
    await act(async () => fireEvent.click(screen.getByRole("option", { name: label })));
    const expected = structuredClone(unchanged);
    expected.violence_district.bindings.self_heal = { key: 2, mode, hold_ms: 500 };
    expect((await port.get_state()).settings).toEqual(expected);
    expect(screen.queryByRole("slider", { name: "Violence District Self Heal / Recover hold duration" })).toBeNull();

  });

});
