import { get_app_icon, get_icon } from "../../lib/icons/__services";

const __apps_icon     = get_app_icon("apps");
const __explorer_icon = get_icon("code-tree");
const __home_icon     = get_app_icon("home");
const __settings_icon = get_app_icon("settings");
const __window_icon   = get_app_icon("window");

export type dock_item = {
  icon: string;
  id: "explorer" | "home" | "features" | "workspace" | "settings";
  label: string;
};

export const __dock_items: readonly dock_item[] = [

  { icon: __home_icon, id: "home", label: "Home" },
  { icon: __apps_icon, id: "features", label: "Features" },
  { icon: __window_icon, id: "workspace", label: "Workspace" },
  { icon: __explorer_icon, id: "explorer", label: "Explorer" },
  { icon: __settings_icon, id: "settings", label: "Settings" }

] as const;
