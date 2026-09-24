import { motion } from "motion/react";
import { useEffect, useState } from "react";

import { listen_combat_state } from "../../../lib/__api";
import type { app_settings, combat_logic_mode, combat_state_dto, settings_patch } from "../../../lib/__types";

interface __source_parity_panel_props {
  patch: (patch: settings_patch) => void;
  settings: app_settings;
}

const __modes: readonly { description: string; label: string; value: combat_logic_mode }[] = [

  { description: "Keeps Fatomic's predictive clash and recovery logic.", label: "Modern", value: "modern" },
  { description: "Uses the recovered targeted-ball counter and distance formula.", label: "External 2", value: "external_2" },

] as const;

const __styles = {

  __canvas: "relative size-full overflow-hidden",
  __content: "size-full overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
  __group: "overflow-hidden rounded-[15px] border border-white/[0.055] bg-[#242526] shadow-[0_9px_24px_rgba(0,0,0,0.14),inset_0_1px_rgba(255,255,255,0.022)]",
  __heading: "text-[28px] font-medium leading-[34px] tracking-[-0.035em] text-[#f0f0f1]",
  __inner: "mx-auto flex min-h-full w-[82%] max-w-[760px] flex-col pb-10 pt-10 max-[850px]:w-[90%]",
  __section: "relative mt-8",
  __section_title: "mb-2 px-3 text-[12px] font-semibold leading-4 text-[#898b8f]",

} as const;

/**begin __source_parity_panel */
export function __SourceParityPanel({ patch, settings }: __source_parity_panel_props) {

  const [combat, set_combat] = useState<combat_state_dto | null>(null);

  useEffect(() => {

    let active = true;
    let stop: (() => void) | undefined;

    void listen_combat_state((state) => {

      if (active) set_combat(state);

    }).then((unlisten) => {

      if (active) stop = unlisten;
      else unlisten();

    });

    return () => {

      active = false;
      stop?.();

    };

  }, []);

  return (

    <div className={__styles.__canvas}>
      <div className={__styles.__content}>
        <motion.div animate={{ opacity: 1, y: 0 }} className={__styles.__inner} initial={{ opacity: 0, y: 5 }} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
          <h1 className={__styles.__heading}>External 2 Logic</h1>

          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Combat Mode</h2>
            <div className={`${__styles.__group} grid gap-2 p-2`}>
              {__modes.map((mode) => {

                const selected = settings.combat_logic_mode === mode.value;

                return (

                  <motion.button
                    aria-pressed={selected}
                    className={`grid min-h-[60px] cursor-pointer grid-cols-[1fr_auto] items-center gap-4 rounded-[11px] border px-3.5 text-left ${selected ? "border-[#2ed5ad]/35 bg-[#2ed5ad]/[0.09]" : "border-white/[0.055] bg-[#1f2021]"}`}
                    key={mode.value}
                    onClick={() => patch({ combat_logic_mode: mode.value })}
                    type="button"
                    whileTap={{ scale: 0.99 }}
                  >
                    <span className="grid gap-1">
                      <strong className="text-[13px] font-medium text-[#e5e5e6]">{mode.label}</strong>
                      <span className="text-[11px] leading-[1.45] text-[#898b8f]">{mode.description}</span>
                    </span>
                    <span className={`size-2 rounded-full ${selected ? "bg-[#31d6af]" : "bg-[#55575a]"}`} />
                  </motion.button>

                );

              })}
            </div>
          </section>

          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Recovered Auto Spam State</h2>
            <div className={`${__styles.__group} grid grid-cols-2 gap-px bg-[#191a1b] p-px`}>
              <__Metric label="Reason" value={combat?.source_auto_spam_reason || "inactive"} />
              <__Metric label="Target Counter" value={String(combat?.source_targeted_ball_counter ?? 0)} />
              <__Metric label="Dynamic Distance" value={format_number(combat?.source_auto_spam_dynamic_distance)} />
              <__Metric label="Ping Scale" value={format_number(combat?.source_auto_spam_ping_scale)} />
            </div>
          </section>

          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Parity Rules</h2>
            <div className={`${__styles.__group} px-4 py-3 text-[11px] leading-5 text-[#97999c]`}>
              <p>RealBall and local-target checks run before input. Pulsed and singularity balls are rejected.</p>
              <p>The targeted-ball counter resets when the ball list changes, increments for a newly targeted ball, and decays every 500 ms.</p>
              <p>Manual Spam caches <code className="text-[#d8d8d9]">1,000,000 / CPS</code> timing for 500 ms. Ability Triggerbot has a separate per-ball latch and always sends Q.</p>
            </div>
          </section>
        </motion.div>
      </div>
    </div>

  );

}

interface __metric_props {
  label: string;
  value: string;
}

function __Metric({ label, value }: __metric_props) {

  return (

    <div className="grid min-h-[58px] gap-1 bg-[#242526] px-4 py-3">
      <span className="text-[10px] font-semibold uppercase tracking-[0.08em] text-[#77797c]">{label}</span>
      <strong className="truncate text-[12px] font-medium text-[#dededf]">{value}</strong>
    </div>

  );

}

function format_number(value: number | null | undefined) {

  return value === null || value === undefined ? "--" : value.toFixed(2);

}
