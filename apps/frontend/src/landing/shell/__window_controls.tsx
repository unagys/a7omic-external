import { invoke } from "@tauri-apps/api/core";
import { motion, useReducedMotion } from "motion/react";

import { __central_icon as __CentralIcon } from "../../components/icons/__central_icon";

const __native_host = "__TAURI_INTERNALS__" in window;

async function close_window() {

  if (!__native_host) return;
  await invoke("shutdown");

}

/**begin window controls */
export function __window_controls() {

  const __reduced_motion = useReducedMotion();

  return (

    <>
      <div
        aria-hidden = "true"
        className   = "absolute inset-x-0 top-0 z-[70] h-[104px] cursor-grab touch-none active:cursor-grabbing"
        data-tauri-drag-region
      />
      <div className="absolute top-3 right-3 z-[80]" data-window-controls>
        <motion.button
          aria-label = "Close window"
          className  = "grid size-8 cursor-pointer place-items-center rounded-full border-0 bg-transparent text-white/34 outline-none focus-visible:ring-2 focus-visible:ring-[#3be0bc]/75"
          onClick    = {() => void close_window()}
          transition = {{ duration: __reduced_motion ? 0 : 0.14, ease: "easeOut" }}
          type       = "button"
          whileHover = {{ backgroundColor: "rgba(238,96,105,0.14)", color: "rgba(255,176,181,0.94)" }}
          whileTap   = {{ scale: __reduced_motion ? 1 : 0.92 }}
        >
          <__CentralIcon class_name="size-[17px] opacity-55" icon_name="IconArrowBoxLeft" />
        </motion.button>
      </div>
    </>

  );

}
