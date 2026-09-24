import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { AnimatePresence, motion, useReducedMotion, type Transition, type Variants } from "motion/react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";

import __logo from "../assets/__logo.svg";
import __player_fallback from "../assets/__player_fallback.jpg";
import { get_runtime_mode, has_backend, invoke_backend } from "../lib/__bridge";
import { get_icon } from "../lib/__icon_services";
import type { app_state, settings_patch, settings_snapshot, settings_store } from "../lib/__settings_state";
import { shallow_equal, use_settings } from "../lib/__use_settings";
import { select_security } from "../lib/__privacy";
import { __Button } from "./__button";
import { __Icon } from "./__icon";
import { __SettingsToggle } from "./__settings_controls";

const __arrow_icon     = get_icon("arrow-up-right");
const __back_icon      = get_icon("arrow-left");
const __camera_icon    = get_icon("camera-1");
const __chevron_icon   = get_icon("arrow-right");
const __close_icon     = get_icon("minimize-45");
const __distance_icon  = get_icon("ruler");
const __eye_icon       = get_icon("eye-slash");
const __health_icon    = get_icon("heart-beat");
const __heart_icon     = get_icon("heart-2");
const __open_icon      = get_icon("expand-45");
const __player_id_icon = get_icon("people-id-card");
const __reset_icon     = get_icon("arrow-rotate-counter-clockwise");
const __refresh_icon   = get_icon("arrow-rotate-clockwise");
const __fling_icon     = get_icon("rocket-2");
const __search_icon    = get_icon("magnifying-glass", "reversed");
const __shuffle_icon   = get_icon("shuffle");
const __spectate_icon  = get_icon("eye-open");
const __spin_icon      = get_icon("around");
const __team_icon      = get_icon("team");
const __teleport_icon  = get_icon("location");
const __track_icon     = get_icon("radar");

type home_state = {

  target_generation?: string | null;
  a7mc_version: string;
  auth_active: boolean;
  discord_name?: string | null;
  game_name: string | null;
  ping_ms: number | null;
  player: player_state | null;
  player_actions: player_actions_state;
  player_count: number | null;
  player_mods: player_mods;
  player_roster: player_roster_state;
  roblox_version: string | null;
  server_capacity: number | null;
  subscription_days_left?: number | null;
  thumbnail_url: string | null;

};

type home_state_payload = Omit<home_state, "player_roster"> & {

  player_roster?: player_roster_state;
  server_players?: readonly server_player_state[];

};

type player_actions_state = {

  fling?: string | null;
  fling_error?: string | null;
  fling_sequence?: number;
  fling_status?: "" | "cancelled" | "cleanup_pending" | "failed" | "running" | "succeeded";
  spectate: string | null;
  track: string | null;

};

type player_state = {

  avatar_url: string | null;
  created_at: string | null;
  display_name: string;
  friends: number | null;
  friends_joined: number | null;
  friends_online: number | null;
  name: string;
  user_id: number;

};

type player_mods = {

  camera_fov_degrees: number;
  camera_fov_enabled: boolean;
  fly_enabled: boolean;
  fly_speed: number;
  freecam_enabled?: boolean;
  jump_power: number;
  jump_power_enabled: boolean;
  noclip_enabled: boolean;
  spinbot_enabled: boolean;
  spinbot_speed: number;
  walkspeed: number;
  walkspeed_enabled: boolean;

};

type server_player_state = {

  player_generation?: string;
  avatar_url: string | null;
  distance?: number | null;
  display_name: string;
  friend?: boolean;
  health?: number | null;
  life_state?: string;
  max_health?: number | null;
  name: string;
  team_name?: string | null;
  teammate?: boolean;
  user_id: number | null;

};

type player_roster_state = {

  error: string | null;
  generation: number;
  players: readonly server_player_state[];
  status: "loading" | "ready" | "empty" | "stale" | "unavailable" | "error";
  updated_at_ms: number | null;

};

type player_action = "fling" | "spectate" | "teleport" | "track";

type ball_state = {

  ping_ms: number | null;

};

const __enter = {

  duration: 0.42,
  ease: [0.16, 1, 0.3, 1],

} as const;

const __ease_out_back: [number, number, number, number] = [0.175, 0.885, 0.32, 1.275];
const __frame_stagger                                  = 0.065;

const __frame_open = {

  delayChildren: 0.1,
  opacity: { duration: 0.16, ease: "easeOut" },
  staggerChildren: 0.022,
  x: { duration: 0.5, ease: __ease_out_back },

} satisfies Transition;

const __frame_close = {

  opacity: { duration: 0.2, ease: [0.4, 0, 1, 1] },
  staggerChildren: 0.018,
  staggerDirection: -1,
  x: { duration: 0.3, ease: [0.22, 1, 0.36, 1] },

} satisfies Transition;

const __home_stack: Variants = {

  hidden: {

    transition: { staggerChildren: 0.06, staggerDirection: -1, when: "afterChildren" },

  },
  visible: {

    transition: { delayChildren: 0.04, staggerChildren: 0.075, when: "beforeChildren" },

  },

};

const __item_variants: Variants = {

  detail: {

    opacity: 1,
    transition: { duration: 0.2, ease: [0.22, 1, 0.36, 1] },
    y: 0,

  },
  hidden: {

    opacity: 0,
    transition: { duration: 0.1, ease: "easeIn" },
    y: 8,

  },
  visible: {

    opacity: 1,
    transition: { duration: 0.3, ease: __ease_out_back },
    y: 0,

  },

};

const __greeting_variants: Variants = {

  hidden: {

    opacity: 0,
    transition: { duration: 0.16, ease: "easeIn" },
    x: -32,

  },
  visible: {

    opacity: 1,
    transition: {

      delayChildren: 0.1,
      opacity: { duration: 0.18, ease: "easeOut" },
      staggerChildren: 0.055,
      x: { duration: 0.5, ease: __ease_out_back },

    },
    x: 0,

  },

};

const __control_motion = {

  duration: 0.16,
  ease: "easeOut",

} as const;

const __control_colors = {

  flight: "#c83f91",
  jump: "#4b53dc",
  speed: "#963fe8",

} as const;

const __mock_player_avatars = {

  builderman: "/__mock_builderman.png",
  nova: "/__mock_nova.png",
  sirius: "/__mock_sirius.png",

} as const;

const __default_mods: player_mods = {

  camera_fov_degrees: 70,
  camera_fov_enabled: false,
  fly_enabled: false,
  fly_speed: 50,
  freecam_enabled: false,
  jump_power: 50,
  jump_power_enabled: false,
  noclip_enabled: false,
  spinbot_enabled: false,
  spinbot_speed: 1,
  walkspeed: 32,
  walkspeed_enabled: false,

};

function select_home(snapshot: settings_snapshot) {

  return player_mods_from_state(snapshot.state);

}

function player_mods_from_state(value: app_state | null | undefined): player_mods | null {

  const mods = value?.settings.universal.player_mods;

  if (!mods) return null;
  return {

    camera_fov_degrees: mods.camera_fov.value,
    camera_fov_enabled: mods.camera_fov.binding.enabled,
    fly_enabled: mods.fly.binding.enabled,
    fly_speed: mods.fly.value,
    freecam_enabled: value?.settings.universal.utilities?.freecam?.binding?.enabled ?? false,
    jump_power: mods.jump_power.value,
    jump_power_enabled: mods.jump_power.binding.enabled,
    noclip_enabled: mods.noclip.enabled,
    spinbot_enabled: mods.spinbot.binding.enabled,
    spinbot_speed: mods.spinbot.value,
    walkspeed: mods.walkspeed.value,
    walkspeed_enabled: mods.walkspeed.binding.enabled,

  };

}

function player_mods_patch(patch: Partial<player_mods>): settings_patch {

  const __has_player_patch = Object.entries(patch).some(([key, value]) => key !== "freecam_enabled" && value !== undefined);
  const __player_mods      = {

    ...(patch.camera_fov_enabled === undefined && patch.camera_fov_degrees === undefined ? {} : {
      camera_fov: {
        ...(patch.camera_fov_enabled === undefined ? {} : { binding: { enabled: patch.camera_fov_enabled } }),
        ...(patch.camera_fov_degrees === undefined ? {} : { value: patch.camera_fov_degrees }),
      },
    }),
    ...(patch.fly_enabled === undefined && patch.fly_speed === undefined ? {} : {
      fly: {
        ...(patch.fly_enabled === undefined ? {} : { binding: { enabled: patch.fly_enabled } }),
        ...(patch.fly_speed === undefined ? {} : { value: patch.fly_speed }),
      },
    }),
    ...(patch.jump_power_enabled === undefined && patch.jump_power === undefined ? {} : {
      jump_power: {
        ...(patch.jump_power_enabled === undefined ? {} : { binding: { enabled: patch.jump_power_enabled } }),
        ...(patch.jump_power === undefined ? {} : { value: patch.jump_power }),
      },
    }),
    ...(patch.noclip_enabled === undefined ? {} : { noclip: { enabled: patch.noclip_enabled } }),
    ...(patch.spinbot_enabled === undefined && patch.spinbot_speed === undefined ? {} : {
      spinbot: {
        ...(patch.spinbot_enabled === undefined ? {} : { binding: { enabled: patch.spinbot_enabled } }),
        ...(patch.spinbot_speed === undefined ? {} : { value: patch.spinbot_speed }),
      },
    }),
    ...(patch.walkspeed_enabled === undefined && patch.walkspeed === undefined ? {} : {
      walkspeed: {
        ...(patch.walkspeed_enabled === undefined ? {} : { binding: { enabled: patch.walkspeed_enabled } }),
        ...(patch.walkspeed === undefined ? {} : { value: patch.walkspeed }),
      },
    }),

  };

  return {

    universal: {

      ...(!__has_player_patch ? {} : { player_mods: __player_mods }),
      ...(patch.freecam_enabled === undefined ? {} : {
        utilities: { freecam: { binding: { enabled: patch.freecam_enabled } } },
      }),

    },

  };

}

const __web_server_players: readonly server_player_state[] = [

  { avatar_url: __mock_player_avatars.builderman, distance: 14.8, display_name: "Builderman", friend: false, health: 100, life_state: "alive", max_health: 100, name: "builderman", team_name: "Builders", teammate: false, user_id: 156 },
  { avatar_url: __mock_player_avatars.nova, distance: 32.4, display_name: "Nova", friend: true, health: 82, life_state: "alive", max_health: 100, name: "nova_player", team_name: "Blue Team", teammate: true, user_id: 245 },
  { avatar_url: __mock_player_avatars.sirius, distance: 47.1, display_name: "Sirius", friend: false, health: 64, life_state: "injured", max_health: 100, name: "sirius_dev", team_name: null, teammate: false, user_id: 913 },

];

const __loading_player_roster: player_roster_state = {

  error: null,
  generation: 0,
  players: [],
  status: "loading",
  updated_at_ms: null,

};

const __web_state: home_state = {

  a7mc_version: "1.0.0",
  auth_active: true,
  discord_name: "Discord User",
  game_name: null,
  ping_ms: null,
  player: null,
  player_actions: { spectate: null, track: null },
  player_count: null,
  player_mods: __default_mods,
  player_roster: {

    error: null,
    generation: 1,
    players: __web_server_players,
    status: "ready",
    updated_at_ms: Date.now(),

  },
  roblox_version: null,
  server_capacity: null,
  subscription_days_left: 30,
  thumbnail_url: null,

};

