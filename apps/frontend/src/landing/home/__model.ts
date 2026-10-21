import type { app_state, settings_patch, settings_snapshot, settings_store } from "../../lib/settings/__store";
import { get_player_key } from "../../lib/players/__roster";
import type {
  player_action,
  player_actions_state,
  player_roster_state,
  server_player_state
} from "../../lib/players/__roster";

export type home_state = {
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

export type home_state_payload = Omit<home_state, "player_roster"> & {
  player_roster?: player_roster_state;
  server_players?: readonly server_player_state[];
};

export type player_state = {
  avatar_url: string | null;
  created_at: string | null;
  display_name: string;
  friends: number | null;
  friends_joined: number | null;
  friends_online: number | null;
  name: string;
  user_id: number;
};

export type player_mods = {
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

export type ball_state = {
  ping_ms: number | null;
};

export const __mock_player_avatars = {

  builderman: "/__mock_builderman.png",
  nova: "/__mock_nova.png",
  sirius: "/__mock_sirius.png"

} as const;

export const __default_mods: player_mods = {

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
  walkspeed_enabled: false

};

/**begin select home */
export function select_home(snapshot: settings_snapshot) {

  return player_mods_from_state(snapshot.state);

}

/**begin player mods from state */
export function player_mods_from_state(value: app_state | null | undefined): player_mods | null {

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
    walkspeed_enabled: mods.walkspeed.binding.enabled
  };

}

/**begin player mods patch */
export function player_mods_patch(patch: Partial<player_mods>): settings_patch {

  const __has_player_patch = Object.entries(patch).some(
    ([key, value]) => key !== "freecam_enabled" && value !== undefined
  );
  const __player_mods = {

    ...(patch.camera_fov_enabled === undefined && patch.camera_fov_degrees === undefined
      ? {}
      : {
          camera_fov: {
            ...(patch.camera_fov_enabled === undefined ? {} : { binding: { enabled: patch.camera_fov_enabled } }),
            ...(patch.camera_fov_degrees === undefined ? {} : { value: patch.camera_fov_degrees })
          }
        }),
    ...(patch.fly_enabled === undefined && patch.fly_speed === undefined
      ? {}
      : {
          fly: {
            ...(patch.fly_enabled === undefined ? {} : { binding: { enabled: patch.fly_enabled } }),
            ...(patch.fly_speed === undefined ? {} : { value: patch.fly_speed })
          }
        }),
    ...(patch.jump_power_enabled === undefined && patch.jump_power === undefined
      ? {}
      : {
          jump_power: {
            ...(patch.jump_power_enabled === undefined ? {} : { binding: { enabled: patch.jump_power_enabled } }),
            ...(patch.jump_power === undefined ? {} : { value: patch.jump_power })
          }
        }),
    ...(patch.noclip_enabled === undefined ? {} : { noclip: { enabled: patch.noclip_enabled } }),
    ...(patch.spinbot_enabled === undefined && patch.spinbot_speed === undefined
      ? {}
      : {
          spinbot: {
            ...(patch.spinbot_enabled === undefined ? {} : { binding: { enabled: patch.spinbot_enabled } }),
            ...(patch.spinbot_speed === undefined ? {} : { value: patch.spinbot_speed })
          }
        }),
    ...(patch.walkspeed_enabled === undefined && patch.walkspeed === undefined
      ? {}
      : {
          walkspeed: {
            ...(patch.walkspeed_enabled === undefined ? {} : { binding: { enabled: patch.walkspeed_enabled } }),
            ...(patch.walkspeed === undefined ? {} : { value: patch.walkspeed })
          }
        })

  };

  return {
    universal: {
      ...(!__has_player_patch ? {} : { player_mods: __player_mods }),
      ...(patch.freecam_enabled === undefined
        ? {}
        : {
            utilities: { freecam: { binding: { enabled: patch.freecam_enabled } } }
          })
    }
  };

}

export const __web_server_players: readonly server_player_state[] = [

  {
    avatar_url: __mock_player_avatars.builderman,
    distance: 14.8,
    display_name: "Builderman",
    friend: false,
    health: 100,
    life_state: "alive",
    max_health: 100,
    name: "builderman",
    team_name: "Builders",
    teammate: false,
    user_id: 156
  },
  {
    avatar_url: __mock_player_avatars.nova,
    distance: 32.4,
    display_name: "Nova",
    friend: true,
    health: 82,
    life_state: "alive",
    max_health: 100,
    name: "nova_player",
    team_name: "Blue Team",
    teammate: true,
    user_id: 245
  },
  {
    avatar_url: __mock_player_avatars.sirius,
    distance: 47.1,
    display_name: "Sirius",
    friend: false,
    health: 64,
    life_state: "injured",
    max_health: 100,
    name: "sirius_dev",
    team_name: null,
    teammate: false,
    user_id: 913
  }

];

export const __loading_player_roster: player_roster_state = {

  error: null,
  generation: 0,
  players: [],
  status: "loading",
  updated_at_ms: null

};

export const __web_state: home_state = {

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
    updated_at_ms: Date.now()
  },
  roblox_version: null,
  server_capacity: null,
  subscription_days_left: 30,
  thumbnail_url: null

};

