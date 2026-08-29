import { getCurrentWindow } from "@tauri-apps/api/window";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState } from "react";

import __logo from "../assets/__logo.svg";
import __discord from "../assets/icons/central-icons-fill/discord.svg";
import __hand_icon from "../assets/icons/central-icons-fill/hand-5-finger.svg";
import __loader_icon from "../assets/icons/central-icons-fill/loader.svg";
import { has_backend, invoke_backend } from "../lib/__bridge";
import { __dock_items, type dock_item } from "../lib/__navigation";
import { use_auto_size, use_frame_fit } from "../lib/__window";
import { __Icon } from "./__icon";
import { __LoaderPanel } from "./__loader_panel";
import { __NotificationBody } from "./__notifications";

type dock_props = {

  active_id: dock_item["id"];
  loading_only?: boolean;
  on_navigate: (id: dock_item["id"]) => void;
  on_ready: () => void;
  on_waiting_change: (waiting: boolean) => void;

};

type boot_stage = "done" | "injecting" | "starting";
type dock_stage = "dock" | "square" | "waiting" | boot_stage;

type roblox_state = {

  roblox_running: boolean;
  roblox_version: string;

};

type v2_window = Window & {

  __A7MC_V2_DOCKED__?: boolean;
  __A7MC_V2_SHOW__?: boolean;

};

const __tabs_motion = {

  damping: 21,
  mass: 0.68,
  stiffness: 310,
  type: "spring",

} as const;

