import { __settings_toggle as __Toggle } from "../../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __SettingRow
} from "../../../../components/layout/__settings_frame";
import type { player_mods_state } from "../../../../lib/settings/__store";

const __status_labels: Record<string, string> = {

  already_hidden: "Already hidden",
  disabled: "Disabled",
  error: "Apply or restore failed",
  overridden: "Changed by game",
  waiting_for_head: "Waiting for character",
  write_confirmed: "Visibility write confirmed"

};

type props = {
  attached: boolean;
  disabled: boolean;
  headless: boolean;
  on_change: (headless: boolean) => void;
  state: player_mods_state["avatar_visuals"];
};

/**begin universal avatar */
export function __universal_avatar({ attached, disabled, headless, on_change, state }: props) {

  const status = !attached
    ? "Not attached"
    : (__status_labels[state?.status ?? ""] ?? (headless ? "Waiting for character" : "Disabled"));

  return (

    <div className="flex min-w-0 flex-col gap-6" data-visual-page="avatar">
      <__SettingsGroup label="Local appearance">
        <__Card>
          <__SettingRow
            description = "Experimental. Restores the original head visibility when disabled."
            label       = "Headless"
          >
            <__Toggle checked={headless} disabled={disabled} label="Headless" on_change={on_change} />
          </__SettingRow>
          <__SettingRow
            description = "A confirmed write still requires visual verification in the target."
            label       = "Headless status"
          >
            <span aria-live="polite" className="text-[13px] text-settings-text-secondary">
              {status}
            </span>
          </__SettingRow>
        </__Card>
        {state?.last_error && (
          <p className="m-0 text-[13px] text-settings-text-secondary" role="alert">
            {state.last_error}
          </p>
        )}
        <p className="m-0 text-[13px] text-settings-text-secondary">
          Face decals and accessories may remain visible. This setting does not change your account avatar.</p>
      </__SettingsGroup>
      <__SettingsGroup label="Unavailable">
        <__Card>
          <__SettingRow description="Exact leg replacement requires a verified mesh refresh path." label="Korblox">
            <span className="text-[13px] text-settings-text-secondary">Unavailable</span>
          </__SettingRow>
          <__SettingRow
            description = "Full avatar replacement requires verified asset and rig updates."
            label       = "Avatar Changer"
          >
            <span className="text-[13px] text-settings-text-secondary">Unavailable</span>
          </__SettingRow>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
