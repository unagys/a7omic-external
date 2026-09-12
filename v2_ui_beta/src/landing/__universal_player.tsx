import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";

import {
  __SettingsButton as __Button,
  __SettingsKeybind as __Keybind,
  __SettingsNotice as __Notice,
  __SettingsNotify as __Notify,
  __SettingsSelect as __Select,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __Row,
} from "../components/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../lib/__bridge";
import type { player_mods_state, settings_patch, settings_snapshot, settings_store } from "../lib/__settings_state";
import {
  __universal_defaults,
  type bound_feature_settings,
  type feature_mode,
  type universal_player_mods_settings,
} from "../lib/__universal";

export type universal_player_page =
  | "universal_movement"
  | "universal_character"
  | "universal_player_list";

type movement_mod_key = "fly" | "jump_power" | "noclip" | "walkspeed";
type valued_movement_mod_key = Exclude<movement_mod_key, "noclip">;
type player_sort = "Distance" | "Health" | "Name" | "Team";
type player_filter = "All" | "Enemy" | "Friends" | "Team";
type player_action = "spectate" | "track";

type player_action_state = {

  spectate: string | null;
  track: string | null;

};

type server_player_state = {

  avatar_url: string | null;
  distance?: number | null;
  display_name: string;
  friend?: boolean;
  health?: number | null;
  life_state?: string;
  max_health?: number | null;
  name: string;
  player_generation?: string;
  team_name?: string | null;
  teammate?: boolean;
  user_id: number | null;

};

type character_state = {

  health: number | null;
  humanoid: boolean;
  max_health: number | null;
  rig: string | null;
  root_part: boolean;
  state: string;

};

type player_roster_state = {

  error: string | null;
  generation: number;
  players: readonly server_player_state[];
  status: "empty" | "error" | "loading" | "ready" | "stale" | "unavailable";
  updated_at_ms: number | null;

};

type player_home_state = {

  auth_active?: boolean;
  character?: character_state;
  player_actions?: player_action_state;
  player_roster?: player_roster_state;
  target_generation?: string | null;

};

const __mode_labels: Record<feature_mode, string> = {

  hold: "Hold",
  toggle: "Toggle",

};

const __sort_options: readonly player_sort[] = [

  "Name",
  "Distance",
  "Health",
  "Team",

];

const __filter_options: readonly player_filter[] = [

  "All",
  "Enemy",
  "Team",
  "Friends",

];

const __empty_actions: player_action_state = {

  spectate: null,
  track: null,

};

const __loading_roster: player_roster_state = {

  error: null,
  generation: 0,
  players: [],
  status: "loading",
  updated_at_ms: null,

};

const __empty_snapshot: settings_snapshot = {

  error: null,
  loading: false,
  pending_fields: [],
  revision: 0,
  save_state: "idle",
  state: null,

};

function empty_subscribe() {

  return () => undefined;

}

function empty_snapshot() {

  return __empty_snapshot;

}

function option_value(label: string) {

  return (Object.entries(__mode_labels).find(([, value]) => value === label)?.[0] ?? "hold") as feature_mode;

}

function applied_status(enabled: boolean, applied: boolean, state: player_mods_state | undefined) {

  if (state?.last_error) return state.last_error;
  if (enabled) return applied ? "Applied and verified" : "Waiting for Roblox focus and a verified write";
  if (applied) return "Waiting for a verified restore";

  return "Restored";

}

function get_player_key(player: server_player_state) {

  return player.user_id === null ? player.name : String(player.user_id);

}

function roster_message(roster: player_roster_state, load_error: string) {

  if (load_error) return load_error;

  switch (roster.status) {

    case "loading": return "Loading the verified player roster.";
    case "unavailable": return roster.error || "Player list unavailable.";
    case "error": return roster.error || "Player list failed.";
    case "stale": return roster.error || "The last player roster is stale.";
    default: return "No players match the current search.";

  }

}

function __Value({ children, muted = false }: { children: string; muted?: boolean }) {

  return <span className={`max-w-80 text-right text-[13px] ${muted ? "text-white/38" : "text-white/55"}`}>{children}</span>;

}