const __tab_icon_motion = {

  damping: 14,
  mass: 0.52,
  stiffness: 430,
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

const __wait_layout = {

  damping: 24,
  mass: 0.82,
  stiffness: 210,
  type: "spring",

} as const;

const __wait_hover_motion = {

  duration: 0.34,
  ease: [0.22, 1, 0.36, 1],
  type: "tween",

} as const;

const __dock_frame = "bg-[linear-gradient(102deg_in_oklab,#3be0bc_0%,#4e8cff_100%)]";
const __loader_height = 320;
const __loader_width  = 600;
const __native_recovery_delay = 250;

const __boot_steps = [

  { id: "starting", progress: 0.18, status: "Starting A7OMIC..." },
  { id: "injecting", progress: 0.76, status: "Injecting to Roblox..." },
  { id: "done", progress: 1, status: "Ready" },

] as const satisfies readonly { id: boot_stage; progress: number; status: string }[];

/**begin dock */
export function __Dock({ active_id, loading_only = false, on_navigate, on_ready, on_waiting_change }: dock_props) {

  const [stage, set_stage]                      = useState<dock_stage>("starting");
  const [roblox_version, set_roblox_version]    = useState<string | null>(null);
  const [hovered_id, set_hovered_id]            = useState<dock_item["id"] | null>(null);
  const [waiting_hovered, set_waiting_hovered]  = useState(false);
  const __frame_ref                             = useRef<HTMLDivElement>(null);
  const __drop_started                          = useRef(false);
  const __dock_after_inject                     = useRef(false);
  const __active_index                          = Math.max(0, __dock_items.findIndex((item) => item.id === active_id));
  const __hovered_index                         = __dock_items.findIndex((item) => item.id === hovered_id);
  const __hovered_item                          = __hovered_index >= 0 ? __dock_items[__hovered_index] : null;
  const __reduced_motion                        = useReducedMotion();
  const __dock_ready                            = stage === "dock";
  const __square                                = stage === "square";
  const __waiting                               = stage === "waiting";
  const __waiting_expanded                      = __waiting && waiting_hovered;
  const __loader_fit                            = use_frame_fit(__loader_width, __loader_height);
  const __frame_height                          = __dock_ready || __square ? 56 : __waiting_expanded ? 80 : __waiting ? 62 : __loader_fit.height;
  const __frame_width                           = __dock_ready ? 500 : __square ? 56 : __waiting ? 275 : __loader_fit.width;
  const __layout_motion                         = __dock_ready ? __expand : __square ? __collapse : __wait_layout;
  const __step_index                            = __boot_steps.findIndex((step) => step.id === stage);
  const __step                                  = __boot_steps[Math.max(0, __step_index)] ?? __boot_steps[0];

  use_auto_size(__frame_ref, __waiting ? "waiting" : "bootstrap", !__dock_ready, __waiting ? 24 : 88);

  useEffect(() => {

    const __host                            = window as v2_window;
    const __params                          = new URLSearchParams(window.location.search);
    const __waiting_preview                 = __params.get("onloadingbutrobloxnotopenned") === "true";
    const __forced_roblox                   = __waiting_preview ? "false" : __params.get("roblox");
    let __active                            = true;
    let __started                           = false;
    let __inject_timer: number | undefined;
    let __done_timer: number | undefined;
    let __recovery_timer: number | undefined;

    function show_dock() {

      if (loading_only) return;

      __drop_started.current = true;
      __dock_after_inject.current = false;
      on_waiting_change(false);
      set_stage("dock");
      on_ready();

    }

    async function read_roblox() {

      if (!has_backend()) return __forced_roblox !== "false";

      try {

        const __state = await invoke_backend<roblox_state>("get_v2_boot_state");

        if (!__active) return false;
        set_roblox_version(__state.roblox_version);

        return __state.roblox_running;

      } catch {

        return false;

      }

    }

    function queue_dock() {

      __dock_after_inject.current = true;
      set_stage("injecting");

    }

    async function finish_boot() {

      const __roblox_running = await read_roblox();

      if (!__active) return;
      if (__roblox_running) {

        queue_dock();
        return;

      }

      on_waiting_change(true);
      set_stage("waiting");

    }

    function start_boot() {

      if (__started) return;
      __started = true;
      if (loading_only && __forced_roblox !== "false") {

        __dock_after_inject.current = false;
        __inject_timer = window.setTimeout(() => set_stage("injecting"), 0);
        __done_timer = window.setTimeout(() => set_stage("done"), 750);

      } else {

        void finish_boot();

      }

    }

    async function recover_boot() {

      try {

        const __visible = await getCurrentWindow().isVisible();

        if (__active && __visible) start_boot();

      } catch {

        // native event still owns the normal path

      }

    }

    window.addEventListener("a7mc:v2-docked", show_dock);
    window.addEventListener("a7mc:v2-show", start_boot);
    if (__host.__A7MC_V2_DOCKED__) show_dock();
    else if (!("__TAURI_INTERNALS__" in window) || __host.__A7MC_V2_SHOW__) start_boot();
    else __recovery_timer = window.setTimeout(() => void recover_boot(), __native_recovery_delay);

    return () => {

      __active = false;
      window.removeEventListener("a7mc:v2-docked", show_dock);
      window.removeEventListener("a7mc:v2-show", start_boot);
      if (__inject_timer !== undefined) window.clearTimeout(__inject_timer);
      if (__done_timer !== undefined) window.clearTimeout(__done_timer);
      if (__recovery_timer !== undefined) window.clearTimeout(__recovery_timer);

    };

  }, [loading_only, on_ready, on_waiting_change]);

  useEffect(() => {

    if (!__dock_after_inject.current) return;
    if (stage !== "injecting" && stage !== "done") return;

    const __timer = stage === "injecting"
      ? window.setTimeout(() => set_stage("done"), 700)
      : window.setTimeout(() => set_stage("square"), 450);

    return () => window.clearTimeout(__timer);

  }, [stage]);

  useEffect(() => {

    if (stage !== "waiting") return;
    let __active = true;
    let __checking = false;

    function show_injecting() {

      if (!__active) return;
      __active = false;
      __dock_after_inject.current = true;
      on_waiting_change(false);
      set_stage("injecting");

    }

    async function watch_roblox() {

      if (__checking || !has_backend()) return;
      __checking = true;

      try {

        const __state = await invoke_backend<roblox_state>("get_v2_boot_state");
        if (__active && __state.roblox_running) {

          set_roblox_version(__state.roblox_version);
          await invoke_backend("rescan_game").catch(() => undefined);
          show_injecting();

        }

      } catch {

        // still waiting

      } finally {

        __checking = false;

      }

    }

    window.addEventListener("a7mc:v2-roblox-ready", show_injecting);
    const __timer = window.setInterval(() => void watch_roblox(), 1200);

    return () => {

      __active = false;
      window.removeEventListener("a7mc:v2-roblox-ready", show_injecting);
      window.clearInterval(__timer);

    };

  }, [on_waiting_change, stage]);

  function start_drop() {

    if (loading_only || stage !== "square" || __drop_started.current) return;
    __drop_started.current = true;

    if ("__TAURI_INTERNALS__" in window) {
      void invoke_backend("finish_v2_loading").catch(() => {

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
      animate={{ height: __frame_height, opacity: 1, scale: 1, width: __frame_width }}
      className="relative isolate grid place-items-center"
      data-v2-frame={__waiting ? "waiting" : __dock_ready ? "dock" : "loader"}
      initial={{ height: __frame_height, opacity: 0, scale: 0.96, width: __frame_width }}
      onAnimationComplete={start_drop}
      ref={__frame_ref}
      transition={__reduced_motion
        ? { duration: 0 }
        : {
          height: __waiting ? __wait_hover_motion : __layout_motion,
          opacity: { duration: 0.25 },
          scale: { duration: 0.25 },
          width: { ...__layout_motion, delay: __waiting ? 0.1 : 0 },
        }}
    >
      <AnimatePresence>
        {__dock_ready && __hovered_item && (

          <motion.div
            animate={{

              opacity: 1,
              scale: 1,
              x: __hovered_index * 100,
              y: 0,
              transition: { delay: 2, duration: __reduced_motion ? 0 : 0.16, ease: [0.22, 1, 0.36, 1] },

            }}
            aria-hidden="true"
            className="pointer-events-none absolute bottom-[70px] left-0 z-30 flex w-[100px] justify-center"
            exit={{

              opacity: 0,
              scale: __reduced_motion ? 1 : 0.98,
              y: __reduced_motion ? 0 : 2,
              transition: { duration: __reduced_motion ? 0 : 0.1, ease: "easeOut" },

            }}
            initial={{ opacity: 0, scale: __reduced_motion ? 1 : 0.96, x: __hovered_index * 100, y: __reduced_motion ? 0 : 4 }}
            key={__hovered_item.id}
          >
            <span className="relative whitespace-nowrap rounded-[11px] bg-[#191b1f]/96 px-3 py-2 text-[12px] leading-none font-medium tracking-[-0.01em] text-white/92 shadow-[0_12px_32px_rgba(0,0,0,0.52),inset_0_1px_rgba(255,255,255,0.07)] ring-1 ring-white/[0.07] backdrop-blur-xl">
              {__hovered_item.label}
              <span aria-hidden="true" className="absolute -bottom-[6px] left-1/2 h-[7px] w-[12px] -translate-x-1/2 bg-[#191b1f] [clip-path:polygon(0_0,100%_0,50%_100%)]" />
            </span>
          </motion.div>

        )}
      </AnimatePresence>
      <motion.section
        animate={{

          backgroundColor: __waiting ? "#292929" : "#121315",
          borderRadius: __dock_ready ? 8 : __square ? 14 : __waiting_expanded ? 24 : __waiting ? 31 : 36,
          boxShadow: __waiting
            ? "0 0 1px rgba(0,0,0,0.05)"
            : "0 18px 44px rgba(0,0,0,0.42), inset 0 1px rgba(255,255,255,0.018)",

        }}
        aria-label={__waiting ? "Waiting for Roblox" : undefined}
        className="relative z-10 size-full overflow-hidden bg-[#121315] shadow-[0_18px_44px_rgba(0,0,0,0.42),inset_0_1px_rgba(255,255,255,0.018)]"
        initial={{ borderRadius: 36 }}
        onPointerEnter={() => {

          if (__waiting) set_waiting_hovered(true);

        }}
        onPointerLeave={() => set_waiting_hovered(false)}
        transition={__reduced_motion
          ? { duration: 0 }
          : {
            backgroundColor: { duration: 0.22, ease: [0.22, 1, 0.36, 1] },
            borderRadius: __waiting ? __wait_hover_motion : __layout_motion,
            boxShadow: { duration: 0.22, ease: [0.22, 1, 0.36, 1] },
          }}
      >
        {__dock_ready && (

          <motion.span
            animate={{ x: __active_index * 100 }}
            aria-hidden="true"
            className="pointer-events-none absolute inset-y-0 left-0 z-0 w-[100px] overflow-hidden"
            initial={{ x: __active_index * 100 }}
            transition={__reduced_motion ? { duration: 0 } : __tabs_motion}
          >
            <motion.span
              animate={{ x: __active_index * -100 }}
              className={`absolute inset-y-0 left-0 w-[500px] ${__dock_frame}`}
              initial={{ x: __active_index * -100 }}
              transition={__reduced_motion ? { duration: 0 } : __tabs_motion}
            />
          </motion.span>

        )}
        <AnimatePresence>
          {__square && (

            <motion.div
              animate={{ opacity: 1, scale: 1 }}
              className="absolute inset-0 z-20 grid place-items-center"
              exit={{ opacity: 0, scale: 0.86 }}
              initial={{ opacity: 0, scale: 0.86 }}
              transition={__reduced_motion ? { duration: 0 } : __collapse}
            >
              <img alt="" aria-hidden="true" className="h-[29px] w-[32px] object-contain" src={__logo} />
            </motion.div>

          )}
        </AnimatePresence>
        <AnimatePresence mode="wait">
          {!__square && !__dock_ready && !__waiting && (

            <__LoaderPanel
              brand="A7OMIC Bootstrapper"
              discord_icon={__discord}
              embedded
              fit_scale={__loader_fit.scale}
              key="loading_content"
              logo={__logo}
              progress={__step.progress}
              status={__step.status}
              version={roblox_version}
            />

          )}
          {__waiting && (

            <motion.div
              animate={{ filter: "blur(0px)", opacity: 1, scale: 1, x: 0 }}
              aria-live="polite"
              className="absolute inset-0"
              exit={{ filter: __reduced_motion ? "blur(0px)" : "blur(3px)", opacity: 0, scale: __reduced_motion ? 1 : 0.97, x: __reduced_motion ? 0 : 8 }}
              initial={{ filter: __reduced_motion ? "blur(0px)" : "blur(3px)", opacity: 0, scale: __reduced_motion ? 1 : 0.97, x: __reduced_motion ? 0 : 8 }}
              key="waiting_for_roblox"
              transition={__reduced_motion ? { duration: 0 } : { delay: 0.28, duration: 0.32, ease: [0.22, 1, 0.36, 1] }}
            >
              <__NotificationBody
                description="A7OMIC will attach once Roblox is open."
                expanded={__waiting_expanded}
                icon={<__Icon class_name="size-[18px]" src={__hand_icon} />}
                title="Waiting for Roblox"
                trailing={(

                  <motion.span
                    animate={{ rotate: __reduced_motion ? 0 : [0, 360] }}
                    aria-hidden="true"
                    className="grid size-5 place-items-center"
                    initial={{ rotate: 0 }}
                    transition={__reduced_motion
                      ? { duration: 0 }
                      : { duration: 0.9, ease: "linear", repeat: Number.POSITIVE_INFINITY, repeatType: "loop" }}
                  >
                    <__Icon class_name="size-[18px]" src={__loader_icon} />
                  </motion.span>

                )}
              />
            </motion.div>

          )}
        </AnimatePresence>
        <AnimatePresence>
          {__dock_ready && (

            <motion.nav
              animate={{ opacity: 1, scale: 1 }}
              aria-label="Primary navigation"
              className="absolute inset-0 z-10 grid grid-cols-5"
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
                    className="relative isolate grid size-full cursor-pointer place-items-center border-0 bg-transparent p-0 text-[#5f6166] outline-0 focus-visible:text-white"
                    initial={{ opacity: 0, y: 3 }}
                    key={item.id}
                    onBlur={() => set_hovered_id((current) => current === item.id ? null : current)}
                    onClick={() => on_navigate(item.id)}
                    onFocus={() => set_hovered_id(item.id)}
                    onPointerCancel={() => set_hovered_id((current) => current === item.id ? null : current)}
                    onPointerEnter={() => set_hovered_id(item.id)}
                    onPointerLeave={() => set_hovered_id((current) => current === item.id ? null : current)}
                    transition={{ delay: __reduced_motion ? 0 : 0.1 + index * 0.022, duration: __reduced_motion ? 0 : 0.16, ease: "easeOut" }}
                    type="button"
                    whileHover={{ scale: __reduced_motion ? 1 : 1.035 }}
                    whileTap={{ scale: __reduced_motion ? 1 : 0.965 }}
                  >
                    <AnimatePresence>
                      {__active && !__reduced_motion && (

                        <motion.span
                          animate={{ opacity: [0, 0.42, 0], scale: [0.4, 1.65, 1.9] }}
                          aria-hidden="true"
                          className="pointer-events-none absolute z-0 size-7 rounded-full bg-white/30 blur-[8px]"
                          exit={{ opacity: 0 }}
                          initial={{ opacity: 0, scale: 0.4 }}
                          transition={{ duration: 0.48, ease: [0.22, 1, 0.36, 1], times: [0, 0.36, 1] }}
                        />

                      )}
                    </AnimatePresence>
                    <motion.span
                      animate={{ color: __active ? "#ffffff" : "currentColor", scale: __active ? 1 : 0.9, y: __active ? -1 : 0 }}
                      className="relative z-10"
                      transition={__reduced_motion ? { duration: 0 } : __tab_icon_motion}
                    >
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
