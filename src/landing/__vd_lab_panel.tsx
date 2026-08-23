import { __Slider } from "../components/__slider";
import { __Toggle } from "../components/__toggle";
import { __VdCanvas, __vd_group, __vd_section, __vd_title, type __vd_panel_props } from "./__violence_district_panels";

/**begin __vd_lab_panel */
export function __VdLabPanel({ on_change, settings }: __vd_panel_props) {

  const patch_lab = (lab: Partial<typeof settings.lab>) => on_change({ ...settings, lab: { ...settings.lab, ...lab } });
  const available = false;

  return (

    <__VdCanvas badge="disabled by default" heading="External Lab">
      <p className="mt-3 text-[12px] leading-5 text-[#8d8f93]">These controls remain blocked until live read-back and server-reconciliation acceptance are verified for the active build.</p>
      <section className={__vd_section}>
        <h2 className={__vd_title}>Acceptance gate</h2>
        <div className={__vd_group}>
          <__Toggle checked={false} disabled label="Enable Verified Lab Features" note="No feature has passed live server-reconciliation acceptance for this build." on_change={() => undefined} />
          <__Toggle checked={settings.lab.teleport_generator} disabled={!available} label="Teleport to Generator" on_change={(teleport_generator) => patch_lab({ teleport_generator })} />
          <__Toggle checked={settings.lab.teleport_gate} disabled={!available} label="Teleport to Gate" on_change={(teleport_gate) => patch_lab({ teleport_gate })} />
          <__Toggle checked={settings.lab.teleport_hook} disabled={!available} label="Teleport to Hook" on_change={(teleport_hook) => patch_lab({ teleport_hook })} />
          <__Toggle checked={settings.lab.auto_flee} disabled={!available} label="Auto Flee" on_change={(auto_flee) => patch_lab({ auto_flee })} />
          <__Slider label="Flee Distance" max={200} min={5} on_change={(flee_distance) => patch_lab({ flee_distance })} suffix=" studs" value={settings.lab.flee_distance} />
          <__Toggle checked={settings.lab.hitbox_enabled} disabled={!available} label="Client Hitbox Expansion" on_change={(hitbox_enabled) => patch_lab({ hitbox_enabled })} />
          <__Slider label="Hitbox Size" max={50} min={1} on_change={(hitbox_size) => patch_lab({ hitbox_size })} suffix=" studs" value={settings.lab.hitbox_size} />
        </div>
      </section>
    </__VdCanvas>

  );

}
