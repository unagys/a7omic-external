import type { affinity_status, app_state_dto, streamproof_status } from "../lib/__types";

interface __status_props {
  state: app_state_dto;
}

/**begin __status */
export function __Status({ state }: __status_props) {

  const label = state.connection === "attached"
    ? `Attached · PID ${state.target_pid ?? "?"}`
    : state.connection === "error"
      ? "Connection error"
      : state.connection === "stopped"
        ? "Stopped"
        : "Searching for target";

  const dot_class = state.connection === "attached"
    ? "bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.45)]"
    : state.connection === "error" || state.connection === "stopped"
      ? "bg-rose-400"
      : "bg-amber-400";

  return (

    <div className="flex min-h-8 items-center gap-2 whitespace-nowrap rounded-xl border border-border-button-default bg-background-tertiary-default px-3 text-[9px] text-text-secondary">
      <span className={`size-[7px] rounded-full ${dot_class}`} />
      <span>{label}</span>
      {state.target_version ? <span className="hidden">{state.target_version}</span> : null}
    </div>

  );

}

interface __affinity_props {
  label: string;
  status: affinity_status;
}

function __Affinity({ label, status }: __affinity_props) {

  const state = status.applied
    ? status.requested ? "Excluded" : "Visible"
    : "Failed";

  return (

    <div className="grid grid-cols-[minmax(90px,1fr)_auto_auto] items-center gap-x-2.5 gap-y-1.5 rounded-xl border border-border-button-default bg-background-tertiary-default px-3 py-2.5 text-[10px] text-text-secondary first:mt-3.5">
      <span>{label}</span>
      <strong className="font-semibold text-emerald-300">{state}</strong>
      <code className="font-mono text-[9px] text-text-tertiary">0x{status.affinity.toString(16).padStart(8, "0")}</code>
      {status.error ? <span className="col-span-full text-rose-300">{status.error}</span> : null}
    </div>

  );

}

interface __streamproof_status_props {
  status: streamproof_status;
}

/**begin __streamproof_status */
export function __StreamproofStatus({ status }: __streamproof_status_props) {

  return (

    <div aria-label="Stream proof diagnostics" className="grid gap-2 border-t border-[#2a2d35] px-4 pb-3.5">
      <__Affinity label="Menu window" status={status.menu} />
      <__Affinity label="Overlay window" status={status.overlay} />
    </div>

  );

}
