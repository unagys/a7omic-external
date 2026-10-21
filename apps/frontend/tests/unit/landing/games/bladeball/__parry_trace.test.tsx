import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
  __parry_trace as ParryTrace,
  type parry_trace_status
} from "../../../../../src/landing/games/bladeball/combat/__parry_trace";

const __bridge = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("../../../../../src/lib/bridge/__bridge", () => ({ invoke_backend: __bridge.invoke }));
const __stopped: parry_trace_status = {

  revision: 0,
  enabled: false,
  file: null,
  submitted: 0,
  written: 0,
  dropped: 0,
  error: null

};

afterEach(() => {

  cleanup();
  vi.clearAllMocks();

});

describe("parry diagnostics", () => {

  it("keeps recording off when the backend rejects the request", async () => {

    __bridge.invoke.mockRejectedValueOnce(new Error("disk unavailable"));
    render(<ParryTrace status={__stopped} />);
    fireEvent.click(screen.getByRole("button", { name: "Start recording" }));
    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("disk unavailable"));
    expect(screen.getByText("Stopped")).toBeTruthy();
    expect(__bridge.invoke).toHaveBeenCalledWith("set_auto_parry_trace", { enabled: true });

  });

  it("shows the returned file and explicit record loss", async () => {

    __bridge.invoke.mockResolvedValueOnce({
      ...__stopped,
      revision: 1,
      enabled: true,
      file: "trace.jsonl",
      submitted: 12,
      written: 10,
      dropped: 2
    });
    render(<ParryTrace status={__stopped} />);
    fireEvent.click(screen.getByRole("button", { name: "Start recording" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Stop recording" })).toBeTruthy());
    expect(screen.getByText("trace.jsonl")).toBeTruthy();
    expect(screen.getByText("10 written / 12 submitted")).toBeTruthy();
    expect(screen.getByText("2")).toBeTruthy();

  });

  it("ignores a delayed recording status after stop was acknowledged", async () => {

    const recording = { ...__stopped, revision: 3, enabled: true, file: "trace.jsonl" };
    __bridge.invoke.mockResolvedValueOnce({ ...recording, revision: 4, enabled: false, written: 17, submitted: 17 });
    const view = render(<ParryTrace status={recording} />);
    fireEvent.click(screen.getByRole("button", { name: "Stop recording" }));
    await waitFor(() => expect(screen.getByText("Stopped")).toBeTruthy());
    view.rerender(<ParryTrace status={{ ...recording, written: 12 }} />);
    expect(screen.getByText("Stopped")).toBeTruthy();
    expect(screen.getByText("17 written / 17 submitted")).toBeTruthy();

  });

});
