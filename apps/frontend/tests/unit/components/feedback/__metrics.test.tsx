import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __live_metrics as LiveMetrics } from "../../../../src/components/feedback/__metrics";

const { __invoke_backend, __listen, __runtime } = vi.hoisted(() => ({
  __invoke_backend: vi.fn(),
  __listen: vi.fn(),
  __runtime: { mode: "native" as "app" | "native" }
}));

vi.mock("../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => __runtime.mode,
  has_backend: () => true,
  invoke_backend: __invoke_backend
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: __listen
}));

describe("live metrics", () => {

  beforeEach(() => {

    __runtime.mode = "native";
    __invoke_backend.mockResolvedValue({ ping_ms: 38.4, roblox_fps: 143.6 });
    __listen.mockResolvedValue(() => undefined);
    vi.stubGlobal(
      "requestAnimationFrame",
      vi.fn(() => 1)
    );
    vi.stubGlobal("cancelAnimationFrame", vi.fn());
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });

  });

  afterEach(() => {

    vi.useRealTimers();
    cleanup();
    Reflect.deleteProperty(window, "__TAURI_INTERNALS__");
    vi.unstubAllGlobals();
    vi.clearAllMocks();

  });

  it("shows local-player ping and Roblox FPS from native runtime telemetry", async () => {

    render(<LiveMetrics />);

    await waitFor(() => expect(screen.getByText("38 ms")).toBeTruthy());
    expect(screen.getByText("144")).toBeTruthy();
    expect(__invoke_backend).toHaveBeenCalledWith("get_runtime_performance");
    expect(requestAnimationFrame).not.toHaveBeenCalled();

  });

  it("keeps native telemetry current from runtime events", async () => {

    let __publish: ((event: { payload: { ping_ms: number | null; roblox_fps: number | null } }) => void) | null = null;
    __listen.mockImplementation(async (_event: string, callback: typeof __publish) => {

      __publish = callback;

      return () => undefined;

    });
    render(<LiveMetrics />);

    await waitFor(() => expect(__publish).not.toBeNull());

    act(() => __publish?.({ payload: { ping_ms: 21.2, roblox_fps: 239.8 } }));

    expect(screen.getByText("21 ms")).toBeTruthy();
    expect(screen.getByText("240")).toBeTruthy();
    expect(__listen).toHaveBeenCalledWith("app://runtime-performance", expect.any(Function));

  });

  it("keeps browser telemetry current without waiting a full second", async () => {

    vi.useFakeTimers();
    __runtime.mode = "app";
    __invoke_backend
      .mockResolvedValueOnce({ ping_ms: 38.4, roblox_fps: 143.6 })
      .mockResolvedValueOnce({ ping_ms: 52.1, roblox_fps: 154.7 });
    render(<LiveMetrics />);

    await act(async () => Promise.resolve());
    expect(screen.getByText("38 ms")).toBeTruthy();
    expect(screen.getByText("144")).toBeTruthy();

    await act(async () => {

      vi.advanceTimersByTime(100);
      await Promise.resolve();

    });

    expect(screen.getByText("52 ms")).toBeTruthy();
    expect(screen.getByText("155")).toBeTruthy();

  });

  it("uses one native snapshot and events without duplicate polling", async () => {

    vi.useFakeTimers();
    render(<LiveMetrics />);
    await act(async () => Promise.resolve());
    expect(__invoke_backend).toHaveBeenCalledTimes(1);
    await act(async () => vi.advanceTimersByTimeAsync(2_000));
    expect(__invoke_backend).toHaveBeenCalledTimes(1);
    expect(screen.getByText("144")).toBeTruthy();

  });

  it("shows the native sustained ping alert as a lag notifier", async () => {

    __invoke_backend.mockResolvedValue({
      alerts: [{ level: "critical", metric: "ping", threshold: 250, value: 312.4 }],
      ping_ms: 312.4,
      roblox_fps: 120
    });
    render(<LiveMetrics lag_notifier />);

    expect(await screen.findByRole("complementary", { name: "Lag notifier" })).toHaveTextContent("Network lag312 ms");

  });

  it("releases a native listener that finishes registering after unmount", async () => {

    const __stop                              = vi.fn();
    let __resolve: (stop: () => void) => void = () => undefined;
    __listen.mockReturnValue(
      new Promise((resolve) => {

        __resolve = resolve;

      })
    );
    const __view = render(<LiveMetrics />);
    __view.unmount();
    await act(async () => {

      __resolve(__stop);

    });
    expect(__stop).toHaveBeenCalledTimes(1);

  });

  it("does not request hidden metrics when both displays are disabled", async () => {

    render(<LiveMetrics display_fps={false} display_ping={false} />);
    await act(async () => Promise.resolve());
    expect(__invoke_backend).not.toHaveBeenCalled();
    expect(__listen).not.toHaveBeenCalled();
    expect(screen.getByText("Time")).toBeTruthy();

  });

  it("updates the displayed local time every minute", () => {

    vi.useFakeTimers();
    vi.setSystemTime(new Date("2026-08-26T09:10:00"));
    render(<LiveMetrics />);

    expect(screen.getByText("9:10 AM")).toBeTruthy();
    act(() => vi.advanceTimersByTime(60_000));
    expect(screen.getByText("9:11 AM")).toBeTruthy();

  });

});
