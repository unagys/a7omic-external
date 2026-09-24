import { __VdCanvas, __vd_group, __vd_section, __vd_title, use_vd_state, type __vd_panel_props } from "./__violence_district_panels";

const __metric = "flex min-h-[54px] items-center justify-between gap-4 px-4 text-[12px]";

/**begin __vd_overview_panel */
export function __VdOverviewPanel(_props: __vd_panel_props) {

  const state = use_vd_state();

  return (

    <__VdCanvas badge={state?.compatible_game ? "ready" : "fail closed"} heading="Violence District">
      <section className={__vd_section}>
        <h2 className={__vd_title}>Runtime</h2>
        <div className={__vd_group}>
          <div className={__metric}><span>Game identity</span><strong>{state?.compatible_game ? "Verified" : "Unavailable"}</strong></div>
          <div className={__metric}><span>Roblox / offsets</span><strong>{state ? `${state.roblox_build || "unknown"} · ${state.offset_compatible ? "compatible" : "mismatch"}` : "—"}</strong></div>
          <div className={__metric}><span>Role</span><strong>{state?.role ?? "idle"}</strong></div>
          <div className={__metric}><span>Map</span><strong>{state?.map_name ?? "not resolved"}</strong></div>
          <div className={__metric}><span>Players / objects</span><strong>{state ? `${state.player_count} / ${state.object_count}` : "—"}</strong></div>
          <div className={__metric}><span>Ping</span><strong>{state?.ping_ms === null || state?.ping_ms === undefined ? "unavailable" : `${state.ping_ms.toFixed(1)} ms`}</strong></div>
          <div className={__metric}><span>Equipped item</span><strong>{state?.equipped_item ?? "none"}</strong></div>
          <div className={__metric}><span>Animation mapping</span><strong>{state?.animation_mapping ?? "idle"}</strong></div>
          <div className={__metric}><span>QTE mapping</span><strong>{state?.qte_mapping ?? "idle"}</strong></div>
        </div>
      </section>
      <section className={__vd_section}>
        <h2 className={__vd_title}>Last action</h2>
        <div className={__vd_group}>
          <div className={__metric}><span>Action</span><strong>{state?.last_action ?? "none"}</strong></div>
          <div className={__metric}><span>Action reason</span><strong>{state?.last_action_reason || "none"}</strong></div>
          <div className={__metric}><span>Dispatch</span><strong>{state?.input_dispatched ? "sent" : "not sent"}</strong></div>
          <div className={__metric}><span>Observed result</span><strong>{state?.game_state_observed ? "observed" : "unconfirmed"}</strong></div>
          <p className="px-4 py-3 text-[11px] leading-5 text-[#94969a]">{state?.unavailable_reason ?? state?.runtime_status ?? "Waiting for runtime telemetry."}</p>
        </div>
      </section>
    </__VdCanvas>

  );

}
