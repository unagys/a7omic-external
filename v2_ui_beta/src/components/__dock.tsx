import { invoke } from "@tauri-apps/api/core";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState } from "react";

import __logo from "../assets/__logo.svg";
import { __dock_items, type dock_item } from "../lib/__navigation";
import { __Icon } from "./__icon";

type dock_props = {

  active_id: dock_item["id"];
  on_navigate: (id: dock_item["id"]) => void;
  on_ready: () => void;

};

type dock_stage = "auth" | "dock" | "done" | "injecting" | "square";

type v2_window = Window & {

  __A7MC_V2_DOCKED__?: boolean;
  __A7MC_V2_SHOW__?: boolean;

};

const __spring = {

  bounce: 0.16,
  duration: 0.42,
  type: "spring",

} as const;

const __collapse = {

  duration: 0.18,
  ease: [0.4, 0, 0.2, 1],
  type: "tween",

} as const;

const __expand = {

  duration: 0.26,
  ease: [0.16, 1, 0.3, 1],
  type: "tween",

} as const;

const __text_motion = {

  duration: 0.15,
  ease: "easeInOut",

} as const;

const __selected = "bg-[radial-gradient(130%_165%_at_7%_-12%,rgba(184,255,237,0.18)_0%,rgba(184,255,237,0)_50%),linear-gradient(102deg_in_oklab,#3be0bc_0%,#4e8cff_100%)]";
const __glow     = "bg-[linear-gradient(102deg_in_oklab,rgba(59,224,188,0.72)_0%,rgba(78,140,255,0.72)_100%)]";

