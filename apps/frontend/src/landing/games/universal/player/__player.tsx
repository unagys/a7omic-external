import { use_settings } from "../../../../lib/settings/__use_settings";
import { select_security } from "../../../../lib/settings/__privacy";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";

import { __settings_notice as __Notice } from "../../../../components/controls/settings/__controls";
import { get_runtime_mode, invoke_backend } from "../../../../lib/bridge/__bridge";
import { get_player_key } from "../../../../lib/players/__roster";
import type {
  player_action,
  player_actions_state,
  player_roster_state,
  server_player_state
} from "../../../../lib/players/__roster";
import type { settings_patch, settings_snapshot, settings_store } from "../../../../lib/settings/__store";
import {
  __universal_defaults,
  type bound_feature_settings,
  type universal_backtrack_settings,
  type universal_click_tp_settings,
  type universal_desync_settings,
  type universal_hitbox_settings,
  type universal_state,
  type universal_target_hovering_settings,
  type universal_timer_settings
} from "../../../../lib/__universal";
import type { universal_custom_team } from "./__custom_teams";
import { __player_list_page, type player_filter, type player_home_state, type player_sort } from "./__player_list";
import type { movement_mod_key, valued_movement_mod_key } from "./__player_controls";
import { __character_page } from "./__character_page";
import { __movement_page } from "./__movement_page";

export type universal_player_page = "universal_movement" | "universal_character" | "universal_player_list";

const __loading_roster: player_roster_state = {

  error: null,
  generation: 0,
  players: [],
  status: "loading",
  updated_at_ms: null

};

function same_panel(left: settings_snapshot, right: settings_snapshot) {

  return (

    Boolean(left.state) === Boolean(right.state) &&
    left.state?.state_epoch === right.state?.state_epoch &&
    left.error === right.error &&
    left.loading === right.loading &&
    left.state?.connection === right.state?.connection &&
    left.state?.selected_game === right.state?.selected_game &&
    left.state?.profile_status === right.state?.profile_status &&
    left.state?.profile_error === right.state?.profile_error &&
    left.state?.target_generation === right.state?.target_generation &&
    left.state?.settings.universal.player_mods === right.state?.settings.universal.player_mods &&
    left.state?.player_mods_state === right.state?.player_mods_state

  );

}

