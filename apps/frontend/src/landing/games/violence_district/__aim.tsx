import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { AnimatePresence, motion } from "motion/react";
import {
  __settings_keybind as __SettingsKeybind,
  __settings_select as __SettingsSelect,
  __settings_toggle as __SettingsToggle
} from "../../../components/controls/settings/__controls";
import {
  __settings_card as __SettingsCard,
  __settings_group as __SettingsGroup,
  __settings_row as __SettingsRow
} from "../../../components/layout/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../../../lib/bridge/__bridge";
import type { settings_patch, violence_district_settings } from "../../../lib/settings/__store";
import type { universal_state } from "../../../lib/__universal";

type props = {
  value: violence_district_settings["aim"];
  ready: boolean;
  on_change: (patch: NonNullable<settings_patch["violence_district"]>) => void;
};

const __modes = { off: "Off", assist: "Aim Assist", aimbot: "Aimbot" } as const;

/**begin vd camera aim */
export function __vd_aim({ value, ready, on_change }: props) {

  const [runtime, set_runtime] = useState<universal_state | null>(null);
  const [error, set_error]     = useState<string | null>(null);
  useEffect(() => {

    if (get_runtime_mode() === "template") return;
    let active   = true;
    let received = false;
    let unlisten: (() => void) | undefined;
    function failed(reason: unknown) {

      if (active) set_error(`Runtime unavailable: ${reason instanceof Error ? reason.message : String(reason)}`);

    }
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
      .catch(failed);
    void invoke_backend<universal_state>("get_universal_state")
      .then((state) => {

        if (active && !received) set_runtime(state);

      })
      .catch((reason) => {

        if (!received) failed(reason);

      });
    return () => {

      active = false;
      unlisten?.();

    };

  }, []);
  const enabled       = value.mode !== "off";
  const unbound       = enabled && value.activation === "weapon_aim_keybind" && value.keybind === 0;
  const aim           = runtime?.district_aim;
  const active_status = aim?.status && aim.status !== "Unavailable" ? aim.status : null;
  const status        = !ready
    ? "Select Violence District to activate"
    : !enabled && !value.show_prediction
      ? "Off"
      : unbound
        ? "Set a keybind"
        : (error ?? active_status ?? aim?.reason ?? aim?.status ?? "Waiting for weapon data");
  const weapon        = ready && !error ? runtime?.district_aim?.weapon : null;

  return (

    <__SettingsGroup
      description = "Camera Aim follows the selected target. Supported weapon models can add projectile lead. Release each shot normally."
      label       = "Aim"
    >
      <__SettingsCard>
        <__SettingsRow label="Camera Aim">
          <__SettingsSelect
            label   = "VD Camera Aim"
            options = {Object.values(__modes)}
            value   = {__modes[value.mode]}
            on_change={(label) => {

              const mode = (Object.keys(__modes) as (keyof typeof __modes)[]).find((key) => __modes[key] === label);
              if (mode)
                on_change({
                  aim: { mode },
                  ...(mode !== "off"
                    ? { silent_aim: { binding: { enabled: false } }, combat: { flashlight_assist: false } }
                    : {})
                });

            }}
          />
        </__SettingsRow>
        <AnimatePresence initial={false}>
          {enabled && (
            <motion.div
              key        = "camera"
              initial    = {{ opacity: 0, height: 0 }}
              animate    = {{ opacity: 1, height: "auto" }}
              exit       = {{ opacity: 0, height: 0 }}
              transition = {{ duration: 0.14 }}
              className  = "overflow-hidden"
            >
              <__SettingsRow label="Style">
                <__SettingsSelect
                  label     = "VD Aim style"
                  options   = {["Legit", "Blatant"]}
                  value     = {value.style === "legit" ? "Legit" : "Blatant"}
                  on_change = {(style) => on_change({ aim: { style: style === "Legit" ? "legit" : "blatant" } })}
                />
              </__SettingsRow>
              <__SettingsRow label="Activation">
                <div className="flex items-center justify-end gap-2">
                  <__SettingsSelect
                    label   = "VD Aim activation"
                    options = {["Weapon Aim", "Weapon Aim + Keybind"]}
                    value   = {value.activation === "weapon_aim" ? "Weapon Aim" : "Weapon Aim + Keybind"}
                    on_change={(activation) =>
                      on_change({
                        aim: { activation: activation === "Weapon Aim" ? "weapon_aim" : "weapon_aim_keybind" }
                      })
                    }
                  />
                  {value.activation === "weapon_aim_keybind" && (
                    <__SettingsKeybind
                      label     = "VD Aim hold keybind"
                      value     = {value.keybind}
                      on_change = {(keybind) => on_change({ aim: { keybind } })}
                    />
                  )}
                </div>
              </__SettingsRow>
            </motion.div>
          )}
        </AnimatePresence>
        <__SettingsRow description="Prediction requires a supported weapon trajectory." label="Show Prediction">
          <__SettingsToggle
            label     = "VD Show Prediction"
            checked   = {value.show_prediction}
            on_change = {(show_prediction) => on_change({ aim: { show_prediction } })}
          />
        </__SettingsRow>
        <__SettingsRow label="Weapon">
          <span
            role      = "status"
            title     = {aim?.reason ?? undefined}
            className = "max-w-[400px] text-right text-[13px] text-settings-text-secondary"
          >
            {weapon ? `${weapon} · ${status}` : status}
          </span>
        </__SettingsRow>
      </__SettingsCard>
    </__SettingsGroup>

  );

}
