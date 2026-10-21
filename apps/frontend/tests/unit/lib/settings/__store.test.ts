import { describe, expect, it, vi } from "vitest";

import {
  create_settings_port,
  create_settings_store,
  type app_state,
  type settings_patch,
  type settings_port
} from "../../../../src/lib/settings/__store";

function state(
  revision: number,
  stream_proof = false,
  state_epoch = "epoch-a",
  state_revision = revision,
  requested_jump: app_state["player_mods_state"]["requested_jump"] = "disabled",
  jump_applied = false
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
      writes: 0
    },
    profile_error: null,
    profile_status: "idle",
    selected_game: null,
    settings: {
      application: {
        security: { stream_proof }
      }
    },
    settings_revision: revision,
    streamproof: {
      menu: { affinity: 0, applied: false, error: null, requested: false },
      notifications: { affinity: 0, applied: false, error: null, requested: false },
      overlay: { affinity: 0, applied: false, error: null, requested: false }
    },
    target_pid: null,
    target_place_id: null,
    target_universe_id: null,
    target_version: null
  } as app_state;

}

function deferred<value>() {

  let resolve!: (value: value) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<value>((on_resolve, on_reject) => {

    resolve = on_resolve;
    reject = on_reject;

  });

  return { promise, reject, resolve };

}

