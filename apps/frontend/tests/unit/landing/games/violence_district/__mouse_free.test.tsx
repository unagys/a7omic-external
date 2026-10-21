import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
  create_settings_port,
  create_settings_store,
  __violence_district_defaults,
  type settings_store
} from "../../../../../src/lib/settings/__store";
import type { universal_state } from "../../../../../src/lib/__universal";
import { __vd_mouse_free as __VdMouseFree } from "../../../../../src/landing/games/violence_district/__mouse_free";
import { __violence_district as __ViolenceDistrict } from "../../../../../src/landing/games/violence_district/__profile";

const __bridge = vi.hoisted(() => ({
  mode: "template",
  invoke: vi.fn(),
  receive: undefined as ((event: { payload: universal_state }) => void) | undefined
}));

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => __bridge.mode,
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

const __stores: settings_store[] = [];

afterEach(() => {

  cleanup();

  for (const store of __stores.splice(0)) store.stop();
  vi.restoreAllMocks();
  __bridge.mode = "template";
  __bridge.invoke.mockReset();
  __bridge.receive = undefined;

});

describe("VD Mouse Free binding", () => {

  it("persists its toggle, hold mode, and key independently", async () => {

    const port   = create_settings_port();
    const update = vi.spyOn(port, "update_settings");
    const store  = create_settings_store(port);
    __stores.push(store);
    await store.start();
    const view = render(<__ViolenceDistrict page="vd_player" store={store} />);

    fireEvent.click(screen.getByRole("button", { name: "VD Mouse Free activation" }));
    await act(async () => fireEvent.click(screen.getByRole("option", { name: "Hold" })));
    fireEvent.click(screen.getByRole("button", { name: "VD Mouse Free keybind: Unbound" }));
    await act(async () => fireEvent.keyDown(window, { key: "F8", keyCode: 119 }));
    fireEvent.click(screen.getByRole("switch", { name: "VD Mouse Free enabled" }));

    expect(update.mock.calls).toEqual([
      [{ violence_district: { mouse_free: { mode: "hold" } } }],
      [{ violence_district: { mouse_free: { keybind: 119 } } }],
      [{ violence_district: { mouse_free: { enabled: true } } }]
    ]);
    expect((await port.get_state()).settings.violence_district.mouse_free).toEqual({
      enabled: true,
      keybind: 119,
      mode: "hold",
      notify: false
    });

    view.unmount();
    store.stop();
    const reloaded = create_settings_store(port);
    __stores.push(reloaded);
    await reloaded.start();
    render(<__ViolenceDistrict page="vd_player" store={reloaded} />);
    expect(screen.getByRole("button", { name: "VD Mouse Free activation" })).toHaveTextContent("Hold");
    expect(screen.getByRole("button", { name: "VD Mouse Free keybind: F8" })).toBeEnabled();
    expect(screen.getByRole("switch", { name: "VD Mouse Free enabled" })).toBeChecked();
    const status = screen.getByText("Waiting for cursor state");
    expect(status).toHaveAttribute("role", "status");
    fireEvent.click(screen.getByRole("switch", { name: "VD Mouse Free enabled" }));
    expect(status).toHaveTextContent("Disabled");

  });

  it("reports observed release and retains cleanup failures after disabling", async () => {

    __bridge.mode = "native";
    __bridge.invoke.mockResolvedValue({
      mouse_free: { released: false, visible: false, camera_blocked: false, error: null }
    });
    const value = { ...__violence_district_defaults.mouse_free, enabled: true };
    const view  = render(<__VdMouseFree value={value} ready on_change={vi.fn()} />);
    expect(await screen.findByText("Cursor control paused")).toBeVisible();
    await act(async () => {

      __bridge.receive?.({
        payload: { mouse_free: { released: true, visible: true, camera_blocked: true, error: null } } as universal_state
      });

    });
    expect(screen.getByText("Cursor free")).toBeVisible();
    view.rerender(<__VdMouseFree value={{ ...value, enabled: false }} ready on_change={vi.fn()} />);
    expect(screen.getByText("Restoring cursor")).toBeVisible();
    await act(async () => {

      __bridge.receive?.({
        payload: {
          mouse_free: { released: true, visible: true, camera_blocked: true, error: "Cursor restore failed" }
        } as universal_state
      });

    });
    expect(screen.getByText("Cursor restore failed")).toBeVisible();
    await act(async () => {

      __bridge.receive?.({
        payload: {
          mouse_free: { released: false, visible: false, camera_blocked: false, error: null }
        } as universal_state
      });

    });
    expect(screen.getByText("Disabled")).toBeVisible();

  });

});
