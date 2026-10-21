import { useMemo } from "react";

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
import { get_player_key } from "../../../../lib/players/__roster";
import type {
  player_action,
  player_actions_state,
  player_roster_state,
  server_player_state
} from "../../../../lib/players/__roster";
import { __universal_custom_teams as __UniversalCustomTeams, type universal_custom_team } from "./__custom_teams";

export type player_sort   = "Distance" | "Health" | "Name" | "Team";
export type player_filter = "All" | "Enemy" | "Friends" | "Team";
type character_state = {
  health: number | null;
  humanoid: boolean;
  max_health: number | null;
  rig: string | null;
  root_part: boolean;
  state: string;
};

export type player_home_state = {
  auth_active?: boolean;
  character?: character_state;
  custom_teams?: universal_custom_team[];
  player_actions?: player_actions_state;
  player_roster?: player_roster_state;
  target_generation?: string | null;
};

const __sort_options: readonly player_sort[] = ["Name", "Distance", "Health", "Team"];

const __filter_options: readonly player_filter[] = ["All", "Enemy", "Team", "Friends"];

const __empty_actions: player_actions_state = {

  fling: null,
  fling_error: null,
  fling_sequence: 0,
  fling_status: "",
  spectate: null,
  track: null

};

function roster_message(roster: player_roster_state, load_error: string) {

  if (load_error) return load_error;

  switch (roster.status) {
    case "loading":
      return "Loading the verified player roster.";
    case "unavailable":
      return roster.error || "Player list unavailable.";
    case "error":
      return roster.error || "Player list failed.";
    case "stale":
      return roster.error || "The last player roster is stale.";
    default:
      return "No players match the current search.";
  }

}

function __value({ children, muted = false }: { children: string; muted?: boolean }) {

  return (

    <span
      className={`max-w-80 text-right text-[13px] ${muted ? "text-settings-text-tertiary" : "text-settings-text-secondary"}`}
    >
      {children}
    </span>

  );

}

function __player_entry({
  player,
  selected,
  select
}: {
  player: server_player_state;
  selected: boolean;
  select: () => void;
}) {

  const __initial  = player.display_name.trim().charAt(0).toUpperCase() || "?";
  const __health   = player.health === null || player.health === undefined ? "Waiting" : `${Math.round(player.health)}`;
  const __distance =
    player.distance === null || player.distance === undefined ? "Waiting" : `${Math.round(player.distance)} st`;
  const __team     = player.friend ? "Friend" : player.team_name?.trim() || (player.teammate ? "Team" : "Enemy");

  return (

    <button
      aria-label   = {`Select ${player.display_name}`}
      aria-pressed = {selected}
      className    = {`grid min-h-[66px] w-full cursor-pointer grid-cols-[38px_minmax(0,1fr)_auto] items-center gap-2.5 border-0 border-b border-settings-separator py-2.5 pr-2.5 text-left outline-none last:border-b-0 focus-visible:ring-2 focus-visible:ring-[#478af7] ${selected ? "bg-settings-primary-hover text-settings-text-primary" : "bg-transparent text-settings-text-primary"}`}
      onClick      = {select}
      type         = "button"
    >
      <span className="grid size-[38px] shrink-0 place-items-center overflow-hidden rounded-full border border-settings-border bg-settings-tertiary text-[15px] font-medium text-settings-text-primary">
        {player.avatar_url ? <img alt="" className="size-full object-cover" src={player.avatar_url} /> : __initial}
      </span>
      <span className="min-w-0">
        <span className="block truncate text-[14px] leading-5 font-medium">{player.display_name}</span>
        <span className="block truncate text-[12px] leading-4 text-settings-text-secondary">@{player.name}</span>
      </span>
      <span className="grid grid-cols-3 gap-1 text-right text-[10px] leading-4 text-settings-text-secondary">
        <span>
          Health<br />
          {__health}
        </span>
        <span>
          Distance<br />
          {__distance}
        </span>
        <span>
          Team<br />
          {__team}
        </span>
      </span>
    </button>

  );

}

