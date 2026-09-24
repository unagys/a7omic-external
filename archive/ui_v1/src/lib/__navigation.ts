import type { icon_name } from "../components/icons/__icon";
import type { game_profile } from "./__types";

export type panel_key = "game_selector" | "universal_aimbot" | "universal_silent_aim" | "universal_triggerbot" | "universal_esp" | "universal_player_mods" | "universal_fastflags" | "vd_overview" | "vd_survivor" | "vd_killer" | "vd_aim" | "vd_visuals" | "vd_player" | "vd_lab" | "autoparry" | "source_parity" | "triggerbot" | "ability_triggerbot" | "auto_spam" | "manual_spam" | "ball_stats" | "esp" | "player_mods" | "fastflags" | "ranked_tracker" | "settings" | "configs" | "workspace_debug" | "design_playground";

export interface navigation_item {
  description: string;
  group: "Game" | "Combat" | "Visual" | "Modifications" | "Misc" | "Developer";
  icon: icon_name;
  id: panel_key;
  label: string;
}

const __selector: navigation_item = { description: "Choose the active runtime profile", group: "Game", icon: "gamecontroller", id: "game_selector", label: "Game Selector" };
const __settings: navigation_item = { description: "General application preferences", group: "Misc", icon: "settings", id: "settings", label: "Settings" };
const __configs: navigation_item = { description: "Saved profile-specific configurations", group: "Misc", icon: "folder", id: "configs", label: "Configs" };

export const __idle_navigation: readonly navigation_item[] = [

  __selector,
  __settings,

] as const;

export const __universal_navigation: readonly navigation_item[] = [

  __selector,
  { description: "Crosshair targeting, prediction, smoothing, and FOV", group: "Combat", icon: "target", id: "universal_aimbot", label: "Aimbot" },
  { description: "Transactional click redirection with guaranteed restoration", group: "Combat", icon: "mouse_click", id: "universal_silent_aim", label: "Silent Aim" },
  { description: "One-shot crosshair trigger with delay and hitchance", group: "Combat", icon: "mouse_click", id: "universal_triggerbot", label: "Triggerbot" },
  { description: "Generic player boxes, labels, skeletons, and tracers", group: "Visual", icon: "visuals", id: "universal_esp", label: "ESP" },
  { description: "Bound movement, FOV, noclip, fly, and spin controls", group: "Modifications", icon: "user", id: "universal_player_mods", label: "Player Mods" },
  { description: "Universal recovered FastFlag presets and rollback", group: "Modifications", icon: "flag", id: "universal_fastflags", label: "FastFlags" },
  __configs,
  __settings,

] as const;

export const __blade_ball_navigation: readonly navigation_item[] = [

  __selector,
  { description: "Automatically parry incoming ball attacks", group: "Combat", icon: "shield", id: "autoparry", label: "Autoparry" },
  { description: "Select and inspect the recovered External 2 combat path", group: "Combat", icon: "cloud", id: "source_parity", label: "External 2 Logic" },
  { description: "Parry once when a consistent ball snapshot targets you", group: "Combat", icon: "target", id: "triggerbot", label: "Triggerbot" },
  { description: "Trigger the equipped ability with Q when targeted", group: "Combat", icon: "mouse_click", id: "ability_triggerbot", label: "Ability Triggerbot" },
  { description: "Repeat parry input during a confirmed physics clash", group: "Combat", icon: "animation", id: "auto_spam", label: "Auto Spam" },
  { description: "Repeat the shared parry input while manually active", group: "Combat", icon: "gamecontroller", id: "manual_spam", label: "Manual Spam" },
  { description: "Ball speed, direction, and state information", group: "Visual", icon: "ball", id: "ball_stats", label: "Ball Stats" },
  { description: "Player and world overlays", group: "Visual", icon: "visuals", id: "esp", label: "ESP" },
  { description: "Walkspeed, jump, FOV, noclip, fly, and spinbot", group: "Modifications", icon: "user", id: "player_mods", label: "Player Mods" },
  { description: "Recovered Blade Ball FastFlag preset lifecycle", group: "Modifications", icon: "flag", id: "fastflags", label: "FastFlags" },
  { description: "Track ranked place transitions, rosters, Elo, and delivery", group: "Misc", icon: "target", id: "ranked_tracker", label: "Ranked Tracker" },
  __configs,
  __settings,

] as const;

export const __violence_district_navigation: readonly navigation_item[] = [

  __selector,
  { description: "Live role, map, mapping, and action diagnostics", group: "Game", icon: "gamecontroller", id: "vd_overview", label: "Overview" },
  { description: "Dagger parry and generator or healing skill checks", group: "Combat", icon: "shield", id: "vd_survivor", label: "Survivor" },
  { description: "Native attack and The Veil spear targeting", group: "Combat", icon: "target", id: "vd_killer", label: "Killer" },
  { description: "Role-aware target selection, prediction, and FOV", group: "Combat", icon: "mouse_click", id: "vd_aim", label: "Aim" },
  { description: "Player and map-object streamproof overlays", group: "Visual", icon: "visuals", id: "vd_visuals", label: "Visuals" },
  { description: "Reversible movement, camera, and local-world writes", group: "Modifications", icon: "user", id: "vd_player", label: "Player" },
  { description: "Build-gated external writes awaiting live acceptance", group: "Developer", icon: "animation", id: "vd_lab", label: "External Lab" },
  __configs,
  __settings,

] as const;

export function get_navigation(profile: game_profile | null): readonly navigation_item[] {

  if (profile === "universal") return __universal_navigation;
  if (profile === "blade_ball") return __blade_ball_navigation;
  if (profile === "violence_district") return __violence_district_navigation;
  return __idle_navigation;

}
