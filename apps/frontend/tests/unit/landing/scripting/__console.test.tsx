import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __lua_console as __LuaConsole, type lua_output } from "../../../../src/landing/scripting/__console";

let __resize: (() => void) | undefined;

function output(sequence: number, level: lua_output["level"] = "info", runId = "run-1"): lua_output {

  return { level, message: `Line ${sequence}`, runId, sequence, timestampMs: Date.UTC(2026, 8, 12, 6, 30, sequence) };

}

describe("LuaVM console", () => {

  beforeEach(() => {

    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(callback: () => void) {

          __resize = callback;

        }
        observe() {}
        disconnect() {}
      }
    );

  });

  afterEach(() => {

    cleanup();
    vi.unstubAllGlobals();
    __resize = undefined;

  });

  it("uses backend timestamps and preserves each output level", () => {

    const lines = [output(1), output(2, "warning"), output(3, "error")];

    render(<__LuaConsole notices={[]} output={lines} />);

    for (const line of lines) {
      const row  = screen.getByText(line.message).closest("p")!;
      const time = row.querySelector("time")!;

      expect(row).toHaveAttribute("data-level", line.level);
      expect(time).toHaveAttribute("datetime", new Date(line.timestampMs).toISOString());
      expect(time.textContent).toMatch(/^\[\d{2}:\d{2}:\d{2}\]$/);
    }

  });

  it("follows new output and resizing, pauses while reading, and resumes at the bottom or a new run", () => {

    const view = render(<__LuaConsole notices={[]} output={[]} />);
    const log  = screen.getByRole("log", { name: "LuaVM output" });
    let height = 900;
    let top    = 0;

    Object.defineProperties(log, {
      scrollHeight: { configurable: true, get: () => height },
      clientHeight: { configurable: true, get: () => 180 },
      scrollTop: {
        configurable: true,
        get: () => top,
        set: (value: number) => {

          top = Math.min(value, height - 180);

        }
      }
    });
    view.rerender(<__LuaConsole notices={[]} output={[output(1)]} />);
    expect(top).toBe(720);

    top = 250;
    fireEvent.scroll(log);
    height = 930;
    view.rerender(<__LuaConsole notices={[]} output={[output(1), output(2)]} />);
    expect(top).toBe(250);

    top = 750;
    fireEvent.scroll(log);
    height = 960;
    view.rerender(<__LuaConsole notices={[]} output={[output(1), output(2), output(3)]} />);
    expect(top).toBe(780);

    height = 1100;
    act(() => __resize?.());
    expect(top).toBe(920);

    top = 250;
    fireEvent.scroll(log);
    view.rerender(<__LuaConsole notices={[]} output={[output(1, "info", "run-2")]} />);
    expect(top).toBe(920);

  });

});
