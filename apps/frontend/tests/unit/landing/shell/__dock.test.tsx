import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __dock as __Dock } from "../../../../src/landing/shell/__dock";

const __bridge = vi.hoisted(() => ({
  invoke_backend: vi.fn()
}));

vi.mock("../../../../src/lib/bridge/__bridge", () => ({
  has_backend: () => true,
  invoke_backend: __bridge.invoke_backend
}));

vi.mock("motion/react", async () => {

  const __actual = await vi.importActual<typeof import("motion/react")>("motion/react");

  return {
    ...__actual,
    AnimatePresence: ({ children }: { children: ReactNode }) => <>{children}</>
  };

});

vi.mock("../../../../src/lib/__window", () => ({
  use_auto_size: () => undefined,
  use_frame_fit: (width: number, height: number) => ({ height, scale: 1, width })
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
      value: {}
    });
    delete (window as Window & { __A7MC_V2_DOCKED__?: boolean }).__A7MC_V2_DOCKED__;
    delete (window as Window & { __A7MC_V2_SHOW__?: boolean }).__A7MC_V2_SHOW__;
    __bridge.invoke_backend.mockReset();
    __bridge.invoke_backend.mockResolvedValue({
      roblox_running: true,
      roblox_version: "version-test"
    });

  });

  it("starts the runtime without replaying fake updater stages", async () => {

    render(
      <__Dock
        active_id         = "home"
        on_navigate       = {() => undefined}
        on_ready          = {() => undefined}
        on_waiting_change = {() => undefined}
      />
    );

    expect(screen.getByText("Starting A7OMIC...")).toBeTruthy();
    expect(screen.queryByText("Checking for Updates...")).toBeNull();
    expect(screen.queryByText("Updating...")).toBeNull();

    await act(async () => {

      await vi.advanceTimersByTimeAsync(1_200);

    });

    expect(__bridge.invoke_backend).toHaveBeenCalledWith("get_v2_boot_state");
    expect(screen.queryByText("Checking for Updates...")).toBeNull();
    expect(screen.queryByText("Updating...")).toBeNull();

  });

  it("allows the waiting card to expand on pointer hover", async () => {

    __bridge.invoke_backend.mockResolvedValue({
      roblox_running: false,
      roblox_version: "Waiting for Roblox"
    });
    render(
      <__Dock
        active_id         = "home"
        on_navigate       = {() => undefined}
        on_ready          = {() => undefined}
        on_waiting_change = {() => undefined}
      />
    );

    await act(async () => {

      await Promise.resolve();

    });

    const __waiting     = screen.getByLabelText("Waiting for Roblox");
    const __description = screen.getByText("A7OMIC will attach once Roblox is open.");
    const __frame       = __waiting.closest("[data-v2-frame='waiting']");

    expect(__frame?.className).toContain("pointer-events-auto");
    expect(__description.className).toContain("truncate");

    fireEvent.pointerEnter(__waiting);

    expect(__description.className).toContain("whitespace-normal");

  });

  it("keeps waiting when a native ready event reports an incompatible build", async () => {

    __bridge.invoke_backend.mockResolvedValue({
      roblox_running: false,
      roblox_version: "version-mismatch"
    });
    render(
      <__Dock
        active_id         = "home"
        on_navigate       = {() => undefined}
        on_ready          = {() => undefined}
        on_waiting_change = {() => undefined}
      />
    );

    await act(async () => {

      await Promise.resolve();

    });
    expect(screen.getByLabelText("Waiting for Roblox")).toBeTruthy();

    await act(async () => {

      window.dispatchEvent(new Event("a7mc:v2-roblox-ready"));
      await Promise.resolve();

    });

    expect(__bridge.invoke_backend).toHaveBeenCalledTimes(2);
    expect(screen.getByLabelText("Waiting for Roblox")).toBeTruthy();

  });

  it("boots when the native show event fired before React mounted", async () => {

    window.dispatchEvent(new Event("a7mc:v2-show"));

    render(
      <__Dock
        active_id         = "home"
        on_navigate       = {() => undefined}
        on_ready          = {() => undefined}
        on_waiting_change = {() => undefined}
      />
    );

    await act(async () => {

      await Promise.resolve();

    });

    expect(__bridge.invoke_backend).toHaveBeenCalledWith("get_v2_boot_state");

  });

});
