import {
  __settings_button as __Button,
  __settings_collapsible_controls as __BindingControls,
  __settings_keybind as __Keybind,
  __settings_notify as __Notify,
  __settings_select as __Select,
  __settings_slider as __Slider,
  __settings_toggle as __Toggle
} from "../../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../../../components/layout/__settings_frame";
import type {
  bound_feature_settings,
  feature_mode,
  freecam_teleport,
  universal_modifier_settings,
  universal_state,
  universal_utilities_settings
} from "../../../../lib/__universal";
import type { settings_patch } from "../../../../lib/settings/__store";

export type universal_camera_settings = {
  camera_fov: universal_modifier_settings;
  freecam: universal_utilities_settings["freecam"];
};

type props = {
  cancel_teleport: () => void;
  command_available: boolean;
  confirm_teleport: () => void;
  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  review_teleport: () => void;
  runtime: universal_state | null;
  runtime_error: string | null;
  runtime_verified: boolean;
  save: (patch: settings_patch, next: universal_camera_settings, delayed?: boolean) => void;
  settings: universal_camera_settings;
  teleport: freecam_teleport | null;
  teleport_error: string | null;
  teleport_pending: boolean;
};

const __mode_labels: Record<feature_mode, string> = {

  hold: "Hold",
  toggle: "Toggle"

};

function mode_value(label: string) {

  return (Object.entries(__mode_labels).find(([, value]) => value === label)?.[0] ?? "hold") as feature_mode;

}

/**begin universal camera */
export function __universal_camera({
  cancel_teleport,
  command_available,
  confirm_teleport,
  on_hotkey_change,
  review_teleport,
  runtime,
  runtime_error,
  runtime_verified,
  save,
  settings,
  teleport,
  teleport_error,
  teleport_pending
}: props) {

  const { camera_fov, freecam } = settings;
  const __runtime_freecam       = runtime?.freecam;
  const __freecam_available     = !command_available || Boolean(runtime_verified && __runtime_freecam);
  const __freecam_ready         = Boolean(
    runtime_verified && __runtime_freecam?.position && !__runtime_freecam.error && !__runtime_freecam.cleanup_pending
  );
  const __camera_status         = !command_available
    ? "Template preview"
    : (runtime_error ??
      (__runtime_freecam?.error ||
        (__runtime_freecam?.cleanup_pending
          ? "Camera restoration pending"
          : !runtime_verified
            ? "Waiting for a verified runtime receipt"
            : __runtime_freecam?.active
              ? __freecam_ready
                ? "Freecam active"
                : "Waiting for camera"
              : freecam.binding.enabled
                ? "Waiting for Roblox focus"
                : "Camera released")));

  function save_fov(patch: Record<string, unknown>, next: universal_modifier_settings, delayed = false) {

    save({ universal: { player_mods: { camera_fov: patch } } }, { ...settings, camera_fov: next }, delayed);

  }

  function save_freecam(
    patch: Record<string, unknown>,
    next: universal_utilities_settings["freecam"],
    delayed = false
  ) {

    save({ universal: { utilities: { freecam: patch } } }, { ...settings, freecam: next }, delayed);

  }

  function save_binding(patch: Partial<bound_feature_settings>) {

    save_freecam({ binding: patch }, { ...freecam, binding: { ...freecam.binding, ...patch } });

  }

  return (

    <div className="flex min-w-0 flex-col gap-6" data-world-page="camera">
      <__SettingsGroup label="Camera">
        <__Card>
          <__Row tooltip="Restore the original field of view when disabled or detached." label="Camera FOV">
            <div className="flex items-center gap-2">
              <__Slider
                disabled  = {!camera_fov.binding.enabled}
                label     = "Camera FOV value"
                max       = {120}
                min       = {1}
                on_change = {(value) => save_fov({ value }, { ...camera_fov, value }, true)}
                suffix    = "°"
                value     = {camera_fov.value}
              />
              <__Toggle
                checked = {camera_fov.binding.enabled}
                label   = "Camera FOV enabled"
                on_change={(enabled) =>
                  save_fov({ binding: { enabled } }, { ...camera_fov, binding: { ...camera_fov.binding, enabled } })
                }
              />
            </div>
          </__Row>
        </__Card>
      </__SettingsGroup>
      <fieldset aria-label="Freecam controls" className="contents" disabled={!__freecam_available}>
        <__SettingsGroup label="Freecam">
          <__Card>
            <__Row tooltip="Move with WASD and Q/E, hold Shift to boost, and hold right mouse to look." label="Freecam">
              <__BindingControls
                checked   = {freecam.binding.enabled}
                label     = "Freecam"
                on_change = {(enabled) => save_binding({ enabled })}
              >
                <__Notify
                  checked   = {freecam.binding.notify}
                  label     = "Freecam notifications"
                  on_change = {(notify) => save_binding({ notify })}
                />
                <__Select
                  label     = "Freecam activation"
                  on_change = {(value) => save_binding({ mode: mode_value(value) })}
                  options   = {Object.values(__mode_labels)}
                  value     = {__mode_labels[freecam.binding.mode]}
                />
                <__Keybind
                  label="Freecam keybind"
                  on_change={(keybind) =>
                    on_hotkey_change ? on_hotkey_change("freecam", keybind) : save_binding({ keybind })
                  }
                  value={freecam.binding.keybind}
                />
              </__BindingControls>
            </__Row>
            <__Row label="Speed">
              <__Slider
                label     = "Freecam speed"
                max       = {200}
                min       = {1}
                on_change = {(speed) => save_freecam({ speed }, { ...freecam, speed }, true)}
                step      = {1}
                suffix    = " studs/s"
                value     = {freecam.speed}
              />
            </__Row>
            <__Row label="Sensitivity">
              <__Slider
                label     = "Freecam sensitivity"
                max       = {2}
                min       = {0.01}
                on_change = {(sensitivity) => save_freecam({ sensitivity }, { ...freecam, sensitivity }, true)}
                step      = {0.01}
                suffix    = ""
                value     = {freecam.sensitivity}
              />
            </__Row>
            <__Row tooltip="Menu or focus changes restore the camera." label="Status">
              <span className="max-w-80 text-right text-[13px] text-settings-text-secondary" role="status">
                {__camera_status}
              </span>
            </__Row>
            <__Row description="Confirm the destination before moving your character." label="Teleport to Camera">
              <__Button
                disabled = {!command_available || !__freecam_ready || teleport_pending}
                label    = "Review destination"
                on_click = {review_teleport}
              />
            </__Row>
            {teleport ? (
              <__Row
                description = {`X ${teleport.position.x.toFixed(1)} · Y ${teleport.position.y.toFixed(1)} · Z ${teleport.position.z.toFixed(1)}`}
                label       = {teleport.applied ? "Position written and read back" : "Confirm this destination"}
              >
                {!teleport.applied ? (
                  <div className="flex items-center justify-end gap-2">
                    <__Button disabled={teleport_pending} label="Cancel teleport" on_click={cancel_teleport} />
                    <__Button
                      disabled = {!__freecam_ready || teleport_pending}
                      label    = "Confirm teleport"
                      on_click = {confirm_teleport}
                    />
                  </div>
                ) : null}
              </__Row>
            ) : null}
          </__Card>
          {teleport_error ? (
            <p className="m-0 px-3 text-[13px] leading-[18px] text-[#e77777]" role="alert">
              {teleport_error}
            </p>
          ) : null}
        </__SettingsGroup>
      </fieldset>
    </div>

  );

}
