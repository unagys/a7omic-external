import { __Slider } from "../../../components/controls/__slider";
import { __Toggle } from "../../../components/controls/__toggle";
import { __Keybind } from "../../../components/controls/__keybind";
import { __VdCanvas, __vd_group, __vd_section, __vd_title, use_vd_state, type __vd_panel_props } from "./__violence_district_panels";

/**begin __vd_killer_panel */
export function __VdKillerPanel({ on_change, settings }: __vd_panel_props) {

  const state = use_vd_state();
  const role_ready = state?.role === "killer";
  const patch_combat = (combat: Partial<typeof settings.combat>) => on_change({ ...settings, combat: { ...settings.combat, ...combat } });

  return (

    <__VdCanvas badge={state?.role ?? "idle"} heading="Killer">
      <section className={__vd_section}>
        <h2 className={__vd_title}>Attack</h2>
        <div className={__vd_group}>
          <__Toggle checked={settings.combat.auto_attack} disabled={!role_ready} label="Auto Attack" note={role_ready ? "Send one native M1 after range, role, target, and cooldown gates pass." : "Unavailable until the runtime resolves the local role as killer."} on_change={(auto_attack) => patch_combat({ auto_attack })} />
          <__Slider label="Attack Range" max={30} min={2} on_change={(attack_range) => patch_combat({ attack_range })} suffix=" studs" value={settings.combat.attack_range} />
          <__Keybind label="Attack Input" on_change={(attack_key) => patch_combat({ attack_key })} value={settings.combat.attack_key} />
          <p className="px-4 py-3 text-[11px] text-[#94969a]">Nearest threat: {state?.nearest_threat ?? "none"}{state?.nearest_threat_distance === null || state?.nearest_threat_distance === undefined ? "" : ` · ${state.nearest_threat_distance.toFixed(1)} studs`}</p>
        </div>
      </section>
      <section className={__vd_section}>
        <h2 className={__vd_title}>The Veil</h2>
        <div className={__vd_group}>
          <p className="px-4 py-4 text-[11px] leading-5 text-[#94969a]">Trajectory prediction is implemented and tested. Live spear aim remains fail-closed until the active build's item and charge-animation mapping is observed.</p>
        </div>
      </section>
    </__VdCanvas>

  );

}
