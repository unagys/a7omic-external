import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useState } from "react";

import { __NotificationBody } from "./__notifications";

type notification_item = {

  description: string;
  id: string;
  time: string;
  title: string;

};

type notification_v2_glassed_props = {

  visible: boolean;

};

const __preview_notifications: readonly notification_item[] = [

  { description: "Client is ready", id: "roblox", time: "now", title: "Roblox connected" },
  { description: "Performance is active", id: "config", time: "now", title: "Config applied" },
  { description: "A7omic 1.0.1 is ready", id: "update", time: "now", title: "Update available" },

] as const;

const __closed_rotations = [-8, 7, 1] as const;
const __stack_layers     = ["z-30", "z-20", "z-10"] as const;
const __open_transform   = "translate3d(0, 0, 0) rotate(0deg) scale(1)";

function get_closed_transform(index: number) {

  const __rotation = __closed_rotations[index] ?? 0;
  const __offset   = index * 72 + 6;

  return `translate3d(0, -${__offset}px, 0) rotate(${__rotation}deg) scale(0.94)`;

}

/**begin notification v2 glassed */
export function __NotificationV2Glassed({ visible }: notification_v2_glassed_props) {

  const [notifications, set_notifications] = useState<readonly notification_item[]>(visible ? __preview_notifications : []);
  const [open, set_open]                    = useState(visible);
  const __reduced_motion                    = useReducedMotion();

  function toggle_notifications() {

    set_open((current) => !current);

  }

  function dismiss_notification(id: string) {

    set_notifications((current) => current.filter((notification) => notification.id !== id));

  }

  if (!visible) return null;

  return (

    <aside aria-label="Glass notifications" aria-live="polite" className="pointer-events-none fixed top-5 right-5 z-[100] w-[275px] max-w-[calc(100vw-32px)]">
      <motion.button
        animate={{ opacity: 1, transform: "translate3d(0, 0, 0)" }}
        aria-controls="notification-v2-glassed-list"
        aria-expanded={open}
        aria-label={open ? "Close glass notifications" : "Open glass notifications"}
        className="pointer-events-auto ml-auto flex h-5 cursor-pointer items-center gap-1.5 border-0 bg-transparent p-0 text-[14px] leading-5 font-normal tracking-[-0.02em] text-[#a7afbd] outline-none hover:text-[#f5f7fb] focus-visible:ring-2 focus-visible:ring-[#478af7]"
        initial={__reduced_motion ? false : { opacity: 0, transform: "translate3d(0, -4px, 0)" }}
        onClick={toggle_notifications}
        transition={__reduced_motion ? { duration: 0 } : { duration: 0.25, ease: [0.22, 1, 0.36, 1] }}
        type="button"
        whileTap={{ transform: __reduced_motion ? "translate3d(0, 0, 0)" : "translate3d(0, 0, 0) scale(0.97)" }}
      >
        <span>notifications</span>
        <AnimatePresence initial={false} mode="popLayout">
          <motion.span
            animate={{ opacity: 1, transform: "translate3d(0, 0, 0) scale(1)" }}
            className="flex h-[18px] min-w-[18px] items-center justify-center rounded-[5px] border border-white/[0.12] bg-white/[0.08] px-1 text-[12px] leading-none text-[#b7c0cf]"
            exit={__reduced_motion
              ? { opacity: 0, transform: "translate3d(0, 0, 0) scale(1)" }
              : { opacity: 0, transform: "translate3d(0, -3px, 0) scale(0.75)" }}
            initial={__reduced_motion
              ? { opacity: 0, transform: "translate3d(0, 0, 0) scale(1)" }
              : { opacity: 0, transform: "translate3d(0, 3px, 0) scale(0.75)" }}
            key={notifications.length}
            transition={__reduced_motion ? { duration: 0.15, ease: "easeOut" } : { bounce: 0.18, duration: 0.26, type: "spring" }}
          >
            {notifications.length}
          </motion.span>
        </AnimatePresence>
      </motion.button>
      <ol aria-hidden={!open} className="mt-2 mb-0 flex list-none flex-col gap-2.5 p-0" id="notification-v2-glassed-list">
        <AnimatePresence initial>
          {notifications.map((notification, index) => (

            <motion.li
              animate={open
                ? { opacity: 1, transform: __open_transform }
                : { opacity: 0, transform: __reduced_motion ? __open_transform : get_closed_transform(index) }}
              className={`relative h-[62px] w-full origin-top-right ${__stack_layers[index] ?? "z-0"}`}
              exit={__reduced_motion
                ? { opacity: 0, transform: __open_transform }
                : { opacity: 0, transform: "translate3d(28px, 0, 0) rotate(0deg) scale(0.97)" }}
              initial={__reduced_motion
                ? { opacity: 0, transform: __open_transform }
                : { opacity: 0, transform: get_closed_transform(index) }}
              key={notification.id}
              layout={__reduced_motion ? false : "position"}
              transition={__reduced_motion
                ? { duration: 0.16, ease: [0.23, 1, 0.32, 1] }
                : open
                  ? {
                    opacity: { delay: index * 0.04, duration: 0.18, ease: "easeOut" },
                    transform: { bounce: 0.16, delay: index * 0.045, duration: 0.28, type: "spring" },
                  }
                  : { delay: (notifications.length - index - 1) * 0.025, duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
            >
              <motion.button
                aria-label={`Dismiss ${notification.title}`}
                className={`${open ? "pointer-events-auto" : "pointer-events-none"} v2-notification-glass h-[62px] w-full cursor-pointer rounded-[100px] p-0 text-left outline-none hover:border-white/[0.22] focus-visible:ring-2 focus-visible:ring-[#478af7]`}
                onClick={() => dismiss_notification(notification.id)}
                tabIndex={open ? 0 : -1}
                type="button"
                whileTap={{ transform: __reduced_motion ? "scale(1)" : "scale(0.985)" }}
              >
                <__NotificationBody
                  description={notification.description}
                  image="/__notification_orb.avif"
                  time={notification.time}
                  title={notification.title}
                />
              </motion.button>
            </motion.li>

          ))}
        </AnimatePresence>
      </ol>
    </aside>

  );

}
