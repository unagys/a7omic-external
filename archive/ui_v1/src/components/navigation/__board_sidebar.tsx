import { motion, useReducedMotion } from "motion/react";
import { useEffect, useMemo, useRef, useState } from "react";

import __account_avatar from "../../assets/images/__account_avatar.jpeg";
import { __Icon, type icon_name } from "../icons/__icon";

export interface board_sidebar_item {
  group: string;
  icon: icon_name;
  id: string;
  label: string;
}

interface __board_sidebar_props {
  active_id: string;
  items: readonly board_sidebar_item[];
  on_expand: () => void;
  on_select: (id: string) => void;
  visible: boolean;
}

const __styles = {

  __aside: "h-full shrink-0 overflow-hidden bg-transparent",
  __footer: "flex h-11 w-full cursor-pointer items-center gap-2.5 rounded-[10px] px-2 text-left hover:bg-white/[0.055]",
  __footer_avatar: "size-8 shrink-0 rounded-full border border-white/[0.1] object-cover object-center shadow-[0_2px_8px_rgba(0,0,0,0.22)]",
  __footer_copy: "grid min-w-0 gap-0.5 leading-none",
  __group: "grid gap-0.5",
  __group_title: "mb-1.5 px-2.5 text-[11px] font-semibold text-[#85868a]",
  __nav: "flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto py-3.5 [scrollbar-width:none]",
  __nav_item_shell: "relative isolate",
  __nav_item: "flex h-8 w-full cursor-pointer items-center gap-2.5 rounded-[9px] border border-transparent bg-transparent px-2.5 text-left text-[12px] font-medium text-[#97989b] hover:bg-white/[0.05] hover:text-[#e7e7e8] [&>img]:size-[16px]",
  __nav_item_active: "relative z-10 border-white/[0.08] !bg-[#151719] text-[#f4f4f4] shadow-[0_0_0_1px_rgba(59,224,188,0.08),inset_0_1px_rgba(255,255,255,0.065),inset_0_0_18px_rgba(59,224,188,0.045)] hover:!bg-[#151719] [&>img]:opacity-100",
  __nav_item_glow: "pointer-events-none absolute -inset-x-1.5 -inset-y-1 rounded-[12px] blur-[13px]",
  __search: "flex h-9 items-center gap-2.5 rounded-[10px] border border-white/[0.075] bg-white/[0.028] px-2.5 text-[#85868a] shadow-[inset_0_1px_rgba(255,255,255,0.025),0_3px_12px_rgba(0,0,0,0.08)] focus-within:border-white/[0.13] focus-within:bg-white/[0.045] [&>img]:size-4",

} as const;

interface __nav_row_props {
  active: boolean;
  item: board_sidebar_item;
  on_select: (id: string) => void;
}

function __NavRow({ active, item, on_select }: __nav_row_props) {

  const reduced_motion = useReducedMotion();

  return (

    <div className={__styles.__nav_item_shell}>
      <motion.span
        animate={active ? reduced_motion ? { backgroundPosition: "50% 50%", opacity: 0.5 } : { backgroundPosition: ["0% 50%", "100% 50%", "0% 50%"], opacity: [0.42, 0.62, 0.42] } : { backgroundPosition: "50% 50%", opacity: 0 }}
        className={__styles.__nav_item_glow}
        initial={false}
        style={{ backgroundImage: "linear-gradient(115deg, rgba(59,224,188,0.34), rgba(78,140,255,0.22) 48%, rgba(59,224,188,0.3))", backgroundSize: "220% 160%" }}
        transition={active && !reduced_motion ? { duration: 8, ease: "easeInOut", repeat: Infinity } : { duration: 0.18, ease: [0.4, 0, 0.2, 1] }}
      />
      <button aria-current={active ? "page" : undefined} aria-label={item.label} className={`${__styles.__nav_item} ${active ? __styles.__nav_item_active : ""}`} onClick={() => on_select(item.id)} type="button">
        <__Icon name={item.icon} />
        <span className="truncate">{item.label}</span>
      </button>
    </div>

  );

}

/**begin __board_sidebar */
export function __BoardSidebar({ active_id, items, on_expand, on_select, visible }: __board_sidebar_props) {

  const [query, set_query] = useState("");
  const search_ref         = useRef<HTMLInputElement>(null);

  const groups = useMemo(() => Array.from(new Set(items.map((item) => item.group))), [items]);
  const filtered_items = useMemo(() => {

    const normalized_query = query.trim().toLowerCase();
    return normalized_query ? items.filter((item) => item.label.toLowerCase().includes(normalized_query)) : items;

  }, [items, query]);

  useEffect(() => {

    const handle_shortcut = (event: KeyboardEvent) => {

      if (event.key.toLowerCase() !== "k" || (!event.ctrlKey && !event.metaKey)) return;
      event.preventDefault();
      on_expand();
      window.requestAnimationFrame(() => search_ref.current?.focus());

    };

    window.addEventListener("keydown", handle_shortcut);
    return () => window.removeEventListener("keydown", handle_shortcut);

  }, [on_expand]);

  return (

    <motion.aside animate={{ opacity: visible ? 1 : 0, width: visible ? 232 : 0 }} aria-hidden={!visible} className={__styles.__aside} initial={false} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
      <div className="flex h-full w-[232px] flex-col px-3 pb-2.5">
        <label className={__styles.__search}>
          <__Icon name="search" />
          <input ref={search_ref} aria-label="Search settings" className="min-w-0 flex-1 border-0 bg-transparent p-0 text-[12px] text-[#e2e3e4] outline-0 placeholder:text-[#87888c] [&::-webkit-search-cancel-button]:hidden" onChange={(event) => set_query(event.currentTarget.value)} placeholder="Search.." tabIndex={visible ? 0 : -1} type="search" value={query} />
        </label>

        <nav aria-label="Feature sections" className={__styles.__nav}>
          {groups.map((group) => {

            const group_items = filtered_items.filter((item) => item.group === group);
            if (group_items.length === 0) return null;

            return (

              <section className={__styles.__group} key={group}>
                <h2 className={__styles.__group_title}>{group}</h2>
                {group_items.map((item) => <__NavRow active={item.id === active_id} item={item} key={item.id} on_select={on_select} />)}
              </section>

            );

          })}
          {filtered_items.length === 0 ? <p className="px-2.5 py-3 text-[10px] text-[#70747b]">No matching settings</p> : null}
        </nav>

        <button aria-label="Account" className={__styles.__footer} type="button">
          <img alt="Account avatar" className={__styles.__footer_avatar} draggable={false} src={__account_avatar} />
          <span className={__styles.__footer_copy}>
            <strong className="truncate text-[12px] font-medium text-[#d5d6d7]">{"{Display_Name}"}</strong>
            <span className="truncate text-[10px] text-[#818388]">Expire until...</span>
          </span>
        </button>
      </div>
    </motion.aside>

  );

}
