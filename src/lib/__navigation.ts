import type { icon_name } from "../components/__icon";

export type panel_key = "autoparry" | "source_parity" | "triggerbot" | "ability_triggerbot" | "auto_spam" | "manual_spam" | "ball_stats" | "esp" | "player_mods" | "fastflags" | "ranked_tracker" | "settings" | "configs" | "workspace_debug" | "design_playground";

export interface navigation_item {
  description: string;
  group: "Combat" | "Visual" | "Modifications" | "Misc" | "Developer";
  icon: icon_name;
  id: panel_key;
  label: string;
}

export const __navigation: readonly navigation_item[] = [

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
  { description: "General application preferences", group: "Misc", icon: "settings", id: "settings", label: "Settings" },
  { description: "Saved local configurations", group: "Misc", icon: "folder", id: "configs", label: "Configs" },
  { description: "Inspect and export the live Workspace tree", group: "Developer", icon: "folder", id: "workspace_debug", label: "Workspace Debug" },
  { description: "Interactive reusable component inventory", group: "Developer", icon: "animation", id: "design_playground", label: "Design Playground" },

] as const;
