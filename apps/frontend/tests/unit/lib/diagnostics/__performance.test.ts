// @vitest-environment node
import { PerformanceObserver, performance } from "node:perf_hooks";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { trim_react_measures } from "../../../../src/lib/diagnostics/__performance";

describe("development performance entries", () => {

  let stop: () => void;

  beforeEach(() => {

    vi.stubGlobal("PerformanceObserver", PerformanceObserver);
    vi.stubGlobal("performance", performance);
    stop = trim_react_measures();

  });

  afterEach(() => {

    stop();
    performance.clearMeasures();
    performance.clearMarks();
    vi.unstubAllGlobals();

  });

  it("releases React prop snapshots while retaining application measurements and marks", async () => {

    performance.mark("app:begin");
    performance.measure("app:work", { start: 0, end: 1 });
    performance.measure("\u200bapp:work", { start: 0, end: 1 });
    for (let index = 0; index < 10_000; index++) {
      performance.measure("\u200b__SettingsRow", {
        start: 0,
        end: 1,
        detail: { devtools: { track: "Components \u269b", properties: [["value", index]] } }
      });
    }
    performance.measure("Update", { start: 0, end: 1, detail: { devtools: { trackGroup: "Scheduler \u269b" } } });

    await vi.waitFor(() =>
      expect(performance.getEntriesByType("measure").map((entry) => entry.name)).toEqual(["app:work", "\u200bapp:work"])
    );
    expect(performance.getEntriesByName("app:begin", "mark")).toHaveLength(1);

  });

  it("releases React entries already buffered before installation", async () => {

    stop();
    performance.measure("\u200b__SettingsRow", {
      start: 0,
      end: 1,
      detail: { devtools: { track: "Components \u269b" } }
    });
    stop = trim_react_measures();

    await vi.waitFor(() => expect(performance.getEntriesByName("\u200b__SettingsRow", "measure")).toHaveLength(0));

  });

  it("stops consuming measurements after disposal", async () => {

    stop();
    performance.measure("\u200b__SettingsRow", { start: 0, end: 1 });
    await new Promise<void>((resolve) => setImmediate(resolve));
    expect(performance.getEntriesByName("\u200b__SettingsRow", "measure")).toHaveLength(1);

  });

});
