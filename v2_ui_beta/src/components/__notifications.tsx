import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";

import { invoke_backend } from "../lib/__bridge";
import { get_icon } from "../lib/__icon_services";
import type { notification_receipt } from "../lib/__settings_state";
import { __Icon } from "./__icon";

export type notification_kind = "critical" | "info" | "success" | "warning";

type notification_item = {

  description: string;
  id: string;
  kind: notification_kind;
  notification_id?: number;
  time: string;
  title: string;

};

export type a7omic_notification = Omit<notification_item, "id" | "time">;

type notification_stack_props = {

  notification?: a7omic_notification | null;
  visible: boolean;

};

type notification_body_props = {

  description: string;
  expanded?: boolean;
  icon?: ReactNode;
  time?: string | undefined;
  title: string;
  trailing?: ReactNode;

};

type notification_card_props = notification_body_props & {

  aria_label: string;
  class_name: string;
  on_click: () => void;
  on_height_change?: (height: number, expanded: boolean) => void;
  tab_index?: number;

};

type backend_notice = { description: string; kind?: notification_kind; notification_id: number; title: string };

const __preview_notifications: readonly notification_item[] = [

  { description: "Client is ready", id: "roblox", kind: "success", time: "now", title: "Roblox connected" },
  { description: "Performance is active", id: "config", kind: "info", time: "now", title: "Config applied" },
  { description: "A7OMIC 1.0.1 is ready", id: "update", kind: "info", time: "now", title: "Update available" },

] as const;

const __closed_rotations = [-8, 7, 1] as const;
const __stack_layers     = ["z-30", "z-20", "z-10"] as const;
const __open_transform   = "translate3d(0, 0, 0) rotate(0deg) scale(1)";
const __desktop_timeout  = 4_500;
const __notice_height    = 62;
const __notice_resize_ms = 340;
const __notice_resize    = {

  duration: __notice_resize_ms / 1_000,
  ease: [0.22, 1, 0.36, 1],
  type: "tween",

} as const;

