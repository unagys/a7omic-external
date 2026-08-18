import { __Select, type select_option } from "../../../components/__select";
import { __Slider } from "../../../components/__slider";
import { __Toggle } from "../../../components/__toggle";
import type { app_settings, settings_patch } from "../../../lib/__types";

const __origins: readonly select_option[] = [

  { label: "Cursor", value: 0 },
  { label: "Center", value: 1 },
  { label: "Top", value: 2 },
  { label: "Bottom", value: 3 },
  { label: "Local head", value: 4 },
  { label: "Local root", value: 5 },

];

const __destinations: readonly select_option[] = [

  { label: "Head", value: 0 },
  { label: "Root part", value: 1 },
  { label: "Closest", value: 2 },

];

const __styles: readonly select_option[] = [

  { label: "Straight", value: 0 },
  { label: "Curved", value: 1 },
  { label: "Dashed", value: 2 },

];

interface __panel_props {
  patch: (patch: settings_patch) => void;
  settings: app_settings;
}

/**begin __visuals_panel */
export function __VisualsPanel({ patch, settings }: __panel_props) {

  const esp = settings.esp;

  return (

    <div className="panel_grid">
      <section className="card">
        <h2>Players</h2>
        <__Toggle checked={esp.enabled} label="Enable ESP" on_change={(enabled) => patch({ esp: { enabled } })} />
        <__Toggle checked={esp.boxes} label="Boxes" on_change={(boxes) => patch({ esp: { boxes } })} />
        <__Toggle checked={esp.names} label="Names" on_change={(names) => patch({ esp: { names } })} />
        <__Toggle checked={esp.distance} label="Distance" on_change={(distance) => patch({ esp: { distance } })} />
        <__Toggle checked={esp.health_bar} label="Health bar" on_change={(health_bar) => patch({ esp: { health_bar } })} />
        <__Toggle checked={esp.dead_check} label="Dead check" on_change={(dead_check) => patch({ esp: { dead_check } })} />
      </section>
      <section className="card">
        <h2>Skeleton</h2>
        <__Toggle checked={esp.skeleton} label="Skeleton" on_change={(skeleton) => patch({ esp: { skeleton } })} />
        <__Slider label="Thickness" max={5} min={0.5} on_change={(skeleton_thickness) => patch({ esp: { skeleton_thickness } })} step={0.5} value={esp.skeleton_thickness} />
        <__Toggle checked={esp.skeleton_outline} label="Outline" on_change={(skeleton_outline) => patch({ esp: { skeleton_outline } })} />
      </section>
      <section className="card wide">
        <h2>Snaplines</h2>
        <__Toggle checked={esp.snaplines} label="Snaplines" on_change={(snaplines) => patch({ esp: { snaplines } })} />
        <div className="three_columns">
          <__Select label="Origin" on_change={(snaplines_origin) => patch({ esp: { snaplines_origin } })} options={__origins} value={esp.snaplines_origin} />
          <__Select label="Destination" on_change={(snaplines_destination) => patch({ esp: { snaplines_destination } })} options={__destinations} value={esp.snaplines_destination} />
          <__Select label="Style" on_change={(snaplines_style) => patch({ esp: { snaplines_style } })} options={__styles} value={esp.snaplines_style} />
        </div>
        <__Slider label="Thickness" max={5} min={0.5} on_change={(snaplines_thickness) => patch({ esp: { snaplines_thickness } })} step={0.5} value={esp.snaplines_thickness} />
        <__Toggle checked={esp.snaplines_outline} label="Outline" on_change={(snaplines_outline) => patch({ esp: { snaplines_outline } })} />
      </section>
    </div>

  );

}

