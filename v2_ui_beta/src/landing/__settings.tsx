import { AnimatePresence, motion } from "motion/react";
import { useEffect, useMemo, useRef, useState } from "react";

import { __CentralIcon } from "../components/__central_icon";
import { __SettingsFrame, type settings_frame_group } from "../components/__settings_frame";
import type { a7omic_notification } from "../components/__notifications";
import {
  create_settings_port,
  create_settings_store,
  type app_state,
  type settings_patch,
  type settings_snapshot,
  type settings_store,
} from "../lib/__settings_state";
import { use_settings } from "../lib/__use_settings";
import { __SettingsPages, type settings_page_id } from "./__settings_pages";
import { get_hotkeys, hotkey_conflicts, hotkey_patch } from "../lib/__hotkeys";
import { merge_settings, settings_patch_applied } from "../lib/__settings_state";

type settings_props = {

  hotkey_list_visible: boolean;
  on_close: () => void;
  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  on_hotkey_list_change: (visible: boolean) => void;
  on_notify: (notification?: a7omic_notification) => void;
  manage_store?: boolean;
  store?: settings_store;

};

const __base_nav_groups: readonly settings_frame_group<settings_page_id>[] = [

  {

    label: "Settings",
    items: [

      { icon: "user", id: "profile", label: "Profile" },
      { icon: "studio-display", id: "preferences_interface", label: "Interface" },
      { icon: "eye-open", id: "overlay", label: "Overlay" },
      { icon: "drawer-2", id: "configuration", label: "Configuration" },
      { icon: "shield-keyhole", id: "security", label: "Security" },
      { icon: "bubble-alert", id: "performance_alerts", label: "Alerts" },

    ],

  },
  {

    label: "Roblox",
    items: [

      { icon: "gamepad", id: "client", label: "Client" },
      { icon: "flag-2", id: "fflags", label: "FFlags" },

    ],

  },
  {

    label: "Application",
    items: [

      { icon: "info-simple", id: "about", label: "About" },

    ],

  },

] as const;

const __page_labels: Record<settings_page_id, string> = {

  about: "About",
  client: "Roblox Client",
  configuration: "Configuration",
  designsystem: "Design System",
  fflags: "FFlags",
  launch: "Launch",
  notifications: "Notifications",
  overlay: "Overlay",
  performance: "Performance Overview",
  performance_alerts: "Performance Alerts",
  performance_runtime: "Runtime Performance",
  preferences: "Preferences",
  preferences_behavior: "Behavior",
  preferences_interface: "Interface",
  preferences_keybinds: "Keybinds",
  profile: "Profile",
  security: "Security",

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

  return left.error === right.error
    && left.loading === right.loading
    && left.revision === right.revision
    && left.save_state === right.save_state
    && left.pending_fields === right.pending_fields
    && Boolean(left.state) === Boolean(right.state)
    && left.state?.settings === right.state?.settings
    && left.state?.state_epoch === right.state?.state_epoch
    && left.state?.settings_revision === right.state?.settings_revision
    && left.state?.connection === right.state?.connection
    && left.state?.target_pid === right.state?.target_pid
    && left.state?.profile_error === right.state?.profile_error;

}

