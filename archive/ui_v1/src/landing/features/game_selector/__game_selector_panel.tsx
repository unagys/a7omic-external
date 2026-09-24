import { motion } from "motion/react";

import { __Icon } from "../../../components/icons/__icon";
import type { game_profile, game_profile_descriptor_dto, profile_status } from "../../../lib/__types";

interface __game_selector_panel_props {
  catalog_error: string | null;
  error: string | null;
  games: readonly game_profile_descriptor_dto[];
  on_select: (profile: game_profile | null) => void;
  selected: game_profile | null;
  status: profile_status;
}

const __game_copy: Record<game_profile, { description: string; icon: "visuals" | "ball"; summary: string }> = {

  blade_ball: { description: "Auto parry, ball telemetry, combat, ESP, ranked tracking, and gameplay recording.", icon: "ball", summary: "Specialized ball combat" },
  hypershoot: { description: "Registered for a future dedicated runtime.", icon: "visuals", summary: "Dedicated runtime unavailable" },
  universal: { description: "Generic aimbot, triggerbot, ESP, player modifiers, and FastFlags.", icon: "visuals", summary: "Generic Roblox runtime" },
  violence_district: { description: "Registered for a future dedicated runtime.", icon: "visuals", summary: "Dedicated runtime unavailable" },

};

const __styles = {

  __canvas: "size-full overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
  __card: "group grid min-h-[172px] cursor-pointer grid-rows-[auto_1fr_auto] rounded-[18px] border border-white/[0.07] bg-[#242526] p-5 text-left shadow-[0_14px_34px_rgba(0,0,0,0.17),inset_0_1px_rgba(255,255,255,0.025)] outline-none focus-visible:ring-2 focus-visible:ring-[#35d6b2]/45 disabled:cursor-wait disabled:opacity-55",
  __grid: "mt-8 grid grid-cols-2 gap-4 max-[780px]:grid-cols-1",
  __heading: "text-[30px] font-medium leading-[36px] tracking-[-0.04em] text-[#f2f2f3]",
  __inner: "mx-auto flex min-h-full w-[82%] max-w-[840px] flex-col justify-center py-12 max-[850px]:w-[90%]",

} as const;

/**begin __game_selector_panel */
export function __GameSelectorPanel({ catalog_error, error, games, on_select, selected, status }: __game_selector_panel_props) {

  const switching = status === "switching";

  return (

    <div className={__styles.__canvas}>
      <motion.div animate={{ opacity: 1, y: 0 }} className={__styles.__inner} initial={{ opacity: 0, y: 5 }} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
        <span className="text-[11px] font-semibold uppercase tracking-[0.16em] text-[#6f7276]">Runtime profile</span>
        <h1 className={`${__styles.__heading} mt-2`}>Choose a game profile</h1>
        <p className="mt-2 max-w-[620px] text-[12px] leading-[1.65] text-[#8e9094]">Only Settings and this selector are active until the backend acknowledges a profile. Switching restores outgoing inputs, modifiers, overlays, and FastFlags first.</p>

        <div className={__styles.__grid}>
          {games.map((game) => {

            const active = selected === game.profile && status === "active";
            const available = game.availability === "available";
            const copy = __game_copy[game.profile];

            return (

              <motion.button
                animate={{ borderColor: active ? "rgba(47,212,177,0.34)" : "rgba(255,255,255,0.07)" }}
                aria-label={available ? `Select ${game.label}` : `${game.label} unavailable`}
                className={__styles.__card}
                disabled={switching || !available}
                key={game.profile}
                onClick={() => {

                  if (available) on_select(game.profile);

                }}
                type="button"
                {...(switching ? {} : { whileHover: { y: -2 }, whileTap: { scale: 0.99 } })}
              >
                <span className="flex items-start justify-between gap-4">
                  <span className="grid size-10 place-items-center rounded-[12px] border border-white/[0.07] bg-white/[0.035] text-[#dfe0e1]"><__Icon name={copy.icon} /></span>
                  <span className={`rounded-full border px-2.5 py-1 text-[9px] font-semibold uppercase tracking-[0.12em] ${active ? "border-emerald-400/20 bg-emerald-400/[0.07] text-emerald-200" : "border-white/[0.07] bg-white/[0.025] text-[#777a7e]"}`}>{active ? "Active" : !available ? "Unavailable" : switching ? "Waiting" : "Select"}</span>
                </span>
                <span className="mt-5 grid gap-1.5">
                  <strong className="text-[17px] font-semibold text-[#ededee]">{game.label}</strong>
                  <span className="text-[11px] font-medium text-[#777a7e]">{copy.summary}</span>
                  <span className="mt-2 text-[11px] leading-[1.55] text-[#989a9d]">{game.reason ?? copy.description}</span>
                </span>
                <span className={`mt-5 flex items-center gap-1.5 text-[10px] font-semibold ${available ? "text-[#46d8b7]" : "text-[#6f7276]"}`}>{available ? "Open profile" : "Not selectable"} <__Icon class_name="size-3" name="chevron_right" /></span>
              </motion.button>

            );

          })}
        </div>

        {catalog_error ? <p className="mt-4 rounded-[13px] border border-amber-400/15 bg-amber-400/[0.055] px-3.5 py-3 text-[11px] text-amber-200">Profile catalog unavailable: {catalog_error}</p> : null}

        {error ? <p className="mt-4 rounded-[13px] border border-red-400/15 bg-red-400/[0.055] px-3.5 py-3 text-[11px] text-red-300">{error}</p> : null}
        {selected ? <motion.button aria-label="Return to no profile" className="mt-4 w-fit cursor-pointer rounded-[10px] border border-white/[0.07] bg-white/[0.025] px-3 py-2 text-[10px] font-semibold text-[#a5a7aa] disabled:cursor-wait disabled:opacity-50" disabled={switching} onClick={() => on_select(null)} type="button" whileHover={{ y: -1 }} whileTap={{ scale: 0.98 }}>Deactivate current profile</motion.button> : null}
      </motion.div>
    </div>

  );

}
