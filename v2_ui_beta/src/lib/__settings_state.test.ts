import { describe, expect, it, vi } from "vitest";

import {
  create_settings_store,
  type app_state,
  type settings_patch,
  type settings_port,
} from "./__settings_state";

function state(
  revision: number,
  stream_proof = false,
  state_epoch = "epoch-a",
  state_revision = revision,
  requested_jump: app_state["player_mods_state"]["requested_jump"] = "disabled",
  jump_applied = false,
): app_state {

  return {

    state_epoch,
    state_revision,
    connection: "searching",
    error: null,
    menu_open: true,
    player_mods_state: {

      camera_fov_applied: false,
      fall_guard_ready: false,
      fly_applied: false,
      foreground: jump_applied,
      jump_applied,
      jump_power_applied: requested_jump === "power" && jump_applied,
      last_error: null,
      noclip_applied: false,
      requested_jump,
      spinbot_applied: false,
      status: jump_applied ? "applied" : "idle",
      stun_applied: false,
      updated_at_ms: state_revision,
      walkspeed_applied: false,
      writes: 0,

    },
    profile_error: null,
    profile_status: "idle",
    selected_game: null,
    settings: {

      application: {

        security: { stream_proof },

      },

    },
    settings_revision: revision,
    streamproof: {

      menu: { affinity: 0, applied: false, error: null, requested: false },
      notifications: { affinity: 0, applied: false, error: null, requested: false },
      overlay: { affinity: 0, applied: false, error: null, requested: false },

    },
    target_pid: null,
    target_place_id: null,
    target_universe_id: null,
    target_version: null,

  } as app_state;

}

function deferred<value>() {

  let resolve!: (value: value) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<value>((on_resolve, on_reject) => {

    resolve = on_resolve;
    reject  = on_reject;

  });

  return { promise, reject, resolve };

}

describe("settings state", () => {

  it("orders state inside one process epoch and rejects a retired epoch", async () => {

    const listener: { current: ((value: app_state) => void) | null } = { current: null };
    const result = deferred<app_state>();
    const port: settings_port = {

      get_state: vi.fn().mockResolvedValue(state(1)),
      subscribe: vi.fn(async (next) => {

        listener.current = next;
        return () => undefined;

      }),
      update_settings: vi.fn(() => result.promise),

    };
    const store = create_settings_store(port);

    await store.start();
    const saving = store.update({ application: { security: { stream_proof: true } } });

    expect(store.get_snapshot().save_state).toBe("saving");
    result.resolve(state(2, true, "epoch-a", 2, "height", true));
    await saving;
    listener.current?.(state(1, false, "epoch-a", 1, "power", false));

    expect(store.get_snapshot().state?.settings.application.security.stream_proof).toBe(true);
    expect(store.get_snapshot().state?.player_mods_state).toMatchObject({

      jump_applied: true,
      requested_jump: "height",

    });
    expect(store.get_snapshot().revision).toBe(2);

    listener.current?.(state(0, false, "epoch-b", 0));

    expect(store.get_snapshot().state?.state_epoch).toBe("epoch-b");
    expect(store.get_snapshot().state?.player_mods_state.requested_jump).toBe("disabled");
    expect(store.get_snapshot().revision).toBe(0);

    listener.current?.(state(3, true, "epoch-a", 3));

    expect(store.get_snapshot().state?.state_epoch).toBe("epoch-b");
    expect(store.get_snapshot().state?.settings.application.security.stream_proof).toBe(false);

  });

  it("restores backend state and retains an exact retry patch after a rejected save", async () => {

    const rejected_patch: settings_patch = { application: { security: { stream_proof: true } } };
    const port: settings_port = {

      get_state: vi.fn().mockResolvedValue(state(4, false)),
      subscribe: vi.fn(async () => () => undefined),
      update_settings: vi.fn().mockRejectedValueOnce(new Error("disk is read-only")).mockResolvedValue(state(5, true)),

    };
    const store = create_settings_store(port);

    await store.start();
    await store.update(rejected_patch);

    expect(store.get_snapshot().save_state).toBe("failed");
    expect(store.get_snapshot().error).toBe("disk is read-only");
    expect(store.get_snapshot().state?.settings.application.security.stream_proof).toBe(false);

    await store.retry();

    expect(port.update_settings).toHaveBeenLastCalledWith(rejected_patch);
    expect(store.get_snapshot().save_state).toBe("saved");
    expect(store.get_snapshot().state?.settings.application.security.stream_proof).toBe(true);

  });

});