/**begin home */
export function __Home({ active = true, store }: { active?: boolean; store?: settings_store | undefined }) {

  const [clock, set_clock]                               = useState(() => new Date());
  const [ping, set_ping]                                 = useState<number | null>(null);
  const [state, set_state]                               = useState<home_state | null>(() => has_backend() ? null : __web_state);
  const [running, set_running]                           = useState(false);
  const [run_error, set_run_error]                       = useState(false);
  const [control_error, set_control_error]               = useState("");
  const [player_action_message, set_player_action_message] = useState("");
  const [player_action_failed, set_player_action_failed] = useState(false);
  const __session_started                                = useRef(Date.now());
  const __control_version                                = useRef(0);
  const __fling_event                                    = useRef("");
  const __target_generation                              = useRef<string | null | undefined>(undefined);
  const __shared_player_mods                             = useRef("");
  const __settings_mods                                  = use_settings(store, select_home, shallow_equal);
  const __security                                       = use_settings(store, select_security);
  const __hide_players                                   = Boolean(__security?.streamer_mode || __security?.hide_player_identity);
  const __hide_server                                    = Boolean(__security?.streamer_mode || __security?.hide_server_details);
  const __visible_state                                  = state ? {

    ...state,
    ...(__hide_players ? { player: null, player_roster: { ...__loading_player_roster, status: "unavailable" as const, error: "Player identities are hidden by your privacy settings." } } : {}),
    ...(__hide_server ? { game_name: "Hidden", thumbnail_url: null, server_capacity: null, player_count: null } : {}),

  } : null;
  const __reduced_motion                                 = useReducedMotion();
  const __motion                                         = __reduced_motion ? { duration: 0 } : __enter;
  const __game                                           = __visible_state?.game_name ?? "Roblox";
  const __ping                                           = ping ?? state?.ping_ms ?? null;
  const __roblox_version                                 = state?.roblox_version ?? "Waiting for Roblox";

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
    set_state((current) => current ? { ...current, player_mods: __mods } : current);

  }, [__settings_mods]);

  useEffect(() => {

    if (!active || !has_backend()) return;
    __target_generation.current = undefined;
    let __active  = true;
    let __syncing = false;
    let __resync = false;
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

      try {

        const __state = await invoke_backend<home_state_payload>("get_v2_home_state");
        if (__active) apply_home_state(__state, __version);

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

      }).then(keep_listener).catch(() => undefined);
      void listen<{ target_generation?: string | null; target_pid?: number | null }>("app://state", ({ payload }) => {

        const generation = payload.target_generation ?? (payload.target_pid ? `pid:${payload.target_pid}` : null);

        if (!__active || __target_generation.current === generation) return;
        __target_generation.current = generation;
        __control_version.current += 1;
        __fling_event.current = "";
        set_player_action_message("");
        set_player_action_failed(false);
        set_state((current) => current ? {

          ...current,
          player_actions: { fling: null, fling_error: null, fling_sequence: 0, fling_status: "", spectate: null, track: null },
          player_roster: { error: null, generation: 0, players: [], status: generation ? "loading" : "unavailable", updated_at_ms: null },
          target_generation: generation,

        } : current);
        void sync_state();

      }).then(keep_listener).catch(() => undefined);
      void listen<[string | null, player_actions_state]>("app://player-actions", ({ payload }) => {

        const [generation, actions] = payload;

        if (!__active || generation !== __target_generation.current) return;
        __control_version.current += 1;
        set_state((current) => current?.target_generation === generation ? { ...current, player_actions: actions } : current);
        const __fling_key = `${actions.fling_sequence ?? 0}:${actions.fling_status ?? ""}:${actions.fling_error ?? ""}`;

        if (__fling_key !== __fling_event.current && actions.fling_status) {

          __fling_event.current = __fling_key;
          if (actions.fling_status === "running") set_player_action_message("Fling started with runtime-confirmed contact.");
          else if (actions.fling_status === "succeeded") set_player_action_message("Fling completed and restored your position and velocity.");
          else if (actions.fling_status === "cancelled") set_player_action_message("Fling cancelled and restored your position and velocity.");
          else set_player_action_message(actions.fling_error || "Fling cleanup failed.");
          set_player_action_failed(actions.fling_status === "failed" || actions.fling_status === "cleanup_pending");

        } else {

          set_player_action_message("Player action state confirmed by the runtime.");
          set_player_action_failed(false);

        }

      }).then(keep_listener).catch(() => undefined);

    }

    const __timer = window.setInterval(sync_state, get_runtime_mode() === "native" ? 10_000 : 2_000);

    return () => {

      __active = false;
      window.clearInterval(__timer);
      __unlisten.forEach((stop) => stop());

    };

  }, [active]);

  async function run_game() {

    if (running) return;
    set_running(true);
    set_run_error(false);

    try {

      await invoke_backend("rescan_game");
      for (let __attempt = 0; __attempt < 12; __attempt += 1) {

        const __version = __control_version.current;
        const __state = await invoke_backend<home_state_payload>("get_v2_home_state");
        apply_home_state(__state, __version);
        if (__state.roblox_version) break;
        await wait(350);

      }

    } catch {

      set_run_error(true);

    } finally {

      set_running(false);

    }

  }

  async function refresh_home() {

    try {

      const __version = __control_version.current;
      apply_home_state(await invoke_backend<home_state_payload>("get_v2_home_state"), __version);
      set_control_error("");

    } catch (error) {

      set_control_error(String(error));

    }

  }

  function set_mods(patch: Partial<player_mods>) {

    __control_version.current += 1;
    set_state((current) => current ? {

      ...current,
      player_mods: { ...current.player_mods, ...patch },

    } : current);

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
        if (__receipt.status === "failed") throw new Error(__receipt.error ?? "Player modifier settings were not saved.");
        __player_mods = player_mods_from_state(__receipt.state);

      } else {

        if (patch.freecam_enabled !== undefined) throw new Error("Freecam settings are unavailable.");
        __player_mods = await invoke_backend<player_mods>("update_v2_home_mods", { patch });

      }
      if (!__player_mods) throw new Error("Player modifier settings are unavailable.");
      const __saved_mods = __player_mods;

      if (__version === __control_version.current) {

        set_state((current) => current ? { ...current, player_mods: __saved_mods } : current);

      }

    } catch (error) {

      if (__version === __control_version.current) {

        const __rollback = player_mods_from_state(store?.get_snapshot().state) ?? __previous;

        set_state((current) => current ? { ...current, player_mods: __rollback } : current);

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

      set_state((current) => current ? {

        ...current,
        player_actions: patch_player_actions(current.player_actions, action, is_player_action_once(action) ? false : enabled, __key),

      } : current);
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
        player: { name: player.name, player_generation: player.player_generation, target_generation: generation, user_id: player.user_id },

      });

      if ((action === "spectate" || action === "track") && __actions[action] !== (enabled ? __key : null)) {

        throw new Error(`${action === "spectate" ? "Spectate" : "Track"} was not confirmed by the runtime`);

      }
      if (action === "fling" && (__actions.fling !== __key || __actions.fling_status !== "running")) {

        throw new Error(__actions.fling_error || "Fling was not confirmed by the runtime");

      }
      if (__version === __control_version.current) {

        set_state((current) => current?.target_generation === generation ? { ...current, player_actions: __actions } : current);
        const __label = action === "track" ? "Track" : action === "spectate" ? "Spectate" : action === "teleport" ? "Teleport" : "Fling";

        set_player_action_message(action === "spectate" || action === "track"
          ? `${__label} ${enabled ? "enabled" : "disabled"} for @${player.name}.`
          : action === "fling"
            ? `Fling started for @${player.name}.`
            : `Teleported to @${player.name}.`);

      }

    } catch (error) {

      const __error = String(error);

      set_control_error(__error);
      set_player_action_message(__error);
      set_player_action_failed(true);

    }

  }

  function apply_home_state(payload: home_state_payload, control_version: number) {

    let next = normalize_home_state(payload);

    const __freecam_enabled = player_mods_from_state(store?.get_snapshot().state)?.freecam_enabled
      ?? next.player_mods.freecam_enabled
      ?? false;
    const generation = next.target_generation ?? null;

    next = { ...next, player_mods: { ...next.player_mods, freecam_enabled: __freecam_enabled } };
    if (__target_generation.current !== undefined && __target_generation.current !== generation) return;
    __target_generation.current = generation;
    set_state((current) => {

      if (!current || current.target_generation !== next.target_generation || control_version === __control_version.current) return next;
      return {

        ...next,
        player_actions: current.player_actions,
        player_mods: current.player_mods,

      };

    });

  }

  function reset_mods() {

    void patch_mods(__default_mods);

  }

  return (

    <>
      <div className="v2-home-canvas size-full">
        <motion.div className="absolute bottom-[86px] left-6 flex w-[760px] flex-col gap-[64px]" variants={__home_stack}>
          <__Greeting
            date={clock}
            days_left={__security?.streamer_mode || __security?.hide_account_details ? null : state?.subscription_days_left ?? null}
            discord_name={__hide_players || __security?.hide_account_details ? "User" : state?.discord_name ?? state?.player?.display_name ?? "User"}
          />
          <__PlayerPanel
            active={active}
            key={__hide_players ? "private" : "visible"}
            control_error={__hide_players ? "" : control_error}
            elapsed={format_elapsed(clock.getTime() - __session_started.current)}
            on_commit={patch_mods}
            on_refresh={refresh_home}
            on_rescan={run_game}
            on_reset={reset_mods}
            on_player_action={run_player_action}
            on_value={set_mods}
            ping={__ping}
            player_action_failed={player_action_failed}
            player_action_message={__hide_players ? "" : player_action_message}
            state={__visible_state}
            transition={__motion}
          />
        </motion.div>
      </div>
      <motion.section
        animate={{ filter: "blur(0px)", opacity: 1, x: 0 }}
        aria-label="Current game"
        className="absolute right-5 bottom-5 h-[136px] w-[342px] overflow-hidden rounded-xl bg-[radial-gradient(120%_150%_at_100%_100%,rgba(78,140,255,0.22)_0%,rgba(78,140,255,0)_56%),linear-gradient(112deg,#151719_0%,#101214_100%)] shadow-[0_14px_36px_rgba(0,0,0,0.46),0_0_24px_rgba(59,224,188,0.16),0_0_46px_rgba(78,140,255,0.12),inset_0_1px_rgba(255,255,255,0.025)]"
        initial={{ filter: "blur(4px)", opacity: 0, x: 12 }}
        transition={{ ...__motion, delay: __reduced_motion ? 0 : 0.1 }}
      >
        {__visible_state?.thumbnail_url ? (

          <img
            alt=""
            aria-hidden="true"
            className="absolute inset-y-0 right-0 h-full w-[190px] object-cover opacity-85 [mask-image:linear-gradient(90deg,transparent_0%,rgba(0,0,0,0.12)_16%,rgba(0,0,0,0.72)_44%,#000_70%)] [-webkit-mask-image:linear-gradient(90deg,transparent_0%,rgba(0,0,0,0.12)_16%,rgba(0,0,0,0.72)_44%,#000_70%)]"
            src={__visible_state.thumbnail_url}
          />

        ) : (

          <div aria-hidden="true" className="absolute -right-12 -bottom-16 size-[210px] rotate-[-8deg] opacity-[0.075]">
            <img alt="" className="size-full object-contain" src={__logo} />
          </div>

        )}
        <div aria-hidden="true" className="absolute inset-y-0 right-0 w-[224px] bg-[linear-gradient(90deg,#121416_0%,rgba(18,20,22,0.98)_20%,rgba(18,20,22,0.78)_42%,rgba(18,20,22,0.34)_68%,rgba(18,20,22,0.04)_100%)]" />
        <div aria-hidden="true" className="absolute -right-8 top-0 h-full w-[178px] bg-[linear-gradient(118deg,transparent_4%,rgba(59,224,188,0.08)_52%,rgba(78,140,255,0.15)_100%)] [clip-path:polygon(36%_0,100%_0,100%_100%,0_100%)]" />

        <div className="relative z-10 flex h-full w-[220px] flex-col px-[18px] py-[16px]">
          <__GameTitle title={__game} />
          <div className="grid gap-0.5 text-[10px] leading-[1.35] text-white/46">
            <p className="m-0 truncate">Roblox <span className="text-white/72">{__roblox_version}</span></p>
            <p className="m-0">a7mc <span className="text-white/72">{state?.a7mc_version ?? "1.0.0"}</span></p>
          </div>
        </div>
        <__Button
          aria-busy={running}
          aria-label={run_error ? "Execute failed. Try again" : "Execute game external"}
          className="absolute right-[18px] bottom-[13px] z-20"
          disabled={running}
          icon={__arrow_icon}
          label={running ? "Executing..." : "Execute"}
          onClick={run_game}
        />
      </motion.section>
    </>

  );

}

