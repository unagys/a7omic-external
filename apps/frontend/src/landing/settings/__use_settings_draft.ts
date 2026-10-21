import { useEffect, useMemo, useRef, useState } from "react";

import type { a7omic_notification } from "../../components/feedback/__notifications";
import { get_hotkeys, hotkey_conflicts, hotkey_patch } from "../../lib/input/__hotkeys";
import {
  create_settings_port,
  create_settings_store,
  merge_settings,
  settings_patch_applied,
  type app_state,
  type settings_patch,
  type settings_snapshot,
  type settings_store
} from "../../lib/settings/__store";
import { use_settings } from "../../lib/settings/__use_settings";

type settings_draft_options = {
  hotkey_list_visible: boolean;
  manage_store: boolean;
  on_close: () => void;
  on_hotkey_list_change: (visible: boolean) => void;
  on_notify: (notification?: a7omic_notification) => void;
  store?: settings_store | undefined;
};

type save_phase = "idle" | "saving" | "saved";

const __merge_patch = merge_settings;

function error_text(error: unknown) {

  return error instanceof Error ? error.message : String(error);

}

function select_settings(snapshot: settings_snapshot) {

  return snapshot;

}

function same_settings(left: settings_snapshot, right: settings_snapshot) {

  return (

    left.error === right.error &&
    left.loading === right.loading &&
    left.revision === right.revision &&
    left.save_state === right.save_state &&
    left.pending_fields === right.pending_fields &&
    Boolean(left.state) === Boolean(right.state) &&
    left.state?.settings === right.state?.settings &&
    left.state?.state_epoch === right.state?.state_epoch &&
    left.state?.settings_revision === right.state?.settings_revision &&
    left.state?.connection === right.state?.connection &&
    left.state?.target_pid === right.state?.target_pid &&
    left.state?.profile_error === right.state?.profile_error

  );

}

/**begin settings draft */
export function use_settings_draft({
  hotkey_list_visible,
  manage_store,
  on_close,
  on_hotkey_list_change,
  on_notify,
  store: supplied_store
}: settings_draft_options) {

  const [store]                          = useState(() => supplied_store ?? create_settings_store(create_settings_port()));
  const [draft_patch, set_draft_patch]   = useState<settings_patch | null>(null);
  const [saving_patch, set_saving_patch] = useState<settings_patch | null>(null);
  const [save_error, set_save_error]     = useState<string | null>(null);
  const [save_phase, set_save_phase]     = useState<save_phase>("idle");
  const draft_ref                        = useRef<settings_patch | null>(null);
  const saving_ref                       = useRef(false);
  const snapshot                         = use_settings(store, select_settings, same_settings);
  const __reduced_motion                 = snapshot.state?.settings.application.preferences.interface.motion === false;

  const visible_patch = useMemo(() => {

    if (!saving_patch) return draft_patch;
    return draft_patch ? __merge_patch(saving_patch, draft_patch) : saving_patch;

  }, [draft_patch, saving_patch]);
  const visible_snapshot = useMemo(() => {

    if (!snapshot.state || !visible_patch) return snapshot;
    const state: app_state = {

      ...snapshot.state,
      settings: __merge_patch(snapshot.state.settings, visible_patch)

    };

    return { ...snapshot, state };

  }, [snapshot, visible_patch]);
  const visible_theme = visible_snapshot.state?.settings.application.preferences.interface.theme ?? "dark";
  const saved_theme   = snapshot.state?.settings.application.preferences.interface.theme ?? "dark";

  useEffect(() => {

    document.documentElement.dataset.v2Theme = visible_theme;

    return () => {

      document.documentElement.dataset.v2Theme = saved_theme;

    };

  }, [saved_theme, visible_theme]);

  useEffect(() => {

    if (!manage_store) return;
    void store.start();
    return store.stop;

  }, [manage_store, store]);

  useEffect(() => {

    const visible = snapshot.state?.settings.application.preferences.behavior.hotkey_overlay_visible;

    if (visible !== undefined && visible !== hotkey_list_visible) on_hotkey_list_change(visible);

  }, [hotkey_list_visible, on_hotkey_list_change, snapshot.state]);

  useEffect(() => {

    if (save_phase !== "saved") return;
    const timeout = window.setTimeout(() => {

      set_saving_patch(null);
      set_save_phase("idle");

    }, 850);

    return () => window.clearTimeout(timeout);

  }, [save_phase]);

  function stage_patch(patch: settings_patch) {

    const next = __merge_patch(draft_ref.current ?? {}, patch) as settings_patch;

    draft_ref.current = next;
    set_draft_patch(next);
    set_save_error(null);
    return next;

  }

  async function stage_update(patch: settings_patch) {

    if (!snapshot.state) return { error: "Settings are not loaded.", state: null, status: "failed" as const };
    const next = stage_patch(patch);
    const state: app_state = {

      ...snapshot.state,
      settings: __merge_patch(snapshot.state.settings, next)

    };

    return { error: null, state, status: "saved" as const };

  }

  function queue_slider(patch: settings_patch) {

    stage_patch(patch);

  }

  function stage_hotkey(id: string, keybind: number) {

    const conflicts = hotkey_conflicts(get_hotkeys(visible_snapshot.state, true), id, keybind);

    if (conflicts.length) {
      on_notify({
        description: `This key is already assigned to ${conflicts.map((item) => item.label).join(", ")}. Choose another key first.`,
        kind: "warning",
        title: "Shortcut conflict"
      });
      return;
    }
    stage_patch(hotkey_patch(id, keybind));

  }

  function undo() {

    if (saving_ref.current) return;
    draft_ref.current = null;
    set_draft_patch(null);
    set_save_error(null);

  }

  async function save() {

    const patch = draft_ref.current;

    if (!patch || saving_ref.current) return;
    saving_ref.current = true;
    draft_ref.current = null;
    set_draft_patch(null);
    set_saving_patch(patch);
    set_save_error(null);
    set_save_phase("saving");

    let saved = false;
    try {
      let receipt = await store.update(patch);

      if (receipt.status === "superseded" && store.barrier) receipt = await store.barrier();
      if (receipt.status === "saved" && !settings_patch_applied(receipt.state?.settings, patch)) {
        throw new Error("The backend did not confirm these settings. Your changes are still unsaved.");
      }
      if (receipt.status !== "saved") {
        const restored = __merge_patch(patch, draft_ref.current ?? {}) as settings_patch;

        draft_ref.current = restored;
        set_draft_patch(restored);
        set_save_error(receipt.error ?? "Settings could not be saved.");
      } else {
        saved = true;
        set_save_phase("saved");
      }
    } catch (error) {
      const restored = __merge_patch(patch, draft_ref.current ?? {}) as settings_patch;

      draft_ref.current = restored;
      set_draft_patch(restored);
      set_save_error(error_text(error));
    } finally {
      saving_ref.current = false;
      if (!saved) {
        set_saving_patch(null);
        set_save_phase("idle");
      }
    }

  }

  function close() {

    if (saving_ref.current) return;
    if (draft_ref.current && !window.confirm("Discard unsaved settings?")) return;
    draft_ref.current = null;
    set_draft_patch(null);
    on_close();

  }

  return {
    store,
    snapshot,
    visible_patch,
    visible_snapshot,

    draft_patch,
    save_error,
    save_phase,
    __reduced_motion,

    stage_hotkey,
    queue_slider,
    stage_update,
    undo,
    save,
    close
  };

}
