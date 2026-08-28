import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState, type ReactNode } from "react";

import { invoke_backend } from "../lib/__bridge";

type notification_item = {

  description: string;
  id: string;
  time: string;
  title: string;

};

type notification_stack_props = {

  visible: boolean;

};

type notification_body_props = {

  description: string;
  expanded?: boolean;
  icon?: ReactNode;
  image?: string;
  time?: string;
  title: string;
  trailing?: ReactNode;

};

type feature_notice = {

  enabled: boolean;
  label: string;

};

type test_notice = {

  description: string;
  title: string;

};

const __preview_notifications: readonly notification_item[] = [

  { description: "Client is ready", id: "roblox", time: "now", title: "Roblox connected" },
  { description: "Performance is active", id: "config", time: "now", title: "Config applied" },
  { description: "A7omic 1.0.1 is ready", id: "update", time: "now", title: "Update available" },

] as const;

const __closed_rotations = [-8, 7, 1] as const;
const __stack_layers     = ["z-30", "z-20", "z-10"] as const;
const __open_transform   = "translate3d(0, 0, 0) rotate(0deg) scale(1)";
const __desktop_timeout  = 4_500;

function get_time() {

  return new Intl.DateTimeFormat("en", {

    hour: "numeric",
    minute: "2-digit",

  }).format(new Date());

}

function get_closed_transform(index: number) {

  const __rotation = __closed_rotations[index] ?? 0;
  const __offset   = index * 72 + 6;

  return `translate3d(0, -${__offset}px, 0) rotate(${__rotation}deg) scale(0.94)`;

}

/**begin notification body */
export function __NotificationBody({ description, expanded = false, icon, image, time, title, trailing }: notification_body_props) {

  return (

    <span className="flex size-full items-start gap-2.5 py-2.5 pr-4 pl-[15px] text-left">
      {icon
        ? <span className="grid size-8 shrink-0 self-center place-items-center rounded-full bg-[#3a3a3a] text-[#cccccc]">{icon}</span>
        : <img alt="" className="size-8 shrink-0 self-center rounded-full object-cover" height="32" src={image} width="32" />}
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="truncate text-[15px] leading-[22px] font-normal tracking-[-0.02em] text-[#cccccc]">{title}</span>
        <span className={`flex min-w-0 justify-between gap-2 text-[14px] leading-[18px] font-normal tracking-[-0.02em] ${expanded ? "min-h-[18px] items-start" : "h-[18px] items-center"}`}>
          <span className={`${expanded ? "whitespace-normal" : "truncate"} text-[#999999]`}>{description}</span>
          {time && <time className="shrink-0 text-[#666666]">{time}</time>}
        </span>
      </span>
      {trailing && <span className="grid size-5 shrink-0 self-center place-items-center text-[#777777]">{trailing}</span>}
    </span>

  );

}

/**begin notification host */
export function __NotificationHost() {

  const [notification, set_notification] = useState<notification_item | null>(null);
  const next_id                          = useRef(0);

  useEffect(() => {

    let active = true;
    let stop_feature: (() => void) | undefined;
    let stop_test: (() => void) | undefined;

    function show_notification(title: string, description: string) {

      if (!active || !title.trim() || !description.trim()) return;

      set_notification({

        description: description.trim(),
        id: String(++next_id.current),
        time: get_time(),
        title: title.trim(),

      });
      void invoke_backend<void>("show_notification_window").catch(() => undefined);

    }

    function read_bridge() {

      const __root = document.documentElement;
      const __raw  = __root.getAttribute("data-a7mc-notification");

      if (!__raw) return;
      __root.removeAttribute("data-a7mc-notification");

      try {
        const __notice = JSON.parse(__raw) as test_notice;

        if (typeof __notice.title !== "string" || typeof __notice.description !== "string") return;
        show_notification(__notice.title, __notice.description);
      } catch {
        return;
      }

    }

    const __observer = new MutationObserver(read_bridge);

    __observer.observe(document.documentElement, {

      attributeFilter: ["data-a7mc-notification"],
      attributes: true,

    });
    read_bridge();

    void listen<feature_notice>("app://feature-notice", ({ payload }) => {

      show_notification(payload.label, payload.enabled ? "Enabled" : "Disabled");

    }).then((stop) => {

      if (active) stop_feature = stop;
      else stop();

    });
    void listen<test_notice>("app://test-notification", ({ payload }) => {

      show_notification(payload.title, payload.description);

    }).then((stop) => {

      if (active) stop_test = stop;
      else stop();

    });

    return () => {

      active = false;
      __observer.disconnect();
      stop_feature?.();
      stop_test?.();

    };

  }, []);

  useEffect(() => {

    if (!notification) return;

    const __timer = window.setTimeout(() => {

      set_notification(null);
      void invoke_backend<void>("hide_notification_window").catch(() => undefined);

    }, __desktop_timeout);

    return () => window.clearTimeout(__timer);

  }, [notification]);

  function dismiss_notification() {

    set_notification(null);
    void invoke_backend<void>("hide_notification_window").catch(() => undefined);

  }

  if (!notification) return null;

  return (

    <section
      aria-label="Desktop notification"
      aria-live="polite"
      className="fixed inset-0 h-[62px] w-[275px] overflow-hidden rounded-[100px] bg-[#292929] shadow-[0_0_1px_rgba(0,0,0,0.05)]"
      data-v2-frame="notification-toast"
      role="status"
    >
      <button
        aria-label="Dismiss desktop notification"
        className="size-full cursor-pointer border-0 bg-transparent p-0 text-left outline-none"
        onClick={dismiss_notification}
        type="button"
      >
        <__NotificationBody
          description={notification.description}
          image="/__notification_orb.avif"
          time={notification.time}
          title={notification.title}
        />
      </button>
    </section>

  );

}

/**begin notification stack */
export function __NotificationStack({ visible }: notification_stack_props) {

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

    <aside aria-label="Notifications" aria-live="polite" className="pointer-events-none fixed top-5 right-5 z-[100] w-[275px] max-w-[calc(100vw-32px)]" data-v2-frame="notifications">
      <motion.button
        animate={{ opacity: 1, transform: "translate3d(0, 0, 0)" }}
        aria-controls="notification-preview-list"
        aria-expanded={open}
        aria-label={open ? "Close notifications" : "Open notifications"}
        className="pointer-events-auto ml-auto flex h-5 cursor-pointer items-center gap-1.5 border-0 bg-transparent p-0 text-[14px] leading-5 font-normal tracking-[-0.02em] text-[#999999] outline-none hover:text-[#cccccc] focus-visible:ring-2 focus-visible:ring-[#478af7]"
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
            className="flex h-[18px] min-w-[18px] items-center justify-center rounded-[5px] bg-[#242424] px-1 text-[12px] leading-none text-[#999999]"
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
      <ol aria-hidden={!open} className="mt-2 mb-0 flex list-none flex-col gap-2.5 p-0" id="notification-preview-list">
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
                className={`${open ? "pointer-events-auto" : "pointer-events-none"} h-[62px] w-full cursor-pointer rounded-[100px] border-0 bg-[#292929] p-0 text-left shadow-[0_0_1px_rgba(0,0,0,0.05)] outline-none hover:bg-[#494949] focus-visible:ring-2 focus-visible:ring-[#478af7]`}
                onClick={() => dismiss_notification(notification.id)}
                tabIndex={open ? 0 : -1}
                transition={{ duration: __reduced_motion ? 0 : 0.15, ease: "easeOut" }}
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