type player_panel_props = {

  active?: boolean;
  control_error: string;
  elapsed: string;
  on_commit: (patch: Partial<player_mods>) => Promise<void>;
  on_refresh: () => Promise<void>;
  on_rescan: () => Promise<void>;
  on_reset: () => void;
  on_player_action: (player: server_player_state, action: player_action, enabled: boolean) => Promise<void>;
  on_value: (patch: Partial<player_mods>) => void;
  ping: number | null;
  player_action_failed: boolean;
  player_action_message: string;
  state: home_state | null;
  transition: Transition;

};

/**begin player panel */
function __CompactPlayerPanel({ control_error, elapsed, on_commit, on_reset, on_value, ping, state, transition }: player_panel_props) {

  const __player = state?.player;
  const __mods   = state?.player_mods;

  return (

    <motion.section
      animate={{ filter: "blur(0px)", opacity: 1, x: 0 }}
      aria-label="Player controls"
      className="absolute bottom-[86px] left-6 h-[300px] w-[328px]"
      initial={{ filter: "blur(5px)", opacity: 0, x: -12 }}
      transition={{ ...transition, delay: 0.08 }}
    >
      <div aria-hidden="true" className="absolute -inset-2 rounded-[22px] bg-[radial-gradient(90%_100%_at_14%_18%,rgba(59,224,188,0.2),transparent_62%),radial-gradient(85%_90%_at_92%_88%,rgba(78,140,255,0.17),transparent_68%)] blur-xl" />
      <div className="relative flex size-full flex-col overflow-hidden rounded-[18px] bg-[linear-gradient(135deg,rgba(20,23,25,0.98),rgba(13,15,17,0.97))] p-[14px] shadow-[0_18px_42px_rgba(0,0,0,0.48),inset_0_1px_rgba(255,255,255,0.025)]">
        <div className="flex h-[62px] items-center gap-3">
          <div className="relative size-[58px] shrink-0 rounded-full bg-[linear-gradient(135deg,#3be0bc,#4e8cff_54%,#9b5cff)] p-[2px]">
            <div className="size-full overflow-hidden rounded-full bg-[#1b1e21]">
              {__player?.avatar_url ? (

                <img alt={`${__player.display_name} avatar`} className="size-full object-cover" src={__player.avatar_url} />

              ) : (

                <div className="grid size-full place-items-center text-white/26"><__Icon class_name="size-6" src={__logo} /></div>

              )}
            </div>
          </div>
          <div className="min-w-0 flex-1">
            <p className="m-0 truncate text-[16px] leading-tight font-medium tracking-[-0.03em] text-white/94">{__player?.display_name ?? "Reading Roblox..."}</p>
            <p className="mt-1 mb-0 truncate text-[10px] leading-none text-white/36">{__player ? `@${__player.name}` : "Waiting for player data"}</p>
          </div>
          <span className={`size-2 rounded-full ${__player ? "bg-[#3be0bc] shadow-[0_0_10px_rgba(59,224,188,0.72)]" : "bg-white/18"}`} />
        </div>

        <div className="mt-2 grid grid-cols-5 gap-1 text-center">
          <__Fact label="Joined" value={format_joined(__player?.created_at)} />
          <__Fact label="Friends" value={format_count(__player?.friends)} />
          <__Fact label="Players" value={format_count(state?.player_count)} />
          <__Fact label="Session" value={elapsed} />
          <__Fact label="Ping" value={ping === null ? "--" : `${Math.round(ping)}ms`} />
        </div>

        <div className="mt-3 grid gap-2">
          <__ModRow
            active={__mods?.fly_enabled ?? false}
            label="Flight"
            max={500}
            min={1}
            on_change={(value) => on_value({ fly_speed: value })}
            on_commit={(value) => on_commit({ fly_speed: value })}
            on_toggle={() => void on_commit({ fly_enabled: !__mods?.fly_enabled })}
            unit="s/s"
            value={__mods?.fly_speed ?? 50}
          />
          <__ModRow
            active={__mods?.walkspeed_enabled ?? false}
            label="Speed"
            max={500}
            min={0}
            on_change={(value) => on_value({ walkspeed: value })}
            on_commit={(value) => on_commit({ walkspeed: value })}
            on_toggle={() => void on_commit({ walkspeed_enabled: !__mods?.walkspeed_enabled })}
            unit="s/s"
            value={__mods?.walkspeed ?? 32}
          />
          <__ModRow
            active={__mods?.jump_power_enabled ?? false}
            label="Jump"
            max={500}
            min={0}
            on_change={(value) => on_value({ jump_power: value })}
            on_commit={(value) => on_commit({ jump_power: value })}
            on_toggle={() => void on_commit({ jump_power_enabled: !__mods?.jump_power_enabled })}
            unit="studs"
            value={__mods?.jump_power ?? 50}
          />
        </div>

        <div className="mt-auto flex items-end justify-between gap-2">
          <div className="flex gap-2">
            <__IconAction active={false} icon={__reset_icon} label="Reset modifiers" on_click={on_reset} />
            <__IconAction active={__mods?.noclip_enabled ?? false} icon={__eye_icon} label="Noclip" on_click={() => void on_commit({ noclip_enabled: !__mods?.noclip_enabled })} />
            <__IconAction active={__mods?.spinbot_enabled ?? false} icon={__spin_icon} label="Spin" on_click={() => void on_commit({ spinbot_enabled: !__mods?.spinbot_enabled })} />
            <__IconAction active={__mods?.freecam_enabled ?? false} icon={__camera_icon} label="Free Cam" on_click={() => void on_commit({ freecam_enabled: !__mods?.freecam_enabled })} />
          </div>
          <p className={`m-0 max-w-[108px] truncate text-right text-[8px] leading-tight ${control_error ? "text-[#ff8f9a]" : state?.auth_active ? "text-[#3be0bc]/64" : "text-white/24"}`} title={control_error}>
            {control_error || (state?.auth_active ? "Controls live" : "Auth required")}
          </p>
        </div>
      </div>
    </motion.section>

  );

}

type fact_props = {

  label: string;
  value: string;

};

/**begin fact */
function __Fact({ label, value }: fact_props) {

  return (

    <div className="min-w-0 border-r border-white/[0.055] last:border-r-0">
      <p className="m-0 truncate text-[9px] leading-tight font-medium text-white/72">{value}</p>
      <p className="mt-0.5 mb-0 truncate text-[7px] leading-none text-white/24">{label}</p>
    </div>

  );

}

type mod_row_props = {

  active: boolean;
  label: string;
  max: number;
  min: number;
  on_change: (value: number) => void;
  on_commit: (value: number) => Promise<void>;
  on_toggle: () => void;
  unit: string;
  value: number;

};

/**begin mod row */
function __ModRow({ active, label, max, min, on_change, on_commit, on_toggle, unit, value }: mod_row_props) {

  return (

    <div className="grid h-9 grid-cols-[52px_1fr_54px] items-center gap-2 rounded-lg bg-v2-panel-inset px-2">
      <div className="min-w-0">
        <p className="m-0 text-[10px] leading-none font-medium text-settings-text-primary">{label}</p>
        <p className="mt-1 mb-0 text-[7px] leading-none text-settings-text-tertiary">{Math.round(value)} {unit}</p>
      </div>
      <input
        aria-label={`${label} value`}
        className="h-1 w-full cursor-pointer appearance-none rounded-full bg-v2-panel-hover accent-[#3be0bc] disabled:cursor-not-allowed disabled:opacity-30"
        max={max}
        min={min}
        onChange={(event) => on_change(Number(event.currentTarget.value))}
        onKeyUp={(event) => void on_commit(Number(event.currentTarget.value))}
        onPointerUp={(event) => void on_commit(Number(event.currentTarget.value))}
        step="1"
        type="range"
        value={value}
      />
      <motion.button
        className="h-6 cursor-pointer rounded-md border-0 text-[9px] font-medium outline-0"
        onClick={on_toggle}
        style={{ backgroundColor: active ? "rgba(59,224,188,0.86)" : "var(--color-v2-panel-muted)", color: active ? "#071411" : "var(--color-settings-text-secondary)" }}
        type="button"
        whileTap={{ scale: 0.95 }}
      >
        {active ? "On" : "Off"}
      </motion.button>
    </div>

  );

}

type icon_action_props = {

  active: boolean;
  color?: string;
  fill?: boolean;
  icon: string;
  label: string;
  on_click: () => void;

};

type server_player_row_props = {

  active_actions: readonly player_action[];
  index: number;
  on_action: (action: player_action) => void;
  on_select: () => void;
  player: server_player_state;
  reduced_motion: boolean;
  refresh_revision: number;
  selected: boolean;
  shape: string;
  stage: "detail" | "hidden" | "visible";

};

type selected_player_panel_props = {

  active_actions: readonly player_action[];
  action_failed: boolean;
  action_message: string;
  on_action: (action: player_action) => void;
  on_close: () => void;
  page_active: boolean;
  player: server_player_state;
  reduced_motion: boolean;

};

type player_action_button_props = {

  active: boolean;
  icon: string;
  label: string;
  on_click: () => void;

};

const __player_actions: readonly { action: player_action; icon: string; label: string }[] = [

  { action: "teleport", icon: __teleport_icon, label: "Teleport" },
  { action: "spectate", icon: __spectate_icon, label: "Spectate" },
  { action: "track", icon: __track_icon, label: "Track" },

];

