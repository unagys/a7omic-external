import {
  RiArrowDownSLine,
  RiCheckLine,
  RiCheckboxCircleLine,
  RiCloseLine,
  RiErrorWarningLine,
  RiInformationLine,
  RiKeyboardBoxLine,
  type RemixiconComponentType,
} from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent as react_keyboard_event, type PointerEvent as react_pointer_event } from "react";
import { createPortal } from "react-dom";

import { format_key_code, get_key_code, get_mouse_code } from "../lib/__keybind";
import { __CentralIcon } from "./__central_icon";

type button_props = {

  disabled?: boolean;
  icon?: RemixiconComponentType;
  label: string;
  on_click?: () => void;
  tone?: "danger" | "default";

};

type color_picker_props = {

  disabled?: boolean;
  label: string;
  on_change: (value: string) => void;
  swatch_only?: boolean;
  value: string;

};

type hsv_color = readonly [number, number, number];

type keybind_props<value_type extends number | string> = {

  disabled?: boolean;
  label: string;
  on_change: (value: value_type) => void;
  value: value_type;

};

type menu_position = {

  above: boolean;
  max_height: number;
  x: number;
  y: number;

};

type notice_props = {

  description: string;
  on_close: () => void;
  title: string;
  tone?: "info" | "success" | "warning";

};

type notify_props = {

  checked: boolean;
  disabled?: boolean;
  label: string;
  on_change: (checked: boolean) => void;

};

type select_props = {

  disabled?: boolean;
  disabled_options?: readonly string[];
  label: string;
  on_change?: (value: string) => void;
  option_descriptions?: Readonly<Record<string, string>>;
  option_reasons?: Readonly<Record<string, string>>;
  options?: readonly string[];
  size?: "md" | "sm";
  value?: string;

};

const __select_menu_width = 218;

type slider_props = {

  disabled?: boolean;
  label: string;
  max?: number;
  min?: number;
  on_change: (value: number) => void;
  step?: number;
  suffix?: string;
  value: number;

};

type toggle_props = {

  checked: boolean;
  disabled?: boolean;
  label: string;
  on_change: (checked: boolean) => void;

};

const __notice_icons = {

  info: RiInformationLine,
  success: RiCheckboxCircleLine,
  warning: RiErrorWarningLine,

} as const;

const __color_presets = [

  "#478AF7",
  "#35D7B3",
  "#A77BFF",
  "#E16F9D",
  "#E66B61",
  "#E5AC55",
  "#F2F2F2",
  "#787A7E",

] as const;

const __notice_tones = {

  info: "text-[#78a4fb]",
  success: "text-[#57c786]",
  warning: "text-[#d9aa62]",

} as const;

