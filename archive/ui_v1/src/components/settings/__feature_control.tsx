import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState, type ReactNode } from "react";

import __bell from "../../assets/icons/central-icons-reversed/bell.svg";
import __bell_off from "../../assets/icons/central-icons-reversed/bell-off.svg";
import __cmd_box from "../../assets/icons/central-icons-reversed/cmd-box.svg";
import { __Icon } from "../icons/__icon";
import { __SettingsToggle } from "./__settings_row";

export type feature_mode = "toggle" | "hold";

interface __feature_control_props {
  accessory?: ReactNode;
  checked: boolean;
  description?: string;
  keybind: number;
  label: string;
  mode: feature_mode;
  notify: boolean;
  on_change: (checked: boolean) => void;
  on_keybind_change: (keybind: number) => void;
  on_mode_change: (mode: feature_mode) => void;
  on_notify_change: (notify: boolean) => void;
}

const __key_names: Readonly<Record<number, string>> = {

  1: "LMB",
  2: "RMB",
  4: "MMB",
  5: "Mouse 4",
  6: "Mouse 5",
  9: "Tab",
  16: "Shift",
  17: "Ctrl",
  18: "Alt",
  27: "Escape",
  32: "Space",
  45: "Insert",

};

const __mode_labels: Readonly<Record<feature_mode, string>> = {

  hold: "Hold",
  toggle: "Toggle",

};

const __modes: readonly feature_mode[] = [

  "toggle",
  "hold",

] as const;

const __styles = {

  __control: "flex min-h-[64px] items-center justify-between gap-4 px-4 py-2.5",
  __controls: "flex flex-wrap items-center justify-end gap-2",
  __copy: "grid min-w-0 gap-[3px] pr-3",
  __description: "max-w-[330px] text-[11px] leading-[1.45] text-[#89898b]",
  __icon: "size-4 brightness-0 invert opacity-65",
  __icon_button: "grid size-8 shrink-0 cursor-pointer place-items-center rounded-[9px] border border-white/[0.075] bg-[#2c2c2e] shadow-[inset_0_1px_rgba(255,255,255,0.025)] outline-none focus-visible:ring-2 focus-visible:ring-[#3be0bc]/50",
  __keybind: "flex h-8 w-fit min-w-0 cursor-pointer items-center justify-center gap-1.5 rounded-[9px] border border-white/[0.075] bg-[#2c2c2e] px-2.5 text-[11px] font-medium text-[#e6e6e7] shadow-[inset_0_1px_rgba(255,255,255,0.025)] outline-none focus-visible:ring-2 focus-visible:ring-[#3be0bc]/50",
  __label: "min-w-0 text-[13px] font-medium leading-[17px] text-[#dededf]",
  __mode_option: "flex h-8 w-full cursor-pointer items-center justify-between rounded-[9px] border-0 px-2.5 text-left text-[11px] font-medium",
  __mode_panel: "absolute right-0 top-[calc(100%+5px)] z-[90] grid w-[112px] gap-1 rounded-[13px] border border-white/[0.085] bg-[#292a2b] p-1.5 shadow-[0_16px_38px_rgba(0,0,0,0.4),0_3px_10px_rgba(0,0,0,0.26),inset_0_1px_rgba(255,255,255,0.045)]",
  __mode_trigger: "flex h-8 min-w-[104px] cursor-pointer items-center justify-between gap-2 rounded-[9px] border border-white/[0.075] bg-[#2c2c2e] px-2.5 text-[11px] font-medium text-[#e6e6e7] shadow-[inset_0_1px_rgba(255,255,255,0.025)] outline-none focus-visible:ring-2 focus-visible:ring-[#3be0bc]/50",

} as const;

function get_key_name(key: number) {

  if (key === 0) return "None";

  if (key >= 112 && key <= 123) return `F${key - 111}`;

  return __key_names[key] ?? (key >= 65 && key <= 90 ? String.fromCharCode(key) : `Key ${key}`);

}