/**begin icon action */
function __IconAction({ active, color = __control_colors.jump, fill = false, icon, label, on_click }: icon_action_props) {

  const [open, set_open] = useState(false);
  const __reduced_motion = useReducedMotion();
  const __tooltip_in     = __reduced_motion ? { duration: 0 } : { delay: 0.08, duration: 0.15, ease: "easeOut" } as const;
  const __tooltip_out    = __reduced_motion ? { duration: 0 } : { duration: 0.05, ease: "easeOut" } as const;

  return (

    <motion.div
      className={fill ? "relative min-w-0 flex-1" : "relative shrink-0"}
      onMouseEnter={() => set_open(true)}
      onMouseLeave={() => set_open(false)}
      variants={__item_variants}
    >
      <motion.span
        animate={{ backgroundColor: color, opacity: active ? 0.56 : 0, scale: active ? 1 : 0.92 }}
        aria-hidden="true"
        className="pointer-events-none absolute inset-[5px] rounded-[11px] blur-[11px]"
        initial={false}
        transition={__control_motion}
      />
      <motion.button
        aria-label={label}
        className={`relative grid h-[52px] cursor-pointer place-items-center rounded-[9px] border-0 outline-0 ${fill ? "w-full" : "w-[52px]"}`}
        onBlur={() => set_open(false)}
        onClick={on_click}
        onFocus={() => set_open(true)}
        style={{ backgroundColor: active ? color : "var(--color-v2-panel-muted)", color: active ? "#ffffff" : "var(--color-settings-text-secondary)" }}
        transition={__control_motion}
        type="button"
        whileTap={{ scale: 0.92 }}
      >
        <__Icon class_name="size-5" src={icon} />
      </motion.button>

      <AnimatePresence>
        {open && (

          <div className="pointer-events-none absolute bottom-full left-1/2 z-50 -translate-x-1/2 pb-[10px]">
            <motion.span
              animate={{ opacity: 1, scale: 1, y: 0 }}
              className="relative block origin-bottom whitespace-nowrap rounded-[10px] bg-v2-tooltip px-[11px] py-[8px] text-[11px] leading-none font-medium text-settings-text-primary shadow-[0_10px_28px_rgba(0,0,0,0.28)] ring-1 ring-settings-border"
              exit={{ opacity: 0, scale: 0.98, transition: __tooltip_out, y: 3 }}
              initial={{ opacity: 0, scale: 0.98, y: 4 }}
              role="tooltip"
              transition={__tooltip_in}
            >
              <span className="relative">{label}</span>
              <svg aria-hidden="true" className="absolute top-full left-1/2 size-[9px] -translate-x-1/2 fill-v2-tooltip" viewBox="0 0 12 12">
                <path d="M0 0C5.48 8 6.5 8 12 0Z" />
              </svg>
            </motion.span>
          </div>

        )}
      </AnimatePresence>
    </motion.div>

  );

}

function __PlayerActionButton({ active, icon, label, on_click }: player_action_button_props) {

  const __reduced_motion = useReducedMotion();

  return (

    <motion.button
      aria-label={label}
      aria-pressed={active}
      className="grid size-8 shrink-0 cursor-pointer place-items-center rounded-[9px] border border-settings-border outline-none focus-visible:ring-2 focus-visible:ring-[#4e8cff]"
      onClick={on_click}
      style={{ backgroundColor: active ? "rgba(78,140,255,0.9)" : "var(--color-v2-panel-inset)", color: active ? "#ffffff" : "var(--color-settings-text-secondary)" }}
      title={label}
      transition={__control_motion}
      type="button"
      whileHover={{ backgroundColor: active ? "rgba(78,140,255,1)" : "var(--color-v2-panel-inset-hover)", color: active ? "#ffffff" : "var(--color-settings-text-primary)" }}
      whileTap={{ scale: __reduced_motion ? 1 : 0.92 }}
    >
      <__Icon class_name="size-4" src={icon} />
    </motion.button>

  );

}

function __ServerPlayerRow({ active_actions, index, on_action, on_select, player, reduced_motion, refresh_revision, selected, shape, stage }: server_player_row_props) {

  const __initial                    = player.display_name.trim().charAt(0).toUpperCase() || "?";
  const [focused, set_focused]       = useState(false);
  const __actions_visible            = Boolean(player.player_generation || !has_backend());
  const __variants                   = get_roster_row_variants(reduced_motion, index);
  const __selected_opacity           = selected ? 0.075 : focused ? 0.03 : 0;
  const __layout_transition          = reduced_motion ? { duration: 0 } : { damping: 34, mass: 0.72, stiffness: 420, type: "spring" as const };
  const __refresh_overlay_transition = reduced_motion ? { duration: 0 } : { duration: 0.48, ease: [0.16, 1, 0.3, 1] as const };

  return (

    <motion.div
      animate={stage}
      aria-expanded={focused}
      aria-label={`Focus ${player.display_name}`}
      aria-pressed={selected}
      className={`relative isolate grid h-[60px] cursor-pointer grid-cols-[36px_minmax(0,1fr)_auto] items-center gap-2 overflow-hidden bg-v2-panel-inset px-2.5 outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500 ${shape}`}
      data-roster-revision={refresh_revision}
      data-roster-row={player.name}
      exit="exit"
      initial={stage === "hidden" ? "hidden" : "enter"}
      layout={reduced_motion ? false : "position"}
      onClick={() => {

        set_focused(true);
        on_select();

      }}
      onKeyDown={(event) => {

        if (event.key !== "Enter" && event.key !== " ") return;

        event.preventDefault();
        set_focused(true);
        on_select();

      }}
      onMouseLeave={() => set_focused(false)}
      role="button"
      tabIndex={0}
      transition={{ layout: __layout_transition }}
      variants={__variants}
    >
      <motion.span
        animate={{ opacity: __selected_opacity }}
        aria-hidden="true"
        className="pointer-events-none absolute inset-0 z-0 bg-settings-text-primary"
        data-player-selected-fill
        initial={false}
        transition={__control_motion}
      />
      <motion.span
        animate={{ opacity: 0 }}
        aria-hidden="true"
        className="pointer-events-none absolute inset-0 z-0 bg-settings-text-primary"
        initial={{ opacity: reduced_motion ? 0 : 0.07 }}
        key={refresh_revision}
        transition={__refresh_overlay_transition}
      />
      <div className="relative z-10 size-9 overflow-hidden rounded-full border border-settings-border bg-v2-panel-muted">
        {player.avatar_url ? (

          <img alt={`${player.display_name} avatar`} className="size-full object-cover" src={player.avatar_url} />

        ) : (

          <div className="grid size-full place-items-center bg-[linear-gradient(145deg,#30343b,#202226)] text-[18px] font-semibold text-white/62">{__initial}</div>

        )}
      </div>
      <div className="relative z-10 min-w-0">
        <p className="m-0 truncate text-[14px] leading-[18px] font-semibold tracking-[-0.01em] text-settings-text-primary">{player.display_name}</p>
        <AnimatePresence initial={false}>
          {focused || selected ? (

            <motion.p animate={{ height: 14, opacity: 1, y: 0 }} className="mt-0.5 mb-0 truncate text-[10px] leading-[14px] font-medium text-settings-text-secondary" exit={{ height: 0, opacity: 0, y: -2 }} initial={{ height: 0, opacity: 0, y: -2 }} transition={__control_motion}>@{player.name}</motion.p>

          ) : null}
        </AnimatePresence>
      </div>
      <AnimatePresence initial={false}>
        {focused && __actions_visible ? (

          <motion.div animate={{ opacity: 1, scale: 1, x: 0 }} className="relative z-10 flex items-center gap-1" exit={{ opacity: 0, scale: 0.96, x: 4 }} initial={{ opacity: 0, scale: 0.96, x: 4 }} transition={__control_motion}>
            {__player_actions.map((action) => (

              <__PlayerActionButton
                active={active_actions.includes(action.action)}
                icon={action.icon}
                key={action.action}
                label={`${action.label} ${player.display_name}`}
                on_click={() => on_action(action.action)}
              />

            ))}
          </motion.div>

        ) : null}
      </AnimatePresence>
    </motion.div>

  );

}

/**begin roster row variants */
function get_roster_row_variants(reduced_motion: boolean, index: number): Variants {

  if (reduced_motion) return {

    detail: { filter: "blur(0px)", opacity: 1, scale: 1, y: 0, transition: { duration: 0 } },
    enter: { filter: "blur(0px)", opacity: 1, scale: 1, y: 0 },
    exit: { filter: "blur(0px)", opacity: 0, scale: 1, y: 0, transition: { duration: 0 } },
    hidden: { filter: "blur(0px)", opacity: 0, scale: 1, y: 0, transition: { duration: 0 } },
    visible: { filter: "blur(0px)", opacity: 1, scale: 1, y: 0, transition: { duration: 0 } },

  };

  const __delay = Math.min(index, 8) * 0.028;
  const __show  = {

    delay: __delay,
    duration: 0.34,
    ease: [0.16, 1, 0.3, 1] as const,

  };

  return {

    detail: { filter: "blur(0px)", opacity: 1, scale: 1, transition: __show, y: 0 },
    enter: { filter: "blur(4px)", opacity: 0, scale: 0.965, y: 10 },
    exit: { filter: "blur(3px)", opacity: 0, scale: 0.975, transition: { duration: 0.18, ease: [0.4, 0, 1, 1] }, y: -6 },
    hidden: { filter: "blur(2px)", opacity: 0, scale: 0.985, transition: { duration: 0.14, ease: "easeIn" }, y: 8 },
    visible: { filter: "blur(0px)", opacity: 1, scale: 1, transition: __show, y: 0 },

  };

}

function format_player_stat(value: number | null | undefined) {

  if (!has_player_stat(value)) return "Unavailable";

  return Math.round(value).toLocaleString();

}

/**begin player stat availability */
function has_player_stat(value: number | null | undefined): value is number {

  return value !== null && value !== undefined && Number.isFinite(value);

}

/**begin stack shape */
function get_stack_shape(index: number, length: number) {

  if (length === 1) return "rounded-[18px]";
  if (index === 0) return "rounded-t-[18px] rounded-b-[8px]";
  if (index === length - 1) return "rounded-t-[8px] rounded-b-[18px]";
  return "rounded-[8px]";

}