function format_key(event: KeyboardEvent) {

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

function get_menu_position(button: HTMLButtonElement | null) {

  const __rect = button?.getBoundingClientRect();

  if (!__rect) return null;

  const __edge       = 16;
  const __gap        = 4;
  const __menu_max   = 196;
  const __below      = Math.max(0, window.innerHeight - __rect.bottom - __gap - __edge);
  const __above      = Math.max(0, __rect.top - __gap - __edge);
  const __open_above = __below < Math.min(__menu_max, 160) && __above > __below;
  const __room       = __open_above ? __above : __below;
  const __max_x      = Math.max(__edge, window.innerWidth - __select_menu_width - __edge);

  return {

    above: __open_above,
    max_height: Math.min(__menu_max, __room),
    x: Math.min(Math.max(__edge, __rect.right - __select_menu_width), __max_x),
    y: __open_above ? window.innerHeight - __rect.top + __gap : __rect.bottom + __gap,

  };

}

function normalize_hex(value: string) {

  const __raw = value.trim().replace(/^#/, "").toUpperCase();

  if (/^[0-9A-F]{3}$/.test(__raw)) return `#${__raw.split("").map((character) => character.repeat(2)).join("")}`;
  if (/^[0-9A-F]{6}$/.test(__raw)) return `#${__raw}`;

  return null;

}

function hex_to_hsv(value: string): hsv_color {

  const __hex        = normalize_hex(value) ?? "#478AF7";
  const __red        = Number.parseInt(__hex.slice(1, 3), 16) / 255;
  const __green      = Number.parseInt(__hex.slice(3, 5), 16) / 255;
  const __blue       = Number.parseInt(__hex.slice(5, 7), 16) / 255;
  const __max        = Math.max(__red, __green, __blue);
  const __min        = Math.min(__red, __green, __blue);
  const __difference = __max - __min;
  let __hue          = 0;

  if (__difference !== 0) {

    if (__max === __red) __hue = 60 * (((__green - __blue) / __difference) % 6);
    else if (__max === __green) __hue = 60 * (((__blue - __red) / __difference) + 2);
    else __hue = 60 * (((__red - __green) / __difference) + 4);

  }

  if (__hue < 0) __hue += 360;

  return [__hue, __max === 0 ? 0 : (__difference / __max) * 100, __max * 100];

}

function hsv_to_hex(hue: number, saturation: number, brightness: number) {

  const __chroma      = (brightness / 100) * (saturation / 100);
  const __hue_section = hue / 60;
  const __secondary   = __chroma * (1 - Math.abs((__hue_section % 2) - 1));
  const __match       = brightness / 100 - __chroma;
  let __red           = 0;
  let __green         = 0;
  let __blue          = 0;

  if (__hue_section < 1) [__red, __green, __blue] = [__chroma, __secondary, 0];
  else if (__hue_section < 2) [__red, __green, __blue] = [__secondary, __chroma, 0];
  else if (__hue_section < 3) [__red, __green, __blue] = [0, __chroma, __secondary];
  else if (__hue_section < 4) [__red, __green, __blue] = [0, __secondary, __chroma];
  else if (__hue_section < 5) [__red, __green, __blue] = [__secondary, 0, __chroma];
  else [__red, __green, __blue] = [__chroma, 0, __secondary];

  return `#${[__red, __green, __blue].map((channel) => Math.round((channel + __match) * 255).toString(16).padStart(2, "0")).join("").toUpperCase()}`;

}

function get_picker_position(button: HTMLButtonElement | null, panel: HTMLDivElement | null) {

  const __rect         = button?.getBoundingClientRect();
  const __panel_height = panel?.offsetHeight ?? 0;

  if (!__rect) return { above: false, x: 0, y: 0 };

  const __below = __rect.bottom + 4;
  const __above = Math.max(16, __rect.top - __panel_height - 4);
  const __x     = Math.min(Math.max(16, __rect.right - 266), Math.max(16, window.innerWidth - 282));
  const above   = __panel_height > 0 && __below + __panel_height > window.innerHeight - 16;

  return { above, x: __x, y: above ? __above : __below };

}

/**begin settings button */
export function __SettingsButton({ disabled = false, icon: __ButtonIcon, label, on_click, tone = "default" }: button_props) {

  const __reduced_motion = useReducedMotion();
  const __tone            = tone === "danger" ? "text-[#e77777]" : "text-settings-text-primary";

  return (

    <motion.button
      className={`flex h-8 items-center gap-1 rounded-lg border border-settings-border bg-settings-primary px-2 py-1.5 text-[14px] leading-5 font-medium outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"} ${__tone}`}
      disabled={disabled}
      onClick={on_click}
      transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
      type="button"
      whileHover={{ backgroundColor: "lab(27.036% 0 0)", borderColor: "lab(48.496% 0 0)" }}
      whileTap={{ scale: __reduced_motion ? 1 : 0.98 }}
    >
      {__ButtonIcon && <__ButtonIcon aria-hidden="true" className="size-4" />}
      <span>{label}</span>
    </motion.button>

  );

}

/**begin settings toggle */
export function __SettingsToggle({ checked, disabled = false, label, on_change }: toggle_props) {

  const __reduced_motion = useReducedMotion();

  return (

    <motion.button
      aria-checked={checked}
      aria-disabled={disabled}
      aria-label={label}
      className={`relative h-6 w-[42px] overflow-hidden rounded-full border-0 bg-settings-tertiary p-[3px] shadow-[inset_0_1.5px_0_rgba(255,255,255,0.03)] outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] focus-visible:ring-offset-2 focus-visible:ring-offset-settings-secondary ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"}`}
      disabled={disabled}
      onClick={() => on_change(!checked)}
      role="switch"
      type="button"
      whileTap={{ scale: __reduced_motion ? 1 : 0.96 }}
    >
      <motion.span animate={{ opacity: checked ? 1 : 0 }} className="absolute inset-0 rounded-full bg-settings-accent-500 shadow-[inset_0_1.5px_0_rgba(255,255,255,0.18)]" initial={false} transition={{ duration: __reduced_motion ? 0 : 0.18, ease: "easeOut" }} />
      <motion.span animate={{ x: checked ? 18 : 0 }} className="relative block size-[18px] rounded-full bg-white shadow-[0_3px_3px_rgba(0,0,0,0.03),0_0.75px_0_rgba(0,0,0,0.05)]" transition={__reduced_motion ? { duration: 0 } : { damping: 23, mass: 0.55, stiffness: 430, type: "spring" }} />
    </motion.button>

  );

}

/**begin settings select */
export function __SettingsSelect({ disabled = false, disabled_options = [], label, on_change, option_descriptions = {}, option_reasons = {}, options = [label, "Automatic", "Disabled"], size = "sm", value }: select_props) {

  const [open, set_open]                 = useState(false);
  const [uncontrolled, set_uncontrolled] = useState(value ?? label);
  const [position, set_position]         = useState<menu_position | null>(null);
  const __selected                       = value ?? uncontrolled;
  const __button_ref                     = useRef<HTMLButtonElement>(null);
  const __menu_ref                       = useRef<HTMLDivElement>(null);
  const __reduced_motion                 = useReducedMotion();
  const __size                           = size === "md" ? "h-[38px] rounded-[10px] px-2.5 py-2" : "h-8 rounded-lg px-2 py-1.5";

  function update_position() {

    const __position = get_menu_position(__button_ref.current);

    if (__position) set_position(__position);

  }

  function toggle_menu() {

    if (open) {

      set_open(false);
      return;

    }

    const __position = get_menu_position(__button_ref.current);

    if (!__position) return;

    set_position(__position);
    set_open(true);

  }

  useLayoutEffect(() => {

    if (open) update_position();

  }, [open]);

  useEffect(() => {

    if (!open) return;

    function handle_resize() {

      update_position();

    }

    function handle_pointer(event: PointerEvent) {

      const __target = event.target as Node;

      if (__button_ref.current?.contains(__target) || __menu_ref.current?.contains(__target)) return;

      set_open(false);

    }

    window.addEventListener("resize", handle_resize);
    window.addEventListener("scroll", handle_resize, true);
    document.addEventListener("pointerdown", handle_pointer);

    return () => {

      window.removeEventListener("resize", handle_resize);
      window.removeEventListener("scroll", handle_resize, true);
      document.removeEventListener("pointerdown", handle_pointer);

    };

  }, [open]);

  return (

    <>
      <motion.button
        aria-expanded={open}
        aria-label={label}
        className={`flex items-center gap-1 border border-settings-border bg-settings-primary font-sans text-[14px] leading-5 font-medium text-settings-text-primary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"} ${__size}`}
        disabled={disabled}
        onClick={toggle_menu}
        ref={__button_ref}
        transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
        type="button"
        whileHover={{ backgroundColor: "lab(27.036% 0 0)", borderColor: "lab(48.496% 0 0)" }}
        whileTap={{ scale: __reduced_motion ? 1 : 0.98 }}
      >
        <span>{__selected}</span>
        <motion.span animate={{ rotate: open ? 180 : 0 }} aria-hidden="true" className="grid size-4 place-items-center text-settings-text-secondary" transition={{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }}><RiArrowDownSLine className="size-4" /></motion.span>
      </motion.button>
      {createPortal(

        <AnimatePresence>
          {open && position && (

            <motion.div
              animate={{ opacity: 1, scale: 1, y: 0, transition: { duration: __reduced_motion ? 0 : 0.22, ease: [0.22, 1, 0.36, 1] } }}
              aria-label={`${label} options`}
              className={`fixed z-[120] w-[218px] max-w-[calc(100vw-32px)] overflow-y-auto overscroll-contain rounded-[14px] border-0 bg-[#242424] p-[3px] font-sans shadow-[0_12px_30px_rgba(0,0,0,0.3)] ring-1 ring-[rgba(255,255,255,0.08)] [-ms-overflow-style:none] [scrollbar-width:none] [&::-webkit-scrollbar]:hidden ${position.above ? "origin-bottom-right" : "origin-top-right"}`}
              exit={{ opacity: 0, scale: __reduced_motion ? 1 : 0.99, y: __reduced_motion ? 0 : position.above ? 2 : -2, transition: { duration: __reduced_motion ? 0 : 0.13, ease: [0.4, 0, 0.2, 1] } }}
              initial={{ opacity: 0, scale: __reduced_motion ? 1 : 0.97, y: __reduced_motion ? 0 : position.above ? 5 : -5 }}
              ref={__menu_ref}
              role="listbox"
              style={{ bottom: position.above ? position.y : undefined, left: position.x, maxHeight: position.max_height, top: position.above ? undefined : position.y }}
            >
              <div className="flex w-full flex-col">
                {options.map((option) => {

                  const __active          = __selected === option;
                  const __description     = option_reasons[option] ?? option_descriptions[option];
                  const __option_disabled = disabled_options.includes(option);

                  return (

                    <motion.button
                      aria-disabled={__option_disabled}
                      aria-label={option}
                      aria-selected={__active}
                      className={`flex w-full items-center justify-between gap-1.5 rounded-[11px] border-0 bg-transparent px-[7px] text-left text-[#f5f5f5] ${__description ? "h-auto py-1.5" : "min-h-7 py-0.5"} ${__option_disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"}`}
                      disabled={__option_disabled}
                      {...(!__option_disabled ? { whileHover: { backgroundColor: "rgba(255,255,255,0.055)" } } : {})}
                      key={option}
                      onClick={() => {

                        set_uncontrolled(option);
                        on_change?.(option);
                        set_open(false);

                      }}
                      role="option"
                      title={option_reasons[option]}
                      type="button"
                    >
                      <span className="flex min-w-0 flex-col">
                        <span className="text-[13px] leading-4 font-normal">{option}</span>
                        {__description && <span className="text-[12px] leading-[15px] font-normal text-[#b2b2b2]">{__description}</span>}
                      </span>
                      {__active && <RiCheckLine aria-hidden="true" className="size-3 shrink-0 text-[#f5f5f5]" />}
                    </motion.button>

                  );

                })}
              </div>
            </motion.div>

          )}
        </AnimatePresence>,
        document.body,

      )}
    </>

  );

}

/**begin settings color picker */
export function __SettingsColorPicker({ disabled = false, label, on_change, swatch_only = false, value }: color_picker_props) {

  const __value                               = normalize_hex(value) ?? "#478AF7";
  const [draft, set_draft]                    = useState(__value);
  const [open, set_open]                      = useState(false);
  const [position, set_position]              = useState({ above: false, x: 0, y: 0 });
  const __button_ref                          = useRef<HTMLButtonElement>(null);
  const __panel_ref                           = useRef<HTMLDivElement>(null);
  const __reduced_motion                      = useReducedMotion();
  const [__hue, __saturation, __value_amount] = hex_to_hsv(__value);
  const __pure_hue                            = hsv_to_hex(__hue, 100, 100);

  function update_position() {

    set_position(get_picker_position(__button_ref.current, __panel_ref.current));

  }

  useLayoutEffect(() => {

    if (!open) return;

    update_position();
    __panel_ref.current?.focus({ preventScroll: true });

  }, [open]);

  useEffect(() => {

    set_draft(__value);

  }, [__value]);

  useEffect(() => {

    if (disabled) set_open(false);

  }, [disabled]);

  useEffect(() => {

    if (!open) return;

    function handle_resize() {

      update_position();

    }

    function handle_pointer(event: PointerEvent) {

      const __target = event.target as Node;

      if (__button_ref.current?.contains(__target) || __panel_ref.current?.contains(__target)) return;

      set_open(false);

    }

    function handle_key(event: KeyboardEvent) {

      if (event.key !== "Escape") return;

      event.preventDefault();
      set_open(false);
      __button_ref.current?.focus();

    }

    window.addEventListener("resize", handle_resize);
    window.addEventListener("scroll", handle_resize, true);
    document.addEventListener("pointerdown", handle_pointer);
    document.addEventListener("keydown", handle_key);

    return () => {

      window.removeEventListener("resize", handle_resize);
      window.removeEventListener("scroll", handle_resize, true);
      document.removeEventListener("pointerdown", handle_pointer);
      document.removeEventListener("keydown", handle_key);

    };

  }, [open]);

  function update_field(event: react_pointer_event<HTMLButtonElement>) {

    const __bounds     = event.currentTarget.getBoundingClientRect();
    const __next_x     = Math.min(1, Math.max(0, (event.clientX - __bounds.left) / __bounds.width));
    const __next_y     = Math.min(1, Math.max(0, (event.clientY - __bounds.top) / __bounds.height));
    const __next_color = hsv_to_hex(__hue, __next_x * 100, (1 - __next_y) * 100);

    on_change(__next_color);

  }

  function start_field(event: react_pointer_event<HTMLButtonElement>) {

    event.currentTarget.setPointerCapture(event.pointerId);
    update_field(event);

  }

  function move_field(event: react_pointer_event<HTMLButtonElement>) {

    if (event.currentTarget.hasPointerCapture(event.pointerId)) update_field(event);

  }

  function stop_field(event: react_pointer_event<HTMLButtonElement>) {

    if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);

  }

  function move_field_with_key(event: react_keyboard_event<HTMLButtonElement>) {

    const __step            = event.shiftKey ? 10 : 1;
    let __next_saturation   = __saturation;
    let __next_value_amount = __value_amount;

    if (event.key === "ArrowLeft") __next_saturation -= __step;
    else if (event.key === "ArrowRight") __next_saturation += __step;
    else if (event.key === "ArrowDown") __next_value_amount -= __step;
    else if (event.key === "ArrowUp") __next_value_amount += __step;
    else return;

    event.preventDefault();
    on_change(hsv_to_hex(
      __hue,
      Math.min(100, Math.max(0, __next_saturation)),
      Math.min(100, Math.max(0, __next_value_amount)),
    ));

  }

  function commit_hex() {

    const __next = normalize_hex(draft);

    if (__next) {

      set_draft(__next);
      on_change(__next);
      return;

    }

    set_draft(__value);

  }

  return (

    <>
      <motion.button
        aria-expanded={open}
        aria-haspopup="dialog"
        aria-label={`${label}: ${__value}`}
        className={`${swatch_only ? "grid size-8 place-items-center p-0" : "flex h-8 items-center gap-1.5 px-2 py-1.5"} rounded-lg border border-settings-border bg-settings-primary text-[13px] leading-[18px] font-medium text-settings-text-primary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"}`}
        disabled={disabled}
        onClick={() => set_open(!open)}
        ref={__button_ref}
        transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
        type="button"
        whileHover={{ backgroundColor: "lab(27.036% 0 0)", borderColor: "lab(48.496% 0 0)" }}
        whileTap={{ scale: __reduced_motion ? 1 : 0.98 }}
      >
        <motion.span animate={{ backgroundColor: __value }} aria-hidden="true" className={`${swatch_only ? "size-5" : "size-4"} rounded-[5px] border border-white/20 shadow-[inset_0_1px_0_rgba(255,255,255,0.22),0_1px_3px_rgba(0,0,0,0.36)]`} transition={{ duration: __reduced_motion ? 0 : 0.15, ease: "easeOut" }} />
        {!swatch_only ? <span className="tabular-nums">{__value}</span> : null}
        {!swatch_only ? <RiArrowDownSLine aria-hidden="true" className="size-4 text-settings-text-secondary" /> : null}
      </motion.button>
      {createPortal(

        <AnimatePresence initial={false}>
          {open && (

            <motion.div
              animate={{ filter: "blur(0px)", opacity: 1, scale: 1, x: position.x, y: position.y }}
              aria-label={`${label} picker`}
              className={`fixed top-0 left-0 z-[120] w-[266px] max-w-[calc(100vw-32px)] rounded-2xl border border-settings-border bg-settings-primary p-2.5 shadow-[0_1px_1px_rgba(0,0,0,0.14),0_8px_28px_rgba(0,0,0,0.34)] outline-none ${position.above ? "origin-bottom-right" : "origin-top-right"}`}
              exit={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, scale: __reduced_motion ? 1 : 0.96, x: position.x, y: position.y + (position.above ? 3 : -3) }}
              initial={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, scale: __reduced_motion ? 1 : 0.96, x: position.x, y: position.y + (position.above ? 3 : -3) }}
              ref={__panel_ref}
              role="dialog"
              tabIndex={-1}
              transition={{ duration: __reduced_motion ? 0 : 0.16, ease: [0.32, 0.72, 0, 1] }}
            >
              <motion.button
                animate={{ backgroundColor: __pure_hue }}
                aria-keyshortcuts="ArrowUp ArrowDown ArrowLeft ArrowRight"
                aria-label={`${label} saturation and brightness`}
                className="relative block h-[124px] w-full cursor-crosshair touch-none overflow-hidden rounded-xl border-0 p-0 outline-none focus-visible:opacity-90"
                onKeyDown={move_field_with_key}
                onPointerCancel={stop_field}
                onPointerDown={start_field}
                onPointerMove={move_field}
                onPointerUp={stop_field}
                type="button"
              >
                <span aria-hidden="true" className="absolute inset-0 bg-[linear-gradient(to_right,#fff,transparent)]" />
                <span aria-hidden="true" className="absolute inset-0 bg-[linear-gradient(to_bottom,transparent,#000)]" />
                <motion.span
                  animate={{ left: `${__saturation}%`, top: `${100 - __value_amount}%` }}
                  aria-hidden="true"
                  className="pointer-events-none absolute size-3.5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white bg-transparent shadow-[0_1px_5px_rgba(0,0,0,0.8)]"
                  transition={{ duration: __reduced_motion ? 0 : 0.1, ease: "easeOut" }}
                />
                <span className="sr-only">{Math.round(__saturation)}% saturation, {Math.round(__value_amount)}% brightness</span>
              </motion.button>

              <div className="relative mt-2 h-6">
                <span aria-hidden="true" className="absolute inset-x-0 top-1/2 h-2.5 -translate-y-1/2 rounded-full border border-white/10 bg-[linear-gradient(to_right,#f00,#ff0,#0f0,#0ff,#00f,#f0f,#f00)] shadow-[inset_0_1px_2px_rgba(0,0,0,0.34)]" />
                <motion.span animate={{ left: `${(__hue / 360) * 100}%` }} aria-hidden="true" className="pointer-events-none absolute top-1/2 size-4 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white bg-transparent shadow-[0_1px_5px_rgba(0,0,0,0.68)]" transition={{ duration: __reduced_motion ? 0 : 0.1, ease: "easeOut" }} />
                <input aria-label={`${label} hue`} className="absolute inset-0 size-full cursor-pointer appearance-none opacity-0" max={360} min={0} onChange={(event) => on_change(hsv_to_hex(event.currentTarget.valueAsNumber, __saturation, __value_amount))} type="range" value={__hue} />
              </div>

              <div className="mt-2 flex items-center gap-2">
                <motion.span animate={{ backgroundColor: __value }} aria-hidden="true" className="size-8 shrink-0 rounded-lg border border-white/10 shadow-[inset_0_1px_0_rgba(255,255,255,0.22)]" transition={{ duration: __reduced_motion ? 0 : 0.15, ease: "easeOut" }} />
                <label className="flex h-8 min-w-0 flex-1 items-center rounded-lg border border-settings-border bg-settings-secondary px-2 outline-none focus-within:ring-2 focus-within:ring-[#478af7]">
                  <span className="text-[11px] leading-4 font-medium text-settings-text-tertiary">HEX</span>
                  <input
                    aria-label={`${label} hex value`}
                    className="h-full min-w-0 flex-1 border-0 bg-transparent px-2 text-[13px] leading-[18px] font-medium tabular-nums text-settings-text-primary uppercase outline-none"
                    maxLength={7}
                    onBlur={commit_hex}
                    onChange={(event) => set_draft(event.currentTarget.value)}
                    onKeyDown={(event) => {

                      if (event.key === "Enter") commit_hex();

                    }}
                    spellCheck={false}
                    value={draft}
                  />
                </label>
              </div>

              <div className="mt-2 grid grid-cols-8 gap-1.5" role="group" aria-label={`${label} presets`}>
                {__color_presets.map((preset) => (

                  <motion.button
                    animate={{ backgroundColor: preset }}
                    aria-label={`Use color ${preset}`}
                    className="aspect-square w-full cursor-pointer rounded-full border-0 p-0 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-white/85"
                    key={preset}
                    onClick={() => on_change(preset)}
                    type="button"
                    whileHover={{ scale: __reduced_motion ? 1 : 1.06 }}
                    whileTap={{ scale: __reduced_motion ? 1 : 0.94 }}
                  />

                ))}
              </div>
            </motion.div>

          )}
        </AnimatePresence>,
        document.body,

      )}
    </>

  );

}

