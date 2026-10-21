import { AnimatePresence, motion, useReducedMotion } from "motion/react";

import { __icon as __Icon } from "../icons/__icon";

type loader_panel_props = {
  brand: string;
  discord_icon: string;
  embedded?: boolean;
  fit_scale?: number;
  logo: string;
  progress: number;
  status: string;
  version?: string | null;
};

const __ease          = [0.22, 1, 0.36, 1] as const;
const __loader_height = 320;
const __loader_width  = 600;

/**begin loader_panel */
export function __loader_panel({
  brand,
  discord_icon,
  embedded = false,
  fit_scale = 1,
  logo,
  progress,
  status,
  version = null
}: loader_panel_props) {

  const __reduced_motion = useReducedMotion();

  return (

    <motion.section
      animate    = {{ filter: "blur(0px)", opacity: 1, scale: 1, y: 0 }}
      aria-label = "A7OMIC bootstrap status"
      className  = {`flex size-full flex-col rounded-[36px] bg-v2-loader-shell p-3 text-settings-text-primary ring-1 ring-v2-loader-border ${embedded ? "shadow-[inset_0_1px_rgba(255,255,255,0.04)]" : "shadow-[0_18px_44px_rgba(0,0,0,0.42),inset_0_1px_rgba(255,255,255,0.04)]"}`}
      exit={{
        filter: __reduced_motion ? "blur(0px)" : "blur(3px)",
        opacity: 0,
        scale: __reduced_motion ? 1 : 0.98,
        y: __reduced_motion ? 0 : -8
      }}
      initial={{
        filter: __reduced_motion ? "blur(0px)" : "blur(3px)",
        opacity: 0,
        scale: __reduced_motion ? 1 : 0.975,
        y: __reduced_motion ? 0 : 8
      }}
      style      = {{ height: __loader_height, width: __loader_width, zoom: fit_scale }}
      transition = {{ duration: __reduced_motion ? 0 : 0.4, ease: __ease }}
    >
      <header
        className="flex h-16 shrink-0 cursor-grab touch-none items-center justify-between px-3 active:cursor-grabbing"
        data-tauri-drag-region
      >
        <div className="flex min-w-0 items-center gap-3.5">
          <img
            alt         = ""
            aria-hidden = "true"
            className   = "v2-themed-logo h-[28px] w-[31px] shrink-0 object-contain"
            draggable   = {false}
            src         = {logo}
          />
          <h1 className="m-0 truncate text-[23px] leading-none font-semibold tracking-[-0.035em] text-settings-text-primary">
            {brand}
          </h1>
        </div>
        <span aria-label="Discord" className="grid size-9 shrink-0 place-items-center text-settings-text-primary">
          <__Icon class_name="size-[22px]" src={discord_icon} />
        </span>
      </header>

      <div className="flex min-h-0 flex-1 flex-col rounded-[27px] bg-v2-loader-panel px-7 py-6 shadow-[inset_0_1px_rgba(255,255,255,0.035)] ring-1 ring-v2-loader-border">
        <div className="flex items-center justify-between text-[13px] leading-none font-medium tracking-[-0.01em] text-settings-text-tertiary">
          <span>{version ?? "version-pending"}</span>
          <span>ROBLOX</span>
        </div>

        <div className="mt-auto">
          <div className="relative min-h-[34px] overflow-hidden">
            <AnimatePresence initial={false} mode="wait">
              <motion.div
                animate   = {{ filter: "blur(0px)", opacity: 1, y: 0 }}
                aria-live = "polite"
                exit={{
                  filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
                  opacity: 0,
                  y: __reduced_motion ? 0 : -5
                }}
                initial={{
                  filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
                  opacity: 0,
                  y: __reduced_motion ? 0 : 5
                }}
                key        = {status}
                transition = {{ duration: __reduced_motion ? 0 : 0.15, ease: "easeInOut" }}
              >
                <p className="m-0 text-[30px] leading-none font-medium tracking-[-0.04em] text-settings-text-primary">
                  {status}
                </p>
              </motion.div>
            </AnimatePresence>
          </div>

          <div
            aria-label    = {`${Math.round(progress * 100)}% complete`}
            aria-valuemax = {100}
            aria-valuemin = {0}
            aria-valuenow = {Math.round(progress * 100)}
            className     = "mt-5 h-[7px] w-full overflow-hidden rounded-full bg-v2-loader-track"
            role          = "progressbar"
          >
            <motion.span
              animate    = {{ scaleX: progress }}
              className  = "block size-full origin-left rounded-full bg-[#4e8cff] shadow-[0_0_18px_rgba(78,140,255,0.2)]"
              initial    = {{ scaleX: 0.04 }}
              transition = {{ duration: __reduced_motion ? 0 : 0.52, ease: __ease }}
            />
          </div>
        </div>
      </div>
    </motion.section>

  );

}
