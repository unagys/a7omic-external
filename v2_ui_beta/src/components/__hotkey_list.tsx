import { RiArrowDownSLine } from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useState } from "react";

export type hotkey_item = {

  id: string;
  label: string;
  shortcut: string;

};

type hotkey_list_props = {

  collapsed: boolean;
  items: readonly hotkey_item[];
  on_change: (id: string, shortcut: string) => void;
  on_collapsed_change: (collapsed: boolean) => void;
  title?: string;

};

const __ease = [0.22, 1, 0.36, 1] as const;

function format_shortcut(event: KeyboardEvent) {

  if (["Alt", "Control", "Meta", "Shift"].includes(event.key)) return null;

  const __parts: string[] = [];
  const __key             = event.key.length === 1 ? event.key.toUpperCase() : event.key.replace("Arrow", "");

  if (event.metaKey) __parts.push("⌘");
  if (event.ctrlKey) __parts.push("Ctrl");
  if (event.altKey) __parts.push("Alt");
  if (event.shiftKey) __parts.push("Shift");

  __parts.push(__key === " " ? "Space" : __key);

  return __parts.join("+");

}

/**begin hotkey list */
export function __HotkeyList({ collapsed, items, on_change, on_collapsed_change, title = "Hotkeys" }: hotkey_list_props) {

  const [editing_id, set_editing_id] = useState<string | null>(null);
  const __reduced_motion             = useReducedMotion();

  useEffect(() => {

    if (!editing_id) return;

    const __editing_id = editing_id;

    function handle_keydown(event: KeyboardEvent) {

      event.preventDefault();
      event.stopImmediatePropagation();

      if (event.key === "Escape") {

        set_editing_id(null);
        return;

      }

      if (event.repeat) return;

      const __shortcut = format_shortcut(event);

      if (!__shortcut) return;

      on_change(__editing_id, __shortcut);
      set_editing_id(null);

    }

    window.addEventListener("keydown", handle_keydown, true);

    return () => window.removeEventListener("keydown", handle_keydown, true);

  }, [editing_id, on_change]);

  return (

    <motion.section aria-label={title} className="group relative w-[280px] select-none text-settings-text-primary" layout transition={{ duration: __reduced_motion ? 0 : 0.18, ease: __ease }}>
      <header className="flex h-12 items-center rounded-full bg-settings-full px-5 shadow-[0_10px_28px_rgba(0,0,0,0.32)]">
        <h2 className="m-0 text-[18px] leading-none font-semibold tracking-[-0.015em]">{title}</h2>
      </header>
      <AnimatePresence initial={false}>
        {!collapsed ? (

          <motion.div
            animate={{ filter: "blur(0px)", height: "auto", opacity: 1 }}
            className="overflow-hidden"
            exit={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", height: 0, opacity: 0 }}
            initial={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", height: 0, opacity: 0 }}
            transition={{ duration: __reduced_motion ? 0 : 0.18, ease: __ease }}
          >
            <ul className="mt-2 flex list-none flex-col gap-1.5 p-0 pb-10">
              {items.map((item) => {

                const __editing = editing_id === item.id;

                return (

                  <li className="grid h-9 grid-cols-[52px_minmax(0,1fr)] gap-2" key={item.id}>
                    <motion.button
                      aria-label={__editing ? `${item.label}: press a shortcut` : `${item.label} shortcut: ${item.shortcut}`}
                      aria-pressed={__editing}
                      className={`grid h-9 cursor-pointer place-items-center rounded-full border px-2 font-[inherit] text-[14px] leading-none font-medium shadow-[0_8px_22px_rgba(0,0,0,0.24)] outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${__editing ? "border-[#5790f7] bg-[#315fae] text-white" : "border-transparent bg-settings-primary text-settings-text-secondary"}`}
                      onBlur={() => set_editing_id((current) => current === item.id ? null : current)}
                      onClick={() => set_editing_id(item.id)}
                      onPointerDown={(event) => event.stopPropagation()}
                      type="button"
                      whileHover={{ backgroundColor: __editing ? "#315fae" : "lab(27.036% 0 0)", color: "lab(98.26% 0 0)" }}
                      whileTap={{ scale: __reduced_motion ? 1 : 0.96 }}
                    >
                      <AnimatePresence initial={false} mode="wait">
                        <motion.kbd animate={{ filter: "blur(0px)", opacity: 1, y: 0 }} className="font-[inherit]" exit={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, y: __reduced_motion ? 0 : -2 }} initial={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, y: __reduced_motion ? 0 : 2 }} key={__editing ? "editing" : item.shortcut} transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}>
                          {__editing ? "…" : item.shortcut}
                        </motion.kbd>
                      </AnimatePresence>
                    </motion.button>
                    <span className="flex h-9 min-w-0 items-center rounded-full bg-settings-primary px-4 text-[14px] leading-none font-medium text-settings-text-secondary shadow-[0_8px_22px_rgba(0,0,0,0.24)]">{item.label}</span>
                  </li>

                );

              })}
            </ul>
          </motion.div>

        ) : null}
      </AnimatePresence>
      <motion.button
        aria-expanded={!collapsed}
        aria-label={collapsed ? "Show hotkeys" : "Collapse hotkeys"}
        className="absolute right-0 bottom-1 grid size-10 cursor-pointer place-items-center border-0 bg-transparent p-0 text-settings-text-primary opacity-0 outline-none group-focus-within:opacity-100 group-hover:opacity-100 focus-visible:ring-2 focus-visible:ring-[#478af7] focus-visible:opacity-100"
        onClick={() => on_collapsed_change(!collapsed)}
        onPointerDown={(event) => event.stopPropagation()}
        type="button"
        whileTap={{ scale: __reduced_motion ? 1 : 0.92 }}
      >
        <motion.span animate={{ rotate: collapsed ? 0 : 180 }} aria-hidden="true" className="grid size-[25px] place-items-center" transition={{ duration: __reduced_motion ? 0 : 0.16, ease: __ease }}>
          <RiArrowDownSLine className="block size-[25px] shrink-0" />
        </motion.span>
      </motion.button>
    </motion.section>

  );

}