/**begin settings keybind */
export function __SettingsKeybind<value_type extends number | string>({ disabled = false, label, on_change, value }: keybind_props<value_type>) {

  const [listening, set_listening] = useState(false);
  const __reduced_motion           = useReducedMotion();
  const __bound                    = typeof value === "number" ? value !== 0 : !["", "None", "Unbound"].includes(value);

  useEffect(() => {

    if (!listening || disabled) return;

    function handle_keydown(event: KeyboardEvent) {

      event.preventDefault();

      if (event.key === "Escape") {

        set_listening(false);
        return;

      }

      const __key = (typeof value === "number" ? get_key_code(event) : format_key(event)) as value_type;

      if (!__key) return;

      on_change(__key);
      set_listening(false);

    }

    function handle_pointer(event: MouseEvent) {

      const __code = get_mouse_code(event.button);

      if (!__code) return;

      event.preventDefault();
      on_change((typeof value === "number" ? __code : `Mouse${event.button + 1}`) as value_type);
      set_listening(false);

    }

    window.addEventListener("keydown", handle_keydown);
    window.addEventListener("mousedown", handle_pointer, true);

    return () => {

      window.removeEventListener("keydown", handle_keydown);
      window.removeEventListener("mousedown", handle_pointer, true);

    };

  }, [disabled, listening, on_change, value]);

  const __value = typeof value === "number" ? format_key_code(value) : value;

  function clear_keybind() {

    on_change((typeof value === "number" ? 0 : "None") as value_type);
    set_listening(false);

  }

  return (

    <div className="flex h-8 items-stretch">
      <motion.button
        aria-label={`${label}: ${listening ? "press a shortcut" : __value}`}
        className={`flex min-w-0 items-center gap-1.5 border bg-settings-primary px-2 text-[13px] leading-[18px] font-medium outline-none focus-visible:z-10 focus-visible:ring-2 focus-visible:ring-[#478af7] ${__bound && !listening ? "rounded-l-lg border-r-0" : "rounded-lg"} ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"} ${listening ? "border-[#5790f7] text-settings-text-primary ring-1 ring-[#5790f7]/35" : "border-settings-border text-settings-text-secondary"}`}
        disabled={disabled}
        onClick={() => set_listening(true)}
        transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
        type="button"
        whileHover={{ backgroundColor: "lab(27.036% 0 0)", borderColor: "lab(48.496% 0 0)", color: "lab(98.26% 0 0)" }}
        whileTap={{ scale: __reduced_motion ? 1 : 0.98 }}
      >
        <RiKeyboardBoxLine aria-hidden="true" className="size-4" />
        <AnimatePresence initial={false} mode="wait">
          <motion.span animate={{ filter: "blur(0px)", opacity: 1, y: 0 }} exit={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, y: __reduced_motion ? 0 : -3 }} initial={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, y: __reduced_motion ? 0 : 3 }} key={listening ? "listening" : __value} transition={{ duration: __reduced_motion ? 0 : 0.15, ease: "easeOut" }}>
            {listening ? "Press keys…" : __value}
          </motion.span>
        </AnimatePresence>
      </motion.button>
      {__bound && !listening ? (

        <motion.button
          aria-label={`Clear ${label}`}
          className={`grid w-7 place-items-center rounded-r-lg border border-settings-border bg-settings-primary p-0 text-settings-text-tertiary outline-none focus-visible:z-10 focus-visible:ring-2 focus-visible:ring-[#478af7] ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"}`}
          disabled={disabled}
          onClick={clear_keybind}
          title="Remove keybind"
          transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
          type="button"
          whileHover={{ backgroundColor: "lab(27.036% 0 0)", borderColor: "lab(48.496% 0 0)", color: "lab(98.26% 0 0)" }}
          whileTap={{ scale: __reduced_motion ? 1 : 0.96 }}
        >
          <RiCloseLine aria-hidden="true" className="size-3.5" />
        </motion.button>

      ) : null}
    </div>

  );

}

