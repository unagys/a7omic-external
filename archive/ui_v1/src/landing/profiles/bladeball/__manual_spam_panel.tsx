import { __CombatFeaturePanel } from "../../../components/settings/__combat_feature_panel";
import { __Select, type select_option } from "../../../components/controls/__select";
import { __Slider } from "../../../components/controls/__slider";
import type { manual_spam_settings, settings_patch } from "../../../lib/__types";

interface __manual_spam_panel_props {
  patch: (patch: settings_patch) => void;
  settings: manual_spam_settings;
}

const __parry_types: readonly select_option[] = [

  { label: "Keyboard", value: 0 },
  { label: "Mouse", value: 1 },

] as const;

/**begin __manual_spam_panel */
export function __ManualSpamPanel({ patch, settings }: __manual_spam_panel_props) {

  return (

    <__CombatFeaturePanel
      common_configuration={(
        <__Select
          label="Parry Type"
          note="Select the input method for parrying."
          on_change={(value) => patch({ manual_spam: { parry_type: value === 0 ? "keyboard" : "mouse" } })}
          options={__parry_types}
          value={settings.parry_type === "keyboard" ? 0 : 1}
        />
      )}
      configuration={(
        <__Slider
          label="Target CPS"
          max={1000}
          min={1}
          note="Uses the recovered 1,000,000 / CPS period and refreshes the cached rate every 500 ms."
          on_change={(target_cps) => patch({ manual_spam: { target_cps } })}
          suffix=" CPS"
          value={settings.target_cps}
        />
      )}
      description="Manually spam parries while the feature is active."
      enabled={settings.enabled}
      heading="Manual Spam"
      keybind={settings.keybind}
      label="Manual Spam"
      mode={settings.mode}
      notify={settings.notify}
      on_enabled_change={(enabled) => patch({ manual_spam: { enabled } })}
      on_keybind_change={(keybind) => patch({ manual_spam: { keybind } })}
      on_mode_change={(mode) => patch({ manual_spam: { mode } })}
      on_notify_change={(notify) => patch({ manual_spam: { notify } })}
    />

  );

}
