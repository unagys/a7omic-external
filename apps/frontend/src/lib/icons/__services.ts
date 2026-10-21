export type icon_style = "fill" | "reversed";
export type app_icon   = "apps" | "home" | "settings" | "window";

const __app_icons = {

  apps: "apps.svg",
  home: "home.svg",
  settings: "settings_gear_2.svg",
  window: "window_2.svg"

} as const;

const __icon_folders = {

  fill: "central-icons-fill",
  reversed: "central-icons-reversed"

} as const;

function normalize_icon_name(icon_name: string) {

  const __name = icon_name
    .trim()
    .replace(/\.svg$/i, "")
    .replace(/^Icon/, "")
    .replace(/([a-z\d])([A-Z])/g, "$1-$2")
    .replace(/([a-wyzA-WYZ])(\d)/g, "$1-$2")
    .replace(/[\s_]+/g, "-")
    .toLowerCase();

  if (!/^[a-z\d]+(?:-[a-z\d]+)*$/.test(__name)) {
    throw new Error(`Invalid icon name: ${icon_name}`);
  }

  return __name;

}

function icon_url(path: string) {

  const __base_url = import.meta.env.DEV ? "/" : import.meta.env.BASE_URL || "./";
  const __base     = __base_url.endsWith("/") ? __base_url : `${__base_url}/`;

  return `${__base}${path}`;

}

/**begin get app icon */
export function get_app_icon(icon_name: app_icon) {

  return icon_url(__app_icons[icon_name]);

}

/**begin get icon */
export function get_icon(icon_name: string, icon_style: icon_style = "fill") {

  return icon_url(`${__icon_folders[icon_style]}/${normalize_icon_name(icon_name)}.svg`);

}

export const __icon_services = {

  get_app_icon,
  get_icon

} as const;