/**begin settings notify */
export function __SettingsNotify({ checked, disabled = false, label, on_change }: notify_props) {

  const __reduced_motion = useReducedMotion();

  return (

    <motion.button
      animate={{

        backgroundColor: checked ? "rgba(71,138,247,0.16)" : "lab(23.519% 0 0)",
        borderColor: checked ? "rgba(87,144,247,0.48)" : "lab(33.01% 0 0)",
        color: checked ? "rgb(120,164,251)" : "lab(71.411% 0 0)",

      }}
      aria-label={label}
      aria-pressed={checked}
      className={`grid size-8 place-items-center rounded-lg border p-0 outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"}`}
      disabled={disabled}
      initial={false}
      onClick={() => on_change(!checked)}
      title={checked ? "Disable shortcut notification" : "Enable shortcut notification"}
      transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
      type="button"
      whileHover={{ borderColor: "lab(48.496% 0 0)", color: "lab(98.26% 0 0)" }}
      whileTap={{ scale: __reduced_motion ? 1 : 0.96 }}
    >
      <__CentralIcon class_name={`size-4 ${checked ? "opacity-100" : "opacity-55"}`} icon_name={checked ? "bell" : "bell-off"} />
    </motion.button>

  );

}

/**begin settings slider */
export function __SettingsSlider({ disabled = false, label, max = 100, min = 0, on_change, step = 1, suffix = "%", value }: slider_props) {

  const __reduced_motion = useReducedMotion();
  const __progress       = Math.min(100, Math.max(0, ((value - min) / (max - min)) * 100));

  return (

    <div className={`flex items-center gap-2.5 ${disabled ? "opacity-40" : ""}`}>
      <div className="relative h-6 w-[142px]">
        <span className="absolute top-1/2 right-0 left-0 h-1.5 -translate-y-1/2 overflow-hidden rounded-full bg-settings-tertiary">
          <motion.span animate={{ width: `${__progress}%` }} className="block h-full rounded-full bg-settings-accent-500" transition={{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }} />
        </span>
        <motion.span animate={{ left: `${__progress}%` }} className="pointer-events-none absolute top-1/2 size-4 -translate-x-1/2 -translate-y-1/2 rounded-full border border-white/25 bg-white shadow-[0_1px_4px_rgba(0,0,0,0.35)]" transition={{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }} />
        <input aria-label={label} className={`absolute inset-0 size-full opacity-0 ${disabled ? "cursor-not-allowed" : "cursor-pointer"}`} disabled={disabled} max={max} min={min} onChange={(event) => on_change(Number(event.target.value))} step={step} type="range" value={value} />
      </div>
      <output className="w-10 text-right text-[13px] leading-[18px] tabular-nums text-settings-text-secondary">{value}{suffix}</output>
    </div>

  );

}

