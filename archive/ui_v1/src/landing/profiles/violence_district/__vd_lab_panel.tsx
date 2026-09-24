import { __Toggle } from "../../../components/controls/__toggle";
import { __VdCanvas, __vd_group, __vd_section, __vd_title, type __vd_panel_props } from "./__violence_district_panels";

/**begin __vd_lab_panel */
export function __VdLabPanel({ on_change, settings }: __vd_panel_props) {

  void on_change;
  void settings;

  return (

    <__VdCanvas badge="disabled by default" heading="External Lab">
      <p className="mt-3 text-[12px] leading-5 text-[#8d8f93]">These controls remain blocked until live read-back and server-reconciliation acceptance are verified for the active build.</p>
      <section className={__vd_section}>
        <h2 className={__vd_title}>Acceptance gate</h2>
        <div className={__vd_group}>
          <__Toggle checked={false} disabled label="Enable Verified Lab Features" note="No feature has passed live server-reconciliation acceptance for this build." on_change={() => undefined} />
          <__Toggle checked={false} disabled label="Teleport to Generator" note="Unavailable: no owner-controlled server read-back signal." on_change={() => undefined} />
          <__Toggle checked={false} disabled label="Teleport to Gate" note="Unavailable: no owner-controlled server read-back signal." on_change={() => undefined} />
          <__Toggle checked={false} disabled label="Teleport to Hook" note="Unavailable: no owner-controlled server read-back signal." on_change={() => undefined} />
          <__Toggle checked={false} disabled label="Auto Flee" note="Unavailable: object-to-root movement lease is not verified." on_change={() => undefined} />
          <__Toggle checked={false} disabled label="Client Hitbox Expansion" note="Unavailable: target generation and restoration are not verified." on_change={() => undefined} />
        </div>
      </section>
    </__VdCanvas>

  );

}
