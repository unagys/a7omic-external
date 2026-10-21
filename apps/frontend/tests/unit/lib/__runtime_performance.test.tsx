import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __live_metrics as LiveMetrics } from "../../../src/components/feedback/__metrics";
import {
  subscribe_runtime_performance,
  use_runtime_performance,
  type runtime_perf
} from "../../../src/lib/__runtime_performance";

const { invoke, listen, mode } = vi.hoisted(() => ({
  invoke: vi.fn(),
  listen: vi.fn(),
  mode: { value: "native" as "app" | "native" | "template" }
}));

vi.mock("../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => mode.value,
  has_backend: () => mode.value !== "template",
  invoke_backend: invoke
}));
vi.mock("@tauri-apps/api/event", () => ({ listen }));

function performance_view() {

  const snapshot = use_runtime_performance();
  return <output>{snapshot.state?.roblox_fps ?? snapshot.error ?? "waiting"}</output>;

}

describe("shared runtime performance", () => {

  const stops: (() => void)[] = [];
  const unlisten              = vi.fn();
  let publish: (event: { payload: runtime_perf }) => void;

  beforeEach(() => {

    vi.useFakeTimers();
    mode.value = "native";
    invoke.mockResolvedValue({ ping_ms: 38, roblox_fps: 144 });
    listen.mockImplementation(async (_event, listener) => {

      publish = listener;
      return unlisten;

    });
    vi.stubGlobal(
      "requestAnimationFrame",
      vi.fn(() => 1)
    );
    vi.stubGlobal("cancelAnimationFrame", vi.fn());

  });

  afterEach(() => {

    cleanup();
    for (const stop of stops.splice(0)) stop();
    vi.useRealTimers();
    vi.unstubAllGlobals();
    vi.clearAllMocks();

  });

  it("shares the transport across live metrics and diagnostic consumers", async () => {

    const PerformanceView = performance_view;
    const view            = render(
      <>
        <LiveMetrics />
        <PerformanceView />
      </>
    );
    await act(async () => Promise.resolve());
    expect(screen.getByText("38 ms")).toBeTruthy();
    expect(screen.getByRole("status")).toHaveTextContent("144");
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(listen).toHaveBeenCalledTimes(1);
    await act(async () => vi.advanceTimersByTimeAsync(2_000));
    expect(invoke).toHaveBeenCalledTimes(1);
    view.unmount();
    expect(unlisten).toHaveBeenCalledTimes(1);

  });

  it("keeps one browser request in flight at the fastest consumer interval", async () => {

    mode.value = "app";
    let resolve!: (value: runtime_perf) => void;
    invoke.mockReturnValueOnce(
      new Promise<runtime_perf>((next) => {

        resolve = next;

      })
    );
    const first  = vi.fn();
    const second = vi.fn();
    stops.push(subscribe_runtime_performance(first, vi.fn(), 100));
    const stop_second = subscribe_runtime_performance(second, vi.fn(), 1_000);
    await vi.advanceTimersByTimeAsync(2_000);
    expect(invoke).toHaveBeenCalledTimes(1);
    const value = { ping_ms: 40, roblox_fps: 240 } as runtime_perf;
    resolve(value);
    await Promise.resolve();
    expect(first).toHaveBeenCalledWith(value);
    expect(second).toHaveBeenCalledWith(value);
    stop_second();
    await vi.advanceTimersByTimeAsync(100);
    expect(invoke).toHaveBeenCalledTimes(2);

  });

  it("keeps an event newer than the initial response", async () => {

    let resolve!: (value: runtime_perf) => void;
    invoke.mockReturnValueOnce(
      new Promise<runtime_perf>((next) => {

        resolve = next;

      })
    );
    const receive = vi.fn();
    stops.push(subscribe_runtime_performance(receive, vi.fn()));
    const value = { ping_ms: 20, roblox_fps: 240 } as runtime_perf;
    publish({ payload: value });
    resolve({ ping_ms: 40, roblox_fps: 144 } as runtime_perf);
    await Promise.resolve();
    expect(receive).toHaveBeenCalledTimes(1);
    expect(receive).toHaveBeenLastCalledWith(value);

  });

  it("releases a late registration and rejects old responses after restart", async () => {

    let resolve_listener!: (stop: () => void) => void;
    let resolve_request!: (value: runtime_perf) => void;
    listen.mockReturnValueOnce(
      new Promise((resolve) => {

        resolve_listener = resolve;

      })
    );
    invoke.mockReturnValueOnce(
      new Promise<runtime_perf>((resolve) => {

        resolve_request = resolve;

      })
    );
    const old_receive = vi.fn();
    const stop        = subscribe_runtime_performance(old_receive, vi.fn());
    stop();
    const receive = vi.fn();
    stops.push(subscribe_runtime_performance(receive, vi.fn()));
    resolve_listener(unlisten);
    resolve_request({ roblox_fps: 10 } as runtime_perf);
    await Promise.resolve();
    expect(unlisten).toHaveBeenCalledTimes(1);
    expect(old_receive).not.toHaveBeenCalled();
    expect(receive).toHaveBeenCalledTimes(1);
    expect(receive).toHaveBeenCalledWith({ ping_ms: 38, roblox_fps: 144 });

  });

  it("falls back to one polling owner when native registration fails", async () => {

    listen.mockRejectedValueOnce(new Error("event unavailable"));
    stops.push(subscribe_runtime_performance(vi.fn(), vi.fn(), 100));
    stops.push(subscribe_runtime_performance(vi.fn(), vi.fn(), 1_000));
    await vi.advanceTimersByTimeAsync(100);
    expect(listen).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenCalledTimes(2);

  });

  it("keeps polling for diagnostics while a visible-only subscriber is hidden", async () => {

    mode.value = "app";
    const visible     = vi.fn();
    const diagnostics = vi.fn();
    const hidden      = vi.spyOn(document, "hidden", "get").mockReturnValue(true);
    stops.push(subscribe_runtime_performance(visible, vi.fn(), 100, true));
    stops.push(subscribe_runtime_performance(diagnostics, vi.fn(), 1_000));
    await vi.advanceTimersByTimeAsync(1_000);
    expect(visible).not.toHaveBeenCalled();
    expect(diagnostics).toHaveBeenCalledTimes(2);
    expect(invoke).toHaveBeenCalledTimes(2);
    hidden.mockReturnValue(false);
    document.dispatchEvent(new Event("visibilitychange"));
    await Promise.resolve();
    expect(visible).toHaveBeenCalledTimes(1);
    hidden.mockRestore();

  });

  it("does not open a transport for template consumers", () => {

    mode.value = "template";
    stops.push(subscribe_runtime_performance(vi.fn(), vi.fn()));
    expect(listen).not.toHaveBeenCalled();
    expect(invoke).not.toHaveBeenCalled();

  });

});