/**begin settings notice */
export function __SettingsNotice({ description, on_close, title, tone = "info" }: notice_props) {

  const __NoticeIcon     = __notice_icons[tone];
  const __reduced_motion = useReducedMotion();

  return (

    <motion.div animate={{ filter: "blur(0px)", opacity: 1, y: 0 }} aria-label={title} className="flex min-h-[58px] items-center gap-3 rounded-2xl border border-settings-separator bg-settings-secondary py-2.5 pr-2.5 pl-3" exit={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, y: __reduced_motion ? 0 : -5 }} initial={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, y: __reduced_motion ? 0 : -5 }} role="status" transition={{ duration: __reduced_motion ? 0 : 0.22, ease: [0.22, 1, 0.36, 1] }}>
      <span className={`grid size-8 shrink-0 place-items-center rounded-[10px] bg-settings-tertiary ${__notice_tones[tone]}`}><__NoticeIcon aria-hidden="true" className="size-[18px]" /></span>
      <div className="min-w-0 flex-1">
        <p className="m-0 truncate text-[14px] leading-5 text-settings-text-primary">{title}</p>
        <p className="m-0 truncate text-[13px] leading-[18px] text-settings-text-secondary">{description}</p>
      </div>
      <motion.button aria-label={`Dismiss ${title}`} className="grid size-8 shrink-0 cursor-pointer place-items-center rounded-lg border-0 bg-transparent text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]" onClick={on_close} type="button" whileHover={{ backgroundColor: "lab(27.036% 0 0)", color: "lab(98.26% 0 0)" }} whileTap={{ scale: __reduced_motion ? 1 : 0.94 }}><RiCloseLine aria-hidden="true" className="size-4" /></motion.button>
    </motion.div>

  );

}