function __SelectedPlayerPanel({ active_actions, action_failed, action_message, on_action, on_close, page_active, player, reduced_motion }: selected_player_panel_props) {

  const [avatar_failed, set_avatar_failed] = useState(false);
  const __team                             = player.team_name?.trim() ?? "";
  const __life_state                       = player.life_state?.trim() ?? "";
  const __relation                         = player.teammate === true ? "Teammate" : player.friend === true ? "Friend" : player.teammate === false || player.friend === false ? "Other Player" : "";
  const __actions_visible                  = Boolean(player.player_generation || !has_backend());
  const __fling_visible                    = !has_backend();
  const __details                          = [

    ...(has_player_stat(player.user_id) ? [{ icon: __player_id_icon, label: "User ID", value: String(player.user_id) }] : []),
    ...(has_player_stat(player.health) && has_player_stat(player.max_health) ? [{ icon: __health_icon, label: "Health", value: `${format_player_stat(player.health)} / ${format_player_stat(player.max_health)}` }] : []),
    ...(__life_state ? [{ icon: __heart_icon, label: "State", value: __life_state.charAt(0).toUpperCase() + __life_state.slice(1) }] : []),
    ...(has_player_stat(player.distance) ? [{ icon: __distance_icon, label: "Distance", value: `${format_player_stat(player.distance)} studs` }] : []),
    ...(__team ? [{ icon: __team_icon, label: "Team", value: __team }] : []),
    ...(__relation ? [{ icon: __team_icon, label: "Relation", value: __relation }] : []),

  ] as const;
  const __spectating = active_actions.includes("spectate");
  const __tracking   = active_actions.includes("track");
  const __exit       = page_active ? {

    filter: reduced_motion ? "blur(0px)" : "blur(5px)",
    height: reduced_motion ? 622 : 574,
    opacity: 0,
    scale: reduced_motion ? 1 : 0.94,
    width: reduced_motion ? 340 : 280,
    x: reduced_motion ? 0 : -260,
    y: 0,

  } : {

    filter: reduced_motion ? "blur(0px)" : "blur(3px)",
    height: 622,
    opacity: 0,
    scale: 1,
    width: 340,
    x: reduced_motion ? 0 : -44,
    y: 0,

  };
  const __transition = reduced_motion ? { duration: 0 } : page_active ? {

    filter: { duration: 0.22, ease: "easeOut" },
    height: { damping: 31, mass: 0.86, stiffness: 280, type: "spring" as const },
    opacity: { duration: 0.16, ease: "easeOut" },
    scale: { damping: 30, mass: 0.82, stiffness: 300, type: "spring" as const },
    width: { damping: 31, mass: 0.86, stiffness: 280, type: "spring" as const },
    x: { damping: 31, mass: 0.86, stiffness: 280, type: "spring" as const },
    y: { damping: 31, mass: 0.86, stiffness: 280, type: "spring" as const },

  } : {

    delay: 3 * __frame_stagger,
    duration: 0.3,
    ease: [0.22, 1, 0.36, 1] as const,

  };

  return (

    <motion.aside
      animate={{ filter: "blur(0px)", height: 622, opacity: 1, scale: 1, width: 340, x: 0, y: 0 }}
      aria-label="Selected player details"
      className="absolute top-0 left-[696px] z-10 flex h-[622px] origin-left flex-col overflow-hidden rounded-[28px] bg-v2-panel px-[18px] py-[18px] text-settings-text-primary shadow-[0_24px_56px_rgba(0,0,0,0.34)] [corner-shape:squircle]"
      data-v2-theme-panel
      exit={__exit}
      initial={{ filter: reduced_motion ? "blur(0px)" : "blur(5px)", height: reduced_motion ? 622 : 574, opacity: 0, scale: reduced_motion ? 1 : 0.94, width: reduced_motion ? 340 : 280, x: reduced_motion ? 0 : -260, y: 0 }}
      transition={__transition}
    >
      <div className="relative flex h-10 shrink-0 items-center justify-center">
        <motion.button
          aria-label="Close selected player"
          className="absolute left-0 grid size-10 cursor-pointer place-items-center rounded-full border-0 bg-v2-panel-inset p-0 text-settings-text-primary outline-none focus-visible:ring-2 focus-visible:ring-[#4e8cff]"
          onClick={on_close}
          transition={__control_motion}
          type="button"
          whileHover={{ backgroundColor: "var(--color-v2-panel-inset-hover)" }}
          whileTap={{ scale: reduced_motion ? 1 : 0.9 }}
        >
          <__Icon class_name="size-[18px]" src={__back_icon} />
        </motion.button>
        <p className="m-0 text-[17px] leading-none font-medium tracking-[-0.02em] text-settings-text-primary">Selected Player</p>
      </div>

      <div
        className="mt-[10px] min-h-0 flex-1 overflow-y-auto overscroll-contain pt-3 pb-7 [mask-image:linear-gradient(to_bottom,transparent_0%,#000_12px,#000_calc(100%-32px),transparent_100%)] [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
        data-player-scroll
      >
        <div className="flex flex-col items-center">
          <div className="size-[92px] overflow-hidden rounded-full border border-settings-border bg-v2-panel-muted p-[3px] shadow-[0_14px_32px_rgba(0,0,0,0.18)]">
            <div className="size-full overflow-hidden rounded-full bg-[#202225]">
              {player.avatar_url && !avatar_failed ? (

                <img alt={`${player.display_name} avatar`} className="size-full object-cover" onError={() => set_avatar_failed(true)} src={player.avatar_url} />

              ) : (

                <img alt={`${player.display_name} fallback avatar`} className="size-full object-cover object-[center_34%]" src={__player_fallback} />

              )}
            </div>
          </div>
          <p className="mt-[10px] mb-0 max-w-full truncate text-[24px] leading-[30px] font-medium tracking-[-0.035em] text-settings-text-primary">{player.display_name}</p>
          <p className="mt-0.5 mb-0 max-w-full truncate text-[13px] leading-[17px] font-normal text-settings-text-secondary" data-player-field="Username">@{player.name}</p>
        </div>

        {__details.length > 0 ? (

          <div className="mt-[12px] grid gap-[2px]" data-player-fields>
            {__details.map((detail, index) => {

              const __shape = get_stack_shape(index, __details.length);

              return (

                <div className={`flex h-[48px] items-center gap-2.5 bg-v2-panel-inset px-3.5 text-[12px] leading-none ${__shape}`} data-player-field={detail.label} key={detail.label}>
                  <span className="grid shrink-0 place-items-center text-settings-text-secondary" data-player-icon={detail.label}>
                    <__Icon class_name="size-[18px]" src={detail.icon} />
                  </span>
                  <span className="shrink-0 font-normal text-settings-text-secondary">{detail.label}</span>
                  <span className="ml-auto min-w-0 truncate text-right font-medium text-settings-text-primary" title={detail.value}>{detail.value}</span>
                </div>

              );

            })}
          </div>

        ) : null}

        {__actions_visible ? (

          <div className="mt-[12px]">
            <p className="mb-[7px] text-[11px] leading-none font-normal text-settings-text-secondary">Actions</p>
            {action_message ? (

              <p
                className={`mt-0 mb-[7px] rounded-[8px] bg-v2-panel-inset px-3 py-2 text-[11px] leading-[15px] ${action_failed ? "text-[#ff8f9a]" : "text-settings-text-secondary"}`}
                role={action_failed ? "alert" : "status"}
              >
                {action_message}
              </p>

            ) : null}
            <div className="grid gap-[2px]" data-player-actions>
              <motion.button
                aria-label={`Teleport selected ${player.display_name}`}
                className="flex h-[50px] w-full cursor-pointer items-center gap-2.5 rounded-t-[18px] rounded-b-[8px] border-0 bg-v2-panel-inset px-3.5 text-left outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#4e8cff]"
                data-player-action="Teleport"
                onClick={() => on_action("teleport")}
                transition={__control_motion}
                type="button"
                whileHover={{ backgroundColor: "var(--color-v2-panel-inset-hover)" }}
                whileTap={{ scale: reduced_motion ? 1 : 0.99 }}
              >
                <__Icon class_name="size-[17px] text-settings-text-secondary" src={__teleport_icon} />
                <span className="text-[12px] font-normal text-settings-text-primary">Teleport</span>
                <span className="ml-auto text-[12px] font-normal text-settings-text-secondary">Go</span>
                <__Icon class_name="size-[15px] text-settings-text-tertiary" src={__chevron_icon} />
              </motion.button>
              <div className="flex h-[50px] items-center gap-2.5 rounded-[8px] bg-v2-panel-inset px-3.5" data-player-action="Spectate">
                <__Icon class_name="size-[17px] text-settings-text-secondary" src={__spectate_icon} />
                <span className="text-[12px] font-normal text-settings-text-primary">Spectate</span>
                <span className="ml-auto"><__SettingsToggle checked={__spectating} label={`Spectate selected ${player.display_name}`} on_change={() => on_action("spectate")} /></span>
              </div>
              <div className={`flex h-[50px] items-center gap-2.5 bg-v2-panel-inset px-3.5 ${__fling_visible ? "rounded-[8px]" : "rounded-t-[8px] rounded-b-[18px]"}`} data-player-action="Track">
                <__Icon class_name="size-[17px] text-settings-text-secondary" src={__track_icon} />
                <span className="text-[12px] font-normal text-settings-text-primary">Track</span>
                <span className="ml-auto"><__SettingsToggle checked={__tracking} label={`Track selected ${player.display_name}`} on_change={() => on_action("track")} /></span>
              </div>
              {__fling_visible ? <motion.button
                aria-label={`Fling selected ${player.display_name}`}
                className="flex h-[50px] w-full cursor-pointer items-center gap-2.5 rounded-t-[8px] rounded-b-[18px] border-0 bg-v2-panel-inset px-3.5 text-left outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#4e8cff]"
                data-player-action="Fling Player"
                onClick={() => on_action("fling")}
                transition={__control_motion}
                type="button"
                whileHover={{ backgroundColor: "var(--color-v2-panel-inset-hover)" }}
                whileTap={{ scale: reduced_motion ? 1 : 0.99 }}
              >
                <__Icon class_name="size-[17px] text-settings-text-secondary" src={__fling_icon} />
                <span className="text-[12px] font-normal text-settings-text-primary">Fling Player</span>
                <__Icon class_name="ml-auto size-[15px] text-settings-text-tertiary" src={__chevron_icon} />
              </motion.button> : null}
            </div>
          </div>

        ) : null}
      </div>
    </motion.aside>

  );

}

