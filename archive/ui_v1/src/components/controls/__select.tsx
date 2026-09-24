import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";

import { __Icon } from "../icons/__icon";

export interface select_option {
  label: string;
  value: number;
}

interface __select_props {
  label: string;
  note?: string;
  on_change: (value: number) => void;
  options: readonly select_option[];
  value: number;
}

const __styles = {

  __option: "flex min-h-8 w-full cursor-pointer items-center justify-between gap-3 rounded-[9px] border-0 px-2.5 text-left text-[11px] font-medium",
  __panel: "absolute right-0 top-[calc(100%+5px)] z-50 grid w-[170px] gap-1 overflow-hidden rounded-[14px] border border-white/[0.085] bg-[#292a2b] p-1.5 shadow-[0_16px_38px_rgba(0,0,0,0.4),0_3px_10px_rgba(0,0,0,0.26),inset_0_1px_rgba(255,255,255,0.045)]",
  __trigger: "flex h-8 min-w-[128px] max-w-[170px] cursor-pointer items-center justify-between gap-2.5 rounded-[10px] border border-white/[0.085] bg-[#2b2c2d] px-2.5 text-[11px] font-medium text-[#e7e7e8] shadow-[0_1px_2px_rgba(0,0,0,0.22),inset_0_1px_rgba(255,255,255,0.035)] outline-none focus-visible:ring-2 focus-visible:ring-[#3be0bc]/50",

} as const;

/**begin __select */
export function __Select({ label, note, on_change, options, value }: __select_props) {

  const [open, set_open] = useState(false);
  const root_ref         = useRef<HTMLDivElement>(null);
  const selected_option  = options.find((option) => option.value === value) ?? options[0];

  useEffect(() => {

    if (!open) return;

    function handle_pointer(event: PointerEvent) {

      if (!root_ref.current?.contains(event.target as Node)) set_open(false);

    }

    function handle_key(event: KeyboardEvent) {

      if (event.key === "Escape") set_open(false);

    }

    document.addEventListener("pointerdown", handle_pointer);
    document.addEventListener("keydown", handle_key);

    return () => {

      document.removeEventListener("pointerdown", handle_pointer);
      document.removeEventListener("keydown", handle_key);

    };

  }, [open]);

  function select_option(option: select_option) {

    on_change(option.value);
    set_open(false);

  }

  return (

    <div className="relative z-[60] flex min-h-[62px] items-center justify-between gap-[18px] border-t border-white/[0.055] px-4 first:border-t-0">
      <span className="grid min-w-0 gap-[3px] pr-3">
        <span className="text-[13px] font-medium text-[#dededf]">{label}</span>
        {note ? <span className="max-w-[420px] text-[11px] leading-[1.45] text-[#89898b]">{note}</span> : null}
      </span>
      <div className="relative" ref={root_ref}>
        <motion.button
          aria-expanded={open}
          aria-haspopup="listbox"
          aria-label={`${label}: ${selected_option?.label ?? "Select an option"}`}
          className={__styles.__trigger}
          data-slot="dropdown-trigger"
          onClick={() => set_open((current) => !current)}
          type="button"
          whileTap={{ scale: 0.98 }}
        >
          <span className="truncate">{selected_option?.label}</span>
          <motion.span animate={{ rotate: open ? -90 : 90 }} className="grid size-4 shrink-0 place-items-center" transition={{ duration: 0.15, ease: [0.4, 0, 0.2, 1] }}>
            <__Icon class_name="size-3.5 opacity-55" name="chevron_right" />
          </motion.span>
        </motion.button>

        <AnimatePresence>
          {open ? (
            <motion.div
              animate={{ filter: "blur(0px)", opacity: 1, scale: 1, y: 0 }}
              aria-label={label}
              className={__styles.__panel}
              data-slot="dropdown-panel"
              exit={{ filter: "blur(3px)", opacity: 0, scale: 0.97, y: -3 }}
              initial={{ filter: "blur(3px)", opacity: 0, scale: 0.97, y: -3 }}
              role="listbox"
              transition={{ duration: 0.15, ease: [0.4, 0, 0.2, 1] }}
            >
              {options.map((option) => {

                const selected = option.value === value;

                return (

                  <motion.button
                    aria-selected={selected}
                    className={`${__styles.__option} ${selected ? "bg-white/[0.085] text-[#f4f4f5]" : "bg-transparent text-[#b7b8ba]"}`}
                    key={option.value}
                    onClick={() => select_option(option)}
                    role="option"
                    type="button"
                    whileHover={{ backgroundColor: selected ? "rgba(255,255,255,0.1)" : "rgba(255,255,255,0.055)", color: "#ffffff" }}
                    whileTap={{ scale: 0.985 }}
                  >
                    <span>{option.label}</span>
                    {selected ? <span aria-hidden="true" className="size-1.5 rounded-full bg-[#35d7b3] shadow-[0_0_8px_rgba(53,215,179,0.5)]" /> : null}
                  </motion.button>

                );

              })}
            </motion.div>
          ) : null}
        </AnimatePresence>
      </div>
    </div>

  );

}
