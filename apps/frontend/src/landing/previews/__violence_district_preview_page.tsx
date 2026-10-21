import { __violence_district_defaults } from "../../lib/settings/__store";
import { __violence_district_preview as __ViolenceDistrictPreview } from "./__violence_district_preview";

const __preview_settings = {

  ...__violence_district_defaults.visuals,

  esp: true,
  exit_gates: true,
  facing_direction: true,
  generator_progress: true,
  generators: true,
  hatch: true,
  hooks: true,
  pallets: true,
  windows: true,
  world_distance: true

};

/**begin violence district preview page */
export function __violence_district_preview_page() {

  return (

    <main className="size-full bg-[#08090A]">
      <__ViolenceDistrictPreview settings={__preview_settings} />
    </main>

  );

}