function __BindingRows({ binding, feature, on_change, on_keybind }: {

  binding: bound_feature_settings;
  feature: string;
  on_change: (patch: Partial<bound_feature_settings>) => void;
  on_keybind: (keybind: number) => void;

}) {

  return (

    <__Row label={feature}>
      <div aria-label={`${feature} shortcut controls`} className="flex items-center justify-end gap-2">
        <__Notify checked={binding.notify} label={`${feature} notifications`} on_change={(notify) => on_change({ notify })} />
        <__Select label={`${feature} activation`} on_change={(value) => on_change({ mode: option_value(value) })} options={Object.values(__mode_labels)} value={__mode_labels[binding.mode]} />
        <__Keybind label={`${feature} keybind`} on_change={on_keybind} value={binding.keybind} />
        <__Toggle checked={binding.enabled} label={`${feature} enabled`} on_change={(enabled) => on_change({ enabled })} />
      </div>
    </__Row>

  );

}

function __MovementPage({ available, on_binding, on_keybind, on_restore, on_value, runtime, settings }: {

  available: boolean;
  on_binding: (key: movement_mod_key, binding: Partial<bound_feature_settings>) => void;
  on_keybind: (key: movement_mod_key, keybind: number) => void;
  on_restore: () => void;
  on_value: (key: valued_movement_mod_key, value: number) => void;
  runtime: player_mods_state | undefined;
  settings: universal_player_mods_settings;

}) {

  const __mode              = get_runtime_mode();
  const __restore_available = settings.walkspeed.binding.enabled
    || settings.jump_power.binding.enabled
    || settings.fly.binding.enabled
    || settings.noclip.enabled;

  return (

    <fieldset aria-label="Universal movement controls" className="contents" disabled={!available}>
      <__SettingsGroup label="Ground">
        <__Card>
          <__BindingRows binding={settings.walkspeed.binding} feature="Speed" on_change={(binding) => on_binding("walkspeed", binding)} on_keybind={(keybind) => on_keybind("walkspeed", keybind)} />
          <__Row label="Speed value"><__Slider label="Speed value" max={500} min={0} on_change={(value) => on_value("walkspeed", value)} step={1} suffix=" studs/s" value={settings.walkspeed.value} /></__Row>
          <__Row label="Status"><__Value>{__mode === "template" ? "Template preview" : applied_status(settings.walkspeed.binding.enabled, runtime?.walkspeed_applied ?? false, runtime)}</__Value></__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Jump">
        <__Card>
          <__BindingRows binding={settings.jump_power.binding} feature="Jump Power" on_change={(binding) => on_binding("jump_power", binding)} on_keybind={(keybind) => on_keybind("jump_power", keybind)} />
          <__Row label="Jump Power value"><__Slider label="Jump Power value" max={500} min={0} on_change={(value) => on_value("jump_power", value)} step={1} suffix="" value={settings.jump_power.value} /></__Row>
          <__Row label="Status"><__Value>{__mode === "template" ? "Template preview" : applied_status(settings.jump_power.binding.enabled, runtime?.jump_power_applied ?? false, runtime)}</__Value></__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Air">
        <__Card>
          <__BindingRows binding={settings.fly.binding} feature="Fly" on_change={(binding) => on_binding("fly", binding)} on_keybind={(keybind) => on_keybind("fly", keybind)} />
          <__Row label="Fly speed"><__Slider label="Fly speed" max={500} min={1} on_change={(value) => on_value("fly", value)} step={1} suffix=" studs/s" value={settings.fly.value} /></__Row>
          <__Row label="Status"><__Value>{__mode === "template" ? "Template preview" : applied_status(settings.fly.binding.enabled, runtime?.fly_applied ?? false, runtime)}</__Value></__Row>
        </__Card>
        <__Card>
          <__BindingRows binding={settings.noclip} feature="Noclip" on_change={(binding) => on_binding("noclip", binding)} on_keybind={(keybind) => on_keybind("noclip", keybind)} />
          <__Row label="Status"><__Value>{__mode === "template" ? "Template preview" : applied_status(settings.noclip.enabled, runtime?.noclip_applied ?? false, runtime)}</__Value></__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Recovery">
        <__Card>
          <__Row description="Disables Speed, Jump Power, Fly, and Noclip in one saved update." label="Restore Movement"><__Button disabled={!__restore_available} label="Restore Movement" on_click={on_restore} /></__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Runtime">
        <__Card>
          <__Row description="Applied fields only become true after their writes succeed." label="Runtime state"><__Value>{__mode === "template" ? "Template preview" : runtime?.status || "Waiting"}</__Value></__Row>
          <__Row label="Verified writes"><__Value>{String(runtime?.writes ?? 0)}</__Value></__Row>
        </__Card>
      </__SettingsGroup>
    </fieldset>

  );

}

