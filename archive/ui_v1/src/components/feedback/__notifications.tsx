import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";

import __notification_orb from "../../assets/images/__notification_orb.avif";
import { listen_feature_notice, listen_test_notification, take_test_notifications } from "../../lib/__api";
import type { feature_notice_dto, notification_test_dto } from "../../lib/__types";

interface notification_item {
  description: string;
  id: number;
  label: string;
  time: string;
}

interface __notifications_props {
  preview?: boolean;
}

interface notification_host extends Window {
  __push_a7mc_notification?: (notice: notification_test_dto) => void;
}

const __max_items = 1;
const __life_ms   = 4400;

const __preview_items: notification_item[] = [

  { description: "Update description", id: 3, label: "Update 3", time: "1/1/24" },
  { description: "Update description", id: 2, label: "Update 2", time: "1/1/24" },
  { description: "Update description", id: 1, label: "Update 1", time: "1/1/24" },

];

const __styles = {

  __backdrop: "absolute -inset-[20px] z-0 bg-cover bg-center blur-[16px] saturate-[1.35]",
  __card: "relative isolate flex h-[62px] w-[275px] items-center gap-[10px] overflow-hidden rounded-[999px] border border-white/[0.16] bg-transparent py-[10px] pr-[16px] pl-[15px] shadow-[inset_0_1px_0_rgba(255,255,255,0.12),0_8px_24px_rgba(0,0,0,0.18)]",
  __copy: "relative z-10 min-w-0 flex-1",
  __description: "min-w-0 flex-1 truncate text-[14px] leading-[18px] tracking-[-0.28px] text-white/65",
  __meta: "flex h-[18px] min-w-0 items-center gap-[2px]",
  __orb: "relative z-10 size-8 shrink-0 rounded-full object-cover",
  __stack: "absolute top-0 right-0 flex w-[275px] flex-col gap-[10px]",
  __surface: "pointer-events-none fixed inset-0 z-[2147483647] overflow-hidden bg-transparent",
  __time: "shrink-0 text-[14px] leading-[18px] tracking-[-0.28px] text-white/65",
  __tint: "absolute inset-0 z-[1] bg-[rgba(18,18,20,0.34)]",
  __title: "truncate text-[15px] leading-[22px] tracking-[-0.3px] text-white/90",

} as const;

function get_time() {

  return new Intl.DateTimeFormat("en", {
    hour: "numeric",
    minute: "2-digit",
  }).format(new Date());

}

function make_feature_item(notice: feature_notice_dto, id: number): notification_item {

  return {
    description: notice.enabled ? "Enabled" : "Disabled",
    id,
    label: notice.label,
    time: get_time(),
  };

}

function make_test_item(notice: notification_test_dto, id: number): notification_item {

  return {
    description: notice.description,
    id,
    label: notice.title,
    time: get_time(),
  };

}

function get_query_item(): notification_item | null {

  const params = new URLSearchParams(window.location.search);
  const title = params.get("title")?.trim();
  const description = params.get("description")?.trim();
  if (!title || !description) return null;

  return make_test_item({ description, title }, Date.now());

}

/**begin __notifications */
export function __Notifications({ preview = false }: __notifications_props) {

  const [items, set_items] = useState<notification_item[]>(() => {

    if (preview) return __preview_items;
    const query_item = get_query_item();

    return query_item ? [query_item] : [];

  });
  const next_id            = useRef(0);
  const timers             = useRef<number[]>([]);

  useEffect(() => {

    if (preview) return;
    let active = true;
    let unlisten_feature: (() => void) | undefined;
    let unlisten_test: (() => void) | undefined;
    const query_timer = get_query_item()
      ? window.setTimeout(() => set_items([]), __life_ms)
      : undefined;

    const push_item = (item: notification_item) => {

      set_items((current) => [item, ...current].slice(0, __max_items));
      timers.current.push(window.setTimeout(() => {

        set_items((current) => current.filter((current_item) => current_item.id !== item.id));

      }, __life_ms));

    };

    const push_test = (notice: notification_test_dto) => {

      if (!active) return;
      const id = ++next_id.current;

      push_item(make_test_item(notice, id));

    };

    const host = window as notification_host;
    host.__push_a7mc_notification = push_test;

    const root = document.documentElement;
    const read_bridge = () => {

      const raw = root.getAttribute("data-a7mc-notification");
      if (!raw) return;
      root.removeAttribute("data-a7mc-notification");

      try {
        const notice = JSON.parse(raw) as notification_test_dto;
        if (typeof notice.title !== "string" || typeof notice.description !== "string") return;

        push_test(notice);
      } catch {
        return;
      }

    };
    const observer = new MutationObserver(read_bridge);
    observer.observe(root, { attributeFilter: ["data-a7mc-notification"], attributes: true });
    read_bridge();

    const handle_test_event = (event: Event) => {

      const notice = (event as CustomEvent<notification_test_dto>).detail;

      push_test(notice);

    };

    window.addEventListener("a7mc:notification", handle_test_event);
    const poll = window.setInterval(() => {

      void take_test_notifications().then((queued) => {

        queued.forEach((notice) => handle_test_event(new CustomEvent("a7mc:notification", { detail: notice })));

      }).catch(() => undefined);

    }, 100);

    void listen_feature_notice((notice) => {

      if (!active) return;
      const id = ++next_id.current;

      push_item(make_feature_item(notice, id));

    }).then((stop) => {

      if (active) unlisten_feature = stop;
      else stop();

    });
    void listen_test_notification((notice) => {

      if (!active) return;
      const id = ++next_id.current;

      push_item(make_test_item(notice, id));

    }).then((stop) => {

      if (active) unlisten_test = stop;
      else stop();

    });

    return () => {

      active = false;
      window.clearInterval(poll);
      window.removeEventListener("a7mc:notification", handle_test_event);
      observer.disconnect();
      delete host.__push_a7mc_notification;
      unlisten_feature?.();
      unlisten_test?.();
      timers.current.forEach((timer) => window.clearTimeout(timer));
      timers.current = [];
      if (query_timer) window.clearTimeout(query_timer);

    };

  }, [preview]);

  return (

    <section aria-label="Notifications" className={__styles.__surface} data-notification-surface>
      <div aria-live="polite" className={__styles.__stack}>
        <AnimatePresence initial={preview} mode="popLayout">
          {items.map((item) => (
            <motion.article
              animate={{ opacity: 1 }}
              className={__styles.__card}
              data-notification-card
              exit={{ opacity: 1 }}
              initial={false}
              key={item.id}
              role="status"
              transition={{ duration: 0 }}
            >
              <div
                aria-hidden="true"
                className={__styles.__backdrop}
                style={{ backgroundImage: "var(--a7mc-backdrop)" }}
              />
              <div aria-hidden="true" className={__styles.__tint} />
              <img alt="" aria-hidden="true" className={__styles.__orb} draggable={false} src={__notification_orb} />
              <div className={__styles.__copy}>
                <p className={__styles.__title}>{item.label}</p>
                <div className={__styles.__meta}>
                  <p className={__styles.__description}>{item.description}</p>
                  <time className={__styles.__time}>{item.time}</time>
                </div>
              </div>
            </motion.article>
          ))}
        </AnimatePresence>
      </div>
    </section>

  );

}
