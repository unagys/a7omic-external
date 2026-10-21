import {
  RiArrowLeftSLine,
  RiArrowDownSLine,
  RiCheckboxCircleLine,
  RiCloseLine,
  RiErrorWarningLine,
  RiInformationLine,
  RiKeyboardBoxLine,
  type RemixiconComponentType
} from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent as react_keyboard_event,
  type PointerEvent as react_pointer_event,
  type ReactNode
} from "react";
import { createPortal } from "react-dom";
import type { icon_style } from "../../../lib/icons/__services";
import { __central_icon as __CentralIcon } from "../../icons/__central_icon";
import { control_shape_class } from "./__shared";
import type { control_shape } from "./__shared";

type color_picker_props = {
  disabled?: boolean;
  label: string;
  on_change: (value: string) => void;
  swatch_only?: boolean;
  value: string;
};

type hsv_color = readonly [number, number, number];

type menu_position = {
  above: boolean;
  max_height: number;
  x: number;
  y: number;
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

const __color_presets = [

  "#478AF7",
  "#35D7B3",
  "#A77BFF",
  "#E16F9D",
  "#E66B61",
  "#E5AC55",
  "#F2F2F2",
  "#787A7E"

] as const;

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
    y: __open_above ? window.innerHeight - __rect.top + __gap : __rect.bottom + __gap
  };

}