function __CharacterPage({ character, loading }: { character: character_state | undefined; loading: boolean }) {

  const __state = character?.state === "detached"
    ? "Waiting for a verified player snapshot"
    : character?.state
      ? character.state.charAt(0).toUpperCase() + character.state.slice(1)
      : loading ? "Loading" : "Waiting";

  return (

    <__SettingsGroup label="Live Character">
      <__Card>
        <__Row label="Character Rig"><__Value muted={!character?.rig}>{character?.rig ?? "Waiting"}</__Value></__Row>
        <__Row label="Humanoid"><__Value muted={!character?.humanoid}>{character?.humanoid ? "Resolved" : "Waiting"}</__Value></__Row>
        <__Row label="Root Part"><__Value muted={!character?.root_part}>{character?.root_part ? "Resolved" : "Waiting"}</__Value></__Row>
        <__Row label="Health"><__Value muted={character?.health === null || character?.health === undefined}>{character?.health === null || character?.health === undefined ? "Waiting" : character.health.toFixed(1)}</__Value></__Row>
        <__Row label="Max Health"><__Value muted={character?.max_health === null || character?.max_health === undefined}>{character?.max_health === null || character?.max_health === undefined ? "Waiting" : character.max_health.toFixed(1)}</__Value></__Row>
        <__Row label="Character State"><__Value muted={!character || character.state === "detached"}>{__state}</__Value></__Row>
      </__Card>
    </__SettingsGroup>

  );

}

function __PlayerEntry({ player, selected, select }: { player: server_player_state; selected: boolean; select: () => void }) {

  const __initial = player.display_name.trim().charAt(0).toUpperCase() || "?";
  const __health  = player.health === null || player.health === undefined ? "Waiting" : `${Math.round(player.health)}`;
  const __distance = player.distance === null || player.distance === undefined ? "Waiting" : `${Math.round(player.distance)} st`;
  const __team = player.friend ? "Friend" : player.team_name?.trim() || (player.teammate ? "Team" : "Enemy");

  return (

    <button
      aria-label={`Select ${player.display_name}`}
      aria-pressed={selected}
      className={`grid min-h-[66px] w-full cursor-pointer grid-cols-[38px_minmax(0,1fr)_auto] items-center gap-2.5 border-0 border-b border-settings-separator bg-transparent py-2.5 pr-2.5 text-left outline-none last:border-b-0 focus-visible:ring-2 focus-visible:ring-[#478af7] ${selected ? "text-white" : "text-white/72"}`}
      onClick={select}
      type="button"
    >
      <span className="grid size-[38px] shrink-0 place-items-center overflow-hidden rounded-full border border-white/10 bg-settings-tertiary text-[15px] font-medium text-white/65">
        {player.avatar_url ? <img alt="" className="size-full object-cover" src={player.avatar_url} /> : __initial}
      </span>
      <span className="min-w-0">
        <span className="block truncate text-[14px] leading-5 font-medium">{player.display_name}</span>
        <span className="block truncate text-[12px] leading-4 text-white/38">@{player.name}</span>
      </span>
      <span className="grid grid-cols-3 gap-1 text-right text-[10px] leading-4 text-white/35">
        <span>Health<br />{__health}</span>
        <span>Distance<br />{__distance}</span>
        <span>Team<br />{__team}</span>
      </span>
    </button>

  );

}

