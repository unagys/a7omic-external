import {
  RiArrowLeftSLine,
  RiArrowDownSLine,
  RiCheckboxCircleLine,
  RiCloseLine,
  RiErrorWarningLine,
  RiInformationLine,
  RiKeyboardBoxLine,
  type RemixiconComponentType,
} from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent as react_keyboard_event, type PointerEvent as react_pointer_event, type ReactNode } from "react";
import { createPortal } from "react-dom";

import { format_key_code, get_key_code, get_mouse_code } from "../lib/__keybind";
import type { icon_style } from "../lib/__icon_services";
import { __CentralIcon } from "./__central_icon";

type button_props = {

  animated_text_weight?: "inherit" | "normal";
  aria_label?: string;
  disabled?: boolean;
  icon?: RemixiconComponentType;
  label: string;
  on_click?: () => void;
  pill?: boolean;
  press_scale?: number;
  shape?: control_shape;
  text_prefix?: string;
  text_suffix?: string;
  tone?: "danger" | "default" | "primary" | "success";

};

type color_picker_props = {

  disabled?: boolean;
  label: string;
  on_change: (value: string) => void;
  swatch_only?: boolean;
  value: string;

};

type collapsible_controls_props = {

  checked?: boolean;
  children: ReactNode;
  disabled?: boolean;
  label: string;
  on_change?: (checked: boolean) => void;

};

type control_shape = "default" | "end" | "middle" | "single" | "start";

type hsv_color = readonly [number, number, number];

type keybind_props<value_type extends number | string> = {

  disabled?: boolean;
  label: string;
  on_change: (value: value_type) => void;
  pill?: boolean;
  shape?: control_shape;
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
  pill?: boolean;
  shape?: control_shape;

};

type select_props = {

  appearance?: "default" | "icon";
  context_position?: { x: number; y: number };
  disabled?: boolean;
  disabled_options?: readonly string[];
  full_width?: boolean;
  icon_name?: string;
  icon_style?: icon_style;
  label: string;
  on_change?: (value: string) => void;
  on_close?: () => void;
  option_descriptions?: Readonly<Record<string, string>>;
  option_icon_style?: icon_style;
  option_icons?: Readonly<Record<string, string>>;
  option_images?: Readonly<Record<string, string>>;
  option_reasons?: Readonly<Record<string, string>>;
  options?: readonly string[];
  pill?: boolean;
  shape?: control_shape;
  size?: "md" | "sm";
  value?: string;

};

const __select_menu_width = 218;

type slider_props = {

  disabled?: boolean;
  fixed_decimals?: number;
  label: string;
  max?: number;
  min?: number;
  on_change: (value: number) => void;
  step?: number;
  suffix?: string;
  value: number;

};

function control_shape_class(shape: control_shape, fallback: string) {

  if (shape === "single") return "rounded-full";
  if (shape === "start") return "rounded-l-full rounded-r-[10px]";
  if (shape === "middle") return "rounded-md";
  if (shape === "end") return "rounded-l-[10px] rounded-r-full";

  return fallback;

}

export type settings_range_value = readonly [number, number];

type range_slider_props = Omit<slider_props, "on_change" | "value"> & {

  on_change: (value: settings_range_value) => void;
  value: settings_range_value;

};

type toggle_props = {

  checked: boolean;
  disabled?: boolean;
  label: string;
  on_change: (checked: boolean) => void;

};

