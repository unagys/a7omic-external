import { RiCloseLine } from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion, type Variants } from "motion/react";

import { __game_labels, __game_meta, type game_id } from "./__feature_catalog";

type game_notice_props = {
  detected: { game: game_id; thumbnail_url: string };
  error: string | null;
  on_close: () => void;
  on_run: () => void;
  running: boolean;
};

type game_notice_motion = {
  index: number;
  last: number;
  reduced: boolean;
};

type game_notice_frame_motion = {
  item_count: number;
  reduced: boolean;
};

const __game_notice_frame: Variants = {

  exit: ({ item_count, reduced }: game_notice_frame_motion) => ({
    opacity: 0,
    scale: reduced ? 1 : 0.975,
    transition: reduced
      ? { duration: 0.1, ease: [0.22, 1, 0.36, 1] }
      : { delay: Math.max(0, item_count - 1) * 0.04 + 0.08, duration: 0.17, ease: [0.22, 1, 0.36, 1] },
    y: reduced ? 0 : -18
  }),
  hidden: ({ reduced }: game_notice_frame_motion) => ({
    opacity: 0,
    scale: reduced ? 1 : 0.985,
    y: reduced ? 0 : -22
  }),
  visible: ({ reduced }: game_notice_frame_motion) => ({
    opacity: 1,
    scale: 1,
    transition: reduced ? { duration: 0.12, ease: [0.22, 1, 0.36, 1] } : { duration: 0.2, ease: [0.22, 1, 0.36, 1] },
    y: 0
  })

};

const __game_notice_item: Variants = {

  exit: ({ index, last, reduced }: game_notice_motion) => ({
    opacity: 0,
    transition: reduced
      ? { duration: 0.08, ease: [0.22, 1, 0.36, 1] }
      : { delay: Math.max(0, last - index) * 0.04, duration: 0.13, ease: [0.22, 1, 0.36, 1] },
    y: reduced ? 0 : -6
  }),
  hidden: ({ reduced }: game_notice_motion) => ({
    opacity: 0,
    scale: reduced ? 1 : 0.98,
    y: reduced ? 0 : -8
  }),
  visible: ({ index, reduced }: game_notice_motion) => ({
    opacity: 1,
    scale: 1,
    transition: reduced
      ? { duration: 0.08, ease: [0.22, 1, 0.36, 1] }
      : { delay: 0.12 + index * 0.075, duration: 0.18, ease: [0.22, 1, 0.36, 1] },
    y: 0
  })

};

