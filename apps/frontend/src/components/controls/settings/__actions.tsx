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
import { control_shape_class } from "./__shared";
import type { control_shape } from "./__shared";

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

type collapsible_controls_props = {
  checked?: boolean;
  children: ReactNode;
  disabled?: boolean;
  label: string;
  on_change?: (checked: boolean) => void;
};

type toggle_props = {
  checked: boolean;
  disabled?: boolean;
  label: string;
  on_change: (checked: boolean) => void;
};

/**begin collapsible binding controls */
export function __settings_collapsible_controls({
  checked,
  children,
  disabled = false,
  label,
  on_change
}: collapsible_controls_props) {

  const [expanded, set_expanded] = useState(false);
  const __reduced_motion         = useReducedMotion();

  return (

    <div aria-label={`${label} binding controls`} className="flex items-center justify-end gap-2.5">
      <motion.button
        animate       = {{ color: expanded ? "var(--color-settings-text-primary)" : "var(--color-settings-text-secondary)" }}
        aria-expanded = {expanded}
        aria-label    = {`${label} keybind settings`}
        className     = {`grid size-5 shrink-0 place-items-center border-0 bg-transparent p-0 outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"}`}
        disabled      = {disabled}
        onClick       = {() => set_expanded((current) => !current)}
        title         = "Show keybind settings"
        transition    = {{ duration: __reduced_motion ? 0 : 0.14, ease: "easeOut" }}
        type          = "button"
        {...(disabled
          ? {}
          : {
              whileHover: { color: "var(--color-settings-text-primary)" },
              whileTap: { scale: __reduced_motion ? 1 : 0.88 }
            })}
      >
        <motion.span
          animate    = {{ rotate: expanded ? 180 : 0 }}
          className  = "grid place-items-center"
          transition = {{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}
        >
          <RiArrowLeftSLine aria-hidden="true" className="size-5" />
        </motion.span>
      </motion.button>

      <AnimatePresence initial={false}>
        {expanded ? (
          <motion.div
            animate    = {{ opacity: 1, width: "auto" }}
            aria-label = {`${label} keybind settings panel`}
            className  = "flex h-8 origin-right items-stretch justify-end gap-1.5 overflow-hidden"
            exit       = {{ opacity: 0, width: 0 }}
            initial    = {{ opacity: 0, width: 0 }}
            transition = {{ duration: __reduced_motion ? 0 : 0.24, ease: [0.22, 1, 0.36, 1] }}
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
export function __settings_button({
  animated_text_weight = "inherit",
  aria_label,
  disabled = false,
  icon: __ButtonIcon,
  label,
  on_click,
  pill = false,
  press_scale = 0.98,
  shape = "default",
  text_prefix = "",
  text_suffix = "",
  tone = "default"
}: button_props) {

  const [settled_label, set_settled_label] = useState(label);
  const __reduced_motion                   = useReducedMotion();
  const __split_start                      = label.startsWith(text_prefix) ? text_prefix.length : 0;
  const __split_end                        = text_suffix && label.endsWith(text_suffix) ? label.length - text_suffix.length : label.length;
  const __prefix                           = label.slice(0, __split_start);
  const __animated_text                    = label.slice(__split_start, Math.max(__split_start, __split_end));
  const __animated_weight                  = animated_text_weight === "normal" ? "font-normal" : "";
  const __suffix                           = label.slice(Math.max(__split_start, __split_end));
  const __animating_text                   = settled_label !== label;
  const __tone                             =
    tone === "primary"
      ? "border-settings-text-primary bg-settings-text-primary text-settings-full"
      : tone === "success"
        ? "border-[#4fbd59] bg-[#4fbd59] text-white"
        : `border-settings-border bg-settings-primary ${tone === "danger" ? "text-[#e77777]" : "text-settings-text-primary"}`;
  const __shape                            = control_shape_class(shape, pill ? "rounded-full" : "rounded-lg");

  return (

    <motion.button
      aria-label = {aria_label ?? label}
      className  = {`flex h-8 shrink-0 items-center gap-1 whitespace-nowrap border px-2 py-1.5 text-[14px] leading-5 font-medium outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${__shape} ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"} ${__tone}`}
      disabled   = {disabled}
      layout     = "size"
      onClick    = {on_click}
      transition={{
        duration: __reduced_motion ? 0 : 0.32,
        ease: [0.22, 1, 0.36, 1],
        layout: { duration: __reduced_motion ? 0 : 0.34, ease: [0.22, 1, 0.36, 1] }
      }}
      type       = "button"
      whileHover = {{ opacity: 0.82 }}
      whileTap   = {{ scale: __reduced_motion ? 1 : press_scale }}
    >
      {__ButtonIcon ? (
        <AnimatePresence initial={false} mode="popLayout">
          <motion.span
            animate   = {{ filter: "blur(0px)", opacity: 1, scale: 1 }}
            className = "grid size-4 shrink-0 place-items-center"
            exit={{
              filter: __reduced_motion ? "blur(0px)" : "blur(9px)",
              opacity: 0,
              scale: __reduced_motion ? 1 : 0.72
            }}
            initial={{
              filter: __reduced_motion ? "blur(0px)" : "blur(9px)",
              opacity: 0,
              scale: __reduced_motion ? 1 : 0.72
            }}
            key        = {label}
            transition = {{ duration: __reduced_motion ? 0 : 0.34, ease: [0.22, 1, 0.36, 1] }}
          >
            <__ButtonIcon aria-hidden="true" className="size-4" />
          </motion.span>
        </AnimatePresence>
      ) : null}
      <span className="flex items-center">
        {__prefix}
        <AnimatePresence initial={false} mode="popLayout">
          <motion.span
            animate   = {{ filter: "blur(0px)", opacity: 1, scale: 1, y: 0 }}
            className = {`inline-block origin-left ${__animated_weight}`}
            exit={{
              filter: __reduced_motion ? "blur(0px)" : "blur(8px)",
              opacity: 0,
              scale: __reduced_motion ? 1 : 0.9,
              y: __reduced_motion ? 0 : -5
            }}
            key        = {__animated_text}
            transition = {{ duration: __reduced_motion ? 0 : 0.24, ease: [0.22, 1, 0.36, 1] }}
          >
            {__animating_text
              ? Array.from(__animated_text).map((character, index, characters) => (
                  <motion.span
                    animate   = {{ filter: "blur(0px)", opacity: 1, scale: 1, y: 0 }}
                    className = "inline-block origin-center"
                    initial={{
                      filter: __reduced_motion ? "blur(0px)" : "blur(8px)",
                      opacity: 0,
                      scale: __reduced_motion ? 1 : 0.9,
                      y: __reduced_motion ? 0 : 5
                    }}
                    key={`${character}-${index}`}
                    transition={{
                      delay: __reduced_motion ? 0 : index * 0.055,
                      duration: __reduced_motion ? 0 : 0.28,
                      ease: [0.22, 1, 0.36, 1]
                    }}
                    {...(index === characters.length - 1
                      ? { onAnimationComplete: () => set_settled_label(label) }
                      : {})}
                  >
                    {character}
                  </motion.span>
                ))
              : __animated_text}
          </motion.span>
        </AnimatePresence>
        {__suffix ? <span className="whitespace-pre">{__suffix}</span> : null}
      </span>
    </motion.button>

  );

}

/**begin settings toggle */
export function __settings_toggle({ checked, disabled = false, label, on_change }: toggle_props) {

  const __reduced_motion = useReducedMotion();

  return (

    <motion.button
      aria-checked  = {checked}
      aria-disabled = {disabled}
      aria-label    = {label}
      className     = {`relative h-6 w-[42px] overflow-hidden rounded-full border-0 bg-v2-toggle-track p-[3px] shadow-[inset_0_1.5px_0_rgba(255,255,255,0.03)] outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] focus-visible:ring-offset-2 focus-visible:ring-offset-settings-secondary ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"}`}
      disabled      = {disabled}
      onClick       = {() => on_change(!checked)}
      role          = "switch"
      type          = "button"
      whileTap      = {{ scale: __reduced_motion ? 1 : 0.96 }}
    >
      <motion.span
        animate    = {{ opacity: checked ? 1 : 0 }}
        className  = "absolute inset-0 rounded-full bg-settings-accent-500 shadow-[inset_0_1.5px_0_rgba(255,255,255,0.18)]"
        initial    = {false}
        transition = {{ duration: __reduced_motion ? 0 : 0.18, ease: "easeOut" }}
      />
      <motion.span
        animate    = {{ x: checked ? 18 : 0 }}
        className  = "relative block size-[18px] rounded-full bg-v2-toggle-thumb shadow-[0_3px_3px_rgba(0,0,0,0.03),0_0.75px_0_rgba(0,0,0,0.05)]"
        transition = {__reduced_motion ? { duration: 0 } : { damping: 23, mass: 0.55, stiffness: 430, type: "spring" }}
      />
    </motion.button>

  );

}

const __SettingsToggle = __settings_toggle;
