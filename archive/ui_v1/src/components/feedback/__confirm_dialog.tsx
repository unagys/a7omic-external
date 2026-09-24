import { motion } from "motion/react";
import { createPortal } from "react-dom";

interface __confirm_dialog_props {
  confirm_label: string;
  description: string;
  on_cancel: () => void;
  on_confirm: () => void;
  title: string;
}

const __styles = {

  __backdrop: "absolute inset-0 z-[100] grid place-items-center bg-black/55 p-5 backdrop-blur-[5px]",
  __button: "inline-flex h-8 cursor-pointer items-center justify-center rounded-[9px] border border-white/[0.08] bg-white/[0.045] px-2.5 text-[11px] font-medium text-[#dedee0]",
  __confirm: "inline-flex h-8 cursor-pointer items-center justify-center rounded-[9px] border border-red-300/[0.16] bg-red-500/[0.14] px-2.5 text-[11px] font-medium text-[#ffb7b7]",
  __dialog: "w-full max-w-[350px] rounded-[16px] border border-white/[0.09] bg-[#292a2c] p-4 shadow-[0_24px_70px_rgba(0,0,0,0.58),inset_0_1px_rgba(255,255,255,0.035)]",

} as const;

/**begin __confirm_dialog */
export function __ConfirmDialog({ confirm_label, description, on_cancel, on_confirm, title }: __confirm_dialog_props) {

  const portal_target = document.querySelector<HTMLElement>("[data-app-shell]") ?? document.body;

  return createPortal((

    <motion.div animate={{ opacity: 1 }} className={__styles.__backdrop} exit={{ opacity: 0 }} initial={{ opacity: 0 }} onMouseDown={on_cancel}>
      <motion.div animate={{ opacity: 1, scale: 1, y: 0 }} aria-labelledby="streamproof_warning_title" aria-modal="true" className={__styles.__dialog} initial={{ opacity: 0, scale: 0.97, y: 6 }} onMouseDown={(event) => event.stopPropagation()} role="dialog" transition={{ duration: 0.16, ease: [0.4, 0, 0.2, 1] }}>
        <h2 className="text-[15px] font-semibold text-[#f0f0f1]" id="streamproof_warning_title">{title}</h2>
        <p className="mt-1.5 text-[12px] leading-[18px] text-[#999b9f]">{description}</p>
        <div className="mt-4 flex justify-end gap-2">
          <motion.button autoFocus className={__styles.__button} onClick={on_cancel} type="button" whileHover={{ backgroundColor: "rgba(255,255,255,0.075)" }} whileTap={{ scale: 0.97 }}>Keep enabled</motion.button>
          <motion.button className={__styles.__confirm} onClick={on_confirm} type="button" whileHover={{ backgroundColor: "rgba(239,68,68,0.22)" }} whileTap={{ scale: 0.97 }}>{confirm_label}</motion.button>
        </div>
      </motion.div>
    </motion.div>

  ), portal_target);

}
