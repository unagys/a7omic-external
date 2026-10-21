import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { app_state } from "../../../../src/lib/settings/__store";
import { __fflags_status as FflagsStatus } from "../../../../src/components/feedback/__fflags_status";

type status_event = {
  custom_applied: boolean;
  custom_error: string | null;
  last_error: string | null;
  live_supported: boolean;
  rollback_status: string;
  status: string;
  target_version: string;
};

const __bridge = vi.hoisted(() => ({ mode: "native" as "native" | "app" | "template" }));
const __events = vi.hoisted(() => ({
  callbacks: [] as Array<(event: { payload: status_event }) => void>,
  unlisten: vi.fn(),
  listen: vi.fn()
}));

vi.mock("../../../../src/lib/bridge/__bridge", () => ({ get_runtime_mode: () => __bridge.mode }));
vi.mock("@tauri-apps/api/event", () => ({ listen: __events.listen }));

function connected_state(overrides: Partial<app_state> = {}): app_state {

  return {
    connection: "attached",
    profile_status: "active",
    selected_game: "universal",
    state_epoch: "test-session",
    target_generation: "target-1",
    target_pid: 41,
    target_version: "version-a",
    ...overrides
  } as app_state;

}

function publish(overrides: Partial<status_event> = {}) {

  const payload: status_event = {

    custom_applied: false,
    custom_error: null,
    last_error: null,
    live_supported: true,
    rollback_status: "idle",
    status: "ready",
    target_version: "version-a",
    ...overrides

  };
  act(() => __events.callbacks.at(-1)?.({ payload }));

}

describe("FFlags native status", () => {

  beforeEach(() => {

    __bridge.mode = "native";
    __events.callbacks = [];
    __events.unlisten.mockReset();
    __events.listen.mockReset();
    __events.listen.mockImplementation(async (_name: string, callback: (event: { payload: status_event }) => void) => {

      __events.callbacks.push(callback);
      return __events.unlisten;

    });

  });

  afterEach(() => {

    cleanup();
    vi.clearAllMocks();

  });

  it("waits for a matching native receipt and reports errors and unsupported versions truthfully", async () => {

    render(<FflagsStatus state={connected_state()} />);

    expect(screen.getByRole("status").textContent).toContain("Waiting for native apply status");
    await waitFor(() => expect(__events.callbacks).toHaveLength(1));
    expect(__events.listen).toHaveBeenCalledWith("app://fastflags-state", expect.any(Function));

    publish({ custom_applied: true, status: "applied", target_version: "version-b" });
    expect(screen.getByRole("status").textContent).toContain("Waiting for native apply status");

    publish({ custom_error: "Unsupported flag on this client", live_supported: false, status: "error" });
    expect(screen.getByRole("status").textContent).toBe("Unsupported flag on this client");

    publish({ last_error: "Rollback failed", status: "error" });
    expect(screen.getByRole("status").textContent).toBe("Rollback failed");

    publish({ live_supported: false, status: "unsupported_version" });
    expect(screen.getByRole("status").textContent).toBe("Live application is unsupported for this client version.");
    expect(screen.getByRole("status").textContent).not.toContain("applied");

  });

  it("clears the previous receipt on detach and profile changes", async () => {

    const state = connected_state();
    const view  = render(<FflagsStatus state={state} />);
    await waitFor(() => expect(__events.callbacks).toHaveLength(1));
    publish({ custom_applied: true, status: "applied" });
    expect(screen.getByRole("status").textContent).toContain("Custom flags: applied");

    view.rerender(<FflagsStatus state={connected_state({ connection: "stopped", profile_status: "idle" })} />);
    expect(screen.getByRole("status").textContent).toContain("Saved flags apply when");
    await waitFor(() => expect(__events.unlisten).toHaveBeenCalledTimes(1));

    view.rerender(<FflagsStatus state={connected_state({ selected_game: "blade_ball" })} />);
    expect(screen.getByRole("status").textContent).toContain("Waiting for native apply status");
    await waitFor(() => expect(__events.callbacks).toHaveLength(2));
    publish({ custom_applied: false, status: "ready" });
    expect(screen.getByRole("status").textContent).toContain("Custom flags: not applied");

    view.rerender(<FflagsStatus state={connected_state()} />);
    expect(screen.getByRole("status").textContent).toContain("Waiting for native apply status");

  });

  it("unlistens on unmount and after a late listener registration", async () => {

    const view = render(<FflagsStatus state={connected_state()} />);
    await waitFor(() => expect(__events.callbacks).toHaveLength(1));
    view.unmount();
    expect(__events.unlisten).toHaveBeenCalledTimes(1);

    let resolve_late: ((stop: () => void) => void) | undefined;
    __events.listen.mockImplementationOnce((_name: string, callback: (event: { payload: status_event }) => void) => {

      __events.callbacks.push(callback);
      return new Promise<() => void>((resolve) => {

        resolve_late = resolve;

      });

    });
    const late = render(<FflagsStatus state={connected_state()} />);
    await waitFor(() => expect(__events.callbacks).toHaveLength(2));
    late.unmount();
    await act(async () => {

      resolve_late?.(__events.unlisten);

    });
    expect(__events.unlisten).toHaveBeenCalledTimes(2);

  });

  it("never claims live application in template or browser mode", () => {

    __bridge.mode = "template";
    const view = render(<FflagsStatus state={connected_state()} />);
    expect(screen.getByRole("status").textContent).toBe("Preview only. No FFlags are applied.");
    expect(__events.listen).not.toHaveBeenCalled();

    __bridge.mode = "app";
    view.rerender(<FflagsStatus state={connected_state({ state_epoch: "browser-session" })} />);
    expect(screen.getByRole("status").textContent).toBe(
      "Saved configuration shown. Live apply status is available in the desktop app."
    );
    expect(__events.listen).not.toHaveBeenCalled();

  });

});