/**begin dock */
export function __Dock({ active_id, on_navigate, on_ready }: dock_props) {

  const [stage, set_stage]          = useState<dock_stage>("injecting");
  const __drop_started              = useRef(false);
  const __active_index              = Math.max(0, __dock_items.findIndex((item) => item.id === active_id));
  const __reduced_motion            = useReducedMotion();
  const __dock_ready                = stage === "dock";
  const __square                    = stage === "square";
  const __frame_size                = __dock_ready ? "h-14 w-[400px]" : __square ? "size-14" : "h-[92px] w-[306px]";
  const __layout_motion             = __dock_ready ? __expand : __collapse;
  const __status                    = stage === "injecting" ? "Injecting to Roblox..." : stage === "auth" ? "Check Auth..." : "Done";
  const __progress                  = stage === "injecting" ? 0.48 : stage === "auth" ? 0.82 : 1;

  useEffect(() => {

    const __host = window as v2_window;
    let __started = false;
    let __auth_timer: number | undefined;
    let __done_timer: number | undefined;
    let __square_timer: number | undefined;

    function show_dock() {

      __drop_started.current = true;
      set_stage("dock");
      on_ready();

    }

    function start_boot() {

      if (__started) return;
      __started = true;
      __auth_timer = window.setTimeout(() => set_stage("auth"), 650);
      __done_timer = window.setTimeout(() => set_stage("done"), 1250);
      __square_timer = window.setTimeout(() => set_stage("square"), 1550);

    }

    window.addEventListener("a7mc:v2-docked", show_dock);
    window.addEventListener("a7mc:v2-show", start_boot);
    if (__host.__A7MC_V2_DOCKED__) show_dock();
    else if (!("__TAURI_INTERNALS__" in window) || __host.__A7MC_V2_SHOW__) start_boot();

    return () => {

      window.removeEventListener("a7mc:v2-docked", show_dock);
      window.removeEventListener("a7mc:v2-show", start_boot);
      if (__auth_timer !== undefined) window.clearTimeout(__auth_timer);
      if (__done_timer !== undefined) window.clearTimeout(__done_timer);
      if (__square_timer !== undefined) window.clearTimeout(__square_timer);

    };

  }, [on_ready]);

  function start_drop() {

    if (stage !== "square" || __drop_started.current) return;
    __drop_started.current = true;

    if ("__TAURI_INTERNALS__" in window) {
      void invoke("finish_v2_loading").catch(() => {

        __drop_started.current = false;

      });
      return;
    }

    window.setTimeout(() => {

      set_stage("dock");
      on_ready();

    }, __reduced_motion ? 0 : 230);

  }

  return (

    <motion.div
      animate={{ opacity: 1, scale: 1 }}
      className={`relative isolate grid place-items-center ${__frame_size}`}
      initial={{ opacity: 0, scale: 0.96 }}
      layout
      layoutAnchor={{ x: 0.5, y: 0.5 }}
      layoutDependency={stage}
      onLayoutAnimationComplete={start_drop}
      transition={__reduced_motion ? { duration: 0 } : { layout: __layout_motion, opacity: { duration: 0.25 }, scale: { duration: 0.25 } }}
    >
      <AnimatePresence>
        {__dock_ready && (

          <motion.span
            animate={{ opacity: 0.68, x: __active_index * 100 }}
            aria-hidden="true"
            className={`pointer-events-none absolute top-[13px] left-0 z-0 h-[34px] w-[100px] rounded-[24px] blur-[21px] ${__glow}`}
            initial={{ opacity: 0, x: __active_index * 100 }}
            transition={__reduced_motion ? { duration: 0 } : { ...__spring, delay: 0.08 }}
          />

        )}
      </AnimatePresence>
      <motion.section
        animate={{ borderRadius: __dock_ready ? 8 : 14 }}
        className="relative z-10 size-full overflow-hidden border border-white/[0.035] bg-[#121315]/[0.98] shadow-[0_8px_26px_rgba(0,0,0,0.34),inset_0_1px_rgba(255,255,255,0.018)]"
        layout
        transition={__reduced_motion ? { duration: 0 } : { borderRadius: __layout_motion, layout: __layout_motion }}
      >
        <AnimatePresence>
          {!__dock_ready && (

            <motion.div
              animate={{ left: __square ? 12 : 20, opacity: 1, scale: 1 }}
              className="absolute inset-y-0 z-20 flex items-center"
              exit={{ opacity: 0, scale: 0.86 }}
              initial={{ left: 20, opacity: 0, scale: 0.86 }}
              transition={__reduced_motion ? { duration: 0 } : __square ? __collapse : { duration: 0.3, ease: [0.22, 1, 0.36, 1] }}
            >
              <img alt="" aria-hidden="true" className="h-[29px] w-[32px] object-contain" src={__logo} />
            </motion.div>

          )}
        </AnimatePresence>
        <AnimatePresence mode="wait">
          {!__square && !__dock_ready && (

            <motion.div
              animate={{ opacity: 1, y: 0 }}
              className="absolute inset-y-0 right-5 left-[66px] grid content-center gap-2.5"
              exit={{ opacity: 0, y: -4 }}
              initial={{ opacity: 0, y: 4 }}
              key="loading_content"
              transition={{ duration: __reduced_motion ? 0 : 0.11, ease: "easeIn" }}
            >
              <AnimatePresence initial={false} mode="wait">
                <motion.p
                  animate={{ filter: "blur(0px)", opacity: 1, y: 0 }}
                  aria-live="polite"
                  className="m-0 text-[12px] font-medium tracking-[-0.01em] text-white/82"
                  exit={{ filter: "blur(2px)", opacity: 0, y: -4 }}
                  initial={{ filter: "blur(2px)", opacity: 0, y: 4 }}
                  key={stage}
                  transition={__reduced_motion ? { duration: 0 } : __text_motion}
                >
                  {__status}
                </motion.p>
              </AnimatePresence>
              <span className="block h-px w-full overflow-hidden rounded-full bg-white/[0.07]">
                <motion.span
                  animate={{ scaleX: __progress }}
                  className={`block h-full w-full origin-left ${__glow}`}
                  initial={{ scaleX: 0.06 }}
                  transition={{ duration: __reduced_motion ? 0 : 0.52, ease: [0.16, 1, 0.3, 1] }}
                />
              </span>
            </motion.div>

          )}
        </AnimatePresence>
        <AnimatePresence>
          {__dock_ready && (

            <motion.nav
              animate={{ opacity: 1, scale: 1 }}
              aria-label="Primary navigation"
              className="absolute inset-0 grid grid-cols-4"
              initial={{ opacity: 0, scale: 0.985 }}
              transition={{ delay: __reduced_motion ? 0 : 0.1, duration: __reduced_motion ? 0 : 0.16, ease: "easeOut" }}
            >
              {__dock_items.map((item, index) => {

                const __active = active_id === item.id;

                return (

                  <motion.button
                    animate={{ opacity: 1, y: 0 }}
                    aria-current={__active ? "page" : undefined}
                    aria-label={item.label}
                    className="relative isolate grid h-14 w-[100px] cursor-pointer place-items-center border-0 bg-transparent p-0 text-[#5f6166] outline-0 focus-visible:outline-2 focus-visible:-outline-offset-4 focus-visible:outline-white/90"
                    initial={{ opacity: 0, y: 3 }}
                    key={item.id}
                    onClick={() => on_navigate(item.id)}
                    transition={{ delay: __reduced_motion ? 0 : 0.1 + index * 0.022, duration: __reduced_motion ? 0 : 0.16, ease: "easeOut" }}
                    type="button"
                    whileHover={{ scale: __reduced_motion ? 1 : 1.035 }}
                    whileTap={{ scale: __reduced_motion ? 1 : 0.965 }}
                  >
                    {__active && (

                      <motion.span
                        className={`absolute inset-0 z-0 shadow-[inset_0_1px_rgba(255,255,255,0.16),inset_0_0_0_1px_rgba(118,222,220,0.14)] ${__selected}`}
                        layoutId="dock_active"
                        transition={__reduced_motion ? { duration: 0 } : __spring}
                      />

                    )}
                    <motion.span animate={{ color: __active ? "#ffffff" : "currentColor", scale: __active ? 1 : 0.92 }} className="relative z-10">
                      <__Icon class_name="size-5" src={item.icon} />
                    </motion.span>
                  </motion.button>

                );

              })}
            </motion.nav>

          )}
        </AnimatePresence>
      </motion.section>
    </motion.div>

  );

}
