import { lazy, useState } from "react";

import { __settings_select as __Select } from "../../../components/controls/settings/__controls";
import type { violence_district_settings as persisted_violence_district_settings } from "../../../lib/settings/__store";
import type { esp_preview_settings } from "../../previews/__esp_preview";
import type { preview_model_id } from "../../previews/__violence_district_preview";

const __EspPreview     = lazy(() =>
  import("../../previews/__esp_preview").then((module) => ({ default: module.__esp_preview }))
);
const __VdModelPreview = lazy(() =>
  import("../../previews/__violence_district_preview").then((module) => ({
    default: module.__violence_district_preview
  }))
);

const __vd_preview_choices = [

  "Avatar",
  "Killer",
  "Generator",
  "Pallet",
  "Dropped Pallet",
  "Window",
  "Exit Gate",
  "Hook"

] as const;
const __vd_preview_unavailable = ["Generator", "Window", "Hook"];
const __vd_preview_descriptions = {

  Avatar: "Show the survivor player ESP",
  "Dropped Pallet": "Show a dropped pallet ESP",
  "Exit Gate": "Show the exit gate ESP",
  Killer: "Show the killer player ESP",
  Pallet: "Show a standing pallet ESP"

};
const __vd_preview_reasons = {

  Generator: "Preview model not captured yet",
  Hook: "Preview model not captured yet",
  Window: "Preview model not captured yet"

};

type vd_preview_choice = (typeof __vd_preview_choices)[number];

const __vd_preview_models: Record<Exclude<vd_preview_choice, "Avatar">, preview_model_id> = {

  "Dropped Pallet": "pallet_dropped",
  "Exit Gate": "exit_gate",
  Generator: "generator",
  Hook: "hook",
  Killer: "killer",
  Pallet: "pallet",
  Window: "window"

};

function get_preview_settings(settings: persisted_violence_district_settings["visuals"]): esp_preview_settings {

  return {
    box_enabled: settings.box_enabled,
    box_mode: settings.box_mode,
    box_thickness: settings.box_thickness,
    display_name: settings.survivor_display_name,
    distance: settings.player_distance,
    enabled: settings.esp && settings.survivor_esp,
    health_bar: settings.health_bar,
    health_bar_color: "#38D477",
    health_text: false,
    name: settings.name,
    opacity: settings.esp_opacity / 100,
    text_color: "#F5F5F5",
    visible_color: settings.survivor_color,
    weapons: settings.equipped_item
  };

}

/**begin preview */
export function __preview({ settings }: { settings: persisted_violence_district_settings["visuals"] }) {

  const [choice, set_choice] = useState<vd_preview_choice>("Avatar");
  const __controls           = (
    <__Select
      disabled_options    = {__vd_preview_unavailable}
      label               = "Violence District preview model"
      on_change           = {(value) => set_choice(value as vd_preview_choice)}
      option_descriptions = {__vd_preview_descriptions}
      option_reasons      = {__vd_preview_reasons}
      options             = {[...__vd_preview_choices]}
      pill
      value={choice}
    />
  );

  if (choice === "Avatar") return <__EspPreview controls={__controls} settings={get_preview_settings(settings)} />;
  return <__VdModelPreview controls={__controls} model_id={__vd_preview_models[choice]} settings={settings} />;

}