describe("settings state", () => {

  it("applies consecutive Blade Ball hotkey events and rejects a stale toggle", async () => {

    const listener: { current: ((value: app_state) => void) | null } = { current: null };

    function hotkey_state(revision: number, enabled: boolean) {

      const current = state(revision);

      current.selected_game = "blade_ball";
      current.settings.auto_parry = { enabled, keybind: 6, mode: "toggle" };
      return current;

    }

    const store = create_settings_store({
      get_state: async () => hotkey_state(1, false),
      subscribe: async (next) => {

        listener.current = next;
        return () => undefined;

      },
      update_settings: vi.fn()
    });

    await store.start();

    listener.current?.(hotkey_state(2, true));
    expect(store.get_snapshot().state?.settings.auto_parry).toMatchObject({ enabled: true });
    listener.current?.(hotkey_state(3, false));
    listener.current?.(hotkey_state(2, true));
    expect(store.get_snapshot().state?.settings.auto_parry).toMatchObject({ enabled: false });
    store.stop();

  });

  it("seeds the canonical Blade Ball contract in template mode", async () => {

    const port    = create_settings_port();
    const initial = await port.get_state();

    expect(initial.settings).toMatchObject({
      auto_parry: { accuracy: 0.98, enabled: false },
      player_bindings: { walkspeed: { keybind: 0, mode: "toggle", notify: false } },
      player_mods: { walkspeed: 32, walkspeed_enabled: false }
    });
    const updated = await port.update_settings({ player_mods: { walkspeed_enabled: true } });

    expect(updated.settings).toMatchObject({ player_mods: { walkspeed_enabled: true } });

  });

  it("reuses settings across one hundred runtime-only state events", async () => {

    const listener: { current: ((value: app_state) => void) | null } = { current: null };
    const store = create_settings_store({
      get_state: async () => state(1),
      subscribe: async (next) => {

        listener.current = next;
        return () => undefined;

      },
      update_settings: vi.fn()
    });

    await store.start();
    const settings   = store.get_snapshot().state!.settings;
    const identities = new Set([settings]);

    for (let revision = 2; revision <= 101; revision++) {
      listener.current?.(state(1, false, "epoch-a", revision, "height", true));
      identities.add(store.get_snapshot().state!.settings);
    }

    expect(identities.size).toBe(1);
    expect(store.get_snapshot().state?.state_revision).toBe(101);
    expect(store.get_snapshot().state?.player_mods_state.jump_applied).toBe(true);
    store.stop();

  });

  it("keeps untouched settings branches through backend and optimistic updates", async () => {

    const initial = state(1);
    initial.settings.application.preferences = {
      interface: { scale: 1 }
    } as app_state["settings"]["application"]["preferences"];
    const listener: { current: ((value: app_state) => void) | null } = { current: null };
    const saved                                                      = deferred<app_state>();
    const store = create_settings_store({
      get_state: async () => initial,
      subscribe: async (next) => {

        listener.current = next;
        return () => undefined;

      },
      update_settings: () => saved.promise
    });

    await store.start();
    const preferences = store.get_snapshot().state!.settings.application.preferences;
    const save        = store.update({ application: { security: { stream_proof: true } } });
    const optimistic  = store.get_snapshot().state!.settings;
    const runtime     = { ...structuredClone(initial), state_revision: 2, menu_open: false };

    listener.current?.(runtime);
    expect(store.get_snapshot().state!.settings).toBe(optimistic);
    expect(store.get_snapshot().state!.settings.application.preferences).toBe(preferences);

    const result = { ...structuredClone(runtime), settings_revision: 2, state_revision: 3 };
    result.settings.application.security.stream_proof = true;
    saved.resolve(result);
    await save;

    expect(store.get_snapshot().state!.settings.application.preferences).toBe(preferences);
    expect(store.get_snapshot().state!.settings).toBe(optimistic);
    expect(store.get_snapshot().state!.settings.application.security.stream_proof).toBe(true);
    store.stop();

  });

  it("does not publish duplicate slider values or duplicate save acknowledgements", async () => {

    const store = create_settings_store({
      get_state: async () => state(1),
      subscribe: async () => () => undefined,
      update_settings: async () => state(2, true)
    });

    await store.start();
    const listener = vi.fn();
    store.subscribe(listener);
    for (let index = 0; index < 100; index++) {
      store.queue_slider({ application: { security: { stream_proof: true } } });
    }
    expect(listener).toHaveBeenCalledTimes(1);
    expect(store.get_snapshot().state?.settings.application.security.stream_proof).toBe(true);
    await store.flush_slider();
    expect(store.get_snapshot().save_state).toBe("saved");
    store.stop();

  });

  it("orders state inside one process epoch and rejects a retired epoch", async () => {

    const listener: { current: ((value: app_state) => void) | null } = { current: null };
    const result                                                     = deferred<app_state>();
    const port: settings_port = {

      get_state: vi.fn().mockResolvedValue(state(1)),
      subscribe: vi.fn(async (next) => {

        listener.current = next;
        return () => undefined;

      }),
      update_settings: vi.fn(() => result.promise)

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
      requested_jump: "height"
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
      update_settings: vi.fn().mockRejectedValueOnce(new Error("disk is read-only")).mockResolvedValue(state(5, true))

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

  it("flushes sliders and waits for active and superseded queued writes", async () => {

    const first = deferred<app_state>();
    const port: settings_port = {

      get_state: vi.fn().mockResolvedValue(state(1)),
      subscribe: vi.fn(async () => () => undefined),
      update_settings: vi
        .fn()
        .mockImplementationOnce(() => first.promise)
        .mockResolvedValueOnce(state(3, true))

    };
    const store = create_settings_store(port);

    await store.start();
    const active = store.update({ application: { security: { stream_proof: true } } });
    const queued = store.update({ application: { preferences: { behavior: { start_minimized: true } } } });

    store.queue_slider({ application: { preferences: { interface: { scale: 0.9 } } } });
    let settled = false;
    const barrier = store.barrier!().then((receipt) => {

      settled = true;
      return receipt;

    });

    await Promise.resolve();
    expect(settled).toBe(false);
    first.resolve(state(2, true));
    expect((await active).status).toBe("saved");
    expect((await queued).status).toBe("superseded");
    expect(await barrier).toMatchObject({ error: null, status: "saved" });
    expect(port.update_settings).toHaveBeenCalledTimes(2);
    expect(port.update_settings).toHaveBeenLastCalledWith({
      application: {
        preferences: {
          behavior: { start_minimized: true },
          interface: { scale: 0.9 }
        }
      }
    });

  });

  it("returns the exact retry failure from the settings barrier", async () => {

    const patch: settings_patch = { application: { security: { stream_proof: true } } };
    const port: settings_port = {

      get_state: vi.fn().mockResolvedValue(state(1)),
      subscribe: vi.fn(async () => () => undefined),
      update_settings: vi
        .fn()
        .mockRejectedValueOnce(new Error("first write failed"))
        .mockRejectedValueOnce(new Error("retry write failed"))

    };
    const store = create_settings_store(port);

    await store.start();
    expect(await store.update(patch)).toMatchObject({ error: "first write failed", status: "failed" });
    expect(await store.barrier!()).toMatchObject({ error: "retry write failed", status: "failed" });
    expect(port.update_settings).toHaveBeenNthCalledWith(1, patch);
    expect(port.update_settings).toHaveBeenNthCalledWith(2, patch);

  });

  it("installs an authoritative config state without replaying a stale retry patch", async () => {

    const patch: settings_patch = { application: { security: { stream_proof: true } } };
    const port: settings_port = {

      get_state: vi.fn().mockResolvedValue(state(1)),
      subscribe: vi.fn(async () => () => undefined),
      update_settings: vi.fn().mockRejectedValue(new Error("old write failed"))

    };
    const store = create_settings_store(port);

    await store.start();
    await store.update(patch);
    const loaded = state(7, false, "epoch-a", 7);

    store.install!(loaded);
    expect(await store.barrier!()).toMatchObject({ error: null, state: loaded, status: "saved" });
    await store.retry();
    expect(port.update_settings).toHaveBeenCalledTimes(1);
    expect(store.get_snapshot()).toMatchObject({ error: null, save_state: "saved", state: loaded });

  });

  it("rejects stale config installs without cancelling newer state or pending writes", async () => {

    const listener: { current: ((value: app_state) => void) | null } = { current: null };
    const result                                                     = deferred<app_state>();
    const patch: settings_patch                                      = { application: { security: { stream_proof: true } } };
    const port: settings_port = {

      get_state: vi.fn().mockResolvedValue(state(1)),
      subscribe: vi.fn(async (next) => {

        listener.current = next;
        return () => undefined;

      }),
      update_settings: vi.fn(() => result.promise)

    };
    const store = create_settings_store(port);

    await store.start();
    const saving = store.update(patch);

    listener.current?.(state(3, false, "epoch-a", 3, "height", true));
    store.install!(state(2, false, "epoch-a", 2, "power", false));

    expect(store.get_snapshot()).toMatchObject({
      pending_fields: ["application.security.stream_proof"],
      save_state: "saving",
      state: {
        state_epoch: "epoch-a",
        state_revision: 3,
        settings: { application: { security: { stream_proof: true } } },
        player_mods_state: { jump_applied: true, requested_jump: "height" }
      }
    });

    result.resolve(state(4, true, "epoch-a", 4, "height", true));
    expect(await saving).toMatchObject({ error: null, status: "saved" });

    listener.current?.(state(0, false, "epoch-b", 0));
    store.install!(state(9, true, "epoch-a", 9, "power", true));
    expect(store.get_snapshot().state).toMatchObject({
      state_epoch: "epoch-b",
      state_revision: 0,
      settings: { application: { security: { stream_proof: false } } }
    });

  });

});
