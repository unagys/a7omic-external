import { RiArrowDownSLine } from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useState } from "react";

import type { hotkey_item } from "../../lib/input/__hotkeys";
import { format_key_code, get_key_code, get_mouse_code } from "../../lib/input/__keybind";

type hotkey_list_props = {
  collapsed: boolean;
  disabled?: boolean;
  items: readonly hotkey_item[];
  on_change: (id: string, keybind: number) => void;
  on_collapsed_change: (collapsed: boolean) => void;
  title?: string;
};

const __ease = [0.22, 1, 0.36, 1] as const;

/**begin hotkey list */
export function __hotkey_list({
  collapsed,
  disabled = false,
  items,
  on_change,
  on_collapsed_change,
  title = "Hotkeys"
}: hotkey_list_props) {

  const [editing_id, set_editing_id] = useState<string | null>(null);
  const __reduced_motion             = useReducedMotion();

  useEffect(() => {

    window.dispatchEvent(new Event("a7mc:key-capture"));
    return () => {

      window.dispatchEvent(new Event("a7mc:key-capture"));

    };

  }, [editing_id]);

  useEffect(() => {

    if (!editing_id || disabled) return;

    const __editing_id = editing_id;

    function handle_keydown(event: KeyboardEvent) {

      event.preventDefault();
      event.stopImmediatePropagation();

      if (event.key === "Escape") {
        set_editing_id(null);
        return;
      }

      if (event.repeat) return;

      const __shortcut = event.key === "Backspace" ? 0 : get_key_code(event);

      if (!__shortcut && event.key !== "Backspace") return;

      on_change(__editing_id, __shortcut);
      set_editing_id(null);

    }

    function handle_pointer(event: MouseEvent) {

      const keybind = get_mouse_code(event.button);

      if (!keybind) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      on_change(__editing_id, keybind);
      set_editing_id(null);

    }

    window.addEventListener("keydown", handle_keydown, true);
    window.addEventListener("mousedown", handle_pointer, true);

    return () => {

      window.removeEventListener("keydown", handle_keydown, true);
      window.removeEventListener("mousedown", handle_pointer, true);

    };

  }, [disabled, editing_id, on_change]);

  return (

    <motion.section
      aria-label = {title}
      className  = "group relative w-[280px] select-none text-settings-text-primary"
      layout
      transition={{ duration: __reduced_motion ? 0 : 0.18, ease: __ease }}
    >
      <header className="flex h-12 items-center rounded-full bg-settings-full px-5 shadow-[0_10px_28px_rgba(0,0,0,0.32)]">
        <h2 className="m-0 text-[18px] leading-none font-semibold tracking-[-0.015em]">{title}</h2>
      </header>
      <AnimatePresence initial={false}>
        {!collapsed ? (
          <motion.div
            animate    = {{ filter: "blur(0px)", height: "auto", opacity: 1 }}
            className  = "-mx-6 overflow-hidden px-6"
            exit       = {{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", height: 0, opacity: 0 }}
            initial    = {{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", height: 0, opacity: 0 }}
            transition = {{ duration: __reduced_motion ? 0 : 0.18, ease: __ease }}
          >
            <ul className="-mx-6 mt-2 flex max-h-[65vh] list-none flex-col gap-1.5 overflow-y-auto px-6 pt-0 pb-10">
              {items.map((item) => {

                const __editing  = editing_id === item.id;
                const __shortcut = format_key_code(item.keybind);

                return (

                  <li className="grid min-h-9 grid-cols-[76px_minmax(0,1fr)] gap-2" key={item.id}>
                    <motion.button
                      aria-label={
                        __editing ? `${item.label}: press a shortcut` : `${item.label} shortcut: ${__shortcut}`
                      }
                      aria-pressed     = {__editing}
                      disabled         = {disabled}
                      data-key-capture = {__editing ? "true" : undefined}
                      className        = {`grid h-9 cursor-pointer place-items-center rounded-full border px-2 font-[inherit] text-[12px] leading-none font-medium shadow-[0_8px_22px_rgba(0,0,0,0.24)] outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${__editing ? "border-[#5790f7] bg-[#315fae] text-white" : "border-transparent bg-settings-primary text-settings-text-secondary"}`}
                      onBlur           = {() => set_editing_id((current) => (current === item.id ? null : current))}
                      onClick          = {() => set_editing_id(item.id)}
                      onPointerDown    = {(event) => event.stopPropagation()}
                      title            = "Click to change. Escape cancels; Backspace clears."
                      type             = "button"
                      whileHover={{
                        backgroundColor: __editing ? "#315fae" : "var(--color-settings-tertiary-hover)",
                        color: "var(--color-settings-text-primary)"
                      }}
                      whileTap={{ scale: __reduced_motion ? 1 : 0.96 }}
                    >
                      <AnimatePresence initial={false} mode="wait">
                        <motion.kbd
                          animate   = {{ filter: "blur(0px)", opacity: 1, y: 0 }}
                          className = "font-[inherit]"
                          exit={{
                            filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
                            opacity: 0,
                            y: __reduced_motion ? 0 : -2
                          }}
                          initial={{
                            filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
                            opacity: 0,
                            y: __reduced_motion ? 0 : 2
                          }}
                          key        = {__editing ? "editing" : __shortcut}
                          transition = {{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
                        >
                          {__editing ? "…" : __shortcut}
                        </motion.kbd>
                      </AnimatePresence>
                    </motion.button>
                    <span className="flex h-9 min-w-0 items-center rounded-full bg-settings-primary px-4 text-[14px] leading-none font-medium text-settings-text-secondary shadow-[0_8px_22px_rgba(0,0,0,0.24)]">
                      {item.label}
                    </span>
                  </li>

                );

              })}
            </ul>
          </motion.div>
        ) : null}
      </AnimatePresence>
      <motion.button
        aria-expanded = {!collapsed}
        aria-label    = {collapsed ? "Show hotkeys" : "Collapse hotkeys"}
        className     = "absolute right-0 bottom-1 grid size-10 cursor-pointer place-items-center border-0 bg-transparent p-0 text-settings-text-primary opacity-0 outline-none group-focus-within:opacity-100 group-hover:opacity-100 focus-visible:ring-2 focus-visible:ring-[#478af7] focus-visible:opacity-100"
        onClick       = {() => on_collapsed_change(!collapsed)}
        onPointerDown = {(event) => event.stopPropagation()}
        type          = "button"
        whileTap      = {{ scale: __reduced_motion ? 1 : 0.92 }}
      >
        <motion.span
          animate     = {{ rotate: collapsed ? 0 : 180 }}
          aria-hidden = "true"
          className   = "grid size-[25px] place-items-center"
          transition  = {{ duration: __reduced_motion ? 0 : 0.16, ease: __ease }}
        >
          <RiArrowDownSLine className="block size-[25px] shrink-0" />
        </motion.span>
      </motion.button>
    </motion.section>

  );

}