/**begin universal player */
export function __universal_player({
  on_hotkey_change,
  page = "universal_movement",
  store
}: {
  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  page?: universal_player_page;
  store?: settings_store | undefined;
}) {

  const __MovementPage   = __movement_page;
  const __CharacterPage  = __character_page;
  const __PlayerListPage = __player_list_page;

  const __mode                                 = get_runtime_mode();
  const __snapshot                             = use_settings(store, (snapshot) => snapshot, same_panel);
  const __state                                = __snapshot.state;
  const __security                             = use_settings(store, select_security);
  const __hide_identity                        = Boolean(__security?.streamer_mode || __security?.hide_player_identity);
  const settings                               = __state?.settings.universal.player_mods ?? __universal_defaults.player_mods;
  const runtime                                = __state?.player_mods_state;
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
  const [feature_runtime, set_feature_runtime] = useState<universal_state | null>(null);
  const __control_version                      = useRef(0);
  const __action_event                         = useRef<{ actions: player_actions_state; generation: string | null; version: number } | null>(
    null
  );
  const __fling_event                          = useRef("");

  const __available         =
    Boolean(store && __state?.settings.universal.player_mods && !__snapshot.loading) &&
    (__mode === "template" ||
      (__state?.connection === "attached" &&
        (__state.selected_game === "universal" || __state.selected_game === "hypershot") &&
        __state.profile_status === "active"));
  const __target_generation = __state?.target_generation ?? null;
  const __roster            = home?.player_roster ?? __loading_roster;
  const __selected          = __roster.players.find((player) => get_player_key(player) === selected_key) ?? null;

  useEffect(() => {

    set_notice_hidden(false);

  }, [
    __snapshot.error,
    __snapshot.loading,
    __state?.connection,
    __state?.profile_error,
    __state?.profile_status,
    runtime?.last_error
  ]);

  useEffect(
    () => () => {

      void store?.flush_slider();

    },
    [store]
  );

  useEffect(() => {

    set_feature_runtime(null);
    if (__mode !== "native" || (page !== "universal_movement" && page !== "universal_character")) return;
    let __active                      = true;
    let __unlisten: UnlistenFn | null = null;

    void listen<universal_state>("app://universal-state", ({ payload }) => {

      if (__active) set_feature_runtime(payload);

    })
      .then((stop) => {

        if (__active) __unlisten = stop;
        else stop();

      })
      .catch(() => undefined);

    return () => {

      __active = false;
      __unlisten?.();

    };

  }, [__mode, __target_generation, page]);

  useEffect(() => {

    __control_version.current += 1;
    __action_event.current = null;
    __fling_event.current = "";
    set_action_busy(false);
    if (page !== "universal_player_list") return;

    set_home(null);
    set_load_error("");
    set_action_message("");
    set_action_failed(false);
    set_selected_key(null);
    if (__mode === "template") return;

    let __active                   = true;
    let __syncing                  = false;
    let __resync                   = false;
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
          if (
            !current ||
            !current.player_actions ||
            current.target_generation !== __next.target_generation ||
            __version === __control_version.current
          )
            return __next;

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
      void listen<[string | null, player_actions_state]>("app://player-actions", ({ payload }) => {

        const [generation, actions] = payload;

        if (!__active || generation !== __target_generation) return;
        const __version = ++__control_version.current;

        __action_event.current = { actions, generation, version: __version };
        set_action_busy(false);
        set_home((current) =>
          current?.target_generation === generation ? { ...current, player_actions: actions } : current
        );
        const __fling_key = `${actions.fling_sequence ?? 0}:${actions.fling_status ?? ""}:${actions.fling_error ?? ""}`;
        if (__fling_key !== __fling_event.current && actions.fling_status) {
          __fling_event.current = __fling_key;
          if (actions.fling_status === "running") set_action_message("Fling started with bounded local-root contact.");
          else if (actions.fling_status === "succeeded")
            set_action_message("Fling completed and restored the local position and velocities.");
          else if (actions.fling_status === "cancelled")
            set_action_message("Fling cancelled and restored the local position and velocities.");
          else set_action_message(actions.fling_error || "Fling cleanup failed.");
          set_action_failed(actions.fling_status === "failed" || actions.fling_status === "cleanup_pending");
        }

      })
        .then(keep_listener)
        .catch(() => undefined);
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

    const player_mods =
      key === "noclip" || key === "infinite_jump" || key === "anti_fling" ? { [key]: binding } : { [key]: { binding } };

    void store.update({ universal: { player_mods } } as settings_patch);

  }

  function save_keybind(key: movement_mod_key, keybind: number) {

    if (on_hotkey_change) on_hotkey_change(key, keybind);
    else save_binding(key, { keybind });

  }

  function save_click_tp(patch: Partial<universal_click_tp_settings>) {

    if (!__available || !store) return;
    if (patch.max_distance === undefined)
      void store.update({ universal: { player_mods: { click_tp: patch } } } as settings_patch);
    else store.queue_slider({ universal: { player_mods: { click_tp: patch } } } as settings_patch);

  }

  function save_click_tp_keybind(keybind: number) {

    if (on_hotkey_change) on_hotkey_change("click_tp", keybind);
    else save_click_tp({ keybind });

  }

  function save_hitbox(patch: Partial<universal_hitbox_settings>) {

    if (!__available || !store) return;
    if (patch.size === undefined)
      void store.update({ universal: { player_mods: { hitbox_extender: patch } } } as settings_patch);
    else store.queue_slider({ universal: { player_mods: { hitbox_extender: patch } } } as settings_patch);

  }

  function save_backtrack(patch: Partial<universal_backtrack_settings>) {

    if (!__available || !store) return;
    if (patch.interval_ms === undefined)
      void store.update({ universal: { player_mods: { backtrack: patch } } } as settings_patch);
    else store.queue_slider({ universal: { player_mods: { backtrack: patch } } } as settings_patch);

  }

  function save_target_hovering(patch: Partial<universal_target_hovering_settings>) {

    if (!__available || !store) return;
    if (patch.radius === undefined && patch.speed === undefined)
      void store.update({ universal: { player_mods: { target_hovering: patch } } } as settings_patch);
    else store.queue_slider({ universal: { player_mods: { target_hovering: patch } } } as settings_patch);

  }

  function save_desync(patch: Partial<universal_desync_settings>) {

    if (!__available || !store) return;
    if (patch.interval_ms === undefined)
      void store.update({ universal: { player_mods: { desync: patch } } } as settings_patch);
    else store.queue_slider({ universal: { player_mods: { desync: patch } } } as settings_patch);

  }

  function save_timer(patch: Partial<universal_timer_settings>) {

    if (!__available || !store) return;
    if (patch.multiply === undefined)
      void store.update({ universal: { player_mods: { timer: patch } } } as settings_patch);
    else store.queue_slider({ universal: { player_mods: { timer: patch } } } as settings_patch);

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
          jump_power: { binding: { enabled: false } },
          infinite_jump: { enabled: false },
          click_tp: { enabled: false },
          walkspeed: { binding: { enabled: false } }
        }
      }
    });

  }

  function restore_character() {

    if (!__available || !store) return;

    void store.update({
      universal: {
        player_mods: {
          anti_fling: { enabled: false },
          backtrack: { binding: { enabled: false } },
          desync: { binding: { enabled: false } },
          fly: { binding: { enabled: false } },
          float: { binding: { enabled: false } },
          hitbox_extender: { enabled: false },
          noclip: { enabled: false },
          target_hovering: { binding: { enabled: false } },
          timer: { binding: { enabled: false } }
        }
      }
    });

  }

  async function run_player_action(player: server_player_state, action: player_action) {

    const __generation         = home?.target_generation;
    const __current_generation = store?.get_snapshot().state?.target_generation ?? null;
    const __player_generation  = player.player_generation;

    if (
      action_busy ||
      __roster.status !== "ready" ||
      !home?.auth_active ||
      !__generation ||
      __generation !== __current_generation ||
      !__player_generation
    ) {
      set_action_message("Player actions require an authenticated, ready, generation-verified player roster.");
      set_action_failed(true);
      return;
    }
    if (player.bot && action !== "teleport") {
      set_action_message("Training bots only support Teleport.");
      set_action_failed(true);
      return;
    }

    const __toggle  = action === "spectate" || action === "track";
    const __enabled = __toggle ? home.player_actions?.[action] !== get_player_key(player) : true;
    const __version = ++__control_version.current;
    set_action_busy(true);
    set_action_message("");
    set_action_failed(false);

    try {
      const __actions = await invoke_backend<player_actions_state>("set_v2_player_action", {
        action,
        enabled: __enabled,
        player: {
          name: player.name,
          ...(player.player_address ? { player_address: player.player_address } : {}),
          ...(player.bot !== undefined ? { bot: player.bot } : {}),
          player_generation: __player_generation,
          target_generation: __generation,
          user_id: player.user_id
        }
      });

      if (__version === __control_version.current) {
        set_home((current) =>
          current?.target_generation === __generation ? { ...current, player_actions: __actions } : current
        );
        const __label =
          action === "track"
            ? "Highlight"
            : action === "spectate"
              ? "Spectate"
              : action === "teleport"
                ? "Teleport"
                : "Fling";

        set_action_message(
          __toggle
            ? `${__label} ${__enabled ? "enabled" : "disabled"}.`
            : action === "fling"
              ? `Fling started for @${player.name}.`
              : `${__label} requested for @${player.name}.`
        );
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
      const security = store?.get_snapshot().state?.settings.application?.security;

      if (security?.clipboard_protection || security?.streamer_mode || security?.hide_player_identity)
        throw new Error(
          "Clipboard protection blocks copying player identities. Change Settings > Security to allow it."
        );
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
          ? (__state.profile_error ?? "Universal player modifiers stopped after a runtime error.")
          : (__snapshot.error ??
            (__state?.connection !== "attached"
              ? "Attach the verified Roblox target before changing player modifiers."
              : "Run the Universal profile before changing player modifiers."));
  const __notice_description = __snapshot.error ?? runtime?.last_error ?? __unavailable_reason;
  const __notice_title       = __snapshot.error
    ? "Player modifier settings were not saved"
    : runtime?.last_error
      ? "Player modifier write failed"
      : "Player modifiers unavailable";

  return (

    <div className="flex min-w-0 flex-col gap-6" data-layout="grouped-rows">
      {(page === "universal_movement" || page === "universal_character") && !notice_hidden && __notice_description ? (
        <__Notice
          description = {__notice_description}
          on_close    = {() => set_notice_hidden(true)}
          title       = {__notice_title}
          tone        = "warning"
        />
      ) : null}
      {page === "universal_movement" ? (
        <__MovementPage
          available           = {__available}
          feature_runtime     = {feature_runtime}
          on_binding          = {save_binding}
          on_click_tp         = {save_click_tp}
          on_click_tp_keybind = {save_click_tp_keybind}
          on_keybind          = {save_keybind}
          on_restore          = {restore_movement}
          on_value            = {save_value}
          runtime             = {runtime}
          settings            = {settings}
        />
      ) : null}
      {page === "universal_character" ? (
        <__CharacterPage
          available          = {__available}
          feature_runtime    = {feature_runtime}
          on_backtrack       = {save_backtrack}
          on_binding         = {save_binding}
          on_desync          = {save_desync}
          on_hitbox          = {save_hitbox}
          on_keybind         = {save_keybind}
          on_restore         = {restore_character}
          on_target_hovering = {save_target_hovering}
          on_timer           = {save_timer}
          on_value           = {save_value}
          runtime            = {runtime}
          settings           = {settings}
        />
      ) : null}
      {page === "universal_player_list" ? (
        <__PlayerListPage
          action_failed  = {action_failed}
          action_message = {__hide_identity ? "" : action_message}
          busy           = {action_busy}
          copy           = {(value, label) => void copy_value(value, label)}
          filter         = {filter}
          home           = {__hide_identity ? null : home}
          load_error={
            __hide_identity
              ? "Player identities are hidden by your privacy settings."
              : __mode === "template"
                ? "Player list unavailable in template mode."
                : load_error
          }
          on_filter         = {set_filter}
          on_search         = {set_search}
          on_sort           = {set_sort}
          on_teams_change   = {(custom_teams) => set_home((current) => (current ? { ...current, custom_teams } : current))}
          roster            = {__hide_identity || __mode === "template" ? { ...__loading_roster, status: "unavailable" } : __roster}
          run_action        = {(player, action) => void run_player_action(player, action)}
          search            = {search}
          selected          = {__hide_identity ? null : __selected}
          select            = {set_selected_key}
          sort              = {sort}
          target_generation = {__target_generation}
        />
      ) : null}
    </div>

  );

}