/**begin format player stat */
export function format_player_stat(value: number | null | undefined) {

  if (!has_player_stat(value)) return "Unavailable";

  return Math.round(value).toLocaleString();

}

/**begin player stat availability */
export function has_player_stat(value: number | null | undefined): value is number {

  return value !== null && value !== undefined && Number.isFinite(value);

}

/**begin stack shape */
export function get_stack_shape(index: number, length: number) {

  if (length === 1) return "rounded-[18px]";
  if (index === 0) return "rounded-t-[18px] rounded-b-[8px]";
  if (index === length - 1) return "rounded-t-[8px] rounded-b-[18px]";
  return "rounded-[8px]";

}

/**begin player actions */
export function get_player_actions(actions: player_actions_state, key: string): player_action[] {

  const __active: player_action[] = [];
  if (actions.spectate === key) __active.push("spectate");
  if (actions.track === key) __active.push("track");

  return __active;

}

/**begin patch player actions */
export function patch_player_actions(
  actions: player_actions_state | undefined,
  action: player_action,
  enabled: boolean,
  key: string
): player_actions_state {

  const __next = actions ?? { spectate: null, track: null };
  if (is_player_action_once(action)) return __next;

  return { ...__next, [action]: enabled ? key : null };

}

/**begin one shot player action */
export function is_player_action_once(action: player_action) {

  return action === "teleport" || action === "fling";

}

/**begin sort server players */
export function sort_server_players(players: readonly server_player_state[], tracked: string | null) {

  if (!tracked) return players;

  return [...players].sort(
    (left, right) => Number(get_player_key(right) === tracked) - Number(get_player_key(left) === tracked)
  );

}

/**begin get player roster message */
export function get_player_roster_message(roster: player_roster_state) {

  switch (roster.status) {
    case "loading":
      return "Loading players";
    case "unavailable":
      return "Player list unavailable";
    case "error":
      return roster.error || "Player list failed";
    case "stale":
      return "Roster may be outdated";
    default:
      return "No other players in server";
  }

}

/**begin normalize home state */
export function normalize_home_state(payload: home_state_payload): home_state {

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
      updated_at_ms: Date.now()
    }
  };

}

/**begin wait */
export function wait(duration: number) {

  return new Promise<void>((resolve) => window.setTimeout(resolve, duration));

}

/**begin format joined */
export function format_joined(value: string | null | undefined) {

  if (!value) return "--";
  const __date = new Date(value);
  if (Number.isNaN(__date.getTime())) return "--";

  return new Intl.DateTimeFormat("en-US", {
    month: "short",
    year: "2-digit"
  }).format(__date);

}

/**begin format joined long */
export function format_joined_long(value: string | null | undefined) {

  if (!value) return "--";
  const __date = new Date(value);
  if (Number.isNaN(__date.getTime())) return "--";

  return new Intl.DateTimeFormat("en-US", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric"
  }).format(__date);

}

/**begin format server count */
export function format_server_count(current: number | null | undefined, capacity: number | null | undefined) {

  const __current  = current ?? "--";
  const __capacity = capacity ?? "--";

  return `${__current} / ${__capacity}`;

}

/**begin format count */
export function format_count(value: number | null | undefined) {

  if (value === null || value === undefined) return "--";

  return new Intl.NumberFormat("en-US", {
    notation: value >= 1_000 ? "compact" : "standard"
  }).format(value);

}

/**begin format elapsed */
export function format_elapsed(duration: number) {

  const __seconds = Math.max(0, Math.floor(duration / 1000));
  const __minutes = Math.floor(__seconds / 60);
  if (__minutes < 1) return `${__seconds}s`;
  if (__minutes < 60) return `${__minutes}m`;

  return `${Math.floor(__minutes / 60)}h`;

}