function set_notification_window_height(notification_id: number, height: number) {

  if (!("__TAURI_INTERNALS__" in window)) return;

  void invoke_backend<void>("resize_notification_window", { height, notificationId: notification_id }).catch(() => undefined);

}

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
export function __NotificationBody({ description, expanded = false, icon, time, title, trailing }: notification_body_props) {

  return (

    <span className="flex min-h-full w-full items-start gap-2.5 py-2.5 pr-4 pl-[15px] text-left">
      <span className="grid size-8 shrink-0 self-center place-items-center rounded-full bg-[#3a3a3a] text-[#cccccc]">{icon}</span>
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

/**begin notification card */
export function __NotificationCard({ aria_label, class_name, description, icon, on_click, on_height_change, tab_index, time, title, trailing }: notification_card_props) {

  const [focused, set_focused] = useState(false);
  const [height, set_height]   = useState(__notice_height);
  const [hovered, set_hovered] = useState(false);
  const __card_ref            = useRef<HTMLButtonElement>(null);
  const __mounted             = useRef(false);
  const __reduced_motion      = useReducedMotion();
  const __expanded            = focused || hovered;

  useLayoutEffect(() => {

    const __content_height = __card_ref.current?.scrollHeight ?? __notice_height;
    const __height         = __expanded ? Math.max(__notice_height, Math.ceil(__content_height)) : __notice_height;

    set_height(__height);

    if (!__mounted.current) {

      __mounted.current = true;
      return;

    }

    on_height_change?.(__height, __expanded);

  }, [__expanded, description, on_height_change, time, title]);

  return (

    <motion.button
      animate={{ borderRadius: __expanded ? 24 : 31, height }}
      aria-label={aria_label}
      className={`w-full cursor-pointer overflow-hidden border-0 p-0 text-left outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${class_name}`}
      data-notification-expanded={__expanded}
      data-notification-height={height}
      initial={{ borderRadius: 31, height: __notice_height }}
      onBlur={() => set_focused(false)}
      onClick={on_click}
      onFocus={() => set_focused(true)}
      onPointerEnter={() => set_hovered(true)}
      onPointerLeave={() => set_hovered(false)}
      ref={__card_ref}
      tabIndex={tab_index}
      transition={__reduced_motion ? { duration: 0 } : __notice_resize}
      type="button"
      whileTap={{ scale: __reduced_motion ? 1 : 0.985 }}
    >
      <__NotificationBody
        description={description}
        expanded={__expanded}
        icon={icon}
        time={time}
        title={title}
        trailing={trailing}
      />
    </motion.button>

  );

}

function read_notice_kind(value: unknown): notification_kind {

  if (value === "critical" || value === "success" || value === "warning") return value;

  return "info";

}

/**begin notification icon */
export function __NotificationIcon({ kind }: { kind: notification_kind }) {

  const __icons = {

    critical: ["circle-x", "text-[#ff6b6b]"],
    info: ["circle-info", "text-[#78a4fb]"],
    success: ["circle-check", "text-[#57d39b]"],
    warning: ["warning-sign", "text-[#f6c344]"],

  } as const;
  const [__icon, __tone] = __icons[kind];

  return <span className={__tone} data-notification-icon={kind}><__Icon class_name="size-[19px]" src={get_icon(__icon)} /></span>;

}

/**begin notification host */
export function __NotificationHost() {

  const [notification, set_notification] = useState<notification_item | null>(null);
  const closing_id                       = useRef<number | null>(null);
  const notification_ref                = useRef<notification_item | null>(null);
  const resize_timer                    = useRef<number | null>(null);
  const __reduced_motion                 = useReducedMotion();

  function resize_notification(notification_id: number, height: number, expanded: boolean) {

    if (resize_timer.current !== null) window.clearTimeout(resize_timer.current);

    if (expanded) {

      resize_timer.current = null;
      set_notification_window_height(notification_id, height);
      return;

    }

    resize_timer.current = window.setTimeout(() => {

      resize_timer.current = null;
      set_notification_window_height(notification_id, __notice_height);

    }, __reduced_motion ? 0 : __notice_resize_ms);

  }

  function close_notification(notification_id: number) {

    closing_id.current        = notification_id;
    notification_ref.current = null;
    set_notification((current) => current?.notification_id === notification_id ? null : current);

  }

  useEffect(() => {

    function show_notification(notice: backend_notice) {

      if (!Number.isSafeInteger(notice.notification_id)
        || notice.notification_id <= 0
        || !notice.title.trim()
        || !notice.description.trim()) return;

      const __notification = {

        description: notice.description.trim(),
        id: String(notice.notification_id),
        kind: read_notice_kind(notice.kind),
        notification_id: notice.notification_id,
        time: get_time(),
        title: notice.title.trim(),

      };

      closing_id.current        = null;
      notification_ref.current = __notification;
      set_notification(__notification);

    }

    function read_bridge() {

      const __root = document.documentElement;
      const __raw  = __root.getAttribute("data-a7mc-notification");

      if (!__raw) return;
      __root.removeAttribute("data-a7mc-notification");

      try {
        const __notice = JSON.parse(__raw) as backend_notice;

        if (typeof __notice.notification_id !== "number"
          || typeof __notice.title !== "string"
          || typeof __notice.description !== "string") return;
        show_notification(__notice);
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

    return () => {

      __observer.disconnect();
      const __notification_id = notification_ref.current?.notification_id ?? closing_id.current;

      if (__notification_id !== null && __notification_id !== undefined) {
        void invoke_backend<notification_receipt>("hide_notification_window", {

          notificationId: __notification_id,

        }).catch(() => undefined);
      }

    };

  }, []);

  useLayoutEffect(() => {

    const __notification_id = notification?.notification_id;

    if (__notification_id === undefined) return;

    let active = true;

    void invoke_backend<notification_receipt>("show_notification_window", {

      notificationId: __notification_id,

    }).then((receipt) => {

      if (!active) return;
      if (receipt.notification_id === __notification_id && receipt.status === "presented") return;
      close_notification(__notification_id);

    }).catch(() => {

      if (active) close_notification(__notification_id);

    });

    return () => {

      active = false;

    };

  }, [notification]);

  useEffect(() => () => {

    if (resize_timer.current !== null) window.clearTimeout(resize_timer.current);

  }, []);

  useEffect(() => {

    if (!notification) return;

    const __notification_id = notification.notification_id;

    if (__notification_id === undefined) return;

    const __timer = window.setTimeout(() => {

      close_notification(__notification_id);

    }, __desktop_timeout);

    return () => window.clearTimeout(__timer);

  }, [notification]);

  function dismiss_notification() {

    if (notification?.notification_id !== undefined) close_notification(notification.notification_id);

  }

  function finish_notification() {

    if (notification_ref.current) return;
    const __notification_id = closing_id.current;

    if (__notification_id === null) return;

    closing_id.current = null;
    void invoke_backend<notification_receipt>("hide_notification_window", {

      notificationId: __notification_id,

    }).catch(() => undefined);

  }

  return (

    <AnimatePresence initial={false} onExitComplete={finish_notification}>
      {notification && <motion.section
        animate={{ opacity: 1, scale: 1, x: 0, y: 0 }}
        aria-label="Desktop notification"
        aria-live="polite"
        className="fixed top-0 left-0 w-[275px]"
        data-notification-kind={notification.kind}
        data-v2-frame="notification-toast"
        exit={__reduced_motion
          ? { opacity: 0 }
          : { opacity: 0, scale: 0.97, x: 28, y: -4 }}
        initial={__reduced_motion
          ? { opacity: 0 }
          : { opacity: 0, scale: 0.96, x: 32, y: -6 }}
        key={notification.id}
        role="status"
        transition={__reduced_motion
          ? { duration: 0 }
          : {
            opacity: { duration: 0.18, ease: "easeOut" },
            scale: { bounce: 0.12, duration: 0.32, type: "spring" },
            x: { bounce: 0.12, duration: 0.32, type: "spring" },
            y: { bounce: 0.12, duration: 0.32, type: "spring" },
          }}
      >
        <__NotificationCard
          aria_label="Dismiss desktop notification"
          class_name="bg-[#292929] shadow-[0_0_1px_rgba(0,0,0,0.05)] hover:bg-[#494949]"
          description={notification.description}
          icon={<__NotificationIcon kind={notification.kind} />}
          on_click={dismiss_notification}
          on_height_change={(height, expanded) => {

            if (notification.notification_id !== undefined) {
              resize_notification(notification.notification_id, height, expanded);
            }

          }}
          time={notification.time}
          title={notification.title}
        />
      </motion.section>}
    </AnimatePresence>

  );

}

/**begin notification stack */
export function __NotificationStack({ notification = null, visible }: notification_stack_props) {

  const [notifications, set_notifications] = useState<readonly notification_item[]>(visible
    ? notification
      ? [{ ...notification, id: "a7omic", time: "now" }]
      : __preview_notifications
    : []);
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
              className={`relative w-full origin-top-right ${__stack_layers[index] ?? "z-0"}`}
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
              <__NotificationCard
                aria_label={`Dismiss ${notification.title}`}
                class_name={`${open ? "pointer-events-auto" : "pointer-events-none"} bg-[#292929] shadow-[0_0_1px_rgba(0,0,0,0.05)] hover:bg-[#494949]`}
                description={notification.description}
                icon={<__NotificationIcon kind={notification.kind} />}
                on_click={() => dismiss_notification(notification.id)}
                tab_index={open ? 0 : -1}
                time={notification.time}
                title={notification.title}
              />
            </motion.li>

          ))}
        </AnimatePresence>
      </ol>
    </aside>

  );

}
