import { useRef, useState } from "react";

import {
  get_hotkeys,
  hotkey_batch_conflicts,
  hotkey_batch_patch,
  hotkey_patch,
  type hotkey_batch_request,
  type hotkey_item
} from "../../lib/input/__hotkeys";
import type { a7omic_notification } from "../../components/feedback/__notifications";
import type { settings_store } from "../../lib/settings/__store";

/**begin use_hotkeys */
export function use_hotkeys(store: settings_store, on_notify: (notification?: a7omic_notification) => void) {

  const [hotkey_conflict, set_hotkey_conflict] = useState<{
    request: hotkey_batch_request;
    conflicts: hotkey_item[];
    epoch: string;
    profile: string | null;
  } | null>(null);
  const [hotkey_saving, set_hotkey_saving]     = useState(false);
  const __hotkey_save_generation               = useRef(0);
  const __hotkey_saves                         = useRef(0);

  async function save_hotkeys(request: hotkey_batch_request, release: readonly hotkey_item[] = []) {

    const generation = __hotkey_save_generation.current + 1;

    __hotkey_save_generation.current = generation;
    __hotkey_saves.current += 1;
    set_hotkey_saving(true);
    try {
      let receipt = await store.update(hotkey_batch_patch(request.changes, release, request.patch));

      if (receipt.status === "superseded") receipt = await store.barrier!();
      if (generation === __hotkey_save_generation.current) {
        if (receipt.status === "failed") show_hotkey_error(receipt.error);
      }
    } catch (error) {
      if (generation === __hotkey_save_generation.current) {
        show_hotkey_error(error);
      }
    } finally {
      __hotkey_saves.current -= 1;
      if (__hotkey_saves.current === 0) set_hotkey_saving(false);
    }

  }

  function update_hotkeys(request: hotkey_batch_request) {

    const state = store.get_snapshot().state;
    const items = get_hotkeys(state, true);

    if (!state) return;
    let conflicts: hotkey_item[];

    try {
      conflicts = hotkey_batch_conflicts(items, request.changes);
    } catch (error) {
      show_hotkey_error(error);
      return;
    }
    if (conflicts.length > 0)
      set_hotkey_conflict({ request, conflicts, epoch: state.state_epoch, profile: state.selected_game });
    else void save_hotkeys(request);

  }

  function update_hotkey(id: string, keybind: number) {

    update_hotkeys({ changes: [{ id, keybind }], patch: hotkey_patch(id, keybind) });

  }

  function confirm_hotkey() {

    if (!hotkey_conflict) return;
    const { request, conflicts: approved } = hotkey_conflict;
    const state                            = store.get_snapshot().state;
    const items                            = get_hotkeys(state, true);

    if (
      state?.state_epoch !== hotkey_conflict.epoch ||
      state.selected_game !== hotkey_conflict.profile ||
      request.changes.some((change) => !items.some((item) => item.id === change.id))
    ) {
      set_hotkey_conflict(null);
      show_hotkey_error("The active profile changed. Choose the shortcut again.");
      return;
    }
    let conflicts: hotkey_item[];

    try {
      conflicts = hotkey_batch_conflicts(items, request.changes);
    } catch (error) {
      set_hotkey_conflict(null);
      show_hotkey_error(error);
      return;
    }

    if (conflicts.some((item) => !approved.some((entry) => entry.id === item.id))) {
      set_hotkey_conflict({ ...hotkey_conflict, conflicts });
      return;
    }
    set_hotkey_conflict(null);
    void save_hotkeys(request, conflicts);

  }

  function show_hotkey_error(error: unknown, fallback = "Shortcut could not be saved.") {

    const description =
      error instanceof Error ? error.message : typeof error === "string" && error.trim() ? error : fallback;

    on_notify({ description, kind: "warning", title: "Shortcut could not be saved" });

  }

  function dismiss_hotkey_conflict() {

    set_hotkey_conflict(null);

  }

  return {
    confirm_hotkey,
    dismiss_hotkey_conflict,
    hotkey_conflict,
    hotkey_saving,
    show_hotkey_error,
    update_hotkey,
    update_hotkeys
  };

}
