import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useReducedMotion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { get_runtime_mode, has_backend, invoke_backend } from "../../lib/bridge/__bridge";
import type { settings_store } from "../../lib/settings/__store";
import { shallow_equal, use_settings } from "../../lib/settings/__use_settings";
import { select_security } from "../../lib/settings/__privacy";
import { get_player_key } from "../../lib/players/__roster";
import type { player_action, player_actions_state, server_player_state } from "../../lib/players/__roster";
import {
  __default_mods,
  __loading_player_roster,
  __web_state,
  is_player_action_once,
  normalize_home_state,
  patch_player_actions,
  player_mods_from_state,
  player_mods_patch,
  select_home,
  wait
} from "./__model";
import type { ball_state, home_state, home_state_payload, player_mods } from "./__model";
import { __enter } from "./__motion";

/**begin use home */
export function use_home({ active, store }: { active: boolean; store?: settings_store | undefined }) {

  const [clock, set_clock]                                 = useState(() => new Date());
  const [ping, set_ping]                                   = useState<number | null>(null);
  const [state, set_state]                                 = useState<home_state | null>(() => (has_backend() ? null : __web_state));
  const [running, set_running]                             = useState(false);
  const [control_error, set_control_error]                 = useState("");
  const [player_action_message, set_player_action_message] = useState("");
  const [player_action_failed, set_player_action_failed]   = useState(false);
  const __session_started                                  = useRef(Date.now());
  const __control_version                                  = useRef(0);
  const __home_request                                     = useRef(0);
  const __fling_event                                      = useRef("");
  const __target_generation                                = useRef<string | null | undefined>(undefined);
  const __shared_player_mods                               = useRef("");
  const __settings_mods                                    = use_settings(store, select_home, shallow_equal);
  const __security                                         = use_settings(store, select_security);
  const __hide_players                                     = Boolean(__security?.streamer_mode || __security?.hide_player_identity);
  const __hide_server                                      = Boolean(__security?.streamer_mode || __security?.hide_server_details);
  const __visible_state                                    = state
    ? {
        ...state,
        ...(__hide_players
          ? {
              player: null,
              player_roster: {
                ...__loading_player_roster,
                status: "unavailable" as const,
                error: "Player identities are hidden by your privacy settings."
              }
            }
          : {}),
        ...(__hide_server
          ? { game_name: "Hidden", thumbnail_url: null, server_capacity: null, player_count: null }
          : {})
      }
    : null;
  const __reduced_motion                                   = useReducedMotion();
  const __motion                                           = __reduced_motion ? { duration: 0 } : __enter;
  const __ping                                             = ping ?? state?.ping_ms ?? null;

  useEffect(() => {

    if (!active) return;
    set_clock(new Date());
    const __timer = window.setInterval(() => set_clock(new Date()), 1000);

    return () => window.clearInterval(__timer);

  }, [active]);

  useEffect(() => {

    __session_started.current = Date.now();

  }, [state?.player?.user_id]);

  useEffect(() => {

    const __mods = __settings_mods;

    if (!__mods) return;
    const __key = JSON.stringify(__mods);

    if (__shared_player_mods.current === __key) return;
    __shared_player_mods.current = __key;
    __control_version.current += 1;
    set_state((current) => (current ? { ...current, player_mods: __mods } : current));

  }, [__settings_mods]);

  useEffect(() => {

    if (!active || !has_backend()) return;
    __target_generation.current = undefined;
    let __active                   = true;
    let __syncing                  = false;
    let __resync                   = false;
    const __unlisten: UnlistenFn[] = [];

    function keep_listener(stop: UnlistenFn) {

      if (__active) __unlisten.push(stop);
      else stop();

    }

    async function sync_state() {

      if (__syncing) {
        __resync = true;
        return;
      }
      __syncing = true;
      const __version = __control_version.current;
      const __request = ++__home_request.current;

      try {
        const __state = await invoke_backend<home_state_payload>("get_v2_home_state");
        if (__active) apply_home_state(__state, __version, __request);
      } catch {
        // keep the last good snapshot when roblox services are flaky
      } finally {
        __syncing = false;
        if (__active && __resync) {
          __resync = false;
          void sync_state();
        }
      }

    }

    void sync_state();
    if (get_runtime_mode() === "native") {
      void listen<ball_state>("app://ball-state", ({ payload }) => {

        if (__active) set_ping(payload.ping_ms);

      })
        .then(keep_listener)
        .catch(() => undefined);
      void listen<{ target_generation?: string | null; target_pid?: number | null }>("app://state", ({ payload }) => {

        const generation = payload.target_generation ?? (payload.target_pid ? `pid:${payload.target_pid}` : null);

        if (!__active || __target_generation.current === generation) return;
        __target_generation.current = generation;
        __control_version.current += 1;
        __fling_event.current = "";
        set_player_action_message("");
        set_player_action_failed(false);
        set_state((current) =>
          current
            ? {
                ...current,
                player_actions: {
                  fling: null,
                  fling_error: null,
                  fling_sequence: 0,
                  fling_status: "",
                  spectate: null,
                  track: null
                },
                player_roster: {
                  error: null,
                  generation: 0,
                  players: [],
                  status: generation ? "loading" : "unavailable",
                  updated_at_ms: null
                },
                target_generation: generation
              }
            : current
        );
        void sync_state();

      })
        .then(keep_listener)
        .catch(() => undefined);
      void listen<[string | null, player_actions_state]>("app://player-actions", ({ payload }) => {

        const [generation, actions] = payload;

        if (!__active || generation !== __target_generation.current) return;
        __control_version.current += 1;
        set_state((current) =>
          current?.target_generation === generation ? { ...current, player_actions: actions } : current
        );
        const __fling_key = `${actions.fling_sequence ?? 0}:${actions.fling_status ?? ""}:${actions.fling_error ?? ""}`;

        if (__fling_key !== __fling_event.current && actions.fling_status) {
          __fling_event.current = __fling_key;
          if (actions.fling_status === "running")
            set_player_action_message("Fling started with runtime-confirmed contact.");
          else if (actions.fling_status === "succeeded")
            set_player_action_message("Fling completed and restored your position and velocity.");
          else if (actions.fling_status === "cancelled")
            set_player_action_message("Fling cancelled and restored your position and velocity.");
          else set_player_action_message(actions.fling_error || "Fling cleanup failed.");
          set_player_action_failed(actions.fling_status === "failed" || actions.fling_status === "cleanup_pending");
        } else {
          set_player_action_message("Player action state confirmed by the runtime.");
          set_player_action_failed(false);
        }

      })
        .then(keep_listener)
        .catch(() => undefined);
    }

    const __timer = window.setInterval(sync_state, get_runtime_mode() === "native" ? 10_000 : 2_000);

    return () => {

      __active = false;
      __home_request.current += 1;
      window.clearInterval(__timer);
      __unlisten.forEach((stop) => stop());

    };

  }, [active]);

  async function run_game() {

    if (running) return;
    set_running(true);

    try {
      await invoke_backend("rescan_game");
      for (let __attempt = 0; __attempt < 12; __attempt += 1) {
        const __version = __control_version.current;
        const __request = ++__home_request.current;
        const __state   = await invoke_backend<home_state_payload>("get_v2_home_state");
        apply_home_state(__state, __version, __request);
        if (__state.roblox_version) break;
        await wait(350);
      }
    } catch (error) {
      set_control_error(String(error));
    } finally {
      set_running(false);
    }

  }

  async function refresh_home() {

    const __version = __control_version.current;
    const __request = ++__home_request.current;

    try {
      apply_home_state(await invoke_backend<home_state_payload>("get_v2_home_state"), __version, __request);
      if (__request === __home_request.current) set_control_error("");
    } catch (error) {
      if (__request === __home_request.current) set_control_error(String(error));
    }

  }

  function set_mods(patch: Partial<player_mods>) {

    __control_version.current += 1;
    set_state((current) =>
      current
        ? {
            ...current,
            player_mods: { ...current.player_mods, ...patch }
          }
        : current
    );

  }

  async function patch_mods(patch: Partial<player_mods>) {

    if (!has_backend()) {
      set_control_error("");
      set_mods(patch);
      return;
    }

    if (!state?.auth_active) {
      set_control_error("Authentication required for controls");
      return;
    }

    const __previous = state.player_mods;
    set_control_error("");
    set_mods(patch);
    const __version = __control_version.current;

    try {
      let __player_mods: player_mods | null;

      if (store) {
        const __receipt = await store.update(player_mods_patch(patch));

        if (__receipt.status === "superseded") return;
        if (__receipt.status === "failed")
          throw new Error(__receipt.error ?? "Player modifier settings were not saved.");
        __player_mods = player_mods_from_state(__receipt.state);
      } else {
        if (patch.freecam_enabled !== undefined) throw new Error("Freecam settings are unavailable.");
        __player_mods = await invoke_backend<player_mods>("update_v2_home_mods", { patch });
      }
      if (!__player_mods) throw new Error("Player modifier settings are unavailable.");
      const __saved_mods = __player_mods;

      if (__version === __control_version.current) {
        set_state((current) => (current ? { ...current, player_mods: __saved_mods } : current));
      }
    } catch (error) {
      if (__version === __control_version.current) {
        const __rollback = player_mods_from_state(store?.get_snapshot().state) ?? __previous;

        set_state((current) => (current ? { ...current, player_mods: __rollback } : current));
      }
      set_control_error(String(error));
    }

  }

  async function run_player_action(player: server_player_state, action: player_action, enabled: boolean) {

    const __key = get_player_key(player);
    set_control_error("");
    set_player_action_message("");
    set_player_action_failed(false);
    __control_version.current += 1;
    const __version = __control_version.current;

    if (!has_backend()) {
      set_state((current) =>
        current
          ? {
              ...current,
              player_actions: patch_player_actions(
                current.player_actions,
                action,
                is_player_action_once(action) ? false : enabled,
                __key
              )
            }
          : current
      );
      return;
    }

    if (!state?.auth_active) {
      set_control_error("Authentication required for player actions");
      return;
    }
    const generation = state.target_generation;

    if (!generation || !player.player_generation) {
      set_control_error("Refresh the player list before using player actions");
      return;
    }

    try {
      const __actions = await invoke_backend<player_actions_state>("set_v2_player_action", {
        action,
        enabled,
        player: {
          name: player.name,
          ...(player.player_address ? { player_address: player.player_address } : {}),
          ...(player.bot !== undefined ? { bot: player.bot } : {}),
          player_generation: player.player_generation,
          target_generation: generation,
          user_id: player.user_id
        }
      });

      if ((action === "spectate" || action === "track") && __actions[action] !== (enabled ? __key : null)) {
        throw new Error(`${action === "spectate" ? "Spectate" : "Track"} was not confirmed by the runtime`);
      }
      if (action === "fling" && (__actions.fling !== __key || __actions.fling_status !== "running")) {
        throw new Error(__actions.fling_error || "Fling was not confirmed by the runtime");
      }
      if (__version === __control_version.current) {
        set_state((current) =>
          current?.target_generation === generation ? { ...current, player_actions: __actions } : current
        );
        const __label =
          action === "track"
            ? "Track"
            : action === "spectate"
              ? "Spectate"
              : action === "teleport"
                ? "Teleport"
                : "Fling";

        set_player_action_message(
          action === "spectate" || action === "track"
            ? `${__label} ${enabled ? "enabled" : "disabled"} for @${player.name}.`
            : action === "fling"
              ? `Fling started for @${player.name}.`
              : `Teleported to @${player.name}.`
        );
      }
    } catch (error) {
      const __error = String(error);

      set_control_error(__error);
      set_player_action_message(__error);
      set_player_action_failed(true);
    }

  }

  function apply_home_state(payload: home_state_payload, control_version: number, request: number) {

    if (request !== __home_request.current) return;
    let next = normalize_home_state(payload);

    const __freecam_enabled =
      player_mods_from_state(store?.get_snapshot().state)?.freecam_enabled ?? next.player_mods.freecam_enabled ?? false;
    const generation        = next.target_generation ?? null;

    next = { ...next, player_mods: { ...next.player_mods, freecam_enabled: __freecam_enabled } };
    if (
      get_runtime_mode() === "native" &&
      __target_generation.current !== undefined &&
      __target_generation.current !== generation
    )
      return;
    __target_generation.current = generation;
    set_state((current) => {

      if (
        !current ||
        current.target_generation !== next.target_generation ||
        control_version === __control_version.current
      )
        return next;
      return {
        ...next,
        player_actions: current.player_actions,
        player_mods: current.player_mods
      };

    });

  }

  function reset_mods() {

    void patch_mods(__default_mods);

  }
  return {
    clock,
    __security,
    state,
    __hide_players,
    control_error,
    __session_started,
    patch_mods,
    refresh_home,
    run_game,
    reset_mods,
    run_player_action,
    set_mods,
    __ping,
    player_action_failed,
    player_action_message,
    __visible_state,
    __motion
  };

}