/**begin player panel */
function __PlayerPanel({ active = true, control_error, elapsed, on_commit, on_player_action, on_refresh, on_rescan, on_reset, on_value, ping, player_action_failed, player_action_message, state, transition }: player_panel_props) {

  const [detail, set_detail]                     = useState(false);
  const [query, set_query]                       = useState("");
  const [selected_player_key, set_selected_key] = useState<string | null>(null);
  const __player                                 = state?.player;
  const __mods               = state?.player_mods;
  const __actions            = state?.player_actions ?? { spectate: null, track: null };
  const __roster             = state?.player_roster ?? __loading_player_roster;
  const __server_players     = sort_server_players(__roster.players, __actions.track);
  const __search             = query.trim().toLowerCase();
  const __filtered_players   = __search.length === 0 ? __server_players : __server_players.filter((player) =>
    player.display_name.toLowerCase().includes(__search) || player.name.toLowerCase().includes(__search));
  const __selected_player    = selected_player_key === null
    ? null
    : __server_players.find((player) => get_player_key(player) === selected_player_key) ?? null;
  const __roster_message     = get_player_roster_message(__roster);
  const __reduced_motion     = transition.duration === 0;
  const __dashboard          = get_dashboard_variants(__reduced_motion);
  const __player_frame       = get_frame_variants(__reduced_motion, 0);
  const __server_frame       = get_frame_variants(__reduced_motion, 1);
  const __activity_frame     = get_activity_variants(__reduced_motion);
  const __side_stage         = active && !detail ? "visible" : "hidden";
  const __activity_stage     = !active ? (detail ? "detail_hidden" : "hidden") : detail ? "detail" : "visible";
  const __item_stage         = !active ? "hidden" : detail ? "detail" : "visible";

  useEffect(() => {

    if (active) return;

    set_selected_key(null);

  }, [active]);

  return (

    <motion.section
      aria-label="Player dashboard"
      className="relative h-[622px] max-h-[622px] w-[760px]"
      data-detail-view={detail}
      data-v2-theme-zone="home"
      variants={__dashboard}
    >
      <motion.div
        animate={__side_stage}
        aria-hidden={detail}
        className="absolute top-0 left-0 flex h-[622px] w-[350px] flex-col items-center overflow-hidden rounded-[28px] bg-v2-panel px-[24px] pt-[24px] pb-[22px] text-settings-text-primary shadow-[0_24px_56px_rgba(0,0,0,0.34)] [corner-shape:squircle]"
        data-v2-frame="player"
        inert={detail}
        initial="hidden"
        variants={__player_frame}
      >
        {__player ? (

          <>
            <motion.div className="relative size-[180px] shrink-0 rounded-full bg-[#4e8cff] p-[4px]" variants={__item_variants}>
              <div className="size-full overflow-hidden rounded-full bg-[#202225] p-[8px]">
                <div className="size-full overflow-hidden rounded-full bg-[#191b1d]">
                  {__player.avatar_url ? (

                    <img alt={`${__player.display_name} avatar`} className="size-full object-cover" src={__player.avatar_url} />

                  ) : (

                    <div className="grid size-full place-items-center opacity-20"><img alt="" className="w-16" src={__logo} /></div>

                  )}
                </div>
              </div>
            </motion.div>

            <motion.p className="mt-[22px] mb-0 max-w-full truncate text-[22px] leading-tight font-medium tracking-[-0.025em] text-settings-text-primary" variants={__item_variants}>{__player.display_name}</motion.p>
            <motion.p className="mt-2 mb-0 max-w-full truncate text-[14px] leading-tight font-medium text-settings-text-secondary" variants={__item_variants}>{__player.name}</motion.p>

            <div className="mt-[24px] grid h-[48px] w-full grid-cols-3 text-center">
              <__ProfileFact label="Joined" value={format_joined_long(__player.created_at)} />
              <__ProfileFact label={`${format_count(__player.friends_joined)} friends`} value="joined" />
              <__ProfileFact label={`${format_count(__player.friends_online)} friends`} value="online" />
            </div>
          </>

        ) : <__PlayerIdentitySkeleton reduced_motion={__reduced_motion} />}

        <div className={`mt-[28px] flex w-full flex-col gap-[12px] ${control_error ? "mb-[18px]" : ""}`}>
          <div className="grid w-full gap-[10px]">
            <__ControlRow
              active={__mods?.fly_enabled ?? false}
              color={__control_colors.flight}
              label="Flight"
              max={500}
              min={1}
              on_change={(value) => on_value({ fly_speed: value })}
              on_commit={(value) => on_commit({ fly_speed: value })}
              on_toggle={() => void on_commit({ fly_enabled: !__mods?.fly_enabled })}
              unit="studs/s"
              value={__mods?.fly_speed ?? 50}
            />
            <__ControlRow
              active={__mods?.walkspeed_enabled ?? false}
              color={__control_colors.speed}
              label="Speed"
              max={500}
              min={0}
              on_change={(value) => on_value({ walkspeed: value })}
              on_commit={(value) => on_commit({ walkspeed: value })}
              on_toggle={() => void on_commit({ walkspeed_enabled: !__mods?.walkspeed_enabled })}
              unit="studs/s"
              value={__mods?.walkspeed ?? 32}
            />
            <__ControlRow
              active={__mods?.jump_power_enabled ?? false}
              color={__control_colors.jump}
              label="Jump"
              max={500}
              min={0}
              on_change={(value) => on_value({ jump_power: value })}
              on_commit={(value) => on_commit({ jump_power: value })}
              on_toggle={() => void on_commit({ jump_power_enabled: !__mods?.jump_power_enabled })}
              unit="studs"
              value={__mods?.jump_power ?? 50}
            />
          </div>

          <div className="flex w-full gap-[10px]">
            <__IconAction active={false} color={__control_colors.flight} fill icon={__reset_icon} label="Reset modifiers" on_click={on_reset} />
            <__IconAction active={__mods?.noclip_enabled ?? false} color={__control_colors.speed} fill icon={__eye_icon} label="Noclip" on_click={() => void on_commit({ noclip_enabled: !__mods?.noclip_enabled })} />
            <__IconAction active={__mods?.spinbot_enabled ?? false} color={__control_colors.flight} fill icon={__heart_icon} label="Spin" on_click={() => void on_commit({ spinbot_enabled: !__mods?.spinbot_enabled })} />
            <__IconAction active={__mods?.freecam_enabled ?? false} color={__control_colors.jump} fill icon={__camera_icon} label="Free Cam" on_click={() => void on_commit({ freecam_enabled: !__mods?.freecam_enabled })} />
          </div>
        </div>
        {control_error && (

          <motion.p
            animate={{ opacity: 1, y: 0 }}
            className="absolute right-[24px] bottom-[10px] left-[24px] m-0 truncate text-center text-[9px] leading-none font-medium text-[#ff8f9a]"
            initial={{ opacity: 0, y: 2 }}
            title={control_error}
            transition={transition}
          >
            {control_error}
          </motion.p>

        )}
      </motion.div>

      <motion.div
        animate={__side_stage}
        aria-hidden={detail}
        className="absolute top-0 left-[376px] z-10 h-[196px] w-[384px] overflow-visible rounded-[28px] bg-v2-panel px-[26px] py-[25px] text-settings-text-primary shadow-[0_24px_56px_rgba(0,0,0,0.34)] [corner-shape:squircle]"
        data-v2-frame="server"
        inert={detail}
        initial="hidden"
        variants={__server_frame}
      >
        <motion.p className="m-0 text-[22px] leading-none font-medium tracking-[-0.025em] text-settings-text-primary" variants={__item_variants}>Server</motion.p>
        {__player ? (

          <div className="mt-[27px] grid gap-[17px] text-[15px] leading-none font-medium text-settings-text-primary">
            <motion.p className="m-0" variants={__item_variants}>{format_server_count(state?.player_count, state?.server_capacity)} <span className="text-settings-text-secondary">players</span></motion.p>
            <motion.p className="m-0" variants={__item_variants}>{elapsed} <span className="text-settings-text-secondary">elapsed</span></motion.p>
            <motion.p className="m-0" variants={__item_variants}>{ping === null ? "--" : Math.round(ping)} <span className="text-settings-text-secondary">ms ping</span></motion.p>
          </div>

        ) : <__ServerFactsSkeleton reduced_motion={__reduced_motion} />}
        <div className="absolute top-[45px] right-[24px] grid gap-[12px]">
          <__ServerAction icon={__shuffle_icon} label="Rescan Roblox" on_click={() => void on_rescan()} />
          <__ServerAction icon={__refresh_icon} label="Refresh data" on_click={() => void on_refresh()} />
        </div>
      </motion.div>

      <motion.div
        animate={__activity_stage}
        className="absolute top-[222px] left-[376px] z-20 h-[400px] w-[384px] min-h-0 overflow-hidden rounded-[28px] bg-v2-panel px-[26px] py-[27px] text-settings-text-primary shadow-[0_24px_56px_rgba(0,0,0,0.34)] [corner-shape:squircle]"
        data-expanded={detail}
        data-v2-frame="activity"
        initial="hidden"
        variants={__activity_frame}
      >
        <div className="flex items-center gap-4">
          <motion.p className="m-0 min-w-0 shrink-0 truncate text-[22px] leading-none font-normal tracking-[-0.025em] text-settings-text-primary" variants={__item_variants}>Players in Server</motion.p>
          <AnimatePresence initial={false}>
            {detail ? (

              <motion.label
                animate={{ filter: "blur(0px)", opacity: 1, scale: 1, x: 0 }}
                className="ml-auto flex h-[38px] w-[200px] shrink-0 items-center gap-2 rounded-full border border-settings-border bg-v2-panel-inset px-3.5 text-settings-text-secondary focus-within:border-[#4e8cff]/55 focus-within:ring-2 focus-within:ring-[#4e8cff]/14"
                exit={{ filter: __reduced_motion ? "blur(0px)" : "blur(3px)", opacity: 0, scale: __reduced_motion ? 1 : 0.96, x: __reduced_motion ? 0 : 10 }}
                initial={{ filter: __reduced_motion ? "blur(0px)" : "blur(3px)", opacity: 0, scale: __reduced_motion ? 1 : 0.96, x: __reduced_motion ? 0 : 10 }}
                transition={{ duration: __reduced_motion ? 0 : 0.22, ease: [0.22, 1, 0.36, 1] }}
              >
                <__Icon class_name="size-[15px] text-settings-text-secondary" src={__search_icon} />
                <input
                  aria-label="Search Player"
                  autoComplete="off"
                  className="min-w-0 flex-1 border-0 bg-transparent p-0 text-[13px] font-normal text-settings-text-primary outline-none placeholder:text-settings-text-tertiary"
                  onChange={(event) => set_query(event.target.value)}
                  placeholder="Search Player"
                  spellCheck={false}
                  type="search"
                  value={query}
                />
              </motion.label>

            ) : null}
          </AnimatePresence>
          <motion.button
            aria-label={detail ? "Close player details" : "Show player details"}
            aria-expanded={detail}
            className={`${detail ? "" : "ml-auto"} grid size-10 shrink-0 cursor-pointer place-items-center border-0 bg-transparent p-0 text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#4e8cff]`}
            onClick={() => set_detail((current) => {

              if (current) {

                set_query("");
                set_selected_key(null);

              }
              return !current;

            })}
            title={detail ? "Close player details" : "Show player details"}
            transition={__control_motion}
            type="button"
            whileHover={{ color: "var(--color-settings-text-primary)" }}
            whileTap={{ scale: __reduced_motion ? 1 : 0.92 }}
          >
            <AnimatePresence initial={false} mode="wait">
              <motion.span
                animate={{ filter: "blur(0px)", opacity: 1, rotate: 0, scale: 1 }}
                className="grid place-items-center"
                exit={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, rotate: __reduced_motion ? 0 : -14, scale: __reduced_motion ? 1 : 0.72 }}
                initial={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, rotate: __reduced_motion ? 0 : 14, scale: __reduced_motion ? 1 : 0.72 }}
                key={detail ? "close" : "open"}
                transition={{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }}
              >
                {detail ? (

                  <span data-detail-icon="close"><__Icon class_name="size-[18px]" src={__close_icon} /></span>

                ) : (

                  <span data-detail-icon="open"><__Icon class_name="size-[18px]" src={__open_icon} /></span>

                )}
              </motion.span>
            </AnimatePresence>
          </motion.button>
        </div>
        <motion.div aria-live="polite" className="mt-4 grid max-h-[calc(100%-56px)] gap-[2px] overflow-y-auto pr-1 pb-7 [mask-image:linear-gradient(to_bottom,#000_0%,#000_calc(100%-32px),transparent_100%)] [scrollbar-color:var(--color-settings-border-hover)_transparent] [scrollbar-width:thin]" variants={__item_variants}>
          {__roster.status === "stale" && __server_players.length > 0 ? (

            <div className="rounded-[10px] border border-v2-warning/20 bg-v2-warning/8 px-3 py-2 text-[11px] font-medium text-v2-warning" title={__roster.error ?? undefined}>Roster may be outdated</div>

          ) : null}
          <AnimatePresence initial={false}>
            {__filtered_players.length > 0 ? __filtered_players.map((player, index) => {

              const __key     = get_player_key(player);
              const __active  = get_player_actions(__actions, __key);

              return (

                <__ServerPlayerRow
                  active_actions={__active}
                  index={index}
                  key={__key}
                  on_action={(action) => void on_player_action(player, action, is_player_action_once(action) || !__active.includes(action))}
                  on_select={() => {

                    if (detail) set_selected_key(__key);

                  }}
                  player={player}
                  reduced_motion={__reduced_motion}
                  refresh_revision={__roster.generation}
                  selected={detail && selected_player_key === __key}
                  shape={get_stack_shape(index, __filtered_players.length)}
                  stage={__item_stage}
                />

              );

            }) : __roster.status === "loading" && !__search ? (

              <__PlayerRosterSkeleton key="roster-loading" reduced_motion={__reduced_motion} />

            ) : (

              <motion.div
                animate={{ filter: "blur(0px)", opacity: 1, y: 0 }}
                className="grid min-h-36 place-items-center px-4 text-center text-[13px] font-medium text-settings-text-tertiary"
                exit={{ filter: __reduced_motion ? "blur(0px)" : "blur(3px)", opacity: 0, y: __reduced_motion ? 0 : -6 }}
                initial={{ filter: __reduced_motion ? "blur(0px)" : "blur(3px)", opacity: 0, y: __reduced_motion ? 0 : 8 }}
                key={__search ? "roster-search-empty" : `roster-${__roster.status}`}
                title={__roster.error ?? undefined}
                transition={__reduced_motion ? { duration: 0 } : { duration: 0.22, ease: [0.22, 1, 0.36, 1] }}
              >
                {__search ? "No players found" : __roster_message}
              </motion.div>

            )}
          </AnimatePresence>
        </motion.div>
      </motion.div>

      <AnimatePresence mode="popLayout">
        {detail && __selected_player ? (

          <__SelectedPlayerPanel
            active_actions={get_player_actions(__actions, selected_player_key ?? "")}
            action_failed={Boolean(control_error) || player_action_failed}
            action_message={control_error || player_action_message}
            key={selected_player_key}
            on_action={(action) => void on_player_action(__selected_player, action, is_player_action_once(action) || !get_player_actions(__actions, selected_player_key ?? "").includes(action))}
            on_close={() => set_selected_key(null)}
            page_active={active}
            player={__selected_player}
            reduced_motion={__reduced_motion}
          />

        ) : null}
      </AnimatePresence>
    </motion.section>

  );

}

