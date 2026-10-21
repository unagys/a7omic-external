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
import { __central_icon as __CentralIcon } from "../../icons/__central_icon";
import { control_shape_class } from "./__shared";
import type { control_shape } from "./__shared";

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

const __notice_icons = {

  info: RiInformationLine,
  success: RiCheckboxCircleLine,
  warning: RiErrorWarningLine

} as const;

const __notice_tones = {

  info: "text-[#78a4fb]",
  success: "text-[#57c786]",
  warning: "text-[#d9aa62]"

} as const;

/**begin settings notify */
export function __settings_notify({
  checked,
  disabled = false,
  label,
  on_change,
  pill = false,
  shape = "default"
}: notify_props) {

  const __reduced_motion = useReducedMotion();
  const __shape          =
    shape === "start"
      ? "rounded-full v2-round-corners"
      : control_shape_class(shape, pill ? "rounded-full" : "rounded-lg");
  const __size           = shape === "start" ? "h-8 w-10" : "size-8";

  return (

    <motion.button
      animate={{
        backgroundColor: checked ? "var(--color-settings-secondary-hover)" : "var(--color-settings-primary)",
        borderColor: checked ? "var(--color-settings-border-hover)" : "var(--color-settings-border)",
        color: checked ? "var(--color-settings-text-primary)" : "var(--color-settings-text-secondary)"
      }}
      aria-label   = {label}
      aria-pressed = {checked}
      className    = {`grid ${__size} place-items-center ${__shape} border p-0 outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer"}`}
      disabled     = {disabled}
      initial      = {false}
      onClick      = {() => on_change(!checked)}
      title        = {checked ? "Disable shortcut notification" : "Enable shortcut notification"}
      transition   = {{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
      type         = "button"
      whileHover   = {{ borderColor: "var(--color-settings-border-hover)", color: "var(--color-settings-text-primary)" }}
      whileTap     = {{ scale: __reduced_motion ? 1 : 0.96 }}
    >
      <__CentralIcon
        class_name = {`size-4 ${checked ? "opacity-100" : "opacity-55"}`}
        icon_name  = {checked ? "bell" : "bell-off"}
      />
    </motion.button>

  );

}

/**begin settings notice */
export function __settings_notice({ description, on_close, title, tone = "info" }: notice_props) {

  const __NoticeIcon     = __notice_icons[tone];
  const __reduced_motion = useReducedMotion();

  return (

    <motion.div
      animate    = {{ filter: "blur(0px)", opacity: 1, y: 0 }}
      aria-label = {title}
      className  = "flex min-h-[58px] items-center gap-3 rounded-2xl border border-settings-separator bg-settings-secondary py-2.5 pr-2.5 pl-3"
      exit       = {{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, y: __reduced_motion ? 0 : -5 }}
      initial    = {{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, y: __reduced_motion ? 0 : -5 }}
      role       = "status"
      transition = {{ duration: __reduced_motion ? 0 : 0.22, ease: [0.22, 1, 0.36, 1] }}
    >
      <span
        className={`grid size-8 shrink-0 place-items-center rounded-[10px] bg-settings-tertiary ${__notice_tones[tone]}`}
      >
        <__NoticeIcon aria-hidden="true" className="size-[18px]" />
      </span>
      <div className="min-w-0 flex-1">
        <p className="m-0 truncate text-[14px] leading-5 text-settings-text-primary">{title}</p>
        <p className="m-0 truncate text-[13px] leading-[18px] text-settings-text-secondary">{description}</p>
      </div>
      <motion.button
        aria-label = {`Dismiss ${title}`}
        className  = "grid size-8 shrink-0 cursor-pointer place-items-center rounded-lg border-0 bg-transparent text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]"
        onClick    = {on_close}
        type       = "button"
        whileHover={{
          backgroundColor: "var(--color-settings-primary-hover)",
          color: "var(--color-settings-text-primary)"
        }}
        whileTap={{ scale: __reduced_motion ? 1 : 0.94 }}
      >
        <RiCloseLine aria-hidden="true" className="size-4" />
      </motion.button>
    </motion.div>

  );

}
