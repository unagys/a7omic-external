import { __settings_row as __SettingsRow } from "../../../components/layout/__settings_frame";
import type { app_state } from "../../../lib/settings/__store";

const __connection_labels: Record<app_state["connection"], string> = {

  attached: "Attached",
  error: "Error",
  searching: "Searching",
  stopped: "Stopped"

};

const __profile_labels: Record<app_state["profile_status"], string> = {

  active: "Active",
  error: "Error",
  idle: "Idle",
  switching: "Switching"

};

function format_profile(state: app_state | null) {

  if (!state) return "Unavailable";
  if (state.selected_game !== "violence_district") return "Inactive";
  return __profile_labels[state.profile_status] ?? "Unavailable";

}

function format_target(state: app_state | null) {

  if (!state) return "Unavailable";
  if (state.target_identity_verified === false) return "Unverified";
  if (state.target_identity_verified !== true) return "Unavailable";
  return state.target_version ? `Verified · ${state.target_version}` : "Verified";

}

function format_runtime(state: app_state | null, action_note: string) {

  const __connection = state ? (__connection_labels[state.connection] ?? "Unavailable") : "Unavailable";

  return [format_profile(state), __connection, format_target(state), action_note].join(" · ");

}

/**begin vd runtime status */
export function __vd_runtime_status({ action_note, state }: { action_note: string; state: app_state | null }) {

  return (

    <__SettingsRow description="Read-only profile, target, and current-action receipt" label="Runtime">
      <span className="max-w-[500px] text-right text-[13px] text-settings-text-secondary" role="status">
        {format_runtime(state, action_note)}
      </span>
    </__SettingsRow>

  );

}
