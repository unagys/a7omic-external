export type icon_style = "fill" | "reversed";

const __icon_folders = {

  fill: "central-icons-fill",
  reversed: "central-icons-reversed",

} as const;

function normalize_icon_name(icon_name: string) {

  const __name = icon_name
    .trim()
    .replace(/\.svg$/i, "")
    .replace(/^Icon/, "")
    .replace(/([a-z\d])([A-Z])/g, "$1-$2")
    .replace(/([a-zA-Z])(\d)/g, "$1-$2")
    .replace(/[\s_]+/g, "-")
    .toLowerCase();

  if (!/^[a-z\d]+(?:-[a-z\d]+)*$/.test(__name)) {
    throw new Error(`Invalid icon name: ${icon_name}`);
  }

  return __name;

}

/**begin get icon */
export function get_icon(icon_name: string, icon_style: icon_style = "reversed") {

  const __base_url = import.meta.env.BASE_URL || "./";
  const __base     = __base_url.endsWith("/") ? __base_url : `${__base_url}/`;

  return `${__base}${__icon_folders[icon_style]}/${normalize_icon_name(icon_name)}.svg`;

}

export const __icon_services = {

  get_icon,

} as const;