type text_input_props = {

  disabled?: boolean;
  input_mode?: "numeric" | "text";
  label: string;
  max_length?: number;
  on_change: (value: string) => void;
  placeholder?: string;
  value: string;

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

/**begin collapsible binding controls */
export function __SettingsCollapsibleControls({ checked, children, disabled = false, label, on_change }: collapsible_controls_props) {

  const [expanded, set_expanded] = useState(false);
  const __reduced_motion         = useReducedMotion();

  return (

    <div aria-label={`${label} binding controls`} className="flex items-center justify-end gap-2.5">
      <motion.button
        animate={{ color: expanded ? "var(--color-settings-text-primary)" : "var(--color-settings-text-secondary)" }}
        aria-expanded={expanded}
        aria-label={`${label} keybind settings`}
        className={`grid size-5 shrink-0 place-items-center border-0 bg-transparent p-0 outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"}`}
        disabled={disabled}
        onClick={() => set_expanded((current) => !current)}
        title="Show keybind settings"
        transition={{ duration: __reduced_motion ? 0 : 0.14, ease: "easeOut" }}
        type="button"
        {...(disabled ? {} : {

          whileHover: { color: "var(--color-settings-text-primary)" },
          whileTap: { scale: __reduced_motion ? 1 : 0.88 },

        })}
      >
        <motion.span animate={{ rotate: expanded ? 180 : 0 }} className="grid place-items-center" transition={{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}>
          <RiArrowLeftSLine aria-hidden="true" className="size-5" />
        </motion.span>
      </motion.button>

      <AnimatePresence initial={false}>
        {expanded ? (

          <motion.div
            animate={{ opacity: 1, width: "auto" }}
            aria-label={`${label} keybind settings panel`}
            className="flex h-8 origin-right items-stretch justify-end gap-1.5 overflow-hidden"
            exit={{ opacity: 0, width: 0 }}
            initial={{ opacity: 0, width: 0 }}
            transition={{ duration: __reduced_motion ? 0 : 0.24, ease: [0.22, 1, 0.36, 1] }}
          >
            {children}
          </motion.div>

        ) : null}
      </AnimatePresence>

      {checked !== undefined && on_change ? (

        <__SettingsToggle checked={checked} disabled={disabled} label={`${label} enabled`} on_change={on_change} />

      ) : null}
    </div>

  );

}

/**begin settings button */
export function __SettingsButton({ animated_text_weight = "inherit", aria_label, disabled = false, icon: __ButtonIcon, label, on_click, pill = false, press_scale = 0.98, shape = "default", text_prefix = "", text_suffix = "", tone = "default" }: button_props) {

  const [settled_label, set_settled_label] = useState(label);
  const __reduced_motion  = useReducedMotion();
  const __split_start     = label.startsWith(text_prefix) ? text_prefix.length : 0;
  const __split_end       = text_suffix && label.endsWith(text_suffix) ? label.length - text_suffix.length : label.length;
  const __prefix          = label.slice(0, __split_start);
  const __animated_text   = label.slice(__split_start, Math.max(__split_start, __split_end));
  const __animated_weight = animated_text_weight === "normal" ? "font-normal" : "";
  const __suffix          = label.slice(Math.max(__split_start, __split_end));
  const __animating_text  = settled_label !== label;
  const __tone            = tone === "primary"
    ? "border-settings-text-primary bg-settings-text-primary text-settings-full"
    : tone === "success"
      ? "border-[#4fbd59] bg-[#4fbd59] text-white"
      : `border-settings-border bg-settings-primary ${tone === "danger" ? "text-[#e77777]" : "text-settings-text-primary"}`;
  const __shape           = control_shape_class(shape, pill ? "rounded-full" : "rounded-lg");

  return (

    <motion.button
      aria-label={aria_label ?? label}
      className={`flex h-8 shrink-0 items-center gap-1 whitespace-nowrap border px-2 py-1.5 text-[14px] leading-5 font-medium outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${__shape} ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"} ${__tone}`}
      disabled={disabled}
      layout="size"
      onClick={on_click}
      transition={{ duration: __reduced_motion ? 0 : 0.32, ease: [0.22, 1, 0.36, 1], layout: { duration: __reduced_motion ? 0 : 0.34, ease: [0.22, 1, 0.36, 1] } }}
      type="button"
      whileHover={{ opacity: 0.82 }}
      whileTap={{ scale: __reduced_motion ? 1 : press_scale }}
    >
      {__ButtonIcon ? (

        <AnimatePresence initial={false} mode="popLayout">
          <motion.span
            animate={{ filter: "blur(0px)", opacity: 1, scale: 1 }}
            className="grid size-4 shrink-0 place-items-center"
            exit={{ filter: __reduced_motion ? "blur(0px)" : "blur(9px)", opacity: 0, scale: __reduced_motion ? 1 : 0.72 }}
            initial={{ filter: __reduced_motion ? "blur(0px)" : "blur(9px)", opacity: 0, scale: __reduced_motion ? 1 : 0.72 }}
            key={label}
            transition={{ duration: __reduced_motion ? 0 : 0.34, ease: [0.22, 1, 0.36, 1] }}
          >
            <__ButtonIcon aria-hidden="true" className="size-4" />
          </motion.span>
        </AnimatePresence>

      ) : null}
      <span className="flex items-center">
        {__prefix}<AnimatePresence initial={false} mode="popLayout">
          <motion.span
            animate={{ filter: "blur(0px)", opacity: 1, scale: 1, y: 0 }}
            className={`inline-block origin-left ${__animated_weight}`}
            exit={{ filter: __reduced_motion ? "blur(0px)" : "blur(8px)", opacity: 0, scale: __reduced_motion ? 1 : 0.9, y: __reduced_motion ? 0 : -5 }}
            key={__animated_text}
            transition={{ duration: __reduced_motion ? 0 : 0.24, ease: [0.22, 1, 0.36, 1] }}
          >
            {__animating_text ? Array.from(__animated_text).map((character, index, characters) => (

              <motion.span
                animate={{ filter: "blur(0px)", opacity: 1, scale: 1, y: 0 }}
                className="inline-block origin-center"
                initial={{ filter: __reduced_motion ? "blur(0px)" : "blur(8px)", opacity: 0, scale: __reduced_motion ? 1 : 0.9, y: __reduced_motion ? 0 : 5 }}
                key={`${character}-${index}`}
                transition={{ delay: __reduced_motion ? 0 : index * 0.055, duration: __reduced_motion ? 0 : 0.28, ease: [0.22, 1, 0.36, 1] }}
                {...(index === characters.length - 1 ? { onAnimationComplete: () => set_settled_label(label) } : {})}
              >
                {character}
              </motion.span>

            )) : __animated_text}
          </motion.span>
        </AnimatePresence>{__suffix ? <span className="whitespace-pre">{__suffix}</span> : null}
      </span>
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
      className={`relative h-6 w-[42px] overflow-hidden rounded-full border-0 bg-v2-toggle-track p-[3px] shadow-[inset_0_1.5px_0_rgba(255,255,255,0.03)] outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] focus-visible:ring-offset-2 focus-visible:ring-offset-settings-secondary ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"}`}
      disabled={disabled}
      onClick={() => on_change(!checked)}
      role="switch"
      type="button"
      whileTap={{ scale: __reduced_motion ? 1 : 0.96 }}
    >
      <motion.span animate={{ opacity: checked ? 1 : 0 }} className="absolute inset-0 rounded-full bg-settings-accent-500 shadow-[inset_0_1.5px_0_rgba(255,255,255,0.18)]" initial={false} transition={{ duration: __reduced_motion ? 0 : 0.18, ease: "easeOut" }} />
      <motion.span animate={{ x: checked ? 18 : 0 }} className="relative block size-[18px] rounded-full bg-v2-toggle-thumb shadow-[0_3px_3px_rgba(0,0,0,0.03),0_0.75px_0_rgba(0,0,0,0.05)]" transition={__reduced_motion ? { duration: 0 } : { damping: 23, mass: 0.55, stiffness: 430, type: "spring" }} />
    </motion.button>

  );

}

/**begin settings select */
export function __SettingsSelect({ appearance = "default", context_position, disabled = false, disabled_options = [], full_width = false, icon_name, icon_style = "fill", label, on_change, on_close, option_descriptions = {}, option_icon_style = "fill", option_icons = {}, option_images = {}, option_reasons = {}, options = [label, "Automatic", "Disabled"], pill = false, shape = "default", size = "sm", value }: select_props) {

  const [open, set_open]                 = useState(false);
  const [uncontrolled, set_uncontrolled] = useState(value ?? label);
  const [position, set_position]         = useState<menu_position | null>(null);
  const __selected                       = value ?? uncontrolled;
  const __button_ref                     = useRef<HTMLButtonElement>(null);
  const __menu_ref                       = useRef<HTMLDivElement>(null);
  const __context                        = context_position !== undefined;
  const __icon_only                      = appearance === "icon";
  const __open                           = __context || open;
  const __reduced_motion                 = useReducedMotion();
  const __size                           = __icon_only ? "size-7 justify-center p-0" : size === "md" ? "h-[38px] px-2.5 py-2" : "h-8 px-2 py-1.5";
  const __layout                         = full_width && !__icon_only ? "w-full justify-between" : "";
  const __shape                          = control_shape_class(shape, __icon_only || pill ? "rounded-full" : size === "md" ? "rounded-[10px]" : "rounded-lg");
  const __surface                        = __icon_only ? "border-0 bg-transparent text-settings-text-tertiary" : "border border-settings-border bg-settings-primary text-settings-text-primary";
  const __context_position               = context_position ? {

    above: false,
    max_height: Math.max(0, window.innerHeight - context_position.y - 16),
    x: Math.min(Math.max(16, context_position.x), Math.max(16, window.innerWidth - __select_menu_width - 16)),
    y: Math.min(Math.max(16, context_position.y), Math.max(16, window.innerHeight - 44)),

  } : null;
  const __menu_position                  = __context_position ?? position;

  function close_menu() {

    set_open(false);
    if (__context) on_close?.();

  }

  function update_position() {

    const __position = get_menu_position(__button_ref.current);

    if (__position) set_position(__position);

  }

  function toggle_menu() {

    if (__open) {

      close_menu();
      return;

    }

    const __position = get_menu_position(__button_ref.current);

    if (!__position) return;

    set_position(__position);
    set_open(true);

  }

  useLayoutEffect(() => {

    if (__open && !__context) update_position();

  }, [__context, __open]);

  useEffect(() => {

    if (!__open) return;

    function handle_resize() {

      if (__context) close_menu();
      else update_position();

    }

    function handle_pointer(event: PointerEvent) {

      const __target = event.target as Node;

      if (__button_ref.current?.contains(__target) || __menu_ref.current?.contains(__target)) return;

      close_menu();

    }

    function handle_key(event: KeyboardEvent) {

      if (event.key !== "Escape") return;
      event.preventDefault();
      close_menu();

    }

    window.addEventListener("resize", handle_resize);
    window.addEventListener("scroll", handle_resize, true);
    window.addEventListener("keydown", handle_key);
    document.addEventListener("pointerdown", handle_pointer);

    return () => {

      window.removeEventListener("resize", handle_resize);
      window.removeEventListener("scroll", handle_resize, true);
      window.removeEventListener("keydown", handle_key);
      document.removeEventListener("pointerdown", handle_pointer);

    };

  }, [__context, __open, on_close]);

  useEffect(() => {

    if (!__context || !__open) return;
    __menu_ref.current?.querySelector<HTMLButtonElement>("button")?.focus();

  }, [__context, __open]);

  return (

    <>
      {!__context ? <motion.button
        aria-expanded={__open}
        aria-label={label}
        className={`flex items-center gap-1 font-sans text-[14px] leading-5 font-medium outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer hover:border-settings-border-hover hover:bg-settings-tertiary-hover"} ${__size} ${__layout} ${__shape} ${__surface}`}
        disabled={disabled}
        onClick={toggle_menu}
        ref={__button_ref}
        transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
        type="button"
        {...(!__icon_only ? { whileHover: { opacity: 0.92 } } : {})}
        whileTap={{ scale: __reduced_motion ? 1 : 0.98 }}
      >
        {__icon_only && icon_name ? <__CentralIcon class_name="size-[17px]" icon_name={icon_name} icon_style={icon_style} tint /> : (

          <>
            {option_images[__selected] && <img alt="" className="size-5 shrink-0 object-contain" src={option_images[__selected]} />}
            <span>{__selected}</span>
            <motion.span animate={{ rotate: __open ? 180 : 0 }} aria-hidden="true" className="grid size-4 place-items-center opacity-65" transition={{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }}><__CentralIcon class_name="size-4" icon_name="chevron-down-small" /></motion.span>
          </>

        )}
      </motion.button> : null}
      {createPortal(

        <AnimatePresence>
          {__open && __menu_position && (

            <motion.div
              animate={{ opacity: 1, scale: 1, y: 0, transition: { duration: __reduced_motion ? 0 : 0.22, ease: [0.22, 1, 0.36, 1] } }}
              aria-label={__context ? label : `${label} options`}
              className={`fixed z-[120] w-[218px] max-w-[calc(100vw-32px)] overflow-y-auto overscroll-contain rounded-[14px] border border-settings-border bg-settings-primary p-[3px] font-sans text-settings-text-primary shadow-[0_12px_30px_rgba(0,0,0,0.18)] ring-1 ring-settings-border backdrop-blur-xl [-ms-overflow-style:none] [scrollbar-width:none] [&::-webkit-scrollbar]:hidden ${__context ? "origin-top-left" : __menu_position.above ? "origin-bottom-right" : "origin-top-right"}`}
              exit={{ opacity: 0, scale: __reduced_motion ? 1 : 0.99, y: __reduced_motion ? 0 : __menu_position.above ? 2 : -2, transition: { duration: __reduced_motion ? 0 : 0.13, ease: [0.4, 0, 0.2, 1] } }}
              initial={{ opacity: 0, scale: __reduced_motion ? 1 : 0.97, y: __reduced_motion ? 0 : __menu_position.above ? 5 : -5 }}
              ref={__menu_ref}
              role={__context ? "menu" : "listbox"}
              style={{ bottom: __menu_position.above ? __menu_position.y : undefined, left: __menu_position.x, maxHeight: __menu_position.max_height, top: __menu_position.above ? undefined : __menu_position.y }}
            >
              <div className="flex w-full flex-col">
                {options.map((option) => {

                  const __active          = __selected === option;
                  const __option_disabled = disabled_options.includes(option);
                  const __description     = __option_disabled ? option_reasons[option] ?? option_descriptions[option] : option_descriptions[option];
                  const __option_icon     = option_icons[option];

                  return (

                    <motion.button
                      aria-disabled={__option_disabled}
                      aria-label={option}
                      aria-selected={__context ? undefined : __active}
                      className={`flex w-full items-center justify-between gap-1.5 rounded-[11px] border-0 bg-transparent px-[7px] text-left text-settings-text-primary ${__description ? "h-auto py-1.5" : "min-h-7 py-0.5"} ${__option_disabled ? "cursor-not-allowed opacity-55" : "cursor-pointer"}`}
                      disabled={__option_disabled}
                      {...(!__option_disabled ? { whileHover: { backgroundColor: "var(--color-settings-primary-hover)" } } : {})}
                      key={option}
                      onClick={() => {

                        set_uncontrolled(option);
                        on_change?.(option);
                        close_menu();

                      }}
                      role={__context ? "menuitem" : "option"}
                      title={__option_disabled ? option_reasons[option] : undefined}
                      type="button"
                    >
                      <span className="flex min-w-0 items-center gap-2">
                        {__option_icon && <__CentralIcon class_name="size-4 opacity-80" icon_name={__option_icon} icon_style={option_icon_style} tint />}
                        {option_images[option] && <img alt="" className="size-7 shrink-0 object-contain" src={option_images[option]} />}
                        <span className="flex min-w-0 flex-col">
                          <span className="text-[13px] leading-4 font-normal">{option}</span>
                          {__description && <span className="text-[12px] leading-[15px] font-normal text-settings-text-secondary">{__description}</span>}
                        </span>
                      </span>
                      {__active && !__context ? <__CentralIcon class_name="size-3" icon_name="checkmark-1-small" /> : null}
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
        className={`${swatch_only ? "grid size-8 place-items-center p-0" : "flex h-8 items-center gap-1.5 px-2 py-1.5"} rounded-lg border border-settings-border bg-settings-primary text-[13px] leading-[18px] font-medium text-settings-text-primary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer hover:border-settings-border-hover hover:bg-settings-tertiary-hover"}`}
        disabled={disabled}
        onClick={() => set_open(!open)}
        ref={__button_ref}
        transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
        type="button"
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
export function __SettingsKeybind<value_type extends number | string>({ disabled = false, label, on_change, pill = false, shape = "default", value }: keybind_props<value_type>) {

  const [listening, set_listening] = useState(false);
  const __reduced_motion           = useReducedMotion();
  const __bound                    = typeof value === "number" ? value !== 0 : !["", "None", "Unbound"].includes(value);
  const __left_shape               = shape === "single" || shape === "start" || shape === "default" && pill ? "rounded-l-full" : shape === "default" ? "rounded-l-lg" : "rounded-l-[10px]";
  const __right_shape              = shape === "single" || shape === "end" || shape === "default" && pill ? "rounded-r-full" : shape === "default" ? "rounded-r-lg" : "rounded-r-[10px]";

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
        className={`flex min-w-0 items-center gap-1.5 border bg-settings-primary px-2 text-[13px] leading-[18px] font-medium outline-none focus-visible:z-10 focus-visible:ring-2 focus-visible:ring-[#478af7] ${__bound && !listening ? `${__left_shape} border-r-0` : `${__left_shape} ${__right_shape}`} ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer hover:border-settings-border-hover hover:bg-settings-tertiary-hover hover:text-settings-text-primary"} ${listening ? "border-[#5790f7] text-settings-text-primary ring-1 ring-[#5790f7]/35" : "border-settings-border text-settings-text-secondary"}`}
        disabled={disabled}
        onClick={() => set_listening(true)}
        transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
        type="button"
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
          className={`grid w-7 place-items-center ${__right_shape} border border-settings-border bg-settings-primary p-0 text-settings-text-tertiary outline-none focus-visible:z-10 focus-visible:ring-2 focus-visible:ring-[#478af7] ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer hover:border-settings-border-hover hover:bg-settings-tertiary-hover hover:text-settings-text-primary"}`}
          disabled={disabled}
          onClick={clear_keybind}
          title="Remove keybind"
          transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
          type="button"
          whileTap={{ scale: __reduced_motion ? 1 : 0.96 }}
        >
          <RiCloseLine aria-hidden="true" className="size-3.5" />
        </motion.button>

      ) : null}
    </div>

  );

}

/**begin settings notify */
export function __SettingsNotify({ checked, disabled = false, label, on_change, pill = false, shape = "default" }: notify_props) {

  const __reduced_motion = useReducedMotion();
  const __shape          = shape === "start" ? "rounded-full v2-round-corners" : control_shape_class(shape, pill ? "rounded-full" : "rounded-lg");
  const __size           = shape === "start" ? "h-8 w-10" : "size-8";

  return (

    <motion.button
      animate={{

        backgroundColor: checked ? "var(--color-settings-secondary-hover)" : "var(--color-settings-primary)",
        borderColor: checked ? "var(--color-settings-border-hover)" : "var(--color-settings-border)",
        color: checked ? "var(--color-settings-text-primary)" : "var(--color-settings-text-secondary)",

      }}
      aria-label={label}
      aria-pressed={checked}
      className={`grid ${__size} place-items-center ${__shape} border p-0 outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"}`}
      disabled={disabled}
      initial={false}
      onClick={() => on_change(!checked)}
      title={checked ? "Disable shortcut notification" : "Enable shortcut notification"}
      transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
      type="button"
      whileHover={{ borderColor: "var(--color-settings-border-hover)", color: "var(--color-settings-text-primary)" }}
      whileTap={{ scale: __reduced_motion ? 1 : 0.96 }}
    >
      <__CentralIcon class_name={`size-4 ${checked ? "opacity-100" : "opacity-55"}`} icon_name={checked ? "bell" : "bell-off"} />
    </motion.button>

  );

}

function slider_precision(step: number) {

  const __text = step.toString();

  return __text.includes(".") ? __text.split(".")[1]?.length ?? 0 : 0;

}

function clamp_slider(value: number, min: number, max: number, step: number) {

  const __precision = slider_precision(step);
  const __clamped   = Math.min(max, Math.max(min, value));
  const __stepped   = min + Math.round((__clamped - min) / step) * step;

  return Number(__stepped.toFixed(__precision));

}

function slider_value_text(value: number, step: number, fixed_decimals?: number) {

  const __precision = slider_precision(step);

  if (fixed_decimals !== undefined) return value.toFixed(fixed_decimals);

  return __precision === 0 ? Math.round(value).toString() : Number(value.toFixed(__precision)).toString();

}

function slider_progress(value: number, min: number, max: number) {

  if (max <= min) return 0;

  return Math.min(100, Math.max(0, ((value - min) / (max - min)) * 100));

}

function slider_thumb_position(progress: number) {

  return `calc(7px + ${progress}% - ${progress * 0.14}px)`;

}

function slider_fill_inset(progress: number) {

  return `calc(${progress}% - ${progress * 0.14}px)`;

}

function slider_pointer_value(client_x: number, element: HTMLElement | null, min: number, max: number, step: number) {

  const __rect     = element?.getBoundingClientRect();
  const __progress = !__rect || __rect.width <= 0 ? 0 : (client_x - __rect.left) / __rect.width;

  return clamp_slider(min + Math.min(1, Math.max(0, __progress)) * (max - min), min, max, step);

}

function parse_slider_value(value: string) {

  const __parsed = Number.parseFloat(value.trim().replace(",", "."));

  return Number.isFinite(__parsed) ? __parsed : null;

}

function parse_slider_range(value: string) {

  const __matches = value.replaceAll(",", ".").match(/\d*\.?\d+/g);

  if (!__matches || __matches.length < 2) return null;

  const __first  = Number.parseFloat(__matches[0] ?? "");
  const __second = Number.parseFloat(__matches[1] ?? "");

  if (!Number.isFinite(__first) || !Number.isFinite(__second)) return null;

  return [__first, __second] as const;

}

/**begin settings text input */
export function __SettingsTextInput({ disabled = false, input_mode = "text", label, max_length = 255, on_change, placeholder, value }: text_input_props) {

  const [draft, set_draft] = useState(value);

  useEffect(() => {

    set_draft(value);

  }, [value]);

  function commit() {

    const __next = draft.trim();

    if (__next !== value) on_change(__next);

  }

  return (

    <input
      aria-label={label}
      autoComplete="off"
      className="h-8 w-[218px] rounded-lg border border-settings-border bg-settings-primary px-2.5 text-[13px] text-settings-text-primary outline-none placeholder:text-settings-text-tertiary focus-visible:ring-2 focus-visible:ring-[#478af7] disabled:cursor-not-allowed disabled:opacity-45"
      disabled={disabled}
      inputMode={input_mode}
      maxLength={max_length}
      onBlur={commit}
      onChange={(event) => set_draft(input_mode === "numeric" ? event.target.value.replace(/\D/g, "") : event.target.value)}
      onKeyDown={(event) => {

        if (event.key === "Enter") event.currentTarget.blur();
        if (event.key === "Escape") {

          set_draft(value);
          event.currentTarget.blur();

        }

      }}
      placeholder={placeholder}
      type="text"
      value={draft}
    />

  );

}

/**begin settings slider */
export function __SettingsSlider({ disabled = false, fixed_decimals, label, max = 100, min = 0, on_change, step = 1, suffix = "%", value }: slider_props) {

  const [editing, set_editing] = useState(false);
  const [draft, set_draft]     = useState("");
  const __reduced_motion = useReducedMotion();
  const __editor_ref     = useRef<HTMLInputElement>(null);
  const __value_drag     = useRef<{ pointer_id: number; start_x: number } | null>(null);
  const __value          = clamp_slider(value, min, max, step);
  const __progress       = slider_progress(__value, min, max);
  const __thumb_position = slider_thumb_position(__progress);
  const __fill_inset     = slider_fill_inset(100 - __progress);

  useEffect(() => {

    if (!editing) return;

    __editor_ref.current?.focus();
    __editor_ref.current?.select();

  }, [editing]);

  function begin_edit() {

    if (disabled) return;

    set_draft(slider_value_text(__value, step, fixed_decimals));
    set_editing(true);

  }

  function commit_edit() {

    const __next = parse_slider_value(draft);

    if (__next !== null) on_change(clamp_slider(__next, min, max, step));
    set_editing(false);

  }

  function edit_key(event: react_keyboard_event<HTMLInputElement>) {

    if (event.key === "Enter") commit_edit();
    if (event.key === "Escape") set_editing(false);

  }

  function start_value_drag(event: react_pointer_event<HTMLButtonElement>) {

    if (disabled || event.button !== 0) return;

    __value_drag.current = { pointer_id: event.pointerId, start_x: event.clientX };
    on_change(slider_pointer_value(event.clientX, event.currentTarget.parentElement, min, max, step));
    event.currentTarget.setPointerCapture?.(event.pointerId);
    event.stopPropagation();

  }

  function move_value_drag(event: react_pointer_event<HTMLButtonElement>) {

    const __drag = __value_drag.current;

    if (!__drag || __drag.pointer_id !== event.pointerId || Math.abs(event.clientX - __drag.start_x) < 3) return;

    on_change(slider_pointer_value(event.clientX, event.currentTarget.parentElement, min, max, step));

  }

  function stop_value_drag(event: react_pointer_event<HTMLButtonElement>) {

    if (__value_drag.current?.pointer_id === event.pointerId) __value_drag.current = null;

    event.stopPropagation();

  }

  return (

    <div className={`relative h-8 w-[218px] overflow-hidden rounded-[10px] bg-settings-tertiary ring-1 ring-inset ring-settings-border ${disabled ? "opacity-40" : ""}`} data-slider-kind="single">
      <motion.span animate={{ right: __fill_inset }} className="pointer-events-none absolute inset-y-0 left-0 rounded-[10px] bg-settings-text-primary/14" data-slider-fill transition={{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }} />
      <motion.span animate={{ left: __thumb_position }} className="pointer-events-none absolute top-1/2 z-10 h-[18px] w-[3px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-settings-text-primary/48 shadow-[0_1px_3px_rgba(0,0,0,0.2)]" data-slider-thumb="single" transition={{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }} />
      <input aria-label={label} className={`absolute inset-0 z-20 size-full opacity-0 ${disabled ? "cursor-not-allowed" : "cursor-pointer"}`} disabled={disabled} max={max} min={min} onChange={(event) => on_change(Number(event.target.value))} step={step} type="range" value={__value} />
      {editing ? (

        <span className="absolute inset-y-0 right-2.5 z-30 flex w-[92px] items-center justify-end text-[13px] leading-4 font-semibold tabular-nums text-settings-text-primary" onPointerDown={(event) => event.stopPropagation()}>
          <input
            aria-label={`${label} custom value`}
            className="min-w-0 flex-1 border-0 bg-transparent p-0 text-right font-sans text-[13px] leading-4 font-semibold tabular-nums text-settings-text-primary outline-none"
            inputMode="decimal"
            onBlur={commit_edit}
            onChange={(event) => set_draft(event.target.value)}
            onKeyDown={edit_key}
            ref={__editor_ref}
            spellCheck={false}
            type="text"
            value={draft}
          />
          <span className="shrink-0">{suffix.startsWith(" ") ? `\u00a0${suffix.trimStart()}` : suffix}</span>
        </span>

      ) : (

        <button aria-label={`Set ${label} custom value`} className="absolute inset-y-0 right-2.5 z-30 max-w-[92px] cursor-ew-resize truncate border-0 bg-transparent p-0 text-right text-[13px] leading-4 font-semibold tabular-nums text-settings-text-primary outline-none" disabled={disabled} onDoubleClick={begin_edit} onPointerCancel={stop_value_drag} onPointerDown={start_value_drag} onPointerMove={move_value_drag} onPointerUp={stop_value_drag} title="Drag to adjust; double-click to enter a custom value" type="button">{slider_value_text(__value, step, fixed_decimals)}{suffix}</button>

      )}
    </div>

  );

}

/**begin settings range slider */
export function __SettingsRangeSlider({ disabled = false, label, max = 100, min = 0, on_change, step = 1, suffix = "%", value }: range_slider_props) {

  const [editing, set_editing]       = useState(false);
  const [draft, set_draft]           = useState("");
  const __reduced_motion             = useReducedMotion();
  const __active_thumb               = useRef<"lower" | "upper" | null>(null);
  const __editor_ref                 = useRef<HTMLInputElement>(null);
  const __value_drag                 = useRef<{ pointer_id: number; start_x: number; thumb: "lower" | "upper" | null } | null>(null);
  const __first                      = clamp_slider(value[0], min, max, step);
  const __second                     = clamp_slider(value[1], min, max, step);
  const __lower                      = Math.min(__first, __second);
  const __upper                      = Math.max(__first, __second);
  const __lower_progress             = slider_progress(__lower, min, max);
  const __upper_progress             = slider_progress(__upper, min, max);
  const __lower_position             = slider_thumb_position(__lower_progress);
  const __upper_position             = slider_thumb_position(__upper_progress);
  const __lower_fill_inset           = slider_fill_inset(__lower_progress);
  const __upper_fill_inset           = slider_fill_inset(100 - __upper_progress);
  const __transition                 = { duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] } as const;

  useEffect(() => {

    if (!editing) return;

    __editor_ref.current?.focus();
    __editor_ref.current?.select();

  }, [editing]);

  function begin_edit() {

    if (disabled) return;

    set_draft(`${slider_value_text(__lower, step)} - ${slider_value_text(__upper, step)}`);
    set_editing(true);

  }

  function commit_edit() {

    const __next = parse_slider_range(draft);

    if (__next) {

      const __next_first  = clamp_slider(__next[0], min, max, step);
      const __next_second = clamp_slider(__next[1], min, max, step);

      on_change([Math.min(__next_first, __next_second), Math.max(__next_first, __next_second)]);

    }

    set_editing(false);

  }

  function edit_key(event: react_keyboard_event<HTMLInputElement>) {

    if (event.key === "Enter") commit_edit();
    if (event.key === "Escape") set_editing(false);

  }

  function pointer_value(event: react_pointer_event<HTMLDivElement>) {

    return slider_pointer_value(event.clientX, event.currentTarget, min, max, step);

  }

  function change_thumb(thumb: "lower" | "upper", next: number) {

    if (thumb === "lower") on_change([Math.min(next, __upper), __upper]);
    else on_change([__lower, Math.max(next, __lower)]);

  }

  function start_pointer(event: react_pointer_event<HTMLDivElement>) {

    if (disabled) return;

    const __next           = pointer_value(event);
    const __lower_distance = Math.abs(__next - __lower);
    const __upper_distance = Math.abs(__next - __upper);
    const __thumb          = __lower_distance === __upper_distance ? (__next <= __lower ? "lower" : "upper") : __lower_distance < __upper_distance ? "lower" : "upper";

    __active_thumb.current = __thumb;
    event.currentTarget.setPointerCapture(event.pointerId);
    change_thumb(__thumb, __next);

  }

  function move_pointer(event: react_pointer_event<HTMLDivElement>) {

    if (disabled || __active_thumb.current === null) return;

    change_thumb(__active_thumb.current, pointer_value(event));

  }

  function stop_pointer() {

    __active_thumb.current = null;

  }

  function start_value_drag(event: react_pointer_event<HTMLButtonElement>) {

    if (disabled || event.button !== 0) return;

    __value_drag.current = { pointer_id: event.pointerId, start_x: event.clientX, thumb: null };
    event.currentTarget.setPointerCapture?.(event.pointerId);
    event.stopPropagation();

  }

  function move_value_drag(event: react_pointer_event<HTMLButtonElement>) {

    const __drag = __value_drag.current;

    if (!__drag || __drag.pointer_id !== event.pointerId || Math.abs(event.clientX - __drag.start_x) < 3) return;

    const __next = slider_pointer_value(event.clientX, event.currentTarget.parentElement, min, max, step);

    if (__drag.thumb === null) {

      const __lower_distance = Math.abs(__next - __lower);
      const __upper_distance = Math.abs(__next - __upper);

      __drag.thumb = __lower_distance < __upper_distance ? "lower" : "upper";

    }

    change_thumb(__drag.thumb, __next);

  }

  function stop_value_drag(event: react_pointer_event<HTMLButtonElement>) {

    if (__value_drag.current?.pointer_id === event.pointerId) __value_drag.current = null;

    event.stopPropagation();

  }

  return (

    <div
      className={`relative h-8 w-[218px] touch-none overflow-hidden rounded-[10px] bg-settings-tertiary ring-1 ring-inset ring-settings-separator ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"}`}
      data-slider-kind="range"
      onPointerCancel={stop_pointer}
      onPointerDown={start_pointer}
      onPointerMove={move_pointer}
      onPointerUp={stop_pointer}
    >
      <motion.span animate={{ left: __lower_fill_inset, right: __upper_fill_inset }} className="pointer-events-none absolute inset-y-0 rounded-[10px] bg-settings-text-primary/14" data-slider-fill transition={__transition} />
      <motion.span animate={{ left: __lower_position }} className="pointer-events-none absolute top-1/2 z-10 h-[18px] w-[3px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-settings-text-primary/48 shadow-[0_1px_3px_rgba(0,0,0,0.2)]" data-slider-thumb="lower" transition={__transition} />
      <motion.span animate={{ left: __upper_position }} className="pointer-events-none absolute top-1/2 z-10 h-[18px] w-[3px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-settings-text-primary/48 shadow-[0_1px_3px_rgba(0,0,0,0.2)]" data-slider-thumb="upper" transition={__transition} />
      <input aria-label={`${label} minimum`} className="pointer-events-none absolute inset-0 size-full opacity-0" disabled={disabled} max={max} min={min} onChange={(event) => change_thumb("lower", Number(event.target.value))} step={step} type="range" value={__lower} />
      <input aria-label={`${label} maximum`} className="pointer-events-none absolute inset-0 size-full opacity-0" disabled={disabled} max={max} min={min} onChange={(event) => change_thumb("upper", Number(event.target.value))} step={step} type="range" value={__upper} />
      {editing ? (

        <span className="absolute inset-y-0 right-2.5 z-30 flex w-[116px] items-center justify-end text-[13px] leading-4 font-semibold tabular-nums text-settings-text-primary" onPointerDown={(event) => event.stopPropagation()}>
          <input
            aria-label={`${label} custom range`}
            className="min-w-0 flex-1 border-0 bg-transparent p-0 text-right font-sans text-[13px] leading-4 font-semibold tabular-nums text-settings-text-primary outline-none"
            inputMode="decimal"
            onBlur={commit_edit}
            onChange={(event) => set_draft(event.target.value)}
            onKeyDown={edit_key}
            ref={__editor_ref}
            spellCheck={false}
            type="text"
            value={draft}
          />
          <span className="shrink-0">{suffix.startsWith(" ") ? `\u00a0${suffix.trimStart()}` : suffix}</span>
        </span>

      ) : (

        <button aria-label={`Set ${label} custom range`} className="absolute inset-y-0 right-2.5 z-30 max-w-[116px] cursor-ew-resize truncate border-0 bg-transparent p-0 text-right text-[13px] leading-4 font-semibold tabular-nums text-settings-text-primary outline-none" disabled={disabled} onDoubleClick={begin_edit} onPointerCancel={stop_value_drag} onPointerDown={start_value_drag} onPointerMove={move_value_drag} onPointerUp={stop_value_drag} title="Drag to adjust; double-click to enter a custom range" type="button">{slider_value_text(__lower, step)} – {slider_value_text(__upper, step)}{suffix}</button>

      )}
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
      <motion.button aria-label={`Dismiss ${title}`} className="grid size-8 shrink-0 cursor-pointer place-items-center rounded-lg border-0 bg-transparent text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]" onClick={on_close} type="button" whileHover={{ backgroundColor: "var(--color-settings-primary-hover)", color: "var(--color-settings-text-primary)" }} whileTap={{ scale: __reduced_motion ? 1 : 0.94 }}><RiCloseLine aria-hidden="true" className="size-4" /></motion.button>
    </motion.div>

  );

}
