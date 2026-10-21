import { motion, useReducedMotion, type HTMLMotionProps } from "motion/react";
import { useState } from "react";

import { __icon as __Icon } from "../icons/__icon";

type button_props = Omit<HTMLMotionProps<"button">, "children"> & {
  icon?: string;
  label: string;
};

const __swap = {

  duration: 0.22,
  ease: [0.16, 1, 0.3, 1]

} as const;

/**begin button */
export function __button({ className = "", icon, label, onBlur, onFocus, ...props }: button_props) {

  const [active, set_active] = useState(false);
  const __reduced_motion     = useReducedMotion();
  const __transition         = __reduced_motion ? { duration: 0 } : __swap;

  return (

    <motion.button
      className={`flex h-6 cursor-pointer items-center gap-1 overflow-hidden border-0 bg-transparent p-0 text-[11px] font-medium tracking-[-0.015em] text-white outline-0 disabled:cursor-wait disabled:opacity-45 ${className}`}
      onBlur={(event) => {

        set_active(false);
        onBlur?.(event);

      }}
      onFocus={(event) => {

        set_active(true);
        onFocus?.(event);

      }}
      onHoverEnd   = {() => set_active(false)}
      onHoverStart = {() => set_active(true)}
      transition   = {{ duration: 0.14, ease: "easeOut" }}
      type         = "button"
      whileTap     = {{ scale: __reduced_motion ? 1 : 0.97 }}
      {...props}
    >
      <span className="relative block h-4 overflow-hidden leading-4">
        <motion.span
          animate    = {{ filter: active ? "blur(3px)" : "blur(0px)", opacity: active ? 0 : 1, y: active ? -16 : 0 }}
          className  = "block whitespace-nowrap"
          transition = {__transition}
        >
          {label}
        </motion.span>
        <motion.span
          animate     = {{ filter: active ? "blur(0px)" : "blur(3px)", opacity: active ? 1 : 0, y: active ? -16 : 0 }}
          aria-hidden = "true"
          className   = "block whitespace-nowrap"
          initial     = {false}
          transition  = {__transition}
        >
          {label}
        </motion.span>
      </span>
      {icon && (
        <motion.span animate={{ x: active ? 1.5 : 0, y: active ? -1.5 : 0 }} transition={__transition}>
          <__Icon class_name="size-3" src={icon} />
        </motion.span>
      )}
    </motion.button>

  );

}
