import __apps_icon from "../assets/icons/apps.svg";
import __explorer_icon from "../assets/icons/central-icons-fill/code-tree.svg";
import __home_icon from "../assets/icons/home.svg";
import __settings_icon from "../assets/icons/settings_gear_2.svg";
import __window_icon from "../assets/icons/window_2.svg";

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
  { icon: __settings_icon, id: "settings", label: "Settings" },

] as const;