/**begin __feature_control */
export function __FeatureControl({ accessory, checked, description, keybind, label, mode, notify, on_change, on_keybind_change, on_mode_change, on_notify_change }: __feature_control_props) {

  const [mode_open, set_mode_open] = useState(false);
  const [waiting, set_waiting]     = useState(false);
  const mode_ref                   = useRef<HTMLDivElement>(null);

  useEffect(() => {

    if (!mode_open) return;

    function handle_pointer(event: PointerEvent) {

      if (!mode_ref.current?.contains(event.target as Node)) set_mode_open(false);

    }

    function handle_key(event: KeyboardEvent) {

      if (event.key === "Escape") set_mode_open(false);

    }

    document.addEventListener("pointerdown", handle_pointer);
    document.addEventListener("keydown", handle_key);

    return () => {

      document.removeEventListener("pointerdown", handle_pointer);
      document.removeEventListener("keydown", handle_key);

    };

  }, [mode_open]);

  useEffect(() => {

    if (!waiting) return;

    function handle_key(event: KeyboardEvent) {

      event.preventDefault();
      if (event.key === "Escape") {
        set_waiting(false);
        return;
      }

      on_keybind_change(event.keyCode);
      set_waiting(false);

    }

    function handle_mouse(event: MouseEvent) {

      event.preventDefault();
      const keys = [1, 4, 2, 5, 6] as const;
      const key  = keys[event.button];
      if (key !== undefined) {
        on_keybind_change(key);
        set_waiting(false);
      }

    }

    window.addEventListener("keydown", handle_key, true);
    window.addEventListener("mousedown", handle_mouse, true);

    return () => {

      window.removeEventListener("keydown", handle_key, true);
      window.removeEventListener("mousedown", handle_mouse, true);

    };

  }, [on_keybind_change, waiting]);

  function select_mode(next_mode: feature_mode) {

    on_mode_change(next_mode);
    set_mode_open(false);

  }

  return (

    <div className={__styles.__control}>
      <span className={__styles.__copy}>
        <span className={__styles.__label}>{label}</span>
        {description ? <span className={__styles.__description}>{description}</span> : null}
      </span>

      <span className={__styles.__controls} data-slot="toggle-controls">
        {accessory}
        <motion.button
          aria-label={`${notify ? "Disable" : "Enable"} ${label} notifications`}
          aria-pressed={notify}
          className={__styles.__icon_button}
          onClick={() => on_notify_change(!notify)}
          type="button"
          whileHover={{ backgroundColor: "rgba(255,255,255,0.075)" }}
          whileTap={{ scale: 0.95 }}
        >
          <img alt="" aria-hidden="true" className={`${__styles.__icon} ${notify ? "opacity-80" : "opacity-40"}`} draggable={false} src={notify ? __bell : __bell_off} />
        </motion.button>

        <div className={`relative ${mode_open ? "z-[80]" : "z-10"}`} ref={mode_ref}>
          <motion.button
            aria-expanded={mode_open}
            aria-haspopup="listbox"
            aria-label={`${label} activation mode: ${__mode_labels[mode]}`}
            className={__styles.__mode_trigger}
            onClick={() => set_mode_open((current) => !current)}
            type="button"
            whileTap={{ scale: 0.98 }}
          >
            <span>{__mode_labels[mode]}</span>
            <motion.span animate={{ rotate: mode_open ? -90 : 90 }} className="grid size-4 place-items-center" transition={{ duration: 0.15, ease: [0.4, 0, 0.2, 1] }}>
              <__Icon class_name="size-3.5 opacity-55" name="chevron_right" />
            </motion.span>
          </motion.button>

          <AnimatePresence>
            {mode_open ? (
              <motion.div
                animate={{ filter: "blur(0px)", opacity: 1, scale: 1, y: 0 }}
                aria-label={`${label} activation mode`}
                className={__styles.__mode_panel}
                exit={{ filter: "blur(3px)", opacity: 0, scale: 0.97, y: -3 }}
                initial={{ filter: "blur(3px)", opacity: 0, scale: 0.97, y: -3 }}
                role="listbox"
                transition={{ duration: 0.15, ease: [0.4, 0, 0.2, 1] }}
              >
                {__modes.map((next_mode) => {

                  const selected = next_mode === mode;

                  return (

                    <motion.button
                      aria-selected={selected}
                      className={`${__styles.__mode_option} ${selected ? "bg-white/[0.085] text-[#f4f4f5]" : "bg-transparent text-[#b7b8ba]"}`}
                      key={next_mode}
                      onClick={() => select_mode(next_mode)}
                      role="option"
                      type="button"
                      whileHover={{ backgroundColor: selected ? "rgba(255,255,255,0.1)" : "rgba(255,255,255,0.055)", color: "#ffffff" }}
                      whileTap={{ scale: 0.985 }}
                    >
                      <span>{__mode_labels[next_mode]}</span>
                      {selected ? <span aria-hidden="true" className="size-1.5 rounded-full bg-[#35d7b3] shadow-[0_0_8px_rgba(53,215,179,0.5)]" /> : null}
                    </motion.button>

                  );

                })}
              </motion.div>
            ) : null}
          </AnimatePresence>
        </div>

        <motion.button
          aria-label={`${label} keybind: ${waiting ? "Press a key" : get_key_name(keybind)}`}
          className={`${__styles.__keybind} ${waiting ? "border-amber-500/60 text-amber-300" : ""}`}
          onClick={() => set_waiting(true)}
          type="button"
          whileHover={{ backgroundColor: "rgba(255,255,255,0.075)" }}
          whileTap={{ scale: 0.97 }}
        >
          <img alt="" aria-hidden="true" className={__styles.__icon} data-slot="cmd-box-icon" draggable={false} src={__cmd_box} />
          <span>{waiting ? "Press a key" : get_key_name(keybind)}</span>
        </motion.button>

        <__SettingsToggle checked={checked} label={label} on_change={on_change} />
      </span>
    </div>

  );

}
