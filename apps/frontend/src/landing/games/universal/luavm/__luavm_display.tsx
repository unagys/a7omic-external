import { motion, useReducedMotion } from "motion/react";

import type { luavm_status, luavm_tab } from "./__luavm_types";

const __tabs: readonly { id: luavm_tab; label: string }[] = [

  { id: "editor", label: "Editor" },
  { id: "scripts", label: "Live scripts" },
  { id: "controls", label: "Controls" },
  { id: "capabilities", label: "Capabilities" }

];

export const __status_labels: Record<luavm_status, string> = {

  cancelled: "Cancelled",
  failed: "Failed",
  queued: "Queued",
  running: "Running",
  succeeded: "Succeeded",
  timed_out: "Timed out"

};

/**begin format_bytes */
export function format_bytes(value: number | null | undefined) {

  if (value === null || value === undefined) return "—";
  if (value < 1_024) return `${value} B`;
  if (value < 1_024 * 1_024) return `${(value / 1_024).toFixed(value < 10 * 1_024 ? 1 : 0)} KB`;

  return `${(value / (1_024 * 1_024)).toFixed(1)} MB`;

}

/**begin format_time */
export function format_time(value: number) {

  return new Date(value).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });

}

function status_tone(status: luavm_status) {

  if (status === "succeeded") return "border-v2-success/30 bg-v2-success/10 text-v2-success";
  if (status === "failed" || status === "timed_out") return "border-v2-danger/30 bg-v2-danger/10 text-v2-danger";
  if (status === "cancelled") return "border-settings-border bg-settings-primary text-settings-text-secondary";
  if (status === "running") return "border-v2-info/35 bg-v2-info/12 text-v2-info";

  return "border-v2-warning/30 bg-v2-warning/10 text-v2-warning";

}

/**begin tabs_panel */
export function __tabs_panel({ active, on_change }: { active: luavm_tab; on_change: (tab: luavm_tab) => void }) {

  const __reduced_motion = useReducedMotion();

  return (

    <div
      aria-label = "LuaVM views"
      className  = "relative grid grid-cols-4 rounded-[11px] bg-settings-primary-hover p-1"
      role       = "tablist"
    >
      {__tabs.map((tab) => {

        const selected = tab.id === active;

        return (

          <motion.button
            aria-controls = {`luavm-${tab.id}-panel`}
            aria-selected = {selected}
            className     = {`relative z-10 h-8 cursor-pointer rounded-lg border-0 bg-transparent px-3 text-[12px] font-medium outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${selected ? "text-settings-text-primary" : "text-settings-text-secondary"}`}
            id            = {`luavm-${tab.id}-tab`}
            key           = {tab.id}
            onClick       = {() => on_change(tab.id)}
            role          = "tab"
            type          = "button"
            whileTap      = {{ scale: __reduced_motion ? 1 : 0.98 }}
          >
            {selected ? (
              <motion.span
                className  = "absolute inset-0 -z-10 rounded-lg border border-settings-border bg-settings-primary"
                layoutId   = "luavm-tab"
                transition = {__reduced_motion ? { duration: 0 } : { damping: 28, stiffness: 420, type: "spring" }}
              />
            ) : null}
            {tab.label}
          </motion.button>

        );

      })}
    </div>

  );

}

/**begin status */
export function __status({ status }: { status: luavm_status }) {

  return (

    <span
      className={`inline-flex h-6 items-center rounded-full border px-2 text-[11px] font-medium ${status_tone(status)}`}
    >
      {__status_labels[status]}
    </span>

  );

}