type greeting_props = {

  date: Date;
  days_left: number | null;
  discord_name: string;

};

/**begin greeting */
function __Greeting({ date, days_left, discord_name }: greeting_props) {

  return (

    <motion.section
      aria-label="Account greeting"
      className="relative z-10 w-[510px]"
      variants={__greeting_variants}
    >
      <motion.p
        className="m-0 truncate text-[30px] leading-[1.08] font-medium tracking-[-0.035em] text-white"
        variants={__item_variants}
      >
        {get_greeting(date)}, {discord_name}
      </motion.p>
      <motion.p
        className="mt-[9px] mb-0 text-[14px] leading-none font-medium tracking-[-0.01em] text-white/38"
        variants={__item_variants}
      >
        {format_days_left(days_left)}
      </motion.p>
    </motion.section>

  );

}

/**begin greeting copy */
function get_greeting(date: Date) {

  const __hour = date.getHours();
  if (__hour >= 5 && __hour < 12) return "Good Morning";
  if (__hour >= 12 && __hour < 17) return "Good Afternoon";
  if (__hour >= 17 && __hour < 22) return "Good Evening";
  return "Good Night";

}

/**begin days left */
function format_days_left(value: number | null) {

  if (value === null) return "You have -- days left";
  const __days = Math.max(0, Math.floor(value));
  return `You have ${__days} ${__days === 1 ? "day" : "days"} left`;

}

/**begin dashboard variants */
function get_dashboard_variants(reduced_motion: boolean): Variants {

  if (reduced_motion) return {

    hidden: { transition: { duration: 0 } },
    visible: { transition: { duration: 0 } },

  };

  return {

    hidden: { transition: { when: "afterChildren" } },
    visible: { transition: { when: "beforeChildren" } },

  };

}

/**begin frame variants */
function get_frame_variants(reduced_motion: boolean, frame_index: number): Variants {

  if (reduced_motion) return {

    hidden: { opacity: 0, transition: { duration: 0 }, x: 0 },
    visible: { opacity: 1, transition: { duration: 0 }, x: 0 },

  };

  const __delay = frame_index * __frame_stagger;

  return {

    hidden: {

      opacity: 0,
      transition: {

        ...__frame_close,
        delayChildren: __delay,
        opacity: { ...__frame_close.opacity, delay: __delay },
        x: { ...__frame_close.x, delay: __delay },

      },
      x: -44,

    },
    visible: {

      opacity: 1,
      transition: {

        ...__frame_open,
        delayChildren: __frame_open.delayChildren + __delay,
        opacity: { ...__frame_open.opacity, delay: __delay },
        x: { ...__frame_open.x, delay: __delay },

      },
      x: 0,

    },

  };

}

/**begin activity variants */
function get_activity_variants(reduced_motion: boolean): Variants {

  if (reduced_motion) return {

    detail: { height: 622, left: 0, opacity: 1, top: 0, transition: { duration: 0 }, width: 680, x: 0 },
    detail_hidden: { height: 622, left: 0, opacity: 0, top: 0, transition: { duration: 0 }, width: 680, x: 0 },
    hidden: { opacity: 0, transition: { duration: 0 }, x: 0 },
    visible: { height: 400, left: 376, opacity: 1, top: 222, transition: { duration: 0 }, width: 384, x: 0 },

  };

  const __delay  = 2 * __frame_stagger;
  const __resize = { damping: 28, mass: 0.85, stiffness: 230, type: "spring" as const };

  return {

    detail: {

      height: 622,
      left: 0,
      opacity: 1,
      top: 0,
      transition: {

        height: __resize,
        left: __resize,
        opacity: { duration: 0.16, ease: "easeOut" },
        top: __resize,
        width: __resize,
        x: { duration: 0.36, ease: [0.22, 1, 0.36, 1] },

      },
      width: 680,
      x: 0,

    },
    detail_hidden: {

      height: 622,
      left: 0,
      opacity: 0,
      top: 0,
      transition: {

        ...__frame_close,
        delayChildren: __delay,
        opacity: { ...__frame_close.opacity, delay: __delay },
        x: { ...__frame_close.x, delay: __delay },

      },
      width: 680,
      x: -44,

    },
    hidden: {

      opacity: 0,
      transition: {

        ...__frame_close,
        delayChildren: __delay,
        opacity: { ...__frame_close.opacity, delay: __delay },
        x: { ...__frame_close.x, delay: __delay },

      },
      x: -44,

    },
    visible: {

      height: 400,
      left: 376,
      opacity: 1,
      top: 222,
      transition: {

        ...__frame_open,
        delayChildren: __frame_open.delayChildren + __delay,
        height: __resize,
        left: __resize,
        opacity: { ...__frame_open.opacity, delay: __delay },
        top: __resize,
        width: __resize,
        x: { ...__frame_open.x, delay: __delay },

      },
      width: 384,
      x: 0,

    },

  };

}

type profile_fact_props = {

  label: string;
  value: string;

};

/**begin player identity skeleton */
function __PlayerIdentitySkeleton({ reduced_motion }: { reduced_motion: boolean }) {

  return (

    <motion.div aria-label="Loading Roblox player" className="flex w-full flex-col items-center" data-skeleton-animation="left-to-right" data-skeleton-repeat-delay="0.9" role="status" variants={__item_variants}>
      <__PlayerSkeletonShape class_name="size-[180px] shrink-0 rounded-full bg-v2-panel-inset-hover" reduced_motion={reduced_motion} />
      <__PlayerSkeletonShape class_name="mt-[22px] h-[22px] w-[148px] rounded-full bg-v2-panel-hover" reduced_motion={reduced_motion} />
      <__PlayerSkeletonShape class_name="mt-2 h-[14px] w-[96px] rounded-full bg-v2-panel-inset-hover" reduced_motion={reduced_motion} />
      <div className="mt-[24px] grid h-[48px] w-full grid-cols-3 text-center">
        {[0, 1, 2].map((item) => (

          <div className="grid min-w-0 content-center justify-items-center gap-1.5 border-r border-settings-border px-2 last:border-r-0" key={item}>
            <__PlayerSkeletonShape class_name="h-[10px] w-[54px] rounded-full bg-v2-panel-hover" reduced_motion={reduced_motion} />
            <__PlayerSkeletonShape class_name="h-[10px] w-[38px] rounded-full bg-v2-panel-inset-hover" reduced_motion={reduced_motion} />
          </div>

        ))}
      </div>
    </motion.div>

  );

}

type player_skeleton_shape_props = {

  class_name: string;
  reduced_motion: boolean;

};

/**begin player skeleton shape */
function __PlayerSkeletonShape({ class_name, reduced_motion }: player_skeleton_shape_props) {

  return (

    <div className={`relative overflow-hidden ${class_name}`} data-skeleton-shape="true">
      {!reduced_motion ? (

        <motion.span
          animate={{ x: ["-240%", "330%"] }}
          aria-hidden="true"
          className="absolute inset-y-0 left-0 w-[44%] bg-gradient-to-r from-transparent via-white/[0.11] to-transparent"
          data-skeleton-shimmer="left-to-right"
          transition={{ duration: 1.05, ease: [0.4, 0, 0.2, 1], repeat: Infinity, repeatDelay: 0.9 }}
        />

      ) : null}
    </div>

  );

}

/**begin server facts skeleton */
function __ServerFactsSkeleton({ reduced_motion }: { reduced_motion: boolean }) {

  const __pulse = reduced_motion ? { opacity: 0.62 } : { opacity: [0.42, 0.78, 0.42] };
  const __loop  = reduced_motion ? { duration: 0 } : { duration: 1.45, ease: "easeInOut" as const, repeat: Infinity };

  return (

    <motion.div aria-label="Loading server details" className="mt-[27px] grid gap-[17px]" role="status" variants={__item_variants}>
      <motion.div animate={__pulse} className="h-[15px] w-[112px] rounded-full bg-v2-panel-hover" transition={__loop} />
      <motion.div animate={__pulse} className="h-[15px] w-[82px] rounded-full bg-v2-panel-inset-hover" transition={{ ...__loop, delay: reduced_motion ? 0 : 0.06 }} />
      <motion.div animate={__pulse} className="h-[15px] w-[96px] rounded-full bg-v2-panel-inset" transition={{ ...__loop, delay: reduced_motion ? 0 : 0.12 }} />
    </motion.div>

  );

}

/**begin player roster skeleton */
function __PlayerRosterSkeleton({ reduced_motion }: { reduced_motion: boolean }) {

  return (

    <motion.div aria-label="Loading server players" className="grid gap-[2px]" role="status" variants={__item_variants}>
      {[0, 1, 2].map((item) => (

        <div className="grid h-[60px] grid-cols-[36px_minmax(0,1fr)] items-center gap-2 bg-v2-panel-inset px-2.5 first:rounded-t-[11px] last:rounded-b-[11px]" key={item}>
          <__PlayerSkeletonShape class_name="size-9 rounded-full bg-v2-panel-hover" reduced_motion={reduced_motion} />
          <div className="grid gap-2">
            <__PlayerSkeletonShape class_name={`h-[12px] rounded-full bg-v2-panel-hover ${item === 1 ? "w-[116px]" : "w-[92px]"}`} reduced_motion={reduced_motion} />
            <__PlayerSkeletonShape class_name={`h-[9px] rounded-full bg-v2-panel-inset-hover ${item === 2 ? "w-[72px]" : "w-[58px]"}`} reduced_motion={reduced_motion} />
          </div>
        </div>

      ))}
    </motion.div>

  );

}

