import { __Select, type select_option } from "../../../components/__select";
import { __Slider } from "../../../components/__slider";
import { __Toggle } from "../../../components/__toggle";
import type { app_settings, settings_patch } from "../../../lib/__types";

const __animation_names = [

  "Default", "Ninja", "Mage", "Pirate", "Robot", "Stylish", "Superhero", "Toy", "Vampire", "Werewolf", "Zombie", "Oldschool",

] as const;

const __animation_options: readonly select_option[] = __animation_names.map((label, value) => ({ label, value }));

interface __panel_props {
  patch: (patch: settings_patch) => void;
  settings: app_settings;
}

/**begin __local_panel */
export function __LocalPanel({ patch, settings }: __panel_props) {

  const local    = settings.local;
  const exploits = settings.exploits;

  return (

    <div className="panel_grid">
      <section className="card">
        <h2>Movement</h2>
        <__Toggle checked={local.speed_enabled} label="Walk speed" on_change={(speed_enabled) => patch({ local: { speed_enabled } })} />
        <__Slider label="Speed" max={200} min={16} on_change={(walk_speed) => patch({ local: { walk_speed } })} value={local.walk_speed} />
        <__Toggle checked={local.jump_enabled} label="Jump power" on_change={(jump_enabled) => patch({ local: { jump_enabled } })} />
        <__Slider label="Power" max={200} min={50} on_change={(jump_power) => patch({ local: { jump_power } })} value={local.jump_power} />
        <__Toggle checked={local.desync_enabled} label="Desync" on_change={(desync_enabled) => patch({ local: { desync_enabled } })} />
      </section>
      <section className="card animation_card">
        <h2>Animation changer</h2>
        <__Toggle checked={exploits.animation_changer} label="Enable changer" on_change={(animation_changer) => patch({ exploits: { animation_changer } })} />
        <div className="animation_grid">
          <__Select label="Idle" on_change={(idle_animation) => patch({ exploits: { idle_animation } })} options={__animation_options} value={exploits.idle_animation} />
          <__Select label="Run" on_change={(run_animation) => patch({ exploits: { run_animation } })} options={__animation_options} value={exploits.run_animation} />
          <__Select label="Walk" on_change={(walk_animation) => patch({ exploits: { walk_animation } })} options={__animation_options} value={exploits.walk_animation} />
          <__Select label="Jump" on_change={(jump_animation) => patch({ exploits: { jump_animation } })} options={__animation_options} value={exploits.jump_animation} />
          <__Select label="Fall" on_change={(fall_animation) => patch({ exploits: { fall_animation } })} options={__animation_options} value={exploits.fall_animation} />
          <__Select label="Climb" on_change={(climb_animation) => patch({ exploits: { climb_animation } })} options={__animation_options} value={exploits.climb_animation} />
          <__Select label="Swim" on_change={(swim_animation) => patch({ exploits: { swim_animation } })} options={__animation_options} value={exploits.swim_animation} />
        </div>
      </section>
    </div>

  );

}