function __PlayerListPage({ action_failed, action_message, busy, copy, filter, home, load_error, on_filter, on_search, on_sort, roster, run_action, search, selected, select, sort, target_generation }: {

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
  roster: player_roster_state;
  run_action: (player: server_player_state, action: player_action) => void;
  search: string;
  selected: server_player_state | null;
  select: (key: string) => void;
  sort: player_sort;
  target_generation: string | null;

}) {

  const __players = useMemo(() => {

    const __query = search.trim().toLocaleLowerCase();

    return [...roster.players]
      .filter((player) => !__query || player.name.toLocaleLowerCase().includes(__query) || player.display_name.toLocaleLowerCase().includes(__query))
      .filter((player) => filter === "All"
        || (filter === "Enemy" && !player.teammate)
        || (filter === "Team" && Boolean(player.teammate))
        || (filter === "Friends" && Boolean(player.friend)))
      .sort((left, right) => {

        if (sort === "Distance") return (left.distance ?? Number.POSITIVE_INFINITY) - (right.distance ?? Number.POSITIVE_INFINITY);
        if (sort === "Health") return (left.health ?? Number.POSITIVE_INFINITY) - (right.health ?? Number.POSITIVE_INFINITY);
        if (sort === "Team") return (left.team_name ?? (left.teammate ? "Team" : "Enemy")).localeCompare(right.team_name ?? (right.teammate ? "Team" : "Enemy"));
        return left.display_name.localeCompare(right.display_name) || left.name.localeCompare(right.name);

      });

  }, [filter, roster.players, search, sort]);
  const __actions            = home?.player_actions ?? __empty_actions;
  const __selected_key       = selected ? get_player_key(selected) : null;
  const __spectating         = __selected_key !== null && __actions.spectate === __selected_key;
  const __tracking           = __selected_key !== null && __actions.track === __selected_key;
  const __action_ready       = !load_error && roster.status === "ready" && Boolean(home?.auth_active && home.target_generation && home.target_generation === target_generation && selected?.player_generation) && !busy;

  return (

    <>
      <__SettingsGroup label="Browse">
        <__Card>
          <__Row label="Search">
            <input
              aria-label="Search players"
              className="h-8 w-[218px] rounded-lg border border-settings-border bg-settings-primary px-2.5 text-[13px] text-settings-text-primary outline-none placeholder:text-settings-text-secondary focus-visible:ring-2 focus-visible:ring-[#478af7]"
              onChange={(event) => on_search(event.target.value)}
              placeholder="Name or display name"
              type="search"
              value={search}
            />
          </__Row>
          <__Row label="Sort">
            <__Select
              label="Player sort"
              on_change={(value) => on_sort(value as player_sort)}
              options={__sort_options}
              value={sort}
            />
          </__Row>
          <__Row label="Filter">
            <__Select
              label="Player filter"
              on_change={(value) => on_filter(value as player_filter)}
              options={__filter_options}
              value={filter}
            />
          </__Row>
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label={`Players (${__players.length})`}>
        <__Card>
          {__players.length > 0 && (load_error || roster.status === "stale") ? <div className="border-b border-settings-separator py-2 pr-3 text-[12px] leading-4 text-amber-100/60" role="status">{roster_message(roster, load_error)}</div> : null}
          {__players.length > 0 ? __players.map((player) => {

            const __key = get_player_key(player);

            return <__PlayerEntry key={`${player.player_generation ?? "unknown"}:${__key}`} player={player} selected={__selected_key === __key} select={() => select(__key)} />;

          }) : <div className="grid min-h-[88px] place-items-center pr-3 text-center text-[13px] text-white/38" role="status">{roster_message(roster, load_error)}</div>}
        </__Card>
      </__SettingsGroup>

      <__SettingsGroup label="Selected Player">
        <__Card>
          <__Row label="Display Name"><__Value muted={!selected}>{selected?.display_name ?? "Select a player"}</__Value></__Row>
          <__Row label="Username"><__Value muted={!selected}>{selected ? `@${selected.name}` : "Select a player"}</__Value></__Row>
          <__Row label="User ID"><__Value muted={!selected?.user_id}>{selected?.user_id === null || selected?.user_id === undefined ? "Not reported" : String(selected.user_id)}</__Value></__Row>
          <__Row label="Health"><__Value muted={selected?.health === null || selected?.health === undefined}>{selected?.health === null || selected?.health === undefined ? "Waiting" : `${selected.health.toFixed(1)} / ${selected.max_health?.toFixed(1) ?? "?"}`}</__Value></__Row>
          <__Row label="Distance"><__Value muted={selected?.distance === null || selected?.distance === undefined}>{selected?.distance === null || selected?.distance === undefined ? "Waiting" : `${selected.distance.toFixed(1)} studs`}</__Value></__Row>
          <__Row label="Team"><__Value muted={!selected}>{selected ? selected.friend ? "Friend" : selected.team_name?.trim() || (selected.teammate ? "Team" : "Enemy") : "Select a player"}</__Value></__Row>
          <__Row label="State"><__Value muted={!selected}>{selected?.life_state ? selected.life_state.charAt(0).toUpperCase() + selected.life_state.slice(1) : "Select a player"}</__Value></__Row>
        </__Card>
        <__Card>
          <__Row description={__action_ready ? "Uses the verified current player and target generations." : "Select a ready, generation-verified player before using Spectate."} label="Spectate">
            <__Toggle checked={__spectating} disabled={!__action_ready} label="Spectate selected player" on_change={() => selected && run_action(selected, "spectate")} />
          </__Row>
          <__Row description={__action_ready ? "Uses the verified current player and target generations." : "Select a ready, generation-verified player before using Highlight."} label="Highlight">
            <__Toggle checked={__tracking} disabled={!__action_ready} label="Highlight selected player" on_change={() => selected && run_action(selected, "track")} />
          </__Row>
        </__Card>
        <__Card>
          <__Row description={selected ? "Copies the exact roster username." : "Select a player first."} label="Copy Username"><__Button disabled={!selected} label="Copy Username" on_click={() => selected && copy(selected.name, "Username")} /></__Row>
          <__Row description={selected?.user_id === null || selected?.user_id === undefined ? "Select a roster entry with a Roblox user ID." : "Copies the exact roster user ID."} label="Copy User ID"><__Button disabled={selected?.user_id === null || selected?.user_id === undefined} label="Copy User ID" on_click={() => selected?.user_id !== null && selected?.user_id !== undefined && copy(String(selected.user_id), "User ID")} /></__Row>
        </__Card>
        {action_message ? <p className={`m-0 px-3 text-[13px] leading-[18px] ${action_failed ? "text-[#e77777]" : "text-white/48"}`} role={action_failed ? "alert" : "status"}>{action_message}</p> : null}
      </__SettingsGroup>
    </>

  );

}