function normalize_hex(value: string) {

  const __raw = value.trim().replace(/^#/, "").toUpperCase();

  if (/^[0-9A-F]{3}$/.test(__raw))
    return `#${__raw.split("").map((character) => character.repeat(2)).join("")}`;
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
    else if (__max === __green) __hue = 60 * ((__blue - __red) / __difference + 2);
    else __hue = 60 * ((__red - __green) / __difference + 4);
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

/**begin settings select */
export function __settings_select({
  appearance = "default",
  context_position,
  disabled = false,
  disabled_options = [],
  full_width = false,
  icon_name,
  icon_style = "fill",
  label,
  on_change,
  on_close,
  option_descriptions = {},
  option_icon_style = "fill",
  option_icons = {},
  option_images = {},
  option_reasons = {},
  options = [label, "Automatic", "Disabled"],
  pill = false,
  shape = "default",
  size = "sm",
  value
}: select_props) {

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
  const __shape                          = control_shape_class(
    shape,
    __icon_only || pill ? "rounded-full" : size === "md" ? "rounded-[10px]" : "rounded-lg"
  );
  const __surface                        = __icon_only
    ? "border-0 bg-transparent text-settings-text-tertiary"
    : "border border-settings-border bg-settings-primary text-settings-text-primary";
  const __context_position               = context_position
    ? {
        above: false,
        max_height: Math.max(0, window.innerHeight - context_position.y - 16),
        x: Math.min(Math.max(16, context_position.x), Math.max(16, window.innerWidth - __select_menu_width - 16)),
        y: Math.min(Math.max(16, context_position.y), Math.max(16, window.innerHeight - 44))
      }
    : null;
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
      {!__context ? (
        <motion.button
          aria-expanded = {__open}
          aria-label    = {label}
          className     = {`flex items-center gap-1 font-sans text-[14px] leading-5 font-medium outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer hover:border-settings-border-hover hover:bg-settings-tertiary-hover"} ${__size} ${__layout} ${__shape} ${__surface}`}
          disabled      = {disabled}
          onClick       = {toggle_menu}
          ref           = {__button_ref}
          transition    = {{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
          type          = "button"
          {...(!__icon_only ? { whileHover: { opacity: 0.92 } } : {})}
          whileTap={{ scale: __reduced_motion ? 1 : 0.98 }}
        >
          {__icon_only && icon_name ? (
            <__CentralIcon class_name="size-[17px]" icon_name={icon_name} icon_style={icon_style} tint />
          ) : (
            <>
              {option_images[__selected] && (
                <img alt="" className="size-5 shrink-0 object-contain" src={option_images[__selected]} />
              )}
              <span>{__selected}</span>
              <motion.span
                animate     = {{ rotate: __open ? 180 : 0 }}
                aria-hidden = "true"
                className   = "grid size-4 place-items-center opacity-65"
                transition  = {{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }}
              >
                <__CentralIcon class_name="size-4" icon_name="chevron-down-small" />
              </motion.span>
            </>
          )}
        </motion.button>
      ) : null}
      {createPortal(
        <AnimatePresence>
          {__open && __menu_position && (
            <motion.div
              animate={{
                opacity: 1,
                scale: 1,
                y: 0,
                transition: { duration: __reduced_motion ? 0 : 0.22, ease: [0.22, 1, 0.36, 1] }
              }}
              aria-label = {__context ? label : `${label} options`}
              className  = {`fixed z-[120] w-[218px] max-w-[calc(100vw-32px)] overflow-y-auto overscroll-contain rounded-[14px] border border-settings-border bg-settings-primary p-[3px] font-sans text-settings-text-primary shadow-[0_12px_30px_rgba(0,0,0,0.18)] ring-1 ring-settings-border backdrop-blur-xl [-ms-overflow-style:none] [scrollbar-width:none] [&::-webkit-scrollbar]:hidden ${__context ? "origin-top-left" : __menu_position.above ? "origin-bottom-right" : "origin-top-right"}`}
              exit={{
                opacity: 0,
                scale: __reduced_motion ? 1 : 0.99,
                y: __reduced_motion ? 0 : __menu_position.above ? 2 : -2,
                transition: { duration: __reduced_motion ? 0 : 0.13, ease: [0.4, 0, 0.2, 1] }
              }}
              initial={{
                opacity: 0,
                scale: __reduced_motion ? 1 : 0.97,
                y: __reduced_motion ? 0 : __menu_position.above ? 5 : -5
              }}
              ref  = {__menu_ref}
              role = {__context ? "menu" : "listbox"}
              style={{
                bottom: __menu_position.above ? __menu_position.y : undefined,
                left: __menu_position.x,
                maxHeight: __menu_position.max_height,
                top: __menu_position.above ? undefined : __menu_position.y
              }}
            >
              <div className="flex w-full flex-col">
                {options.map((option) => {

                  const __active          = __selected === option;
                  const __option_disabled = disabled_options.includes(option);
                  const __description     = __option_disabled
                    ? (option_reasons[option] ?? option_descriptions[option])
                    : option_descriptions[option];
                  const __option_icon     = option_icons[option];

                  return (

                    <motion.button
                      aria-disabled = {__option_disabled}
                      aria-label    = {option}
                      aria-selected = {__context ? undefined : __active}
                      className     = {`flex w-full items-center justify-between gap-1.5 rounded-[11px] border-0 bg-transparent px-[7px] text-left text-settings-text-primary ${__description ? "h-auto py-1.5" : "min-h-7 py-0.5"} ${__option_disabled ? "cursor-not-allowed opacity-55" : "cursor-pointer"}`}
                      disabled      = {__option_disabled}
                      {...(!__option_disabled
                        ? { whileHover: { backgroundColor: "var(--color-settings-primary-hover)" } }
                        : {})}
                      key={option}
                      onClick={() => {

                        set_uncontrolled(option);
                        on_change?.(option);
                        close_menu();

                      }}
                      role  = {__context ? "menuitem" : "option"}
                      title = {__option_disabled ? option_reasons[option] : undefined}
                      type  = "button"
                    >
                      <span className="flex min-w-0 items-center gap-2">
                        {__option_icon && (
                          <__CentralIcon
                            class_name = "size-4 opacity-80"
                            icon_name  = {__option_icon}
                            icon_style = {option_icon_style}
                            tint
                          />
                        )}
                        {option_images[option] && (
                          <img alt="" className="size-7 shrink-0 object-contain" src={option_images[option]} />
                        )}
                        <span className="flex min-w-0 flex-col">
                          <span className="text-[13px] leading-4 font-normal">{option}</span>
                          {__description && (
                            <span className="text-[12px] leading-[15px] font-normal text-settings-text-secondary">
                              {__description}
                            </span>
                          )}
                        </span>
                      </span>
                      {__active && !__context ? (
                        <__CentralIcon class_name="size-3" icon_name="checkmark-1-small" />
                      ) : null}
                    </motion.button>

                  );

                })}
              </div>
            </motion.div>
          )}
        </AnimatePresence>,
        document.body
      )}
    </>

  );

}

/**begin settings color picker */
export function __settings_color_picker({
  disabled = false,
  label,
  on_change,
  swatch_only = false,
  value
}: color_picker_props) {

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

    if (event.currentTarget.hasPointerCapture(event.pointerId))
      event.currentTarget.releasePointerCapture(event.pointerId);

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
    on_change(
      hsv_to_hex(__hue, Math.min(100, Math.max(0, __next_saturation)), Math.min(100, Math.max(0, __next_value_amount)))
    );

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
        aria-expanded = {open}
        aria-haspopup = "dialog"
        aria-label    = {`${label}: ${__value}`}
        className     = {`${swatch_only ? "grid size-8 place-items-center p-0" : "flex h-8 items-center gap-1.5 px-2 py-1.5"} rounded-lg border border-settings-border bg-settings-primary text-[13px] leading-[18px] font-medium text-settings-text-primary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer hover:border-settings-border-hover hover:bg-settings-tertiary-hover"}`}
        disabled      = {disabled}
        onClick       = {() => set_open(!open)}
        ref           = {__button_ref}
        transition    = {{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
        type          = "button"
        whileTap      = {{ scale: __reduced_motion ? 1 : 0.98 }}
      >
        <motion.span
          animate     = {{ backgroundColor: __value }}
          aria-hidden = "true"
          className   = {`${swatch_only ? "size-5" : "size-4"} rounded-[5px] border border-white/20 shadow-[inset_0_1px_0_rgba(255,255,255,0.22),0_1px_3px_rgba(0,0,0,0.36)]`}
          transition  = {{ duration: __reduced_motion ? 0 : 0.15, ease: "easeOut" }}
        />
        {!swatch_only ? <span className="tabular-nums">{__value}</span> : null}
        {!swatch_only ? <RiArrowDownSLine aria-hidden="true" className="size-4 text-settings-text-secondary" /> : null}
      </motion.button>
      {createPortal(
        <AnimatePresence initial={false}>
          {open && (
            <motion.div
              animate    = {{ filter: "blur(0px)", opacity: 1, scale: 1, x: position.x, y: position.y }}
              aria-label = {`${label} picker`}
              className  = {`fixed top-0 left-0 z-[120] w-[266px] max-w-[calc(100vw-32px)] rounded-2xl border border-settings-border bg-settings-primary p-2.5 shadow-[0_1px_1px_rgba(0,0,0,0.14),0_8px_28px_rgba(0,0,0,0.34)] outline-none ${position.above ? "origin-bottom-right" : "origin-top-right"}`}
              exit={{
                filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
                opacity: 0,
                scale: __reduced_motion ? 1 : 0.96,
                x: position.x,
                y: position.y + (position.above ? 3 : -3)
              }}
              initial={{
                filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
                opacity: 0,
                scale: __reduced_motion ? 1 : 0.96,
                x: position.x,
                y: position.y + (position.above ? 3 : -3)
              }}
              ref        = {__panel_ref}
              role       = "dialog"
              tabIndex   = {-1}
              transition = {{ duration: __reduced_motion ? 0 : 0.16, ease: [0.32, 0.72, 0, 1] }}
            >
              <motion.button
                animate           = {{ backgroundColor: __pure_hue }}
                aria-keyshortcuts = "ArrowUp ArrowDown ArrowLeft ArrowRight"
                aria-label        = {`${label} saturation and brightness`}
                className         = "relative block h-[124px] w-full cursor-crosshair touch-none overflow-hidden rounded-xl border-0 p-0 outline-none focus-visible:opacity-90"
                onKeyDown         = {move_field_with_key}
                onPointerCancel   = {stop_field}
                onPointerDown     = {start_field}
                onPointerMove     = {move_field}
                onPointerUp       = {stop_field}
                type              = "button"
              >
                <span aria-hidden="true" className="absolute inset-0 bg-[linear-gradient(to_right,#fff,transparent)]" />
                <span
                  aria-hidden = "true"
                  className   = "absolute inset-0 bg-[linear-gradient(to_bottom,transparent,#000)]"
                />
                <motion.span
                  animate     = {{ left: `${__saturation}%`, top: `${100 - __value_amount}%` }}
                  aria-hidden = "true"
                  className   = "pointer-events-none absolute size-3.5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white bg-transparent shadow-[0_1px_5px_rgba(0,0,0,0.8)]"
                  transition  = {{ duration: __reduced_motion ? 0 : 0.1, ease: "easeOut" }}
                />
                <span className="sr-only">
                  {Math.round(__saturation)}% saturation, {Math.round(__value_amount)}% brightness</span>
              </motion.button>

              <div className="relative mt-2 h-6">
                <span
                  aria-hidden = "true"
                  className   = "absolute inset-x-0 top-1/2 h-2.5 -translate-y-1/2 rounded-full border border-white/10 bg-[linear-gradient(to_right,#f00,#ff0,#0f0,#0ff,#00f,#f0f,#f00)] shadow-[inset_0_1px_2px_rgba(0,0,0,0.34)]"
                />
                <motion.span
                  animate     = {{ left: `${(__hue / 360) * 100}%` }}
                  aria-hidden = "true"
                  className   = "pointer-events-none absolute top-1/2 size-4 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white bg-transparent shadow-[0_1px_5px_rgba(0,0,0,0.68)]"
                  transition  = {{ duration: __reduced_motion ? 0 : 0.1, ease: "easeOut" }}
                />
                <input
                  aria-label = {`${label} hue`}
                  className  = "absolute inset-0 size-full cursor-pointer appearance-none opacity-0"
                  max        = {360}
                  min        = {0}
                  onChange={(event) =>
                    on_change(hsv_to_hex(event.currentTarget.valueAsNumber, __saturation, __value_amount))
                  }
                  type  = "range"
                  value = {__hue}
                />
              </div>

              <div className="mt-2 flex items-center gap-2">
                <motion.span
                  animate     = {{ backgroundColor: __value }}
                  aria-hidden = "true"
                  className   = "size-8 shrink-0 rounded-lg border border-white/10 shadow-[inset_0_1px_0_rgba(255,255,255,0.22)]"
                  transition  = {{ duration: __reduced_motion ? 0 : 0.15, ease: "easeOut" }}
                />
                <label className="flex h-8 min-w-0 flex-1 items-center rounded-lg border border-settings-border bg-settings-secondary px-2 outline-none focus-within:ring-2 focus-within:ring-[#478af7]">
                  <span className="text-[11px] leading-4 font-medium text-settings-text-tertiary">HEX</span>
                  <input
                    aria-label = {`${label} hex value`}
                    className  = "h-full min-w-0 flex-1 border-0 bg-transparent px-2 text-[13px] leading-[18px] font-medium tabular-nums text-settings-text-primary uppercase outline-none"
                    maxLength  = {7}
                    onBlur     = {commit_hex}
                    onChange   = {(event) => set_draft(event.currentTarget.value)}
                    onKeyDown={(event) => {

                      if (event.key === "Enter") commit_hex();

                    }}
                    spellCheck = {false}
                    value      = {draft}
                  />
                </label>
              </div>

              <div className="mt-2 grid grid-cols-8 gap-1.5" role="group" aria-label={`${label} presets`}>
                {__color_presets.map((preset) => (
                  <motion.button
                    animate    = {{ backgroundColor: preset }}
                    aria-label = {`Use color ${preset}`}
                    className  = "aspect-square w-full cursor-pointer rounded-full border-0 p-0 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-white/85"
                    key        = {preset}
                    onClick    = {() => on_change(preset)}
                    type       = "button"
                    whileHover = {{ scale: __reduced_motion ? 1 : 1.06 }}
                    whileTap   = {{ scale: __reduced_motion ? 1 : 0.94 }}
                  />
                ))}
              </div>
            </motion.div>
          )}
        </AnimatePresence>,
        document.body
      )}
    </>

  );

}