/**begin player list page */
export function __player_list_page({
  action_failed,
  action_message,
  busy,
  copy,
  filter,
  home,
  load_error,
  on_filter,
  on_search,
  on_sort,
  on_teams_change,
  roster,
  run_action,
  search,
  selected,
  select,
  sort,
  target_generation
}: {
  action_failed: boolean;
  action_message: string;
  busy: boolean;
  copy: (value: string, label: string) => void;
  filter: player_filter;
  home: player_home_state | null;
  load_error: string;
  on_filter: (filter: player_filter) => void;
  on_search: (search: string) => void;
  on_sort: (sort: player_sort) => void;
  on_teams_change: (teams: universal_custom_team[]) => void;
  roster: player_roster_state;
  run_action: (player: server_player_state, action: player_action) => void;
  search: string;
  selected: server_player_state | null;
  select: (key: string) => void;
  sort: player_sort;
  target_generation: string | null;
}) {

  const __Value       = __value;
  const __PlayerEntry = __player_entry;

  const __players = useMemo(() => {

    const __query = search.trim().toLocaleLowerCase();

    return [...roster.players]
      .filter(
        (player) =>
          !__query ||
          player.name.toLocaleLowerCase().includes(__query) ||
          player.display_name.toLocaleLowerCase().includes(__query)
      )
      .filter(
        (player) =>
          filter === "All" ||
          (filter === "Enemy" && !player.teammate) ||
          (filter === "Team" && Boolean(player.teammate)) ||
          (filter === "Friends" && Boolean(player.friend))
      )
      .sort((left, right) => {

        if (sort === "Distance")
          return (left.distance ?? Number.POSITIVE_INFINITY) - (right.distance ?? Number.POSITIVE_INFINITY);
        if (sort === "Health")
          return (left.health ?? Number.POSITIVE_INFINITY) - (right.health ?? Number.POSITIVE_INFINITY);
        if (sort === "Team")
          return (left.team_name ?? (left.teammate ? "Team" : "Enemy")).localeCompare(
            right.team_name ?? (right.teammate ? "Team" : "Enemy")
          );
        return left.display_name.localeCompare(right.display_name) || left.name.localeCompare(right.name);

      });

  }, [filter, roster.players, search, sort]);
  const __actions             = home?.player_actions ?? __empty_actions;
  const __selected_key        = selected ? get_player_key(selected) : null;
  const __spectating          = __selected_key !== null && __actions.spectate === __selected_key;
  const __tracking            = __selected_key !== null && __actions.track === __selected_key;
  const __action_ready        =
    !load_error &&
    roster.status === "ready" &&
    Boolean(
      home?.auth_active &&
      home.target_generation &&
      home.target_generation === target_generation &&
      selected?.player_generation
    ) &&
    !busy;
  const __player_action_ready = __action_ready && !selected?.bot;
  const __fling_busy          = __actions.fling_status === "running" || __actions.fling_status === "cleanup_pending";

  return (

    <>
      <__SettingsGroup label="Browse">
        <__Card>
          <__Row label="Search">
            <input
              aria-label  = "Search players"
              className   = "h-8 w-[218px] rounded-lg border border-settings-border bg-settings-primary px-2.5 text-[13px] text-settings-text-primary outline-none placeholder:text-settings-text-secondary focus-visible:ring-2 focus-visible:ring-[#478af7]"
              onChange    = {(event) => on_search(event.target.value)}
              placeholder = "Name or display name"
              type        = "search"
              value       = {search}
            />
          </__Row>
          <__Row label="Sort">
            <__Select
              label     = "Player sort"
              on_change = {(value) => on_sort(value as player_sort)}
              options   = {__sort_options}
              value     = {sort}
            />
          </__Row>
          <__Row label="Filter">
            <__Select
              label     = "Player filter"
              on_change = {(value) => on_filter(value as player_filter)}
              options   = {__filter_options}
              value     = {filter}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label={`Players (${__players.length})`}>
        <__Card>
          {__players.length > 0 && (load_error || roster.status === "stale") ? (
            <div
              className = "border-b border-settings-separator py-2 pr-3 text-[12px] leading-4 text-v2-warning"
              role      = "status"
            >
              {roster_message(roster, load_error)}
            </div>
          ) : null}
          {__players.length > 0 ? (
            __players.map((player) => {

              const __key     = get_player_key(player);
              const __row_key =
                player.user_id === null && player.player_address
                  ? __key
                  : `${player.player_generation ?? "unknown"}:${__key}`;

              return (

                <__PlayerEntry
                  key      = {__row_key}
                  player   = {player}
                  selected = {__selected_key === __key}
                  select   = {() => select(__key)}
                />

              );

            })
          ) : (
            <div
              className = "grid min-h-[88px] place-items-center pr-3 text-center text-[13px] text-settings-text-secondary"
              role      = "status"
            >
              {roster_message(roster, load_error)}
            </div>
          )}
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Selected Player">
        <__Card>
          <__Row label="Display Name">
            <__Value muted={!selected}>{selected?.display_name ?? "Select a player"}</__Value>
          </__Row>
          <__Row label="Username">
            <__Value muted={!selected}>{selected ? `@${selected.name}` : "Select a player"}</__Value>
          </__Row>
          <__Row label="User ID">
            <__Value muted={!selected?.user_id}>
              {selected?.user_id === null || selected?.user_id === undefined
                ? "Not reported"
                : String(selected.user_id)}
            </__Value>
          </__Row>
          <__Row label="Health">
            <__Value muted={selected?.health === null || selected?.health === undefined}>
              {selected?.health === null || selected?.health === undefined
                ? "Waiting"
                : `${selected.health.toFixed(1)} / ${selected.max_health?.toFixed(1) ?? "?"}`}
            </__Value>
          </__Row>
          <__Row label="Distance">
            <__Value muted={selected?.distance === null || selected?.distance === undefined}>
              {selected?.distance === null || selected?.distance === undefined
                ? "Waiting"
                : `${selected.distance.toFixed(1)} studs`}
            </__Value>
          </__Row>
          <__Row label="Team">
            <__Value muted={!selected}>
              {selected
                ? selected.friend
                  ? "Friend"
                  : selected.team_name?.trim() || (selected.teammate ? "Team" : "Enemy")
                : "Select a player"}
            </__Value>
          </__Row>
          <__Row label="State">
            <__Value muted={!selected}>
              {selected?.life_state
                ? selected.life_state.charAt(0).toUpperCase() + selected.life_state.slice(1)
                : "Select a player"}
            </__Value>
          </__Row>
        </__Card>
        <__Card>
          <__Row
            description={
              selected?.bot
                ? "Training bots only support Teleport."
                : __action_ready
                  ? "Use the selected player."
                  : "Select an available player first."
            }
            label="Spectate"
          >
            <__Toggle
              checked   = {__spectating}
              disabled  = {!__player_action_ready}
              label     = "Spectate selected player"
              on_change = {() => selected && run_action(selected, "spectate")}
            />
          </__Row>
          <__Row
            description={
              selected?.bot
                ? "Training bots only support Teleport."
                : __action_ready
                  ? "Use the selected player."
                  : "Select an available player first."
            }
            label="Highlight"
          >
            <__Toggle
              checked   = {__tracking}
              disabled  = {!__player_action_ready}
              label     = "Highlight selected player"
              on_change = {() => selected && run_action(selected, "track")}
            />
          </__Row>
          <__Row
            description={
              __action_ready
                ? "Move your current character to the selected player."
                : "Select an available player first."
            }
            label="Teleport"
          >
            <__Button
              disabled = {!__action_ready}
              label    = "Teleport to player"
              on_click = {() => selected && run_action(selected, "teleport")}
            />
          </__Row>
          <__Row
            description={
              selected?.bot
                ? "Training bots only support Teleport."
                : __fling_busy
                  ? "The active fling is restoring your exact local position and velocities before another run."
                  : __action_ready
                    ? "Use your locally owned root for a bounded per-frame contact fling, then restore its exact prior state."
                    : "Select an available player first."
            }
            label="Fling"
          >
            <__Button
              disabled = {!__player_action_ready || __fling_busy}
              label    = "Fling player"
              on_click = {() => selected && run_action(selected, "fling")}
              tone     = "danger"
            />
          </__Row>
        </__Card>
        <__Card>
          <__Row
            description = {selected ? "Copies the exact roster username." : "Select a player first."}
            label       = "Copy Username"
          >
            <__Button
              disabled = {!selected}
              label    = "Copy Username"
              on_click = {() => selected && copy(selected.name, "Username")}
            />
          </__Row>
          <__Row
            description={
              selected?.user_id === null || selected?.user_id === undefined
                ? "Select a roster entry with a Roblox user ID."
                : "Copies the exact roster user ID."
            }
            label="Copy User ID"
          >
            <__Button
              disabled = {selected?.user_id === null || selected?.user_id === undefined}
              label    = "Copy User ID"
              on_click={() =>
                selected?.user_id !== null &&
                selected?.user_id !== undefined &&
                copy(String(selected.user_id), "User ID")
              }
            />
          </__Row>
        </__Card>
        {action_message ? (
          <p
            className = {`m-0 px-3 text-[13px] leading-[18px] ${action_failed ? "text-v2-danger" : "text-settings-text-secondary"}`}
            role      = {action_failed ? "alert" : "status"}
          >
            {action_message}
          </p>
        ) : null}
      </__SettingsGroup>
      <__UniversalCustomTeams
        actions_ready     = {__action_ready}
        on_change         = {on_teams_change}
        selected          = {selected}
        target_generation = {target_generation}
        teams             = {home?.custom_teams ?? []}
      />
    </>

  );

}
