export type player_action = "fling" | "spectate" | "teleport" | "track";

export type player_actions_state = {
  fling?: string | null;
  fling_error?: string | null;
  fling_sequence?: number;
  fling_status?: "" | "cancelled" | "cleanup_pending" | "failed" | "running" | "succeeded";
  spectate: string | null;
  track: string | null;
};

export type server_player_state = {
  avatar_url: string | null;
  character_address?: string | null;
  distance?: number | null;
  display_name: string;
  friend?: boolean;
  health?: number | null;
  life_state?: string;
  max_health?: number | null;
  name: string;
  player_address?: string | null;
  bot?: boolean;
  player_generation?: string;
  team_name?: string | null;
  teammate?: boolean;
  user_id: number | null;
};

export type player_roster_state = {
  error: string | null;
  generation: number;
  players: readonly server_player_state[];
  status: "loading" | "ready" | "empty" | "stale" | "unavailable" | "error";
  updated_at_ms: number | null;
};

/**begin player key */
export function get_player_key(player: server_player_state) {

  if (player.user_id !== null) return String(player.user_id);
  return player.player_address ? `addr:${player.player_address}:${player.character_address ?? "missing"}` : player.name;

}
