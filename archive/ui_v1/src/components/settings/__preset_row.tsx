import { motion } from "motion/react";

interface __preset_option {
  label: string;
  on_click: () => void;
}

interface __preset_row_props {
  options: readonly __preset_option[];
}

const __styles = {

  __button: "rounded-[8px] border border-white/[0.075] bg-[#303133] px-3 py-1.5 text-[11px] font-semibold text-[#d9dadd] outline-none hover:bg-[#37383a]",
  __label: "text-[12px] font-medium text-[#e2e2e3]",
  __row: "flex min-h-[58px] items-center justify-between gap-4 px-4",
  __stack: "flex flex-wrap justify-end gap-1.5",

} as const;

/**begin __preset_row */
export function __PresetRow({ options }: __preset_row_props) {

  return (

    <div className={__styles.__row}>
      <span className={__styles.__label}>Preset</span>
      <div className={__styles.__stack}>
        {options.map((option) => (
          <motion.button className={__styles.__button} key={option.label} onClick={option.on_click} type="button" whileTap={{ scale: 0.96 }}>
            {option.label}
          </motion.button>
        ))}
      </div>
    </div>

  );

}
