import { describe, expect, it, vi } from "vitest";

import { create_patch_sender, merge_patch } from "./__universal";

function deferred<value_type>() {

  let resolve!: (value: value_type) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<value_type>((resolve_promise, reject_promise) => {

    resolve = resolve_promise;
    reject  = reject_promise;

  });

  return { promise, reject, resolve };

}

describe("Universal Combat patch queue", () => {

  it("deeply coalesces settings patches", () => {

    expect(merge_patch(
      { universal: { aimbot: { enabled: true, fov: 100 } } },
      { universal: { aimbot: { fov: 180 }, triggerbot: { enabled: true } } },
    )).toEqual({

      universal: {

        aimbot: { enabled: true, fov: 180 },
        triggerbot: { enabled: true },

      },

    });

  });

  it("serializes writes and coalesces values queued behind an active request", async () => {

    const __first      = deferred<{ id: number }>();
    const __send       = vi.fn().mockImplementationOnce(() => __first.promise).mockResolvedValue({ id: 2 });
    const __on_success = vi.fn();
    const __sender     = create_patch_sender(__send, { on_error: vi.fn(), on_success: __on_success });

    __sender.enqueue({ universal: { aimbot: { fov: 100 } } }, 1);
    __sender.enqueue({ universal: { aimbot: { fov: 120 } } }, 2);
    __sender.enqueue({ universal: { aimbot: { sensitivity: 1.4 } } }, 3);

    expect(__send).toHaveBeenCalledTimes(1);

    __first.resolve({ id: 1 });
    await __first.promise;
    await Promise.resolve();
    await Promise.resolve();

    expect(__send).toHaveBeenCalledTimes(2);
    expect(__send.mock.calls.at(1)?.[0]).toEqual({

      universal: { aimbot: { fov: 120, sensitivity: 1.4 } },

    });
    expect(__on_success).toHaveBeenLastCalledWith({ id: 2 }, 3);

  });

});
