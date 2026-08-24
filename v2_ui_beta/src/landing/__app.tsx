import { invoke } from "@tauri-apps/api/core";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useCallback, useEffect, useRef, useState } from "react";

import { __Dock } from "../components/__dock";
import { __Home } from "../components/__home";
import { __HotkeyList, type hotkey_item } from "../components/__hotkey_list";
import { __LiveMetrics } from "../components/__live_metrics";
import { __NotificationStack } from "../components/__notifications";
import { __RequestModal } from "../components/__request_modal";
import type { dock_item } from "../lib/__navigation";
import { __Explorer } from "./__explorer";
import { __Features } from "./__features";
import { __Settings } from "./__settings";

type shell_stage = "hidden" | "visible";

type v2_window = Window & {

  __A7MC_V2_SHELL_OPEN__?: boolean;

};

const __shell_ease = [0.22, 1, 0.36, 1] as const;

const __shell_motion = {

  hidden: (reduced: boolean) => ({

    transition: reduced
      ? { duration: 0 }
      : { staggerChildren: 0.045, staggerDirection: -1, when: "afterChildren" },

  }),
  visible: (reduced: boolean) => ({

    transition: reduced
      ? { duration: 0 }
      : { delayChildren: 0.03, staggerChildren: 0.055, when: "beforeChildren" },

  }),

} as const;

const __backdrop_motion = {

  hidden: (reduced: boolean) => ({ opacity: 0, transition: { duration: reduced ? 0 : 0.26, ease: __shell_ease } }),
  visible: (reduced: boolean) => ({ opacity: 1, transition: { duration: reduced ? 0 : 0.42, ease: __shell_ease } }),
  waiting: (reduced: boolean) => ({ opacity: 0, transition: { duration: reduced ? 0 : 0.5, ease: __shell_ease } }),

} as const;

const __content_motion = {

  hidden: (reduced: boolean) => ({

    filter: reduced ? "blur(0px)" : "blur(3px)",
    opacity: 0,
    transition: reduced
      ? { duration: 0 }
      : { duration: 0.3, ease: __shell_ease, when: "afterChildren" },
    x: reduced ? 0 : -18,

  }),
  visible: (reduced: boolean) => ({

    filter: "blur(0px)",
    opacity: 1,
    transition: reduced
      ? { duration: 0 }
      : { duration: 0.4, ease: __shell_ease, when: "beforeChildren" },
    x: 0,

  }),

} as const;

const __metrics_motion = {

  hidden: (reduced: boolean) => ({ filter: reduced ? "blur(0px)" : "blur(2px)", opacity: 0, x: reduced ? 0 : -14, y: reduced ? 0 : 4, transition: { duration: reduced ? 0 : 0.32, ease: __shell_ease } }),
  visible: (reduced: boolean) => ({ filter: "blur(0px)", opacity: 1, x: 0, y: 0, transition: { duration: reduced ? 0 : 0.4, ease: __shell_ease } }),

} as const;

const __dock_motion = {

  hidden: (reduced: boolean) => ({ filter: reduced ? "blur(0px)" : "blur(3px)", opacity: 0, y: reduced ? 0 : 18, transition: { duration: reduced ? 0 : 0.34, ease: __shell_ease } }),
  visible: (reduced: boolean) => ({ filter: "blur(0px)", opacity: 1, y: 0, transition: { duration: reduced ? 0 : 0.42, ease: __shell_ease } }),

} as const;

const __notification_motion = {

  hidden: (reduced: boolean) => ({ filter: reduced ? "blur(0px)" : "blur(2px)", opacity: 0, x: reduced ? 0 : 14, transition: { duration: reduced ? 0 : 0.28, ease: __shell_ease } }),
  visible: (reduced: boolean) => ({ filter: "blur(0px)", opacity: 1, x: 0, transition: { duration: reduced ? 0 : 0.36, ease: __shell_ease } }),

} as const;

const __hotkey_motion = {

  hidden: (reduced: boolean) => ({ filter: reduced ? "blur(0px)" : "blur(3px)", opacity: 0, scale: reduced ? 1 : 0.98, transition: { duration: reduced ? 0 : 0.2, ease: __shell_ease }, x: reduced ? 0 : 12 }),
  visible: (reduced: boolean) => ({ filter: "blur(0px)", opacity: 1, scale: 1, transition: { duration: reduced ? 0 : 0.32, ease: __shell_ease }, x: 0 }),

} as const;

const __slot_motion = {

  hidden: { transition: { when: "afterChildren" } },
  visible: { transition: { when: "beforeChildren" } },

} as const;

