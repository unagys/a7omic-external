import { describe, expect, it, vi } from "vitest";

import {
  create_settings_port,
  create_settings_store,
  merge_settings,
  type app_state
} from "../../../src/lib/settings/__store";

function deferred<value_type>() {

  let resolve!: (value: value_type) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<value_type>((resolve_promise, reject_promise) => {

    resolve = resolve_promise;
    reject = reject_promise;

  });

  return { promise, reject, resolve };

}

describe("canonical Universal settings queue", () => {

  it("deeply coalesces settings patches", () => {

    expect(
      merge_settings<Record<string, unknown>>(
        { universal: { aimbot: { enabled: true, fov: 100 } } },
        { universal: { aimbot: { fov: 180 }, triggerbot: { enabled: true } } }
      )
    ).toEqual({
      universal: {
        aimbot: { enabled: true, fov: 180 },
        triggerbot: { enabled: true }
      }
    });

  });

  it("serializes writes and coalesces values queued behind an active request", async () => {

    const __initial = await create_settings_port().get_state();
    const __first   = deferred<app_state>();
    const __second  = { ...__initial, state_revision: 3, settings_revision: 3 };
    const __send    = vi
      .fn()
      .mockImplementationOnce(() => __first.promise)
      .mockResolvedValue(__second);
    const __store   = create_settings_store({
      get_state: async () => __initial,
      subscribe: async () => () => undefined,
      update_settings: __send
    });

    await __store.start();

    const __active = __store.update({ universal: { aimbot: { fov: 100 } } });
    const __queued = __store.update({ universal: { aimbot: { fov: 120 } } });
    const __last   = __store.update({ universal: { aimbot: { sensitivity: 1.4 } } });

    expect(__send).toHaveBeenCalledTimes(1);

    __first.resolve({ ...__initial, state_revision: 2, settings_revision: 2 });
    expect((await __active).status).toBe("saved");
    expect((await __queued).status).toBe("superseded");
    expect(await __last).toMatchObject({ state: __second, status: "saved" });

    expect(__send).toHaveBeenCalledTimes(2);
    expect(__send.mock.calls.at(1)?.[0]).toEqual({
      universal: { aimbot: { fov: 120, sensitivity: 1.4 } }
    });
    __store.stop();

  });

});