/**begin universal player */
export function __UniversalPlayer({ on_hotkey_change, page = "universal_movement", store }: {

  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  page?: universal_player_page;
  store?: settings_store | undefined;

}) {

  const __mode                                = get_runtime_mode();
  const __snapshot                            = useSyncExternalStore(
    store?.subscribe ?? empty_subscribe,
    store?.get_snapshot ?? empty_snapshot,
    store?.get_snapshot ?? empty_snapshot,
  );
  const __state                               = __snapshot.state;
  const settings                              = __state?.settings.universal.player_mods ?? __universal_defaults.player_mods;
  const runtime                               = __state?.player_mods_state;
  const [notice_hidden, set_notice_hidden]     = useState(false);
  const [home, set_home]                       = useState<player_home_state | null>(null);
  const [load_error, set_load_error]           = useState("");
  const [action_message, set_action_message]   = useState("");
  const [action_failed, set_action_failed]     = useState(false);
  const [action_busy, set_action_busy]         = useState(false);
  const [search, set_search]                   = useState("");
  const [sort, set_sort]                       = useState<player_sort>("Name");
  const [filter, set_filter]                   = useState<player_filter>("All");
  const [selected_key, set_selected_key]       = useState<string | null>(null);
  const __control_version                      = useRef(0);
  const __action_event                         = useRef<{ actions: player_action_state; generation: string | null; version: number } | null>(null);
  const __available                           = Boolean(store && __state?.settings.universal.player_mods && !__snapshot.loading) && (
    __mode === "template" || (
      __state?.connection === "attached"
      && (__state.selected_game === "universal" || __state.selected_game === "hypershot")
      && __state.profile_status === "active"
    )
  );
  const __target_generation                   = __state?.target_generation ?? null;
  const __roster                              = home?.player_roster ?? __loading_roster;
  const __selected                            = __roster.players.find((player) => get_player_key(player) === selected_key) ?? null;

  useEffect(() => {

    set_notice_hidden(false);

  }, [__snapshot.error, __snapshot.loading, __state?.connection, __state?.profile_error, __state?.profile_status, runtime?.last_error]);

  useEffect(() => () => {

    void store?.flush_slider();

  }, [store]);

  useEffect(() => {

    __control_version.current += 1;
    __action_event.current = null;
    set_action_busy(false);
    if (page !== "universal_player_list" && page !== "universal_character") return;

    set_home(null);
    set_load_error("");
    set_action_message("");
    set_action_failed(false);
    set_selected_key(null);
    if (__mode === "template") return;

    let __active  = true;
    let __syncing = false;
    let __resync  = false;
    const __unlisten: UnlistenFn[] = [];

    function keep_listener(stop: UnlistenFn) {

      if (__active) __unlisten.push(stop);
      else stop();

    }

    async function sync_roster() {

      if (__syncing) {

        __resync = true;
        return;

      }
      __syncing = true;
      const __version = __control_version.current;

      try {

        const __next = await invoke_backend<player_home_state>("get_v2_home_state");

        if (!__active) return;
        if ((__next.target_generation ?? null) !== __target_generation) {

          set_load_error("Player list response did not match the current target generation.");
          return;

        }
        set_home((current) => {

          const __event = __action_event.current;

          if (__event && __event.generation === __next.target_generation && __event.version > __version) {

            return { ...__next, player_actions: __event.actions };

          }
          if (!current || !current.player_actions || current.target_generation !== __next.target_generation || __version === __control_version.current) return __next;

          return { ...__next, player_actions: current.player_actions };

        });
        set_load_error("");

      } catch (error) {

        if (__active) set_load_error(String(error));

      } finally {

        __syncing = false;
        if (__active && __resync) {

          __resync = false;
          void sync_roster();

        }

      }

    }

    if (__mode === "native") {

      void listen<[string | null, player_action_state]>("app://player-actions", ({ payload }) => {

        const [generation, actions] = payload;

        if (!__active || generation !== __target_generation) return;
        const __version = ++__control_version.current;

        __action_event.current = { actions, generation, version: __version };
        set_action_busy(false);
        set_home((current) => current?.target_generation === generation ? { ...current, player_actions: actions } : current);

      }).then(keep_listener).catch(() => undefined);

    }
    void sync_roster();
    const __timer = window.setInterval(sync_roster, __mode === "native" ? 10_000 : 2_000);

    return () => {

      __active = false;
      window.clearInterval(__timer);
      __unlisten.forEach((stop) => stop());

    };

  }, [__mode, __target_generation, page]);

  function save_binding(key: movement_mod_key, binding: Partial<bound_feature_settings>) {

    if (!__available || !store) return;

    const player_mods = key === "noclip" ? { noclip: binding } : { [key]: { binding } };

    void store.update({ universal: { player_mods } } as settings_patch);

  }

  function save_keybind(key: movement_mod_key, keybind: number) {

    if (on_hotkey_change) on_hotkey_change(key, keybind);
    else save_binding(key, { keybind });

  }

  function save_value(key: valued_movement_mod_key, value: number) {

    if (!__available || !store) return;

    store.queue_slider({ universal: { player_mods: { [key]: { value } } } } as settings_patch);

  }

  function restore_movement() {

    if (!__available || !store) return;

    void store.update({

      universal: {

        player_mods: {

          fly: { binding: { enabled: false } },
          jump_power: { binding: { enabled: false } },
          noclip: { enabled: false },
          walkspeed: { binding: { enabled: false } },

        },

      },

    });

  }

  async function run_player_action(player: server_player_state, action: player_action) {

    const __generation         = home?.target_generation;
    const __current_generation = store?.get_snapshot().state?.target_generation ?? null;
    const __player_generation  = player.player_generation;

    if (action_busy || __roster.status !== "ready" || !home?.auth_active || !__generation || __generation !== __current_generation || !__player_generation) {

      set_action_message("Player actions require an authenticated, ready, generation-verified player roster.");
      set_action_failed(true);
      return;

    }

    const __enabled = home.player_actions?.[action] !== get_player_key(player);
    const __version = ++__control_version.current;
    set_action_busy(true);
    set_action_message("");
    set_action_failed(false);

    try {

      const __actions = await invoke_backend<player_action_state>("set_v2_player_action", {

        action,
        enabled: __enabled,
        player: {

          name: player.name,
          player_generation: __player_generation,
          target_generation: __generation,
          user_id: player.user_id,

        },

      });

      if (__version === __control_version.current) {

        set_home((current) => current?.target_generation === __generation ? { ...current, player_actions: __actions } : current);
        set_action_message(`${action === "track" ? "Highlight" : "Spectate"} ${__enabled ? "enabled" : "disabled"}.`);

      }

    } catch (error) {

      if (__version === __control_version.current) {

        set_action_message(String(error));
        set_action_failed(true);

      }

    } finally {

      if (__version === __control_version.current) set_action_busy(false);

    }

  }

  async function copy_value(value: string, label: string) {

    try {

      if (!navigator.clipboard?.writeText) throw new Error("Clipboard access is unavailable.");
      await navigator.clipboard.writeText(value);
      set_action_message(`${label} copied.`);
      set_action_failed(false);

    } catch (error) {

      set_action_message(String(error));
      set_action_failed(true);

    }

  }

  const __unavailable_reason = __available
    ? null
    : !store
      ? "The shared settings owner is unavailable."
      : __snapshot.loading
        ? "Loading player modifier settings."
        : __state?.profile_status === "error"
          ? __state.profile_error ?? "Universal player modifiers stopped after a runtime error."
          : __snapshot.error
            ?? (__state?.connection !== "attached"
              ? "Attach the verified Roblox target before changing player modifiers."
              : "Run the Universal profile before changing player modifiers.");
  const __notice_description = __snapshot.error ?? runtime?.last_error ?? __unavailable_reason;
  const __notice_title       = __snapshot.error
    ? "Player modifier settings were not saved"
    : runtime?.last_error
      ? "Player modifier write failed"
      : "Player modifiers unavailable";

  return (

    <div className="flex min-w-0 flex-col gap-6" data-layout="grouped-rows">
      {page === "universal_movement" && !notice_hidden && __notice_description ? <__Notice description={__notice_description} on_close={() => set_notice_hidden(true)} title={__notice_title} tone="warning" /> : null}
      {page === "universal_movement" ? <__MovementPage available={__available} on_binding={save_binding} on_keybind={save_keybind} on_restore={restore_movement} on_value={save_value} runtime={runtime} settings={settings} /> : null}
      {page === "universal_character" ? <__CharacterPage character={home?.character} loading={!home && !load_error} /> : null}
      {page === "universal_player_list" ? (

        <__PlayerListPage
          action_failed={action_failed}
          action_message={action_message}
          busy={action_busy}
          copy={(value, label) => void copy_value(value, label)}
          filter={filter}
          home={home}
          load_error={__mode === "template" ? "Player list unavailable in template mode." : load_error}
          on_filter={set_filter}
          on_search={set_search}
          on_sort={set_sort}
          roster={__mode === "template" ? { ...__loading_roster, status: "unavailable" } : __roster}
          run_action={(player, action) => void run_player_action(player, action)}
          search={search}
          selected={__selected}
          select={set_selected_key}
          sort={sort}
          target_generation={__target_generation}
        />

      ) : null}
    </div>

  );

}
