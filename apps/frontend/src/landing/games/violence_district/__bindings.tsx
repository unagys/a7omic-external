import {
  __settings_keybind as __SettingsKeybind,
  __settings_select as __SettingsSelect,
  __settings_slider as __SettingsSlider,
  __settings_toggle as __SettingsToggle
} from "../../../components/controls/settings/__controls";
import { __settings_row as __SettingsRow } from "../../../components/layout/__settings_frame";
import {
  __vd_action_labels,
  __vd_binding_defaults,
  type vd_action,
  type vd_binding,
  type vd_bindings
} from "../../../lib/settings/__vd_bindings";

const __modes = {

  prompt: "Automatic",
  press: "Press",
  hold: "Hold",
  timed: "Timed Hold"

} as const;

type props = {
  action: vd_action;
  checked: boolean;
  label: string;
  note?: string;
  value: vd_bindings;
  runtime_required?: boolean;
  runtime_ready?: boolean;
  on_change: (enabled: boolean) => void;
  on_binding: (action: vd_action, patch: Partial<vd_binding>) => void;
};

/**begin vd action bindings */
export function __vd_bindings({
  action,
  checked,
  label,
  note,
  value,
  runtime_required = false,
  runtime_ready = true,
  on_change,
  on_binding
}: props) {

  const __binding  = value[action] ?? __vd_binding_defaults[action];
  const __action   = __vd_action_labels[action];
  const __disabled = runtime_required && !runtime_ready;

  return (

    <>
      <__SettingsRow {...(note ? { description: note } : {})} label={label}>
        <div aria-label={`Violence District ${label} binding controls`} className="flex items-center justify-end gap-2">
          <__SettingsSelect
            label={`Violence District ${__action} input mode`}
            on_change={(label) => {

              const mode = (Object.keys(__modes) as vd_binding["mode"][]).find((item) => __modes[item] === label);
              if (mode) on_binding(action, mode === "prompt" ? { key: 0, mode } : { mode });

            }}
            options = {Object.values(__modes)}
            value   = {__modes[__binding.mode]}
          />
          <__SettingsKeybind
            label     = {`Violence District ${__action} Key`}
            on_change = {(key) => on_binding(action, { key })}
            value     = {__binding.key}
          />
          <__SettingsToggle
            checked   = {checked}
            disabled  = {__disabled}
            label     = {`Violence District ${label}`}
            on_change = {on_change}
          />
        </div>
      </__SettingsRow>
      {__binding.mode === "timed" ? (
        <__SettingsRow
          description = "Your input duration, not a recovered weapon cooldown"
          label       = {`${label} Hold Duration`}
        >
          <__SettingsSlider
            label     = {`Violence District ${__action} hold duration`}
            max       = {10000}
            min       = {15}
            on_change = {(hold_ms) => on_binding(action, { hold_ms })}
            step      = {5}
            suffix    = " ms"
            value     = {__binding.hold_ms}
          />
        </__SettingsRow>
      ) : null}
    </>

  );

}
