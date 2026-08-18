import { motion } from "motion/react";
import { useEffect, useMemo, useRef, useState } from "react";

import { __Icon, type icon_name } from "./__icon";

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

  __aside: "h-full shrink-0 overflow-hidden border-r border-white/[0.07] bg-[rgba(28,31,34,0.68)] shadow-[inset_-1px_0_rgba(255,255,255,0.02)] backdrop-blur-[24px] backdrop-saturate-150",
  __footer: "flex h-10 w-full cursor-pointer items-center gap-2.5 rounded-lg px-2.5 text-left text-[11px] font-medium text-[#9a9da3] hover:bg-white/[0.06] hover:text-[#e8e9ea] [&>img]:size-4",
  __group: "grid gap-0.5",
  __group_title: "mb-1 px-2.5 text-[9px] font-semibold text-[#73777e]",
  __nav: "flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto py-3 [scrollbar-width:none]",
  __nav_item: "flex h-8 w-full cursor-pointer items-center gap-2.5 rounded-lg border-0 bg-transparent px-2.5 text-left text-[11px] font-medium text-[#96999f] hover:bg-white/[0.055] hover:text-[#e0e1e3] [&>img]:size-4",
  __nav_item_active: "bg-[#45484d] text-[#f3f3f4] shadow-[inset_0_1px_rgba(255,255,255,0.055),0_3px_10px_rgba(0,0,0,0.12)] hover:bg-[#45484d] [&>img]:opacity-100",
  __search: "flex h-9 items-center gap-2.5 rounded-[10px] border border-white/[0.07] bg-white/[0.035] px-3 text-[#777b82] shadow-[inset_0_1px_rgba(255,255,255,0.025),0_3px_12px_rgba(0,0,0,0.08)] focus-within:border-white/[0.12] focus-within:bg-white/[0.055] [&>img]:size-4",

} as const;

interface __nav_row_props {
  active: boolean;
  item: board_sidebar_item;
  on_select: (id: string) => void;
}

function __NavRow({ active, item, on_select }: __nav_row_props) {

  return (

    <button aria-current={active ? "page" : undefined} aria-label={item.label} className={`${__styles.__nav_item} ${active ? __styles.__nav_item_active : ""}`} onClick={() => on_select(item.id)} type="button">
      <__Icon name={item.icon} />
      <span className="truncate">{item.label}</span>
    </button>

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

    <motion.aside animate={{ opacity: visible ? 1 : 0, width: visible ? 210 : 0 }} aria-hidden={!visible} className={__styles.__aside} initial={false} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
      <div className="flex h-full w-[210px] flex-col px-2.5 pb-2 pt-3">
        <label className={__styles.__search}>
          <__Icon name="search" />
          <input ref={search_ref} aria-label="Search settings" className="min-w-0 flex-1 border-0 bg-transparent p-0 text-[11px] text-[#e2e3e5] outline-0 placeholder:text-[#7c8087] [&::-webkit-search-cancel-button]:hidden" onChange={(event) => set_query(event.currentTarget.value)} placeholder="Search.." tabIndex={visible ? 0 : -1} type="search" value={query} />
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

        <button className={__styles.__footer} type="button">
          <__Icon name="chat" />
          <span>Send feedback</span>
        </button>
      </div>
    </motion.aside>

  );

}
