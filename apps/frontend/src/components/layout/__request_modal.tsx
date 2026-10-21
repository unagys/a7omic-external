import { motion, useReducedMotion } from "motion/react";
import { useEffect, useRef } from "react";

type request_modal_props = {
  on_close: () => void;
};

const __ease = [0.22, 1, 0.36, 1] as const;

const __styles = {

  __backdrop:
    "fixed inset-0 z-[200] grid place-items-center bg-v2-overlay px-5 py-6 font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] backdrop-blur-[6px]",
  __button:
    "absolute right-[11px] bottom-[11px] inline-flex h-[30px] min-w-[53px] cursor-pointer items-center justify-center rounded-full border border-settings-border bg-settings-primary px-2.5 text-[12px] leading-none font-medium tracking-[-0.025em] text-settings-text-primary outline-none shadow-[0_2px_4px_rgba(0,0,0,0.18)] focus-visible:ring-2 focus-visible:ring-settings-accent-500",
  __copy: "mt-4 max-w-[450px] text-[14px] leading-[1.48] font-normal tracking-[-0.022em] text-settings-text-secondary",
  __dialog:
    "relative h-[178px] max-h-[calc(100dvh-32px)] w-full max-w-[482px] overflow-hidden rounded-[14px] border border-settings-border bg-v2-panel px-[14px] pt-3 pb-[14px] shadow-[0_28px_90px_rgba(0,0,0,0.34)]",
  __title: "m-0 text-[14px] leading-[1.28] font-normal tracking-[-0.025em] text-settings-text-primary"

} as const;

/**begin request modal */
export function __request_modal({ on_close }: request_modal_props) {

  const __button_ref     = useRef<HTMLButtonElement>(null);
  const __reduced_motion = useReducedMotion();

  useEffect(() => {

    function close_on_escape(event: KeyboardEvent) {

      if (event.key !== "Escape") return;

      event.preventDefault();
      on_close();

    }

    __button_ref.current?.focus();
    window.addEventListener("keydown", close_on_escape);

    return () => window.removeEventListener("keydown", close_on_escape);

  }, [on_close]);

  return (

    <motion.div
      animate    = {{ opacity: 1 }}
      className  = {__styles.__backdrop}
      exit       = {{ opacity: 0, transition: { duration: __reduced_motion ? 0 : 0.15, ease: __ease } }}
      initial    = {{ opacity: 0 }}
      transition = {{ duration: __reduced_motion ? 0 : 0.25, ease: __ease }}
    >
      <motion.section
        animate          = {{ opacity: 1, scale: 1 }}
        aria-describedby = "request-modal-description"
        aria-labelledby  = "request-modal-title"
        aria-modal       = "true"
        className        = {__styles.__dialog}
        data-v2-frame    = "request-modal"
        exit={{
          opacity: 0,
          scale: __reduced_motion ? 1 : 0.98,
          transition: { duration: __reduced_motion ? 0 : 0.15, ease: __ease }
        }}
        initial    = {{ opacity: 0, scale: __reduced_motion ? 1 : 0.96 }}
        role       = "dialog"
        transition = {{ duration: __reduced_motion ? 0 : 0.25, ease: __ease }}
      >
        <h2 className={__styles.__title} id="request-modal-title">
          Too many requests
        </h2>
        <div className={__styles.__copy} id="request-modal-description">
          <p className="m-0">
            You’re making requests too quickly. We’ve temporarily limited access to your conversations to protect your data.
          </p>
          <p className="mt-[14px] mb-0">Please wait a few minutes before trying again.</p>
        </div>
        <motion.button
          className  = {__styles.__button}
          onClick    = {on_close}
          ref        = {__button_ref}
          transition = {{ duration: __reduced_motion ? 0 : 0.15, ease: "easeOut" }}
          type       = "button"
          whileHover = {{ backgroundColor: "var(--color-settings-primary-hover)" }}
          whileTap   = {{ scale: __reduced_motion ? 1 : 0.97 }}
        >
          Got it
        </motion.button>
      </motion.section>
    </motion.div>

  );

}
