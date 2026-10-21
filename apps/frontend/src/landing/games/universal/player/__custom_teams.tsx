import { useEffect, useMemo, useState } from "react";

import {
  __settings_button as __Button,
  __settings_select as __Select,
  __settings_toggle as __Toggle
} from "../../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../../../components/layout/__settings_frame";
import { invoke_backend } from "../../../../lib/bridge/__bridge";

export type universal_custom_team_member = {
  bot: boolean;
  name: string;
  user_id: number | null;
};

export type universal_custom_team = {
  allied: boolean;
  id: string;
  members: universal_custom_team_member[];
  name: string;
};

type player = {
  display_name: string;
  name: string;
  player_generation?: string;
  user_id: number | null;
};

type props = {
  actions_ready: boolean;
  on_change: (teams: universal_custom_team[]) => void;
  selected: player | null;
  target_generation: string | null;
  teams: universal_custom_team[];
};

function member_matches(member: universal_custom_team_member, selected: player) {

  return member.user_id === selected.user_id && member.name === selected.name;

}

/**begin universal custom teams */
export function __universal_custom_teams({ actions_ready, on_change, selected, target_generation, teams }: props) {

  const [allied, set_allied]               = useState(true);
  const [busy, set_busy]                   = useState(false);
  const [name, set_name]                   = useState("");
  const [selected_id, set_selected_id]     = useState<string | null>(null);
  const [status, set_status]               = useState<string | null>(null);
  const [status_failed, set_status_failed] = useState(false);
  const __team                             = teams.find((team) => team.id === selected_id) ?? null;
  const __member_team                      = useMemo(
    () =>
      selected ? (teams.find((team) => team.members.some((member) => member_matches(member, selected))) ?? null) : null,
    [selected, teams]
  );
  const __assigned                         = Boolean(__team && selected && __team.members.some((member) => member_matches(member, selected)));

  useEffect(() => {

    if (selected_id && !teams.some((team) => team.id === selected_id)) set_selected_id(null);

  }, [selected_id, teams]);

  useEffect(() => {

    set_name(__team?.name ?? "");
    set_allied(__team?.allied ?? true);
    set_status(null);
    set_status_failed(false);

  }, [__team?.allied, __team?.id, __team?.name]);

  async function save_team(team_id: string | null) {

    if (busy || !name.trim()) return;
    set_busy(true);
    set_status(null);
    set_status_failed(false);
    try {
      const team = await invoke_backend<universal_custom_team>("save_v2_custom_team", {
        allied,
        name,
        teamId: team_id
      });
      const next = team_id ? teams.map((current) => (current.id === team.id ? team : current)) : [...teams, team];

      on_change(next);
      set_selected_id(team.id);
      set_status(team_id ? "Custom team saved." : "Custom team created.");
    } catch (error) {
      set_status(error instanceof Error ? error.message : String(error));
      set_status_failed(true);
    } finally {
      set_busy(false);
    }

  }

  async function delete_team() {

    if (busy || !__team) return;
    set_busy(true);
    set_status(null);
    set_status_failed(false);
    try {
      const next = await invoke_backend<universal_custom_team[]>("delete_v2_custom_team", { teamId: __team.id });

      on_change(next);
      set_selected_id(null);
      set_status("Custom team deleted.");
    } catch (error) {
      set_status(error instanceof Error ? error.message : String(error));
      set_status_failed(true);
    } finally {
      set_busy(false);
    }

  }

  async function set_member(enabled: boolean) {

    if (busy || !__team || !selected || !selected.player_generation || !target_generation || !actions_ready) return;
    set_busy(true);
    set_status(null);
    set_status_failed(false);
    try {
      const next = await invoke_backend<universal_custom_team[]>("set_v2_custom_team_member", {
        enabled,
        player: {
          name: selected.name,
          player_generation: selected.player_generation,
          target_generation,
          user_id: selected.user_id
        },
        teamId: __team.id
      });

      on_change(next);
      set_status(
        enabled ? `@${selected.name} assigned to ${__team.name}.` : `@${selected.name} removed from ${__team.name}.`
      );
    } catch (error) {
      set_status(error instanceof Error ? error.message : String(error));
      set_status_failed(true);
    } finally {
      set_busy(false);
    }

  }

  return (

    <__SettingsGroup label="Custom Teams">
      <__Card>
        <__Row label="Team">
          <__Select
            label     = "Custom team"
            on_change = {(value) => set_selected_id(teams.find((team) => team.name === value)?.id ?? null)}
            options   = {["New Team", ...teams.map((team) => team.name)]}
            value     = {__team?.name ?? "New Team"}
          />
        </__Row>
        <__Row label="Name">
          <input
            aria-label  = "Custom team name"
            className   = "h-8 w-[218px] rounded-lg border border-settings-border bg-settings-primary px-2.5 text-[13px] text-settings-text-primary outline-none placeholder:text-settings-text-secondary focus-visible:ring-2 focus-visible:ring-[#478af7]"
            maxLength   = {32}
            onChange    = {(event) => set_name(event.target.value)}
            placeholder = "Team name"
            value       = {name}
          />
        </__Row>
        <__Row
          description = "Allied members are excluded by team-aware combat and rendered with ally styling."
          label       = "Allied"
        >
          <__Toggle checked={allied} label="Custom team allied" on_change={set_allied} />
        </__Row>
        <__Row label={__team ? "Save Team" : "Create Team"}>
          <__Button
            disabled = {busy || !name.trim() || (!__team && teams.length >= 16)}
            label    = {busy ? "Saving…" : __team ? "Save team" : "Create team"}
            on_click = {() => void save_team(__team?.id ?? null)}
          />
        </__Row>
        {__team ? (
          <__Row label="Delete Team">
            <__Button disabled={busy} label="Delete team" on_click={() => void delete_team()} tone="danger" />
          </__Row>
        ) : null}
      </__Card>
      {__team ? (
        <__Card>
          <__Row label="Members">
            <span className="max-w-80 text-right text-[13px] text-settings-text-secondary">
              {__team.members.length ? __team.members.map((member) => `@${member.name}`).join(", ") : "No members"}
            </span>
          </__Row>
          <__Row
            description={
              selected
                ? __member_team && __member_team.id !== __team.id
                  ? `Moves @${selected.name} from ${__member_team.name}.`
                  : `Assign @${selected.name} to this team.`
                : "Select a player above first."
            }
            label="Selected Player"
          >
            <__Toggle
              checked   = {__assigned}
              disabled  = {!actions_ready || !selected?.player_generation || busy}
              label     = "Selected player custom team membership"
              on_change = {(enabled) => void set_member(enabled)}
            />
          </__Row>
        </__Card>
      ) : null}
      {status ? (
        <p
          className = {`m-0 px-3 text-[13px] leading-[18px] ${status_failed ? "text-v2-danger" : "text-settings-text-secondary"}`}
          role      = {status_failed ? "alert" : "status"}
        >
          {status}
        </p>
      ) : null}
    </__SettingsGroup>

  );

}
