import { __violence_district_defaults } from "../lib/__settings_state";
import { __ViolenceDistrictPreview } from "./__violence_district_preview";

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
  world_distance: true,

};

/**begin violence district preview page */
export function __ViolenceDistrictPreviewPage() {

  return (

    <main className="size-full bg-[#08090A]">
      <__ViolenceDistrictPreview settings={__preview_settings} />
    </main>

  );

}
