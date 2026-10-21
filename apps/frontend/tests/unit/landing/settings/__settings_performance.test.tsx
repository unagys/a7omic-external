import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { __performance_overview as PerformanceOverview } from "../../../../src/landing/settings/__settings_performance";

const { invoke_backend, listen } = vi.hoisted(() => ({
  invoke_backend: vi.fn(),
  listen: vi.fn()
}));

vi.mock("../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => "native",
  invoke_backend
}));

vi.mock("@tauri-apps/api/event", () => ({ listen }));

function snapshot(ping_ms: number | null, updated_at_ms: number) {

  return {
    coalesced_events: 0,
    dropped_frames: 0,
    output_intent_age_ms: null,
    ping_ms,
    present_fps: 0,
    refresh_hz: 480,
    roblox_fps: null,
    updated_at_ms,
    viewport_age_ms: null,
    world_age_ms: null
  };

}

describe("performance overview", () => {

  afterEach(() => {

    cleanup();
    vi.restoreAllMocks();
    vi.clearAllMocks();

  });

  it("keeps a newer event and still accepts a later runtime reset", async () => {

    let resolve_first: (value: ReturnType<typeof snapshot>) => void    = () => undefined;
    let publish: ((value: ReturnType<typeof snapshot>) => void) | null = null;

    invoke_backend.mockImplementationOnce(
      () =>
        new Promise<ReturnType<typeof snapshot>>((resolve) => {

          resolve_first = resolve;

        })
    );
    listen.mockImplementation(
      async (_name: string, callback: (event: { payload: ReturnType<typeof snapshot> }) => void) => {

        publish = (value) => callback({ payload: value });
        return () => undefined;

      }
    );
    render(<PerformanceOverview />);
    await waitFor(() => expect(publish).not.toBeNull());

    act(() => publish?.(snapshot(25, 200)));
    expect(screen.getByText("25.0 ms")).toBeTruthy();

    await act(async () => resolve_first(snapshot(80, 100)));
    expect(screen.queryByText("80.0 ms")).toBeNull();
    expect(screen.getByText("25.0 ms")).toBeTruthy();

    act(() => publish?.(snapshot(null, 0)));
    await waitFor(() => expect(screen.queryByText("25.0 ms")).toBeNull());
    expect(screen.getByText("Ping").parentElement?.parentElement?.textContent).toContain("Unavailable");

  });

});