const __waiting_slot_motion = {

  damping: 24,
  mass: 0.82,
  stiffness: 210,
  type: "spring",

} as const;

const __native_host = "__TAURI_INTERNALS__" in window;

const __default_hotkey_items: readonly hotkey_item[] = [

  { id: "freecam", label: "Freecam", shortcut: "K" },
  { id: "teleport_freecam", label: "Teleport to freecam", shortcut: "N" },

];

function is_toggle_blocked() {

  const __active = document.activeElement;

  if (!(__active instanceof HTMLElement)) return false;

  return __active.matches("input, textarea, select, [contenteditable='true']")
    || __active.getAttribute("aria-label")?.includes("press a shortcut") === true;

}

/**begin app */
export function __App() {

  const __params                                           = new URLSearchParams(window.location.search);
  const __view                                             = __params.get("view");
  const __loading_only                                     = __params.get("onloading") === "true"
    || __params.get("onloadingbutrobloxnotopenned") === "true";
  const [active_id, set_active_id]                         = useState<dock_item["id"]>("home");
  const [dock_ready, set_dock_ready]                       = useState(false);
  const [waiting_for_roblox, set_waiting_for_roblox]       = useState(false);
  const [notification_batch, set_notification_batch]       = useState(0);
  const [request_modal_open, set_request_modal_open]       = useState(() => __view === "request-modal");
  const [hotkey_items, set_hotkey_items]                   = useState<readonly hotkey_item[]>(__default_hotkey_items);
  const [hotkey_list_collapsed, set_hotkey_list_collapsed] = useState(false);
  const [hotkey_list_visible, set_hotkey_list_visible]     = useState(true);
  const [shell_open, set_shell_open]                       = useState(() => __native_host
    ? (window as v2_window).__A7MC_V2_SHELL_OPEN__ === true
    : (window as v2_window).__A7MC_V2_SHELL_OPEN__ !== false);
  const __close_pending                                    = useRef(false);
  const __shell_ref                                        = useRef<HTMLElement>(null);
  const __reduced_motion                                   = useReducedMotion();
  const __stage: shell_stage                               = shell_open ? "visible" : "hidden";

  function update_hotkey(id: string, shortcut: string) {

    set_hotkey_items((current) => current.map((item) => item.id === id ? { ...item, shortcut } : item));

  }

  const show_dock = useCallback(() => {

    set_waiting_for_roblox(false);
    set_dock_ready(true);

  }, []);

  const show_notification_preview = useCallback(() => {

    set_notification_batch((current) => current + 1);

  }, []);

  useEffect(() => {

    function open_shell() {

      __close_pending.current = false;
      set_shell_open(true);

    }

    function close_shell() {

      __close_pending.current = true;
      set_shell_open(false);

    }

    function toggle_shell(event: KeyboardEvent) {

      if (__native_host || event.code !== "KeyK" || event.repeat || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey || is_toggle_blocked()) return;

      event.preventDefault();
      set_shell_open((current) => {

        const __next = !current;

        __close_pending.current = !__next;
        return __next;

      });

    }

    window.addEventListener("a7mc:v2-shell-open", open_shell);
    window.addEventListener("a7mc:v2-shell-close", close_shell);
    window.addEventListener("keydown", toggle_shell);

    return () => {

      window.removeEventListener("a7mc:v2-shell-open", open_shell);
      window.removeEventListener("a7mc:v2-shell-close", close_shell);
      window.removeEventListener("keydown", toggle_shell);

    };

  }, []);

  function finish_shell_close() {

    if (shell_open || !__close_pending.current) return;

    __close_pending.current = false;
    if (!__native_host) return;

    void invoke("finish_v2_close").catch(() => {

      set_shell_open(true);

    });

  }

  if (__view === "notifications") return null;

  return (

    <motion.main
      animate={__stage}
      aria-hidden={!shell_open}
      className={`relative isolate size-full min-w-0 overflow-hidden bg-transparent font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] text-[#f5f7fb] ${shell_open ? "pointer-events-auto" : "pointer-events-none"}`}
      custom={__reduced_motion}
      initial={__reduced_motion ? false : "hidden"}
      onAnimationComplete={(definition) => {

        if (definition === "hidden") finish_shell_close();

      }}
      ref={__shell_ref}
      variants={__shell_motion}
    >
      <motion.div
        animate={waiting_for_roblox ? "waiting" : __stage}
        aria-hidden="true"
        className="pointer-events-none absolute inset-0 z-0 bg-[radial-gradient(82%_92%_at_0%_100%,rgba(2,4,9,0.48)_0%,rgba(2,4,9,0.18)_44%,transparent_72%),linear-gradient(90deg,rgba(2,4,9,0.3)_0%,rgba(2,4,9,0.12)_17%,transparent_36%),linear-gradient(0deg,rgba(2,4,9,0.52)_0%,rgba(2,4,9,0.2)_22%,transparent_48%)]"
        custom={__reduced_motion}
        variants={__backdrop_motion}
      />
      {!__loading_only && !waiting_for_roblox && <motion.div className="absolute inset-0 z-10" custom={__reduced_motion} variants={__content_motion}>
        <AnimatePresence mode="wait">
          {dock_ready && active_id === "home" && (

            <motion.div
              animate={__stage}
              className="absolute inset-0 origin-left"
              exit="hidden"
              initial="hidden"
              key="home"
            >
              <__Home />
            </motion.div>

          )}
          {dock_ready && active_id === "settings" && (

            <motion.div
              animate={{ opacity: 1 }}
              className="absolute inset-0 z-30"
              exit={{ opacity: 0 }}
              initial={{ opacity: 0 }}
              key="settings"
            >
              <__Settings
                hotkey_list_visible={hotkey_list_visible}
                on_close={() => set_active_id("home")}
                on_hotkey_list_change={set_hotkey_list_visible}
                on_notify={show_notification_preview}
              />
            </motion.div>

          )}
          {dock_ready && active_id === "features" && (

            <motion.div
              animate={{ opacity: 1 }}
              className="absolute inset-0 z-30"
              exit={{ opacity: 0 }}
              initial={{ opacity: 0 }}
              key="features"
            >
              <__Features on_close={() => set_active_id("home")} />
            </motion.div>

          )}
          {dock_ready && active_id === "explorer" && (

            <motion.div
              animate={{ opacity: 1 }}
              className="absolute inset-0 z-30"
              exit={{ opacity: 0 }}
              initial={{ opacity: 0 }}
              key="explorer"
            >
              <__Explorer on_close={() => set_active_id("home")} />
            </motion.div>

          )}
        </AnimatePresence>
      </motion.div>}
      {!__loading_only && !waiting_for_roblox && <motion.div className="pointer-events-none absolute inset-0 z-40" custom={__reduced_motion} variants={__metrics_motion}>
        <__LiveMetrics />
      </motion.div>}
      <AnimatePresence initial={false}>
        {!__loading_only && !waiting_for_roblox && dock_ready && active_id !== "settings" && hotkey_list_visible && (

          <motion.aside
            animate="visible"
            aria-label="Hotkey list overlay"
            className="pointer-events-auto absolute top-6 right-6 z-50 cursor-grab touch-none active:cursor-grabbing"
            custom={__reduced_motion}
            drag
            dragConstraints={__shell_ref}
            dragElastic={0.04}
            dragMomentum={false}
            exit="hidden"
            initial="hidden"
            variants={__hotkey_motion}
            whileDrag={{ scale: __reduced_motion ? 1 : 1.01 }}
          >
            <__HotkeyList
              collapsed={hotkey_list_collapsed}
              items={hotkey_items}
              on_change={update_hotkey}
              on_collapsed_change={set_hotkey_list_collapsed}
            />
          </motion.aside>

        )}
      </AnimatePresence>
      <motion.div
        className={`v2-dock-shell absolute z-20 ${waiting_for_roblox ? "top-5 right-5" : dock_ready ? "bottom-5 left-1/2 -translate-x-1/2" : "top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2"}`}
        layout="position"
        layoutDependency={`${dock_ready}-${waiting_for_roblox}`}
        transition={__reduced_motion ? { duration: 0 } : __waiting_slot_motion}
        variants={__slot_motion}
      >
        <motion.div custom={__reduced_motion} variants={__dock_motion}>
          <__Dock
            active_id={active_id}
            loading_only={__loading_only}
            on_navigate={set_active_id}
            on_ready={show_dock}
            on_waiting_change={set_waiting_for_roblox}
          />
        </motion.div>
      </motion.div>
      {!__loading_only && !waiting_for_roblox && <motion.div className="pointer-events-none absolute inset-0 z-[100]" custom={__reduced_motion} variants={__notification_motion}>
        <__NotificationStack key={notification_batch} visible={notification_batch > 0} />
      </motion.div>}
      {!__loading_only && !waiting_for_roblox && <motion.div
        className={`absolute inset-0 z-[200] ${request_modal_open ? "pointer-events-auto" : "pointer-events-none"}`}
        custom={__reduced_motion}
        variants={__notification_motion}
      >
        <AnimatePresence>
          {request_modal_open && <__RequestModal on_close={() => set_request_modal_open(false)} />}
        </AnimatePresence>
      </motion.div>}
    </motion.main>

  );

}
