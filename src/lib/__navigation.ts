import type { icon_name } from "../components/__icon";

export type panel_key = "autoparry" | "triggerbot" | "auto_spam" | "manual_spam" | "ball_stats" | "esp" | "player" | "fastflags" | "settings" | "configs" | "cloud" | "design_playground";

export interface navigation_item {
  description: string;
  group: "Combat" | "Visual" | "Modifications" | "Misc" | "Developer";
  icon: icon_name;
  id: panel_key;
  label: string;
}

export const __navigation: readonly navigation_item[] = [

  { description: "Automatically parry incoming ball attacks", group: "Combat", icon: "shield", id: "autoparry", label: "Autoparry" },
  { description: "Trigger actions when a target condition is met", group: "Combat", icon: "target", id: "triggerbot", label: "Triggerbot" },
  { description: "Automatically repeat the configured action", group: "Combat", icon: "animation", id: "auto_spam", label: "Auto Spam" },
  { description: "Manually repeat the configured action", group: "Combat", icon: "gamecontroller", id: "manual_spam", label: "Manual Spam" },
  { description: "Ball speed, direction, and state information", group: "Visual", icon: "ball", id: "ball_stats", label: "Ball Stats" },
  { description: "Player and world overlays", group: "Visual", icon: "visuals", id: "esp", label: "ESP" },
  { description: "Local player modifications", group: "Modifications", icon: "user", id: "player", label: "Player" },
  { description: "Runtime client flags and overrides", group: "Modifications", icon: "flag", id: "fastflags", label: "Fastflags" },
  { description: "General application preferences", group: "Misc", icon: "settings", id: "settings", label: "Settings" },
  { description: "Saved local configurations", group: "Misc", icon: "folder", id: "configs", label: "Configs" },
  { description: "Cloud-synced configurations", group: "Misc", icon: "cloud", id: "cloud", label: "Cloud" },
  { description: "Interactive reusable component inventory", group: "Developer", icon: "animation", id: "design_playground", label: "Design Playground" },

] as const;
