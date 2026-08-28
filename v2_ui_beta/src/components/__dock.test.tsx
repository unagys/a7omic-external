import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __Dock } from "./__dock";

const __bridge = vi.hoisted(() => ({

  invoke_backend: vi.fn(),

}));

const __window = vi.hoisted(() => ({

  is_visible: vi.fn(),

}));

vi.mock("@tauri-apps/api/window", () => ({

  getCurrentWindow: () => ({ isVisible: __window.is_visible }),

}));

vi.mock("../lib/__bridge", () => ({

  has_backend: () => true,
  invoke_backend: __bridge.invoke_backend,

}));

vi.mock("../lib/__window", () => ({

  use_auto_size: () => undefined,
  use_frame_fit: (width: number, height: number) => ({ height, scale: 1, width }),

}));

describe("v2 dock boot", () => {

  afterEach(() => {

    cleanup();
    vi.clearAllTimers();
    vi.useRealTimers();

  });

  beforeEach(() => {

    vi.useFakeTimers();
    Object.defineProperty(window, "__TAURI_INTERNALS__", {

      configurable: true,
      value: {},

    });
    delete (window as Window & { __A7MC_V2_DOCKED__?: boolean }).__A7MC_V2_DOCKED__;
    delete (window as Window & { __A7MC_V2_SHOW__?: boolean }).__A7MC_V2_SHOW__;
    __bridge.invoke_backend.mockReset();
    __window.is_visible.mockReset();
    __window.is_visible.mockResolvedValue(true);
    __bridge.invoke_backend.mockResolvedValue({

      roblox_running: true,
      roblox_version: "version-test",

    });

  });

  it("starts the runtime without replaying fake updater stages", async () => {

    render(

      <__Dock
        active_id="home"
        on_navigate={() => undefined}
        on_ready={() => undefined}
        on_waiting_change={() => undefined}
      />,

    );

    expect(screen.getByText("Starting Fatomic...")).toBeTruthy();
    expect(screen.queryByText("Checking for Updates...")).toBeNull();
    expect(screen.queryByText("Updating...")).toBeNull();

    await act(async () => {

      await vi.advanceTimersByTimeAsync(1_200);

    });

    expect(__window.is_visible).toHaveBeenCalledTimes(1);
    expect(__bridge.invoke_backend).toHaveBeenCalledWith("get_v2_boot_state");
    expect(screen.queryByText("Checking for Updates...")).toBeNull();
    expect(screen.queryByText("Updating...")).toBeNull();

  });

});
