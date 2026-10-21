import type { a7omic_notification } from "../../components/feedback/__notifications";
import type { app_state, settings_patch, settings_snapshot, settings_store } from "../../lib/settings/__store";

export type settings_page_id =
  | "about"
  | "client"
  | "configuration"
  | "designsystem"
  | "fflags"
  | "launch"
  | "notifications"
  | "overlay"
  | "performance"
  | "performance_alerts"
  | "performance_runtime"
  | "preferences"
  | "preferences_behavior"
  | "preferences_interface"
  | "preferences_keybinds"
  | "profile"
  | "security";

export type settings_pages_props = {
  config_locked?: boolean;
  flush_slider: () => Promise<void>;
  on_config_loaded?: ((state: app_state) => void) | undefined;
  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  on_notify: (notification?: a7omic_notification) => void;
  page: settings_page_id;
  queue_slider: (patch: settings_patch) => void;
  retry: () => Promise<void>;
  snapshot: settings_snapshot;
  update: settings_store["update"];
};

export type application_page_props = {
  flush_slider: () => Promise<void>;
  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  queue_slider: (patch: settings_patch) => void;
  state: app_state;
  update: settings_store["update"];
};
