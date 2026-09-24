import { motion } from "motion/react";
import { useEffect, useState, type ReactNode } from "react";

import { listen_violence_district_state } from "../../../lib/__api";
import type { violence_district_settings, violence_district_state_dto } from "../../../lib/__types";

export interface __vd_panel_props {
  on_change: (settings: violence_district_settings) => void;
  settings: violence_district_settings;
}

interface __vd_canvas_props {
  badge?: string;
  children: ReactNode;
  heading: string;
}

/**begin __vd_canvas */
export function __VdCanvas({ badge, children, heading }: __vd_canvas_props) {

  return (

    <div className="size-full overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
      <motion.div animate={{ opacity: 1, y: 0 }} className="mx-auto flex min-h-full w-[82%] max-w-[760px] flex-col pb-10 pt-10 max-[850px]:w-[90%]" initial={{ opacity: 0, y: 5 }} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
        <div className="flex items-end justify-between gap-4">
          <h1 className="text-[28px] font-medium leading-[34px] tracking-[-0.035em] text-[#f0f0f1]">{heading}</h1>
          {badge ? <span className="rounded-full border border-white/[0.07] bg-white/[0.035] px-2.5 py-1 text-[10px] font-semibold text-[#999b9e]">{badge}</span> : null}
        </div>
        {children}
      </motion.div>
    </div>

  );

}

export const __vd_group = "overflow-hidden rounded-[15px] border border-white/[0.055] bg-[#242526] shadow-[0_9px_24px_rgba(0,0,0,0.14),inset_0_1px_rgba(255,255,255,0.022)] [&>*+*]:border-t [&>*+*]:border-[#191a1b]";
export const __vd_section = "relative mt-8";
export const __vd_title = "mb-2 px-3 text-[12px] font-semibold leading-4 text-[#898b8f]";

export function use_vd_state() {

  const [state, set_state] = useState<violence_district_state_dto | null>(null);
  useEffect(() => {

    let active = true;
    let stop: (() => void) | undefined;
    void listen_violence_district_state((next) => {

      if (active) set_state(next);

    }).then((unlisten) => {

      if (active) stop = unlisten;
      else unlisten();

    });
    return () => {

      active = false;
      stop?.();

    };

  }, []);
  return state;

}
