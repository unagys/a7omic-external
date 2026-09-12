import { motion } from "motion/react";
import type { ReactNode } from "react";

interface __settings_row_props {
  children: ReactNode;
  description: string;
  label: string;
}

interface __settings_toggle_props {
  checked: boolean;
  disabled?: boolean;
  label: string;
  on_change: (checked: boolean) => void;
}

const __styles = {

  __copy: "grid min-w-0 gap-0.5 pr-4",
  __description: "truncate text-[11px] leading-[15px] text-[#888a8e]",
  __label: "truncate text-[13px] font-medium leading-[17px] text-[#e2e2e3]",
  __row: "flex min-h-[58px] items-center justify-between gap-4 px-4 first:rounded-t-[15px] last:rounded-b-[15px]",
  __toggle: "relative h-6 w-[52px] shrink-0 cursor-pointer rounded-full border border-white/[0.08] p-0.5 shadow-[inset_0_1px_rgba(255,255,255,0.12)]",
  __toggle_thumb: "block h-[18px] w-7 rounded-[9px] bg-white shadow-[0_1px_4px_rgba(0,0,0,0.34)]",

} as const;

/**begin __settings_row */
export function __SettingsRow({ children, description, label }: __settings_row_props) {

  return (

    <div className={__styles.__row}>
      <span className={__styles.__copy}>
        <strong className={__styles.__label}>{label}</strong>
        <span className={__styles.__description}>{description}</span>
      </span>
      {children}
    </div>

  );

}

/**begin __settings_toggle */
export function __SettingsToggle({ checked, disabled = false, label, on_change }: __settings_toggle_props) {

  return (

    <motion.button
      animate={{ backgroundColor: checked ? "#22c99a" : "#4b4d50" }}
      aria-checked={checked}
      aria-label={label}
      className={`${__styles.__toggle} disabled:cursor-not-allowed disabled:opacity-45`}
      data-slot="settings-toggle"
      disabled={disabled}
      onClick={() => on_change(!checked)}
      role="switch"
      transition={{ duration: 0.16, ease: [0.4, 0, 0.2, 1] }}
      type="button"
      whileTap={{ scale: 0.96 }}
    >
      <motion.span animate={{ x: checked ? 18 : 0 }} className={__styles.__toggle_thumb} transition={{ duration: 0.16, ease: [0.4, 0, 0.2, 1] }} />
    </motion.button>

  );

}