/**begin game notice */
export function __game_notice({ detected, error, on_close, on_run, running }: game_notice_props) {

  const __reduced_motion = Boolean(useReducedMotion());
  const __meta           = __game_meta[detected.game];
  const __label          = __game_labels[detected.game];
  const __error_offset   = error ? 1 : 0;
  const __close_index    = 2 + __error_offset;
  const __run_index      = __close_index + 1;
  const __item_motion    = (index: number): game_notice_motion => ({
    index,
    last: __run_index,
    reduced: __reduced_motion
  });

  return (

    <motion.aside
      animate           = "visible"
      aria-label        = {`${__label} supported game`}
      className         = "absolute top-4 left-1/2 z-40 h-[150px] w-[480px] max-w-[calc(100vw-36px)] origin-top -translate-x-1/2 rounded-[26px] shadow-[0_18px_48px_rgba(0,0,0,0.48)]"
      custom            = {{ item_count: __run_index + 1, reduced: __reduced_motion } satisfies game_notice_frame_motion}
      data-motion-count = {__run_index + 1}
      data-motion-stage = "staggered-enter-reverse-exit"
      data-v2-frame     = "game-notice"
      exit              = "exit"
      initial           = "hidden"
      variants          = {__game_notice_frame}
    >
      <div className="absolute inset-0 overflow-hidden rounded-[26px] bg-[#090a0c]">
        {detected.thumbnail_url ? (
          <>
            <img
              alt         = ""
              aria-hidden = "true"
              className   = "absolute inset-0 size-full object-cover brightness-[0.54]"
              src         = {detected.thumbnail_url}
            />
            <img
              alt         = ""
              aria-hidden = "true"
              className   = "v2-game-notice-edge-blur absolute inset-0 size-full object-cover brightness-[0.54]"
              src         = {detected.thumbnail_url}
            />
          </>
        ) : null}
        <div aria-hidden="true" className="absolute inset-0 rounded-[26px] ring-1 ring-inset ring-white/10" />

        <div className="relative z-10 flex h-full flex-col px-6 py-5 pr-20 [text-shadow:0_2px_12px_rgba(0,0,0,0.8)]">
          <motion.h2
            animate                = "visible"
            className              = "m-0 text-[22px] leading-7 font-medium tracking-[-0.03em] text-white"
            custom                 = {__item_motion(0)}
            data-motion-exit-order = {__run_index}
            data-motion-item       = "title"
            data-motion-order      = "0"
            exit                   = "exit"
            initial                = "hidden"
            variants               = {__game_notice_item}
          >
            {__label}
          </motion.h2>
          <motion.p
            animate                = "visible"
            className              = "mt-1 mb-0 max-w-[400px] text-[14px] leading-5 font-medium tracking-[-0.01em] text-white/78"
            custom                 = {__item_motion(1)}
            data-motion-exit-order = {__run_index - 1}
            data-motion-item       = "description"
            data-motion-order      = "1"
            exit                   = "exit"
            initial                = "hidden"
            variants               = {__game_notice_item}
          >
            {__meta.description}
          </motion.p>
          <AnimatePresence initial={false}>
            {error ? (
              <motion.p
                animate                = "visible"
                className              = "mt-1 mb-0 max-w-[340px] truncate text-[12px] leading-4 text-red-300"
                custom                 = {__item_motion(2)}
                data-motion-exit-order = {__run_index - 2}
                data-motion-item       = "error"
                data-motion-order      = "2"
                exit                   = "exit"
                initial                = "hidden"
                role                   = "alert"
                variants               = {__game_notice_item}
              >
                {error}
              </motion.p>
            ) : null}
          </AnimatePresence>
        </div>
        <motion.button
          animate                = "visible"
          aria-label             = {`Dismiss ${__label} prompt`}
          className              = "absolute top-4 right-5 z-20 grid size-8 cursor-pointer place-items-center border-0 bg-transparent p-0 text-white/72 outline-none focus-visible:ring-2 focus-visible:ring-white/80"
          custom                 = {__item_motion(__close_index)}
          data-motion-exit-order = {__run_index - __close_index}
          data-motion-item       = "close"
          data-motion-order      = {__close_index}
          exit                   = "exit"
          initial                = "hidden"
          onClick                = {on_close}
          type                   = "button"
          variants               = {__game_notice_item}
          whileHover             = {{ color: "rgba(255,255,255,1)" }}
          whileTap               = {{ scale: __reduced_motion ? 1 : 0.9 }}
        >
          <RiCloseLine aria-hidden="true" className="size-7" />
        </motion.button>
        <motion.button
          animate                = "visible"
          className              = "absolute right-5 bottom-4 z-20 h-10 min-w-[96px] cursor-pointer rounded-full border border-white/24 bg-black/24 px-6 text-[15px] font-semibold text-white outline-none backdrop-blur-[18px] focus-visible:ring-2 focus-visible:ring-white/80"
          custom                 = {__item_motion(__run_index)}
          data-motion-exit-order = "0"
          data-motion-item       = "run"
          data-motion-order      = {__run_index}
          disabled               = {running}
          exit                   = "exit"
          initial                = "hidden"
          onClick                = {on_run}
          type                   = "button"
          variants               = {__game_notice_item}
          whileHover             = {__reduced_motion ? {} : { scale: 1.025 }}
          whileTap               = {__reduced_motion ? {} : { scale: 0.97 }}
        >
          <AnimatePresence initial={false} mode="wait">
            <motion.span
              animate   = {{ filter: "blur(0px)", opacity: 1, y: 0 }}
              className = "block"
              exit      = {{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, y: __reduced_motion ? 0 : -4 }}
              initial={{
                filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
                opacity: 0,
                y: __reduced_motion ? 0 : 4
              }}
              key        = {running ? "running" : "run"}
              transition = {{ duration: __reduced_motion ? 0 : 0.16, ease: [0.22, 1, 0.36, 1] }}
            >
              {running ? "Running..." : "Run"}
            </motion.span>
          </AnimatePresence>
        </motion.button>
      </div>
    </motion.aside>

  );

}
