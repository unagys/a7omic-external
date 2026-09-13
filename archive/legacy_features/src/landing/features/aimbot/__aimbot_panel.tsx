import { __Keybind } from "../../../components/__keybind";
import { __Select, type select_option } from "../../../components/__select";
import { __Slider } from "../../../components/__slider";
import { __Toggle } from "../../../components/__toggle";
import type { app_settings, settings_patch } from "../../../lib/__types";

const __targets: readonly select_option[] = [

  { label: "Head", value: 0 },
  { label: "Root part", value: 1 },

];

interface __panel_props {
  patch: (patch: settings_patch) => void;
  settings: app_settings;
}

/**begin __aimbot_panel */
export function __AimbotPanel({ patch, settings }: __panel_props) {

  const aimbot = settings.aimbot;

  return (

    <div className="panel_grid">
      <section className="card">
        <h2>Targeting</h2>
        <__Toggle checked={aimbot.enabled} label="Enable aimbot" on_change={(enabled) => patch({ aimbot: { enabled } })} />
        <__Toggle checked={aimbot.show_fov} label="Show FOV" on_change={(show_fov) => patch({ aimbot: { show_fov } })} />
        <__Slider label="FOV radius" max={500} min={10} on_change={(fov_radius) => patch({ aimbot: { fov_radius } })} value={aimbot.fov_radius} />
        <__Slider label="Smoothing" max={20} min={1} on_change={(smoothing) => patch({ aimbot: { smoothing } })} step={0.1} value={aimbot.smoothing} />
      </section>
      <section className="card">
        <h2>Input</h2>
        <__Select label="Aim target" on_change={(aim_target) => patch({ aimbot: { aim_target } })} options={__targets} value={aimbot.aim_target} />
        <__Keybind label="Aim key" on_change={(aimbot_key) => patch({ aimbot: { aimbot_key } })} value={aimbot.aimbot_key} />
      </section>
    </div>

  );

}

