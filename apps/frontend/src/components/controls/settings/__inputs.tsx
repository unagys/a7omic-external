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
import { format_key_code, get_key_code, get_mouse_code } from "../../../lib/input/__keybind";
import type { control_shape } from "./__shared";

type keybind_props<value_type extends number | string> = {
  disabled?: boolean;
  label: string;
  on_change: (value: value_type) => void;
  pill?: boolean;
  shape?: control_shape;
  value: value_type;
};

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

export type settings_range_value = readonly [number, number];

type range_slider_props = Omit<slider_props, "on_change" | "value"> & {
  on_change: (value: settings_range_value) => void;
  value: settings_range_value;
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

/**begin settings keybind */
export function __settings_keybind<value_type extends number | string>({
  disabled = false,
  label,
  on_change,
  pill = false,
  shape = "default",
  value
}: keybind_props<value_type>) {

  const [listening, set_listening] = useState(false);
  const __reduced_motion           = useReducedMotion();
  const __bound                    = typeof value === "number" ? value !== 0 : !["", "None", "Unbound"].includes(value);
  const __left_shape               =
    shape === "single" || shape === "start" || (shape === "default" && pill)
      ? "rounded-l-full"
      : shape === "default"
        ? "rounded-l-lg"
        : "rounded-l-[10px]";
  const __right_shape              =
    shape === "single" || shape === "end" || (shape === "default" && pill)
      ? "rounded-r-full"
      : shape === "default"
        ? "rounded-r-lg"
        : "rounded-r-[10px]";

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
        aria-label = {`${label}: ${listening ? "press a shortcut" : __value}`}
        className  = {`flex min-w-0 items-center gap-1.5 border bg-settings-primary px-2 text-[13px] leading-[18px] font-medium outline-none focus-visible:z-10 focus-visible:ring-2 focus-visible:ring-[#478af7] ${__bound && !listening ? `${__left_shape} border-r-0` : `${__left_shape} ${__right_shape}`} ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer hover:border-settings-border-hover hover:bg-settings-tertiary-hover hover:text-settings-text-primary"} ${listening ? "border-[#5790f7] text-settings-text-primary ring-1 ring-[#5790f7]/35" : "border-settings-border text-settings-text-secondary"}`}
        disabled   = {disabled}
        onClick    = {() => set_listening(true)}
        transition = {{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
        type       = "button"
        whileTap   = {{ scale: __reduced_motion ? 1 : 0.98 }}
      >
        <RiKeyboardBoxLine aria-hidden="true" className="size-4" />
        <AnimatePresence initial={false} mode="wait">
          <motion.span
            animate    = {{ filter: "blur(0px)", opacity: 1, y: 0 }}
            exit       = {{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, y: __reduced_motion ? 0 : -3 }}
            initial    = {{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, y: __reduced_motion ? 0 : 3 }}
            key        = {listening ? "listening" : __value}
            transition = {{ duration: __reduced_motion ? 0 : 0.15, ease: "easeOut" }}
          >
            {listening ? "Press keys…" : __value}
          </motion.span>
        </AnimatePresence>
      </motion.button>
      {__bound && !listening ? (
        <motion.button
          aria-label = {`Clear ${label}`}
          className  = {`grid w-7 place-items-center ${__right_shape} border border-settings-border bg-settings-primary p-0 text-settings-text-tertiary outline-none focus-visible:z-10 focus-visible:ring-2 focus-visible:ring-[#478af7] ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer hover:border-settings-border-hover hover:bg-settings-tertiary-hover hover:text-settings-text-primary"}`}
          disabled   = {disabled}
          onClick    = {clear_keybind}
          title      = "Remove keybind"
          transition = {{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
          type       = "button"
          whileTap   = {{ scale: __reduced_motion ? 1 : 0.96 }}
        >
          <RiCloseLine aria-hidden="true" className="size-3.5" />
        </motion.button>
      ) : null}
    </div>

  );

}

function slider_precision(step: number) {

  const __text = step.toString();

  return __text.includes(".") ? (__text.split(".")[1]?.length ?? 0) : 0;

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
export function __settings_text_input({
  disabled = false,
  input_mode = "text",
  label,
  max_length = 255,
  on_change,
  placeholder,
  value
}: text_input_props) {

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
      aria-label   = {label}
      autoComplete = "off"
      className    = "h-8 w-[218px] rounded-lg border border-settings-border bg-settings-primary px-2.5 text-[13px] text-settings-text-primary outline-none placeholder:text-settings-text-tertiary focus-visible:ring-2 focus-visible:ring-[#478af7] disabled:cursor-not-allowed disabled:opacity-45"
      disabled     = {disabled}
      inputMode    = {input_mode}
      maxLength    = {max_length}
      onBlur       = {commit}
      onChange={(event) =>
        set_draft(input_mode === "numeric" ? event.target.value.replace(/\D/g, "") : event.target.value)
      }
      onKeyDown={(event) => {

        if (event.key === "Enter") event.currentTarget.blur();
        if (event.key === "Escape") {
          set_draft(value);
          event.currentTarget.blur();
        }

      }}
      placeholder = {placeholder}
      type        = "text"
      value       = {draft}
    />

  );

}

/**begin settings slider */
export function __settings_slider({
  disabled = false,
  fixed_decimals,
  label,
  max = 100,
  min = 0,
  on_change,
  step = 1,
  suffix = "%",
  value
}: slider_props) {

  const [editing, set_editing] = useState(false);
  const [draft, set_draft]     = useState("");
  const __reduced_motion       = useReducedMotion();
  const __editor_ref           = useRef<HTMLInputElement>(null);
  const __value_drag           = useRef<{ pointer_id: number; start_x: number } | null>(null);
  const __value                = clamp_slider(value, min, max, step);
  const __progress             = slider_progress(__value, min, max);
  const __thumb_position       = slider_thumb_position(__progress);
  const __fill_inset           = slider_fill_inset(100 - __progress);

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

    <div
      className        = {`relative h-8 w-[218px] overflow-hidden rounded-[10px] bg-settings-tertiary ring-1 ring-inset ring-settings-border ${disabled ? "opacity-40" : ""}`}
      data-slider-kind = "single"
    >
      <motion.span
        animate   = {{ right: __fill_inset }}
        className = "pointer-events-none absolute inset-y-0 left-0 rounded-[10px] bg-settings-text-primary/14"
        data-slider-fill
        transition={{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }}
      />
      <motion.span
        animate           = {{ left: __thumb_position }}
        className         = "pointer-events-none absolute top-1/2 z-10 h-[18px] w-[3px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-settings-text-primary/48 shadow-[0_1px_3px_rgba(0,0,0,0.2)]"
        data-slider-thumb = "single"
        transition        = {{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }}
      />
      <input
        aria-label = {label}
        className  = {`absolute inset-0 z-20 size-full opacity-0 ${disabled ? "cursor-not-allowed" : "cursor-pointer"}`}
        disabled   = {disabled}
        max        = {max}
        min        = {min}
        onChange   = {(event) => on_change(Number(event.target.value))}
        step       = {step}
        type       = "range"
        value      = {__value}
      />
      {editing ? (
        <span
          className     = "absolute inset-y-0 right-2.5 z-30 flex w-[92px] items-center justify-end text-[13px] leading-4 font-semibold tabular-nums text-settings-text-primary"
          onPointerDown = {(event) => event.stopPropagation()}
        >
          <input
            aria-label = {`${label} custom value`}
            className  = "min-w-0 flex-1 border-0 bg-transparent p-0 text-right font-sans text-[13px] leading-4 font-semibold tabular-nums text-settings-text-primary outline-none"
            inputMode  = "decimal"
            onBlur     = {commit_edit}
            onChange   = {(event) => set_draft(event.target.value)}
            onKeyDown  = {edit_key}
            ref        = {__editor_ref}
            spellCheck = {false}
            type       = "text"
            value      = {draft}
          />
          <span className="shrink-0">{suffix.startsWith(" ") ? `\u00a0${suffix.trimStart()}` : suffix}</span>
        </span>
      ) : (
        <button
          aria-label      = {`Set ${label} custom value`}
          className       = "absolute inset-y-0 right-2.5 z-30 max-w-[92px] cursor-ew-resize truncate border-0 bg-transparent p-0 text-right text-[13px] leading-4 font-semibold tabular-nums text-settings-text-primary outline-none"
          disabled        = {disabled}
          onDoubleClick   = {begin_edit}
          onPointerCancel = {stop_value_drag}
          onPointerDown   = {start_value_drag}
          onPointerMove   = {move_value_drag}
          onPointerUp     = {stop_value_drag}
          title           = "Drag to adjust; double-click to enter a custom value"
          type            = "button"
        >
          {slider_value_text(__value, step, fixed_decimals)}
          {suffix}
        </button>
      )}
    </div>

  );

}

/**begin settings range slider */
export function __settings_range_slider({
  disabled = false,
  label,
  max = 100,
  min = 0,
  on_change,
  step = 1,
  suffix = "%",
  value
}: range_slider_props) {

  const [editing, set_editing] = useState(false);
  const [draft, set_draft]     = useState("");
  const __reduced_motion       = useReducedMotion();
  const __active_thumb         = useRef<"lower" | "upper" | null>(null);
  const __editor_ref           = useRef<HTMLInputElement>(null);
  const __value_drag           = useRef<{ pointer_id: number; start_x: number; thumb: "lower" | "upper" | null } | null>(null);
  const __first                = clamp_slider(value[0], min, max, step);
  const __second               = clamp_slider(value[1], min, max, step);
  const __lower                = Math.min(__first, __second);
  const __upper                = Math.max(__first, __second);
  const __lower_progress       = slider_progress(__lower, min, max);
  const __upper_progress       = slider_progress(__upper, min, max);
  const __lower_position       = slider_thumb_position(__lower_progress);
  const __upper_position       = slider_thumb_position(__upper_progress);
  const __lower_fill_inset     = slider_fill_inset(__lower_progress);
  const __upper_fill_inset     = slider_fill_inset(100 - __upper_progress);
  const __transition           = { duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] } as const;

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
    const __thumb          =
      __lower_distance === __upper_distance
        ? __next <= __lower
          ? "lower"
          : "upper"
        : __lower_distance < __upper_distance
          ? "lower"
          : "upper";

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
      className        = {`relative h-8 w-[218px] touch-none overflow-hidden rounded-[10px] bg-settings-tertiary ring-1 ring-inset ring-settings-separator ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"}`}
      data-slider-kind = "range"
      onPointerCancel  = {stop_pointer}
      onPointerDown    = {start_pointer}
      onPointerMove    = {move_pointer}
      onPointerUp      = {stop_pointer}
    >
      <motion.span
        animate   = {{ left: __lower_fill_inset, right: __upper_fill_inset }}
        className = "pointer-events-none absolute inset-y-0 rounded-[10px] bg-settings-text-primary/14"
        data-slider-fill
        transition={__transition}
      />
      <motion.span
        animate           = {{ left: __lower_position }}
        className         = "pointer-events-none absolute top-1/2 z-10 h-[18px] w-[3px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-settings-text-primary/48 shadow-[0_1px_3px_rgba(0,0,0,0.2)]"
        data-slider-thumb = "lower"
        transition        = {__transition}
      />
      <motion.span
        animate           = {{ left: __upper_position }}
        className         = "pointer-events-none absolute top-1/2 z-10 h-[18px] w-[3px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-settings-text-primary/48 shadow-[0_1px_3px_rgba(0,0,0,0.2)]"
        data-slider-thumb = "upper"
        transition        = {__transition}
      />
      <input
        aria-label = {`${label} minimum`}
        className  = "pointer-events-none absolute inset-0 size-full opacity-0"
        disabled   = {disabled}
        max        = {max}
        min        = {min}
        onChange   = {(event) => change_thumb("lower", Number(event.target.value))}
        step       = {step}
        type       = "range"
        value      = {__lower}
      />
      <input
        aria-label = {`${label} maximum`}
        className  = "pointer-events-none absolute inset-0 size-full opacity-0"
        disabled   = {disabled}
        max        = {max}
        min        = {min}
        onChange   = {(event) => change_thumb("upper", Number(event.target.value))}
        step       = {step}
        type       = "range"
        value      = {__upper}
      />
      {editing ? (
        <span
          className     = "absolute inset-y-0 right-2.5 z-30 flex w-[116px] items-center justify-end text-[13px] leading-4 font-semibold tabular-nums text-settings-text-primary"
          onPointerDown = {(event) => event.stopPropagation()}
        >
          <input
            aria-label = {`${label} custom range`}
            className  = "min-w-0 flex-1 border-0 bg-transparent p-0 text-right font-sans text-[13px] leading-4 font-semibold tabular-nums text-settings-text-primary outline-none"
            inputMode  = "decimal"
            onBlur     = {commit_edit}
            onChange   = {(event) => set_draft(event.target.value)}
            onKeyDown  = {edit_key}
            ref        = {__editor_ref}
            spellCheck = {false}
            type       = "text"
            value      = {draft}
          />
          <span className="shrink-0">{suffix.startsWith(" ") ? `\u00a0${suffix.trimStart()}` : suffix}</span>
        </span>
      ) : (
        <button
          aria-label      = {`Set ${label} custom range`}
          className       = "absolute inset-y-0 right-2.5 z-30 max-w-[116px] cursor-ew-resize truncate border-0 bg-transparent p-0 text-right text-[13px] leading-4 font-semibold tabular-nums text-settings-text-primary outline-none"
          disabled        = {disabled}
          onDoubleClick   = {begin_edit}
          onPointerCancel = {stop_value_drag}
          onPointerDown   = {start_value_drag}
          onPointerMove   = {move_value_drag}
          onPointerUp     = {stop_value_drag}
          title           = "Drag to adjust; double-click to enter a custom range"
          type            = "button"
        >
          {slider_value_text(__lower, step)} – {slider_value_text(__upper, step)}
          {suffix}
        </button>
      )}
    </div>

  );

}