/**begin profile fact */
function __ProfileFact({ label, value }: profile_fact_props) {

  return (

    <motion.div className="grid min-w-0 content-center border-r border-settings-border px-2 last:border-r-0" variants={__item_variants}>
      <p className="m-0 truncate text-[11px] leading-tight font-medium text-settings-text-primary">{label}</p>
      <p className="m-0 truncate text-[11px] leading-tight font-medium text-settings-text-primary">{value}</p>
    </motion.div>

  );

}

type control_row_props = {

  active: boolean;
  color: string;
  label: string;
  max: number;
  min: number;
  on_change: (value: number) => void;
  on_commit: (value: number) => Promise<void>;
  on_toggle: () => void;
  unit: string;
  value: number;

};

/**begin control row */
function __ControlRow({ active, color, label, max, min, on_change, on_commit, on_toggle, unit, value }: control_row_props) {

  const __progress       = Math.max(0, Math.min(100, ((value - min) / (max - min)) * 100));
  const __fill           = Math.max(22, __progress);
  const __reduced_motion = useReducedMotion();
  const __transition     = __reduced_motion ? { duration: 0 } : __control_motion;

  return (

    <motion.div className="grid h-[50px] grid-cols-[1fr_90px] gap-[12px]" variants={__item_variants}>
      <div className="relative">
        <motion.span
          animate={{ backgroundColor: color, opacity: 0.48, width: `${__fill}%` }}
          aria-hidden="true"
          className="pointer-events-none absolute inset-y-[5px] left-0 rounded-[10px] blur-[10px]"
          initial={false}
          transition={__transition}
        />
        <div className="relative size-full overflow-hidden rounded-[8px] bg-v2-panel-muted">
          <motion.div
            animate={{ backgroundColor: color, width: `${__fill}%` }}
            className="absolute inset-y-0 left-0"
            initial={false}
            transition={__transition}
          />
          <p className="pointer-events-none absolute inset-0 z-10 m-0 grid place-items-center text-[13px] font-semibold text-settings-text-primary">{Math.round(value)} {unit}</p>
          <input
            aria-label={`${label} value`}
            className="absolute inset-0 z-20 size-full cursor-ew-resize opacity-0"
            max={max}
            min={min}
            onChange={(event) => on_change(Number(event.currentTarget.value))}
            onKeyUp={(event) => void on_commit(Number(event.currentTarget.value))}
            onPointerUp={(event) => void on_commit(Number(event.currentTarget.value))}
            step="1"
            type="range"
            value={value}
          />
        </div>
      </div>
      <div className="relative">
        <motion.span
          animate={{ backgroundColor: color, opacity: active ? 0.5 : 0, scale: active ? 1 : 0.92 }}
          aria-hidden="true"
          className="pointer-events-none absolute inset-[5px] rounded-[10px] blur-[10px]"
          initial={false}
          transition={__transition}
        />
        <motion.button
          className="relative size-full cursor-pointer rounded-[8px] border-0 text-[13px] font-semibold outline-0"
          onClick={on_toggle}
          style={{ backgroundColor: active ? color : "var(--color-v2-panel-muted)", color: active ? "#ffffff" : "var(--color-settings-text-secondary)" }}
          transition={__transition}
          type="button"
          whileTap={{ scale: 0.96 }}
        >
          {label}
        </motion.button>
      </div>
    </motion.div>

  );

}

type server_action_props = {

  icon: string;
  label: string;
  on_click: () => void;

};

/**begin server action */
function __ServerAction({ icon, label, on_click }: server_action_props) {

  const [open, set_open] = useState(false);
  const __reduced_motion = useReducedMotion();
  const __tooltip_in     = __reduced_motion ? { duration: 0 } : { delay: 0.08, duration: 0.15, ease: "easeOut" } as const;
  const __tooltip_out    = __reduced_motion ? { duration: 0 } : { duration: 0.05, ease: "easeOut" } as const;

  return (

    <motion.div className="relative" onMouseEnter={() => set_open(true)} onMouseLeave={() => set_open(false)} variants={__item_variants}>
      <motion.button
        aria-label={label}
        className="grid size-[54px] cursor-pointer place-items-center rounded-[9px] border-0 bg-v2-panel-inset text-settings-text-secondary outline-0 focus-visible:ring-2 focus-visible:ring-settings-accent-500"
        onBlur={() => set_open(false)}
        onClick={on_click}
        onFocus={() => set_open(true)}
        type="button"
        whileHover={{ backgroundColor: "var(--color-v2-panel-inset-hover)", color: "var(--color-settings-text-primary)" }}
        whileTap={{ scale: 0.93 }}
      >
        <__Icon class_name="size-5" src={icon} />
      </motion.button>

      <AnimatePresence>
        {open && (

          <div className="absolute top-1/2 left-full z-50 -translate-y-1/2 pl-[10px]">
            <motion.span
              animate={{ opacity: 1, scale: 1, x: 0 }}
              className="relative block origin-left cursor-default whitespace-nowrap rounded-[14px] bg-v2-tooltip px-[15px] py-[11px] text-[12px] leading-none font-medium text-settings-text-primary shadow-[0_12px_34px_rgba(0,0,0,0.28)] ring-1 ring-settings-border"
              exit={{ opacity: 0, scale: 0.98, transition: __tooltip_out, x: -3 }}
              initial={{ opacity: 0, scale: 0.98, x: -5 }}
              role="tooltip"
              transition={__tooltip_in}
            >
              <svg aria-hidden="true" className="absolute top-1/2 -left-[5px] size-[9px] -translate-y-1/2 rotate-90 fill-v2-tooltip" viewBox="0 0 12 12">
                <path d="M0 0C5.48 8 6.5 8 12 0Z" />
              </svg>
              <span className="relative">{label}</span>
            </motion.span>
          </div>

        )}
      </AnimatePresence>
    </motion.div>

  );

}

type game_title_props = {

  title: string;

};

/**begin game title */
function __GameTitle({ title }: game_title_props) {

  const __frame_ref                  = useRef<HTMLDivElement>(null);
  const __text_ref                   = useRef<HTMLParagraphElement>(null);
  const [distance, set_distance]     = useState(0);
  const __reduced_motion             = useReducedMotion();
  const __travel                     = __reduced_motion ? 0 : distance;
  const __duration                   = Math.max(4.8, 3.4 + distance / 24);
  const __scroll_motion: Transition  = {

    duration: __duration,
    ease: "easeInOut",
    repeat: Infinity,
    times: [0, 0.34, 0.56, 0.9, 1],

  };

  useLayoutEffect(() => {

    const __frame = __frame_ref.current;
    const __text  = __text_ref.current;
    if (!__frame || !__text) return;

    function measure() {

      if (!__frame || !__text) return;
      set_distance(Math.max(0, __text.scrollWidth - __frame.clientWidth));

    }

    measure();
    const __observer = new ResizeObserver(measure);
    __observer.observe(__frame);
    __observer.observe(__text);

    return () => __observer.disconnect();

  }, [title]);

  return (

    <div
      ref={__frame_ref}
      className="relative mb-2 w-full overflow-hidden"
    >
      <motion.p
        ref={__text_ref}
        animate={{ x: __travel > 0 ? [0, -__travel, -__travel, 0, 0] : 0 }}
        className="m-0 w-max whitespace-nowrap text-[17px] leading-tight font-medium tracking-[-0.03em] text-white"
        transition={__travel > 0 ? __scroll_motion : { duration: 0 }}
      >
        {title}
      </motion.p>
      {__travel > 0 && (

        <>
          <motion.span
            animate={{ opacity: [0, 1, 1, 0, 0] }}
            aria-hidden="true"
            className="pointer-events-none absolute inset-y-0 left-0 z-10 w-4 bg-[linear-gradient(90deg,#141618_0%,rgba(20,22,24,0)_100%)]"
            transition={__scroll_motion}
          />
          <motion.span
            animate={{ opacity: [1, 1, 0, 1, 1] }}
            aria-hidden="true"
            className="pointer-events-none absolute inset-y-0 right-0 z-10 w-4 bg-[linear-gradient(270deg,#141618_0%,rgba(20,22,24,0)_100%)]"
            transition={__scroll_motion}
          />
        </>

      )}
    </div>

  );

}

/**begin player key */
function get_player_key(player: server_player_state) {

  return player.user_id === null ? player.name : String(player.user_id);

}

/**begin player actions */
function get_player_actions(actions: player_actions_state, key: string): player_action[] {

  const __active: player_action[] = [];
  if (actions.spectate === key) __active.push("spectate");
  if (actions.track === key) __active.push("track");

  return __active;

}

/**begin patch player actions */
function patch_player_actions(actions: player_actions_state | undefined, action: player_action, enabled: boolean, key: string): player_actions_state {

  const __next = actions ?? { spectate: null, track: null };
  if (is_player_action_once(action)) return __next;

  return { ...__next, [action]: enabled ? key : null };

}

/**begin one shot player action */
function is_player_action_once(action: player_action) {

  return action === "teleport" || action === "fling";

}

/**begin sort server players */
function sort_server_players(players: readonly server_player_state[], tracked: string | null) {

  if (!tracked) return players;

  return [...players].sort((left, right) => Number(get_player_key(right) === tracked) - Number(get_player_key(left) === tracked));

}

/**begin get player roster message */
function get_player_roster_message(roster: player_roster_state) {

  switch (roster.status) {

    case "loading": return "Loading players";
    case "unavailable": return "Player list unavailable";
    case "error": return roster.error || "Player list failed";
    case "stale": return "Roster may be outdated";
    default: return "No other players in server";

  }

}

/**begin normalize home state */
function normalize_home_state(payload: home_state_payload): home_state {

  if (payload.player_roster) return { ...payload, player_roster: payload.player_roster };

  const __players = payload.server_players ?? [];
  const __status  = payload.player ? (__players.length > 0 ? "ready" : "empty") : "unavailable";

  return {

    ...payload,
    player_roster: {

      error: null,
      generation: 0,
      players: __players,
      status: __status,
      updated_at_ms: Date.now(),

    },

  };

}

/**begin wait */
function wait(duration: number) {

  return new Promise<void>((resolve) => window.setTimeout(resolve, duration));

}

/**begin format joined */
function format_joined(value: string | null | undefined) {

  if (!value) return "--";
  const __date = new Date(value);
  if (Number.isNaN(__date.getTime())) return "--";

  return new Intl.DateTimeFormat("en-US", {

    month: "short",
    year: "2-digit",

  }).format(__date);

}

/**begin format joined long */
function format_joined_long(value: string | null | undefined) {

  if (!value) return "--";
  const __date = new Date(value);
  if (Number.isNaN(__date.getTime())) return "--";

  return new Intl.DateTimeFormat("en-US", {

    day: "2-digit",
    month: "2-digit",
    year: "numeric",

  }).format(__date);

}

/**begin format server count */
function format_server_count(current: number | null | undefined, capacity: number | null | undefined) {

  const __current  = current ?? "--";
  const __capacity = capacity ?? "--";

  return `${__current} / ${__capacity}`;

}

/**begin format count */
function format_count(value: number | null | undefined) {

  if (value === null || value === undefined) return "--";

  return new Intl.NumberFormat("en-US", {

    notation: value >= 1_000 ? "compact" : "standard",

  }).format(value);

}

/**begin format elapsed */
function format_elapsed(duration: number) {

  const __seconds = Math.max(0, Math.floor(duration / 1000));
  const __minutes = Math.floor(__seconds / 60);
  if (__minutes < 1) return `${__seconds}s`;
  if (__minutes < 60) return `${__minutes}m`;

  return `${Math.floor(__minutes / 60)}h`;

}
