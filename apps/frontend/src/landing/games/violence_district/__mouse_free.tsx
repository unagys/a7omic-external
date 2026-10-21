import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  __settings_keybind as __SettingsKeybind,
  __settings_notify as __SettingsNotify,
  __settings_select as __SettingsSelect,
  __settings_toggle as __SettingsToggle
} from "../../../components/controls/settings/__controls";
import { __settings_row as __SettingsRow } from "../../../components/layout/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../../../lib/bridge/__bridge";
import type { bound_feature_settings, universal_state } from "../../../lib/__universal";

type props = {
  value: bound_feature_settings;
  ready: boolean;
  on_change: (patch: Partial<bound_feature_settings>) => void;
};

/**begin vd mouse free */
export function __vd_mouse_free({ value, ready, on_change }: props) {

  const [runtime, set_runtime] = useState<universal_state | null>(null);
  const [error, set_error]     = useState<string | null>(null);
  useEffect(() => {

    if (get_runtime_mode() === "template") return;
    let active   = true;
    let received = false;
    let unlisten: (() => void) | undefined;
    void listen<universal_state>("app://universal-state", (event) => {

      received = true;
      if (active) {
        set_runtime(event.payload);
        set_error(null);
      }

    })
      .then((stop) => {

        if (active) unlisten = stop;
        else stop();

      })
      .catch((cause) => {

        if (active) set_error(String(cause));

      });
    void invoke_backend<universal_state>("get_universal_state")
      .then((state) => {

        if (active && !received) set_runtime(state);

      })
      .catch((cause) => {

        if (active && !received) set_error(String(cause));

      });
    return () => {

      active = false;
      unlisten?.();

    };

  }, []);
  const cursor = runtime?.mouse_free;
  const status =
    cursor?.error ??
    error ??
    (!ready
      ? "Select Violence District to activate"
      : !value.enabled
        ? cursor?.released
          ? "Restoring cursor"
          : "Disabled"
        : !cursor
          ? "Waiting for cursor state"
          : cursor.released
            ? cursor.visible
              ? "Cursor free"
              : "Waiting for cursor visibility"
            : "Cursor control paused");

  return (

    <>
      <__SettingsRow label="Mouse Free" description="Release the cursor. Hold the right mouse button to look around.">
        <div aria-label="VD Mouse Free binding controls" className="flex items-center justify-end gap-2">
          <__SettingsNotify
            checked   = {value.notify}
            label     = "VD Mouse Free notifications"
            on_change = {(notify) => on_change({ notify })}
          />
          <__SettingsSelect
            label     = "VD Mouse Free activation"
            options   = {["Toggle", "Hold"]}
            value     = {value.mode === "hold" ? "Hold" : "Toggle"}
            on_change = {(mode) => on_change({ mode: mode === "Hold" ? "hold" : "toggle" })}
          />
          <__SettingsKeybind
            label     = "VD Mouse Free keybind"
            value     = {value.keybind}
            on_change = {(keybind) => on_change({ keybind })}
          />
          <__SettingsToggle
            label     = "VD Mouse Free enabled"
            checked   = {value.enabled}
            on_change = {(enabled) => on_change({ enabled })}
          />
        </div>
      </__SettingsRow>
      <__SettingsRow label="Mouse Free Status">
        <span className="max-w-[400px] text-right text-[13px] text-settings-text-secondary" role="status">
          {status}
        </span>
      </__SettingsRow>
    </>

  );

}
