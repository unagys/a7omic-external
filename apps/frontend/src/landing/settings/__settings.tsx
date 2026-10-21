import { AnimatePresence, motion } from "motion/react";
import { useMemo, useState } from "react";

import { __central_icon as __CentralIcon } from "../../components/icons/__central_icon";
import {
  __settings_frame as __SettingsFrame,
  type settings_frame_group
} from "../../components/layout/__settings_frame";
import type { a7omic_notification } from "../../components/feedback/__notifications";
import type { settings_store } from "../../lib/settings/__store";
import { __settings_pages as SettingsPages, type settings_page_id } from "./__settings_pages";
import { use_settings_draft } from "./__use_settings_draft";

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
      { icon: "bubble-alert", id: "performance_alerts", label: "Alerts" }
    ]
  },
  {
    label: "Roblox",
    items: [
      { icon: "gamepad", id: "client", label: "Client" },
      { icon: "flag-2", id: "fflags", label: "FFlags" }
    ]
  },
  {
    label: "Application",
    items: [{ icon: "info-simple", id: "about", label: "About" }]
  }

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
  security: "Security"

};

/**begin settings */
export function __settings({
  hotkey_list_visible,
  manage_store = true,
  on_close,
  on_hotkey_list_change,
  on_notify,
  store: supplied_store
}: settings_props) {

  const [page, set_page] = useState<settings_page_id>("profile");
  const groups           = useMemo(() => __base_nav_groups, []);
  const {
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
  } = use_settings_draft({
    hotkey_list_visible,
    manage_store,
    on_close,
    on_hotkey_list_change,
    on_notify,
    store: supplied_store
  });

  return (

    <__SettingsFrame
      active_id    = {page}
      close_label  = "Close settings"
      dialog_label = "Settings"
      footer={
        visible_patch ? (
          <footer aria-label="Unsaved settings actions" className="pointer-events-auto flex items-center gap-2">
            {save_error ? (
              <span
                aria-live = "polite"
                className = "max-w-[240px] truncate text-[12px] leading-4 text-[#ff8d8d]"
                title     = {save_error}
              >
                {save_error}
              </span>
            ) : null}
            <motion.button
              aria-label = "Undo unsaved settings"
              className  = "flex h-9 cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-full border border-settings-border bg-settings-primary px-3 text-[13px] leading-5 font-medium text-settings-text-primary outline-none hover:border-settings-border-hover hover:bg-settings-primary-hover focus-visible:ring-2 focus-visible:ring-[#478af7] disabled:cursor-not-allowed disabled:opacity-40"
              disabled   = {save_phase !== "idle" || !draft_patch}
              onClick    = {undo}
              transition = {{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
              type       = "button"
              whileTap   = {{ scale: __reduced_motion ? 1 : 0.98 }}
            >
              <__CentralIcon class_name="size-4" icon_name="arrow-rotate-counter-clockwise" />
              <span>Undo</span>
            </motion.button>
            <motion.button
              aria-busy  = {save_phase === "saving"}
              aria-label = {`${save_phase === "idle" ? "Save" : save_phase === "saving" ? "Saving" : "Saved"} settings`}
              className  = "flex h-9 cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-full border border-settings-text-primary bg-settings-text-primary px-3 text-[13px] leading-5 font-medium text-settings-full outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] disabled:cursor-not-allowed"
              disabled   = {save_phase !== "idle" || !draft_patch}
              layout     = "size"
              onClick    = {() => void save()}
              transition = {{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
              type       = "button"
              whileHover = {{ opacity: 0.82 }}
              whileTap   = {{ scale: __reduced_motion ? 1 : 0.98 }}
            >
              <AnimatePresence initial={false} mode="wait">
                <motion.span
                  animate    = {{ opacity: 1, scale: 1, y: 0 }}
                  className  = "flex items-center gap-1.5"
                  exit       = {{ opacity: 0, scale: __reduced_motion ? 1 : 0.96, y: __reduced_motion ? 0 : -2 }}
                  initial    = {{ opacity: 0, scale: __reduced_motion ? 1 : 0.96, y: __reduced_motion ? 0 : 2 }}
                  key        = {save_phase}
                  transition = {{ duration: __reduced_motion ? 0 : 0.14, ease: "easeOut" }}
                >
                  {save_phase === "saving" ? (
                    <motion.span
                      animate    = {__reduced_motion ? false : { rotate: 360 }}
                      className  = "block size-4"
                      transition = {{ duration: 0.8, ease: "linear", repeat: Number.POSITIVE_INFINITY }}
                    >
                      <__CentralIcon class_name="v2-inverse-icon size-4" icon_name="loader" />
                    </motion.span>
                  ) : (
                    <__CentralIcon
                      class_name = "v2-inverse-icon size-4"
                      icon_name  = {save_phase === "saved" ? "checkmark-2" : "floppy-disk-2"}
                    />
                  )}
                  <span aria-live="polite">
                    {save_phase === "idle" ? "Save" : save_phase === "saving" ? "Saving" : "Saved"}
                  </span>
                </motion.span>
              </AnimatePresence>
            </motion.button>
          </footer>
        ) : undefined
      }
      groups         = {groups}
      layout_id      = "settings-sections"
      nav_label      = "Settings sections"
      on_close       = {close}
      on_navigate    = {set_page}
      overlay_label  = "Settings overlay"
      reduced_motion = {__reduced_motion}
      title          = {__page_labels[page]}
    >
      <SettingsPages
        flush_slider     = {async () => undefined}
        config_locked    = {Boolean(visible_patch) || snapshot.save_state === "saving"}
        on_config_loaded = {store.install}
        on_hotkey_change = {stage_hotkey}
        on_notify        = {on_notify}
        page             = {page}
        queue_slider     = {queue_slider}
        retry            = {store.retry}
        snapshot         = {visible_snapshot}
        update           = {stage_update}
      />
    </__SettingsFrame>

  );

}
