import type { violence_district_settings } from "../../lib/settings/__store";

export const __bundled_models = import.meta.glob<string>("../../assets/models/violence_district/*.obj", {
  eager: true,
  query: "?url",
  import: "default"
});
const __bundled_world_scenes  = import.meta.glob<string>("../../assets/models/violence_district/*.scene.json", {
  eager: true,
  query: "?url",
  import: "default"
});

export type preview_model_id =
  "exit_gate" | "generator" | "hatch" | "hook" | "killer" | "pallet" | "pallet_dropped" | "survivor" | "window";
type preview_kind = "player" | "world";

export type preview_model = {
  color_key: keyof violence_district_settings["visuals"];
  distance: number;
  enabled_key: keyof violence_district_settings["visuals"];
  id: preview_model_id;
  kind: preview_kind;
  label: string;
  role?: "Killer" | "Survivor";
};

export const __models: Record<preview_model_id, preview_model> = {

  survivor: {
    color_key: "survivor_color",
    distance: 68,
    enabled_key: "survivor_esp",
    id: "survivor",
    kind: "player",
    label: "Survivor",
    role: "Survivor"
  },
  killer: {
    color_key: "killer_color",
    distance: 68,
    enabled_key: "killer_esp",
    id: "killer",
    kind: "player",
    label: "Killer",
    role: "Killer"
  },
  generator: {
    color_key: "generator_color",
    distance: 24,
    enabled_key: "generators",
    id: "generator",
    kind: "world",
    label: "Generator"
  },
  pallet: {
    color_key: "pallet_color",
    distance: 18,
    enabled_key: "pallets",
    id: "pallet",
    kind: "world",
    label: "Pallet"
  },
  pallet_dropped: {
    color_key: "pallet_color",
    distance: 22,
    enabled_key: "pallets",
    id: "pallet_dropped",
    kind: "world",
    label: "Dropped Pallet"
  },
  window: {
    color_key: "window_color",
    distance: 14,
    enabled_key: "windows",
    id: "window",
    kind: "world",
    label: "Window"
  },
  exit_gate: {
    color_key: "exit_gate_color",
    distance: 42,
    enabled_key: "exit_gates",
    id: "exit_gate",
    kind: "world",
    label: "Exit Gate"
  },
  hook: {
    color_key: "hook_color",
    distance: 30,
    enabled_key: "hooks",
    id: "hook",
    kind: "world",
    label: "Hook"
  },
  hatch: {
    color_key: "hatch_color",
    distance: 12,
    enabled_key: "hatch",
    id: "hatch",
    kind: "world",
    label: "Hatch"
  }

};

export const __model_order: preview_model_id[] = [

  "survivor",
  "killer",
  "generator",
  "pallet",
  "pallet_dropped",
  "window",
  "exit_gate",
  "hook",
  "hatch"

];
export const __unavailable_models = __model_order
  .filter((id) => {

    const __asset_id = id === "pallet_dropped" ? "pallet" : id;

    return (

      __models[id].kind === "world" &&
      !__bundled_models[`../../assets/models/violence_district/${__asset_id}.obj`] &&
      !__bundled_world_scenes[`../../assets/models/violence_district/${__asset_id}.scene.json`]

    );

  })
  .map((id) => __models[id].label);
export const __unavailable_reasons = Object.fromEntries(
  __unavailable_models.map((label) => [label, "Preview model not captured yet"])
);
/**begin preview model options */
export function get_preview_model_options() {

  return __model_order.map((id) => __models[id].label);

}

/**begin world color */
export function get_world_color(model: preview_model, settings: violence_district_settings["visuals"]) {

  if (model.id === "pallet_dropped") return "#E66B61";
  return String(settings[model.color_key]);

}

/**begin world label */
export function get_world_label(model_id: preview_model_id, settings: violence_district_settings["visuals"]) {

  const __model = __models[model_id];

  if (__model.kind !== "world" || !Boolean(settings[__model.enabled_key])) return null;
  if (model_id === "generator") {
    const __progress = settings.generator_progress ? "63%" : null;

    return {
      color: get_world_color(__model, settings),
      detail: __progress,
      text: __model.label
    };
  }
  if (model_id === "pallet" || model_id === "pallet_dropped") {
    return {
      color: get_world_color(__model, settings),
      detail: null,
      text: settings.world_distance ? `${Math.round(__model.distance * 0.28)}m` : ""
    };
  }
  if (model_id === "hook") {
    return {
      color: get_world_color(__model, settings),
      detail: null,
      text: settings.world_distance ? `${Math.round(__model.distance)}m` : ""
    };
  }
  if (model_id === "window") {
    return {
      color: get_world_color(__model, settings),
      detail: null,
      text: ""
    };
  }
  let __text = __model.label;

  if (settings.world_distance) __text += ` · ${Math.round(__model.distance)} studs`;
  return {
    color: get_world_color(__model, settings),
    detail: null,
    text: __text
  };

}

/**begin hex value */
export function hex_value(hex: string) {

  const __normalized = hex.trim().replace(/^#/, "");

  return /^[0-9a-f]{6}$/i.test(__normalized) ? Number.parseInt(__normalized, 16) : 0xffffff;

}
