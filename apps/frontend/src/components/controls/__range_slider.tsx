import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import {
  useEffect,
  useRef,
  useState,
  type KeyboardEvent as keyboard_event,
  type PointerEvent as pointer_event
} from "react";

type range_slider_props = {
  label: string;
  max?: number;
  min?: number;
  on_change: (value: readonly [number, number]) => void;
  prefix?: string;
  show_value?: boolean;
  step?: number;
  value: readonly [number, number];
};

const __ease = [0.22, 1, 0.36, 1] as const;

const __styles = {

  __bubble:
    "pointer-events-none absolute bottom-[31px] z-20 inline-flex h-[27px] min-w-[43px] -translate-x-1/2 items-center justify-center rounded-[9px] border border-[#e1e1e1] bg-white px-2 text-[13px] leading-none font-medium tracking-[-0.02em] text-[#101010] shadow-[0_2px_6px_rgba(0,0,0,0.22)]",
  __handle:
    "absolute top-1/2 z-10 size-4 -translate-x-1/2 -translate-y-1/2 cursor-grab appearance-none rounded-full border border-white/25 bg-white p-0 outline-none shadow-[0_1px_4px_rgba(0,0,0,0.35)] active:cursor-grabbing focus-visible:ring-2 focus-visible:ring-[#478af7] focus-visible:ring-offset-2 focus-visible:ring-offset-settings-secondary",
  __root: "relative h-6 w-[210px] touch-none select-none"

} as const;

