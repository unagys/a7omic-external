import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useCallback, useState } from "react";

import { __Dock } from "../components/__dock";
import { __Home } from "../components/__home";
import type { dock_item } from "../lib/__navigation";

/**begin app */
export function __App() {

  const __view = new URLSearchParams(window.location.search).get("view");
  const [active_id, set_active_id] = useState<dock_item["id"]>("home");
  const [dock_ready, set_dock_ready] = useState(false);
  const __reduced_motion = useReducedMotion();

  const show_dock = useCallback(() => {

    set_dock_ready(true);

  }, []);

  if (__view === "notifications") return null;

  return (

    <main className="relative size-full min-w-0 overflow-hidden bg-transparent font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] text-[#f5f7fb]">
      <AnimatePresence>
        {dock_ready && active_id === "home" && (

          <motion.div
            animate={{ opacity: 1 }}
            className="absolute inset-0"
            exit={{ opacity: 0 }}
            initial={{ opacity: 0 }}
            transition={{ duration: __reduced_motion ? 0 : 0.22, ease: "easeOut" }}
          >
            <__Home />
          </motion.div>

        )}
      </AnimatePresence>
      <div className={`absolute left-1/2 z-20 -translate-x-1/2 ${dock_ready ? "bottom-5" : "top-1/2 -translate-y-1/2"}`}>
        <__Dock active_id={active_id} on_navigate={set_active_id} on_ready={show_dock} />
      </div>
    </main>

  );

}
