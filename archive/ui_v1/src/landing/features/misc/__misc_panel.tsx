import { __StreamproofStatus } from "../../../components/feedback/__status";
import { __Toggle } from "../../../components/controls/__toggle";
import type { app_settings, settings_patch, streamproof_status } from "../../../lib/__types";

interface __panel_props {
  patch: (patch: settings_patch) => void;
  settings: app_settings;
}

interface __misc_panel_props extends __panel_props {
  streamproof: streamproof_status;
}

/**begin __misc_panel */
export function __MiscPanel({ patch, settings, streamproof }: __misc_panel_props) {

  return (

    <div className="panel_grid">
      <section className="card">
        <h2>Filtering</h2>
        <__Toggle checked={settings.team_check} label="Team check" on_change={(team_check) => patch({ team_check })} />
      </section>
      <section className="card">
        <h2>Capture</h2>
        <__Toggle
          checked={settings.misc.stream_proof}
          label="Stream proof"
          note="Best-effort protection for supported Windows capture APIs."
          on_change={(stream_proof) => patch({ misc: { stream_proof } })}
        />
        <__StreamproofStatus status={streamproof} />
      </section>
    </div>

  );

}

