import { describe, expect, it } from "vitest";

import {
  create_settings_port,
  create_settings_store,
  merge_settings,
  settings_patch_applied
} from "../../../../src/lib/settings/__store";
import { redact_diagnostics } from "../../../../src/lib/settings/__privacy";

describe("settings receipts", () => {

  it("replaces FastFlag maps so removed overrides cannot return from an older draft", () => {

    const initial = {

      universal: { fastflags: { custom_values: { DFFlagRemoved: true, DFIntKept: 5 }, excluded_flags: [] } }

    };
    const next = merge_settings(initial, { universal: { fastflags: { custom_values: { DFIntKept: 8 } } } });

    expect(next.universal.fastflags.custom_values).toEqual({ DFIntKept: 8 });
    expect(initial.universal.fastflags.custom_values.DFFlagRemoved).toBe(true);
    expect(
      merge_settings(next, { universal: { fastflags: { custom_values: {} } } }).universal.fastflags.custom_values
    ).toEqual({});

  });

  it("rejects ignored fields and map deletions the backend did not confirm", () => {

    expect(settings_patch_applied({ interface: {} }, { interface: { theme: "light" } })).toBe(false);
    expect(
      settings_patch_applied({ interface: { theme: "light", motion: true } }, { interface: { theme: "light" } })
    ).toBe(true);
    expect(settings_patch_applied({ custom_values: { DFFlagOld: true } }, { custom_values: {} })).toBe(false);
    expect(settings_patch_applied({ excluded_flags: ["A", "B"] }, { excluded_flags: ["A"] })).toBe(false);

  });

  it("retries initial state loading after the backend becomes available", async () => {

    const initial = await create_settings_port().get_state();
    let available = false;
    const store = create_settings_store({
      get_state: async () => {

        if (!available) throw new Error("Backend unavailable");
        return initial;

      },
      subscribe: async () => () => undefined,
      update_settings: async () => initial
    });

    await store.start();
    expect(store.get_snapshot().state).toBeNull();
    available = true;
    await store.retry();
    expect(store.get_snapshot().state).toEqual(initial);
    expect(store.get_snapshot().error).toBeNull();
    store.stop();

  });

  it("redacts identifying diagnostics while preserving timing evidence", () => {

    const input = {

      target_pid: 42,
      name: "fixture",
      render: { p95_us: 140, player_address: "0x1234" },
      events: [{ file: "C:/private/log", duration_us: 20 }]

    };

    expect(redact_diagnostics(input)).toEqual({
      target_pid: null,
      name: null,
      render: { p95_us: 140, player_address: null },
      events: [{ file: null, duration_us: 20 }]
    });
    expect(input.name).toBe("fixture");

  });

});
