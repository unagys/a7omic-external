import { __Slider } from "../components/__slider";
import { __Toggle } from "../components/__toggle";
import { __Keybind } from "../components/__keybind";
import { __VdCanvas, __vd_group, __vd_section, __vd_title, use_vd_state, type __vd_panel_props } from "./__violence_district_panels";

/**begin __vd_survivor_panel */
export function __VdSurvivorPanel({ on_change, settings }: __vd_panel_props) {

  const state = use_vd_state();
  const role_ready = state?.role === "survivor";
  const patch_combat = (combat: Partial<typeof settings.combat>) => on_change({ ...settings, combat: { ...settings.combat, ...combat } });

  return (

    <__VdCanvas badge={state?.role ?? "idle"} heading="Survivor">
      <section className={__vd_section}>
        <h2 className={__vd_title}>Parrying Dagger</h2>
        <div className={__vd_group}>
          <__Toggle checked={settings.combat.auto_parry} disabled={!role_ready} label="Auto Parry" note={role_ready ? "Native M2 only; requires an equipped dagger and a closing threat." : "Unavailable until the runtime resolves the local role as survivor."} on_change={(auto_parry) => patch_combat({ auto_parry })} />
          <__Slider label="Parry Range" max={30} min={5} on_change={(parry_range) => patch_combat({ parry_range })} suffix=" studs" value={settings.combat.parry_range} />
          <__Slider label="Facing Angle" max={180} min={0} on_change={(parry_angle) => patch_combat({ parry_angle })} suffix="°" value={settings.combat.parry_angle} />
          <__Slider label="Parry Input Guard" max={2000} min={100} on_change={(parry_cooldown_ms) => patch_combat({ parry_cooldown_ms })} step={50} suffix=" ms" value={settings.combat.parry_cooldown_ms} />
          <__Keybind label="Parry Input" on_change={(parry_key) => patch_combat({ parry_key })} value={settings.combat.parry_key} />
        </div>
      </section>
      <section className={__vd_section}>
        <h2 className={__vd_title}>Skill checks</h2>
        <div className={__vd_group}>
          <__Toggle checked={settings.combat.auto_skill_check} disabled={!role_ready} label="Auto SkillCheck" note={role_ready ? "Press Space once only after the external GUI mapping is valid." : "Unavailable until the runtime resolves the local role as survivor."} on_change={(auto_skill_check) => patch_combat({ auto_skill_check })} />
          <__Slider label="Success Tolerance" max={30} min={1} on_change={(skill_check_tolerance) => patch_combat({ skill_check_tolerance })} step={0.5} suffix="°" value={settings.combat.skill_check_tolerance} />
          <__Keybind label="SkillCheck Input" on_change={(skill_check_key) => patch_combat({ skill_check_key })} value={settings.combat.skill_check_key} />
          <__Keybind label="Cancel / Leave Generator" on_change={(cancel_repair_key) => patch_combat({ cancel_repair_key })} value={settings.combat.cancel_repair_key} />
          <p className="px-4 py-3 text-[11px] text-[#94969a]">QTE: {state?.qte_mapping ?? "idle"}{state?.qte_delta_degrees === null || state?.qte_delta_degrees === undefined ? "" : ` · ${state.qte_delta_degrees.toFixed(1)}°`}</p>
        </div>
      </section>
    </__VdCanvas>

  );

}
