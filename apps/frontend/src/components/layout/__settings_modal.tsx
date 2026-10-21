import { RiCloseLine } from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, type KeyboardEvent as react_keyboard_event, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";

type settings_modal_props = {
  children: ReactNode;
  close_label?: string;
  description?: string;
  footer?: ReactNode;
  initial_focus_ref?: RefObject<HTMLElement | null>;
  open: boolean;
  on_close: () => void;
  root_selector: string;
  title: string;
  width?: string;
};

const __ease = [0.22, 1, 0.36, 1] as const;

/**begin settings modal */
export function __settings_modal({
  children,
  close_label = "Close dialog",
  description,
  footer,
  initial_focus_ref,
  on_close,
  open,
  root_selector,
  title,
  width = "max-w-[430px]"
}: settings_modal_props) {

  const __dialog_ref     = useRef<HTMLElement>(null);
  const __close_ref      = useRef<HTMLButtonElement>(null);
  const __reduced_motion = useReducedMotion();
  const __title_id       = `${title.toLowerCase().replace(/[^a-z0-9]+/g, "-")}-modal-title`;
  const __description_id = `${__title_id}-description`;
  const __modal_root     =
    typeof document === "undefined" ? null : (document.querySelector<HTMLElement>(root_selector) ?? document.body);

  useEffect(() => {

    if (!open) return;

    const __previous_focus = document.activeElement instanceof HTMLElement ? document.activeElement : null;

    initial_focus_ref?.current?.focus();
    if (!initial_focus_ref?.current) __close_ref.current?.focus();

    function close_on_escape(event: KeyboardEvent) {

      if (event.key !== "Escape") return;

      event.preventDefault();
      on_close();

    }

    window.addEventListener("keydown", close_on_escape);

    return () => {

      window.removeEventListener("keydown", close_on_escape);
      __previous_focus?.focus();

    };

  }, [initial_focus_ref, on_close, open]);

  function keep_focus_inside(event: react_keyboard_event<HTMLElement>) {

    if (event.key !== "Tab") return;

    const __focusable = Array.from(
      __dialog_ref.current?.querySelectorAll<HTMLElement>(
        "button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex='-1'])"
      ) ?? []
    );

    if (__focusable.length === 0) return;

    const __first = __focusable[0];
    const __last  = __focusable[__focusable.length - 1];

    if (event.shiftKey && document.activeElement === __first) {
      event.preventDefault();
      __last?.focus();
    } else if (!event.shiftKey && document.activeElement === __last) {
      event.preventDefault();
      __first?.focus();
    }

  }

  if (!__modal_root) return null;

  return createPortal(
    <AnimatePresence initial={false}>
      {open ? (
        <motion.div
          animate    = {{ opacity: 1 }}
          className  = "absolute inset-0 z-[60] grid place-items-center bg-v2-overlay px-5 py-6 font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] backdrop-blur-[6px]"
          exit       = {{ opacity: 0 }}
          initial    = {{ opacity: 0 }}
          transition = {{ duration: __reduced_motion ? 0 : 0.2, ease: __ease }}
        >
          <motion.button
            aria-hidden = "true"
            className   = "absolute inset-0 cursor-default border-0 bg-transparent"
            onClick     = {on_close}
            tabIndex    = {-1}
            type        = "button"
          />
          <motion.section
            animate          = {{ opacity: 1, scale: 1 }}
            aria-describedby = {description ? __description_id : undefined}
            aria-labelledby  = {__title_id}
            aria-modal       = "true"
            className        = {`relative flex w-full ${width} flex-col overflow-hidden rounded-[14px] border border-settings-border bg-v2-panel text-settings-text-primary shadow-[0_28px_90px_rgba(0,0,0,0.34)] outline-none`}
            exit             = {{ opacity: 0, scale: __reduced_motion ? 1 : 0.98 }}
            initial          = {{ opacity: 0, scale: __reduced_motion ? 1 : 1.04 }}
            onKeyDown        = {keep_focus_inside}
            ref              = {__dialog_ref}
            role             = "dialog"
            transition       = {{ duration: __reduced_motion ? 0 : 0.25, ease: __ease }}
          >
            <header className="flex min-h-[58px] shrink-0 items-start justify-between gap-4 px-[14px] py-[13px]">
              <div className="min-w-0">
                <h2 className="m-0 text-[14px] leading-[18px] font-normal tracking-[-0.025em]" id={__title_id}>
                  {title}
                </h2>
                {description ? (
                  <p
                    className = "mt-1 mb-0 text-[12px] leading-4 tracking-[-0.015em] text-settings-text-secondary"
                    id        = {__description_id}
                  >
                    {description}
                  </p>
                ) : null}
              </div>
              <motion.button
                aria-label = {close_label}
                className  = "grid size-8 shrink-0 cursor-pointer place-items-center rounded-full border-0 bg-transparent p-0 text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500"
                onClick    = {on_close}
                ref        = {__close_ref}
                transition = {{ duration: __reduced_motion ? 0 : 0.14, ease: "easeOut" }}
                type       = "button"
                whileHover={{
                  backgroundColor: "var(--color-settings-primary-hover)",
                  color: "var(--color-settings-text-primary)"
                }}
                whileTap={{ scale: __reduced_motion ? 1 : 0.94 }}
              >
                <RiCloseLine aria-hidden="true" className="size-[18px]" />
              </motion.button>
            </header>
            <div className="px-[14px] pb-[14px]">{children}</div>
            {footer ? (
              <footer className="flex min-h-[58px] shrink-0 items-center justify-end gap-2 border-t border-settings-separator px-[14px] py-3">
                {footer}
              </footer>
            ) : null}
          </motion.section>
        </motion.div>
      ) : null}
    </AnimatePresence>,

    __modal_root
  );

}