/**begin settings */
export function __Settings({ hotkey_list_visible, manage_store = true, on_close, on_hotkey_list_change, on_notify, store: supplied_store }: settings_props) {

  const [store] = useState(() => supplied_store ?? create_settings_store(create_settings_port()));
  const [page, set_page] = useState<settings_page_id>("profile");
  const [draft_patch, set_draft_patch]   = useState<settings_patch | null>(null);
  const [saving_patch, set_saving_patch] = useState<settings_patch | null>(null);
  const [save_error, set_save_error]     = useState<string | null>(null);
  const [save_phase, set_save_phase]     = useState<save_phase>("idle");
  const draft_ref                        = useRef<settings_patch | null>(null);
  const saving_ref                       = useRef(false);
  const snapshot                         = use_settings(store, select_settings, same_settings);
  const groups                           = useMemo(() => __base_nav_groups, []);
  const __reduced_motion                 = snapshot.state?.settings.application.preferences.interface.motion === false;
  const visible_patch                    = useMemo(() => {

    if (!saving_patch) return draft_patch;
    return draft_patch ? __merge_patch(saving_patch, draft_patch) : saving_patch;

  }, [draft_patch, saving_patch]);
  const visible_snapshot = useMemo(() => {

    if (!snapshot.state || !visible_patch) return snapshot;
    const state: app_state = {

      ...snapshot.state,
      settings: __merge_patch(snapshot.state.settings, visible_patch),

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
      settings: __merge_patch(snapshot.state.settings, next),

    };

    return { error: null, state, status: "saved" as const };

  }

  function queue_slider(patch: settings_patch) {

    stage_patch(patch);

  }

  function stage_hotkey(id: string, keybind: number) {

    const conflicts = hotkey_conflicts(get_hotkeys(visible_snapshot.state, true), id, keybind);

    if (conflicts.length) {

      on_notify({ description: `This key is already assigned to ${conflicts.map((item) => item.label).join(", ")}. Choose another key first.`, kind: "warning", title: "Shortcut conflict" });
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

  return (

    <__SettingsFrame
      active_id={page}
      close_label="Close settings"
      dialog_label="Settings"
      footer={visible_patch ? (

        <footer aria-label="Unsaved settings actions" className="pointer-events-auto flex items-center gap-2">
          {save_error ? <span aria-live="polite" className="max-w-[240px] truncate text-[12px] leading-4 text-[#ff8d8d]" title={save_error}>{save_error}</span> : null}
          <motion.button
            aria-label="Undo unsaved settings"
            className="flex h-9 cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-full border border-settings-border bg-settings-primary px-3 text-[13px] leading-5 font-medium text-settings-text-primary outline-none hover:border-settings-border-hover hover:bg-settings-primary-hover focus-visible:ring-2 focus-visible:ring-[#478af7] disabled:cursor-not-allowed disabled:opacity-40"
            disabled={save_phase !== "idle" || !draft_patch}
            onClick={undo}
            transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
            type="button"
            whileTap={{ scale: __reduced_motion ? 1 : 0.98 }}
          >
            <__CentralIcon class_name="size-4" icon_name="arrow-rotate-counter-clockwise" />
            <span>Undo</span>
          </motion.button>
          <motion.button
            aria-busy={save_phase === "saving"}
            aria-label={`${save_phase === "idle" ? "Save" : save_phase === "saving" ? "Saving" : "Saved"} settings`}
            className="flex h-9 cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-full border border-settings-text-primary bg-settings-text-primary px-3 text-[13px] leading-5 font-medium text-settings-full outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] disabled:cursor-not-allowed"
            disabled={save_phase !== "idle" || !draft_patch}
            layout="size"
            onClick={() => void save()}
            transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
            type="button"
            whileHover={{ opacity: 0.82 }}
            whileTap={{ scale: __reduced_motion ? 1 : 0.98 }}
          >
            <AnimatePresence initial={false} mode="wait">
              <motion.span
                animate={{ opacity: 1, scale: 1, y: 0 }}
                className="flex items-center gap-1.5"
                exit={{ opacity: 0, scale: __reduced_motion ? 1 : 0.96, y: __reduced_motion ? 0 : -2 }}
                initial={{ opacity: 0, scale: __reduced_motion ? 1 : 0.96, y: __reduced_motion ? 0 : 2 }}
                key={save_phase}
                transition={{ duration: __reduced_motion ? 0 : 0.14, ease: "easeOut" }}
              >
                {save_phase === "saving" ? (

                  <motion.span
                    animate={__reduced_motion ? false : { rotate: 360 }}
                    className="block size-4"
                    transition={{ duration: 0.8, ease: "linear", repeat: Number.POSITIVE_INFINITY }}
                  >
                    <__CentralIcon class_name="v2-inverse-icon size-4" icon_name="loader" />
                  </motion.span>

                ) : (

                  <__CentralIcon class_name="v2-inverse-icon size-4" icon_name={save_phase === "saved" ? "checkmark-2" : "floppy-disk-2"} />

                )}
                <span aria-live="polite">{save_phase === "idle" ? "Save" : save_phase === "saving" ? "Saving" : "Saved"}</span>
              </motion.span>
            </AnimatePresence>
          </motion.button>
        </footer>

      ) : undefined}
      groups={groups}
      layout_id="settings-sections"
      nav_label="Settings sections"
      on_close={close}
      on_navigate={set_page}
      overlay_label="Settings overlay"
      reduced_motion={__reduced_motion}
      title={__page_labels[page]}
    >
      <__SettingsPages
        flush_slider={async () => undefined}
        config_locked={Boolean(visible_patch) || snapshot.save_state === "saving"}
        on_config_loaded={store.install}
        on_hotkey_change={stage_hotkey}
        on_notify={on_notify}
        page={page}
        queue_slider={queue_slider}
        retry={store.retry}
        snapshot={visible_snapshot}
        update={stage_update}
      />
    </__SettingsFrame>

  );

}
