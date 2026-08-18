import type { icon_name } from "../components/__icon";

export type panel_key = "aimbot" | "visuals" | "local" | "animations" | "misc" | "capture";

export interface navigation_item {
  description: string;
  group: "Combat" | "Player" | "System";
  icon: icon_name;
  id: panel_key;
  label: string;
}

export const __navigation: readonly navigation_item[] = [

  { description: "Targeting, field of view, and aim input", group: "Combat", icon: "target", id: "aimbot", label: "Aimbot" },
  { description: "Player overlays, skeletons, and snaplines", group: "Combat", icon: "visuals", id: "visuals", label: "Visuals" },
  { description: "Movement and local player controls", group: "Player", icon: "user", id: "local", label: "Local" },
  { description: "Character animation overrides", group: "Player", icon: "animation", id: "animations", label: "Animations" },
  { description: "Shared filters and general behavior", group: "System", icon: "settings", id: "misc", label: "Misc" },
  { description: "Window capture visibility and diagnostics", group: "System", icon: "capture", id: "capture", label: "Capture" },

] as const;
