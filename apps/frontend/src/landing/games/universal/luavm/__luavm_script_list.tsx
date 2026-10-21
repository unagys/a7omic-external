import { motion } from "motion/react";
import { useLayoutEffect, useRef, useState } from "react";

import type { live_script } from "./__luavm_types";

/**begin empty */
export function __empty({ children }: { children: string }) {

  return (

    <div className="grid min-h-28 place-items-center px-5 text-center text-[12px] leading-5 text-settings-text-secondary">
      {children}
    </div>

  );

}

/**begin script list */
export function __script_list({
  scripts,
  selected,
  on_select
}: {
  scripts: live_script[] | null;
  selected: string | undefined;
  on_select: (script: live_script) => void;
}) {

  const __Empty = __empty;

  const viewport                     = useRef<HTMLDivElement>(null);
  const pending_focus                = useRef<number | null>(null);
  const [scroll_top, set_scroll_top] = useState(0);
  const [focused, set_focused]       = useState<number | null>(null);
  const [size, set_size]             = useState({ height: 320, row: 54 });
  const count                        = scripts?.length ?? 0;
  const start                        = Math.max(0, Math.floor(scroll_top / size.row) - 6);
  const end                          = Math.min(count, Math.ceil((scroll_top + size.height) / size.row) + 6);
  const indices                      = Array.from({ length: Math.max(0, end - start) }, (_, index) => start + index);

  // keep keyboard focus alive when its row scrolls outside the viewport.
  if (focused !== null && focused < count && !indices.includes(focused)) indices.push(focused);
  indices.sort((left, right) => left - right);

  useLayoutEffect(() => {

    if (viewport.current) viewport.current.scrollTop = 0;
    set_scroll_top(0);
    set_focused(null);
    pending_focus.current = null;

  }, [scripts]);

  useLayoutEffect(() => {

    const element = viewport.current;
    if (!element) return;
    const row = element.querySelector("button");
    const measure = () => {

      const height     = element.clientHeight || 320;
      const measured   = row ? Number.parseFloat(getComputedStyle(row).height) : 0;
      const row_height = measured > 0 ? measured + 4 : 54;
      set_size((current) =>
        current.height === height && current.row === row_height ? current : { height, row: row_height }
      );

    };
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    if (row) observer.observe(row);
    return () => observer.disconnect();

  }, [scripts]);

  useLayoutEffect(() => {

    const index = pending_focus.current;
    if (index === null) return;
    const button = viewport.current?.querySelector<HTMLButtonElement>(`[data-script-index="${index}"] button`);
    if (!button) return;
    pending_focus.current = null;
    button.focus({ preventScroll: true });

  }, [scroll_top, start, end]);

  return (

    <div
      aria-label = "Live script results"
      className  = "max-h-[320px] overflow-y-auto border-r border-settings-separator p-2 [scrollbar-color:var(--color-settings-border-hover)_transparent] [scrollbar-width:thin] max-[760px]:max-h-40 max-[760px]:border-r-0 max-[760px]:border-b"
      onBlur={(event) => {

        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) set_focused(null);

      }}
      onKeyDown={(event) => {

        if (event.key !== "Tab" || focused === null) return;
        const next = focused + (event.shiftKey ? -1 : 1);
        if (next < 0 || next >= count || indices.includes(next)) return;
        event.preventDefault();
        pending_focus.current = next;
        const top = event.shiftKey ? next * size.row : (next + 1) * size.row - size.height;
        event.currentTarget.scrollTop = Math.max(0, top);
        set_scroll_top(event.currentTarget.scrollTop);

      }}
      onScroll = {(event) => set_scroll_top(event.currentTarget.scrollTop)}
      ref      = {viewport}
      role     = "region"
    >
      {!scripts ? (
        <__Empty>Scan the attached client to list live LocalScript and ModuleScript instances</__Empty>
      ) : count === 0 ? (
        <__Empty>No matching scripts</__Empty>
      ) : (
        <div className="relative" role="list" style={{ height: Math.max(0, count * size.row - 4) }}>
          {indices.map((index) => {

            const script = scripts[index]!;
            const active = script.address === selected;

            return (

              <div
                aria-posinset     = {index + 1}
                aria-setsize      = {count}
                data-script-index = {index}
                key               = {script.address}
                role              = "listitem"
                style             = {{ position: "absolute", top: index * size.row, left: 0, right: 0 }}
              >
                <motion.button
                  aria-pressed = {active}
                  className    = {`mb-1 block w-full cursor-pointer rounded-[10px] border px-2.5 py-2 text-left outline-none last:mb-0 focus-visible:ring-2 focus-visible:ring-[#478af7] ${active ? "border-settings-border bg-settings-primary" : "border-transparent bg-transparent"}`}
                  onClick      = {() => on_select(script)}
                  onFocus      = {() => set_focused(index)}
                  type         = "button"
                  whileHover={{
                    backgroundColor: active
                      ? "var(--color-settings-tertiary-hover)"
                      : "var(--color-settings-primary-hover)"
                  }}
                  whileTap={{ scale: 0.99 }}
                >
                  <span className="block truncate text-[12px] font-medium text-settings-text-primary">
                    {script.name}
                  </span>
                  <span className="block truncate text-[10px] text-settings-text-secondary">{script.className}</span>
                </motion.button>
              </div>

            );

          })}
        </div>
      )}
    </div>

  );

}