/**begin range slider */
export function __range_slider({
  label,
  max = 100,
  min = 0,
  on_change,
  prefix = "",
  show_value = false,
  step = 1,
  value
}: range_slider_props) {

  const __reduced_motion       = useReducedMotion();
  const [__active, set_active] = useState<"low" | "high" | null>(null);
  const __drag_ref             = useRef<"low" | "high" | null>(null);
  const __high_ref             = useRef<HTMLButtonElement>(null);
  const [__low, __high]        = value;
  const __low_ref              = useRef<HTMLButtonElement>(null);
  const __root_ref             = useRef<HTMLDivElement>(null);
  const __size                 = max - min;
  const __low_progress         = ((__low - min) / __size) * 100;
  const __high_progress        = ((__high - min) / __size) * 100;
  const __transition           = { duration: __reduced_motion ? 0 : 0.16, ease: __ease } as const;

  useEffect(() => {

    function close_value(event: PointerEvent) {

      if (__root_ref.current?.contains(event.target as Node)) return;

      set_active(null);

    }

    document.addEventListener("pointerdown", close_value);

    return () => document.removeEventListener("pointerdown", close_value);

  }, []);

  function set_low(next_value: number) {

    const __next = Math.min(next_value, __high - step);

    on_change([__next, __high]);

  }

  function set_high(next_value: number) {

    const __next = Math.max(next_value, __low + step);

    on_change([__low, __next]);

  }

  function get_value(client_x: number) {

    const __bounds = __root_ref.current?.getBoundingClientRect();

    if (!__bounds) return min;

    const __progress = Math.min(1, Math.max(0, (client_x - __bounds.left) / __bounds.width));
    const __steps    = Math.round((__progress * __size) / step);

    return min + __steps * step;

  }

  function set_drag_value(client_x: number) {

    const __next = get_value(client_x);

    if (__drag_ref.current === "low") set_low(__next);
    if (__drag_ref.current === "high") set_high(__next);

  }

  function start_drag(event: pointer_event<HTMLDivElement>) {

    const __next  = get_value(event.clientX);
    const __thumb = Math.abs(__next - __low) <= Math.abs(__next - __high) ? "low" : "high";

    __drag_ref.current = __thumb;
    set_active(__thumb);
    event.currentTarget.setPointerCapture(event.pointerId);

    if (__thumb === "low") __low_ref.current?.focus();
    if (__thumb === "high") __high_ref.current?.focus();

    set_drag_value(event.clientX);

  }

  function move_drag(event: pointer_event<HTMLDivElement>) {

    if (!event.currentTarget.hasPointerCapture(event.pointerId)) return;

    set_drag_value(event.clientX);

  }

  function stop_drag(event: pointer_event<HTMLDivElement>) {

    if (event.currentTarget.hasPointerCapture(event.pointerId))
      event.currentTarget.releasePointerCapture(event.pointerId);

    __drag_ref.current = null;
    set_active(null);

  }

  function change_with_key(event: keyboard_event<HTMLButtonElement>, thumb: "low" | "high") {

    const __current = thumb === "low" ? __low : __high;
    let __next      = __current;

    if (event.key === "ArrowLeft" || event.key === "ArrowDown") __next -= step;
    if (event.key === "ArrowRight" || event.key === "ArrowUp") __next += step;
    if (event.key === "Home") __next = thumb === "low" ? min : __low + step;
    if (event.key === "End") __next = thumb === "low" ? __high - step : max;
    if (__next === __current) return;

    event.preventDefault();
    set_active(thumb);

    if (thumb === "low") set_low(__next);
    if (thumb === "high") set_high(__next);

  }

  return (

    <div
      aria-label      = {label}
      className       = {__styles.__root}
      onPointerCancel = {stop_drag}
      onPointerDown   = {start_drag}
      onPointerMove   = {move_drag}
      onPointerUp     = {stop_drag}
      ref             = {__root_ref}
      role            = "group"
    >
      <span className="sr-only">{label}</span>
      {show_value ? (
        <output className="pointer-events-none absolute right-0 -top-[23px] text-[13px] leading-[18px] tabular-nums text-settings-text-secondary">
          {__low} - {__high}
        </output>
      ) : null}
      <span className="absolute top-1/2 right-0 left-0 h-1.5 -translate-y-1/2 rounded-full bg-settings-tertiary" />
      <motion.span
        animate    = {{ left: `${__low_progress}%`, right: `${100 - __high_progress}%` }}
        className  = "pointer-events-none absolute top-1/2 z-[1] h-1.5 -translate-y-1/2 rounded-full bg-gradient-to-r from-settings-accent-500 to-settings-accent-600"
        transition = {__transition}
      />
      <AnimatePresence initial={false}>
        {__active === "low" ? (
          <motion.output
            animate    = {{ left: `${__low_progress}%`, opacity: 1, scale: 1, y: 0 }}
            className  = {__styles.__bubble}
            exit       = {{ opacity: 0, scale: 0.96, y: 2 }}
            initial    = {{ left: `${__low_progress}%`, opacity: 0, scale: 0.96, y: 2 }}
            key        = "low-value"
            transition = {__transition}
          >
            {prefix}
            {__low}
            <span className="absolute -bottom-[4px] left-1/2 size-2 -translate-x-1/2 rotate-45 border-r border-b border-[#e1e1e1] bg-white" />
          </motion.output>
        ) : null}
        {__active === "high" ? (
          <motion.output
            animate    = {{ left: `${__high_progress}%`, opacity: 1, scale: 1, y: 0 }}
            className  = {__styles.__bubble}
            exit       = {{ opacity: 0, scale: 0.96, y: 2 }}
            initial    = {{ left: `${__high_progress}%`, opacity: 0, scale: 0.96, y: 2 }}
            key        = "high-value"
            transition = {__transition}
          >
            {prefix}
            {__high}
            <span className="absolute -bottom-[4px] left-1/2 size-2 -translate-x-1/2 rotate-45 border-r border-b border-[#e1e1e1] bg-white" />
          </motion.output>
        ) : null}
      </AnimatePresence>
      <motion.button
        animate       = {{ left: `${__low_progress}%` }}
        aria-label    = {`${label} minimum`}
        aria-valuemax = {__high - step}
        aria-valuemin = {min}
        aria-valuenow = {__low}
        className     = {__styles.__handle}
        onBlur        = {() => set_active(null)}
        onKeyDown     = {(event) => change_with_key(event, "low")}
        onKeyUp       = {() => set_active(null)}
        ref           = {__low_ref}
        role          = "slider"
        transition    = {__transition}
        type          = "button"
      />
      <motion.button
        animate       = {{ left: `${__high_progress}%` }}
        aria-label    = {`${label} maximum`}
        aria-valuemax = {max}
        aria-valuemin = {__low + step}
        aria-valuenow = {__high}
        className     = {__styles.__handle}
        onBlur        = {() => set_active(null)}
        onKeyDown     = {(event) => change_with_key(event, "high")}
        onKeyUp       = {() => set_active(null)}
        ref           = {__high_ref}
        role          = "slider"
        transition    = {__transition}
        type          = "button"
      />
    </div>

  );

}
