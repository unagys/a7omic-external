import { __ColorPicker } from "../../../components/controls/__color_picker";
import { __Slider } from "../../../components/controls/__slider";
import { __Toggle } from "../../../components/controls/__toggle";
import { __VdCanvas, __vd_group, __vd_section, __vd_title, type __vd_panel_props } from "./__violence_district_panels";

/**begin __vd_visuals_panel */
export function __VdVisualsPanel({ on_change, settings }: __vd_panel_props) {

  const patch_players = (player_esp: Partial<typeof settings.player_esp>) => on_change({ ...settings, player_esp: { ...settings.player_esp, ...player_esp } });
  const patch_objects = (object_esp: Partial<typeof settings.world.object_esp>) => on_change({ ...settings, world: { ...settings.world, object_esp: { ...settings.world.object_esp, ...object_esp } } });
  const objects = settings.world.object_esp;

  return (

    <__VdCanvas badge="streamproof" heading="VD Visuals">
      <section className={__vd_section}>
        <h2 className={__vd_title}>Players</h2>
        <div className={__vd_group}>
          <__Toggle checked={settings.player_esp.enabled} label="Player ESP" on_change={(enabled) => patch_players({ enabled })} />
          <__Toggle checked={settings.player_esp.name} label="Names" on_change={(name) => patch_players({ name })} />
          <__Toggle checked={settings.player_esp.health_bar} label="Health Bar" on_change={(health_bar) => patch_players({ health_bar })} />
          <__Toggle checked={settings.player_esp.distance} label="Distance" on_change={(distance) => patch_players({ distance })} />
          <__Toggle checked={settings.player_esp.weapons} label="Equipped Item" on_change={(weapons) => patch_players({ weapons })} />
          <__Toggle checked={settings.player_esp.skeleton} label="Skeleton" on_change={(skeleton) => patch_players({ skeleton })} />
          <__Toggle checked={settings.player_esp.chams} label="Overlay Chams" on_change={(chams) => patch_players({ chams })} />
        </div>
      </section>
      <section className={__vd_section}>
        <h2 className={__vd_title}>Map objects</h2>
        <div className={`${__vd_group} !overflow-visible`}>
          <__Toggle checked={objects.enabled} label="Object ESP" on_change={(enabled) => patch_objects({ enabled })} />
          <__Slider label="Maximum Distance" max={10000} min={10} on_change={(max_distance) => patch_objects({ max_distance })} suffix=" studs" value={objects.max_distance} />
          <__Toggle checked={objects.show_distance} label="Show Distance" on_change={(show_distance) => patch_objects({ show_distance })} />
          <__Toggle accessory={<__ColorPicker compact label="Generator color" on_change={(generator_color) => patch_objects({ generator_color })} value={objects.generator_color} />} checked={objects.generators} label="Generators" on_change={(generators) => patch_objects({ generators })} />
          <__Toggle accessory={<__ColorPicker compact label="Gate color" on_change={(gate_color) => patch_objects({ gate_color })} value={objects.gate_color} />} checked={objects.gates} label="Gates" on_change={(gates) => patch_objects({ gates })} />
          <__Toggle accessory={<__ColorPicker compact label="Hook color" on_change={(hook_color) => patch_objects({ hook_color })} value={objects.hook_color} />} checked={objects.hooks} label="Hooks" on_change={(hooks) => patch_objects({ hooks })} />
          <__Toggle accessory={<__ColorPicker compact label="Pallet color" on_change={(pallet_color) => patch_objects({ pallet_color })} value={objects.pallet_color} />} checked={objects.pallets} label="Pallets" on_change={(pallets) => patch_objects({ pallets })} />
          <__Toggle accessory={<__ColorPicker compact label="Window color" on_change={(window_color) => patch_objects({ window_color })} value={objects.window_color} />} checked={objects.windows} label="Windows" on_change={(windows) => patch_objects({ windows })} />
          <__Toggle checked={objects.closest_hook} label="Closest Hook" on_change={(closest_hook) => patch_objects({ closest_hook })} />
          <__Toggle checked={objects.velocity_arrows} label="Velocity Arrows" note="Uses the latest stamped object-motion sample." on_change={(velocity_arrows) => patch_objects({ velocity_arrows })} />
          <__Toggle checked={objects.offscreen_arrows} label="Offscreen Arrows" note="Pins out-of-view objects to the current viewport edge." on_change={(offscreen_arrows) => patch_objects({ offscreen_arrows })} />
        </div>
      </section>
    </__VdCanvas>

  );

}
