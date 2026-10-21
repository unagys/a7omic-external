import { RiCheckboxCircleFill, RiCloseLine, RiFileCopyLine } from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState } from "react";

import { __settings_button as __Button } from "../../components/controls/settings/__controls";
import type { a7omic_notification } from "../../components/feedback/__notifications";
import { flag_type, flag_value, parse_flag_value, valid_flag_name, valid_flag_value } from "./__fflags_values";

type fflags_export_modal_props = {
  content: string;
  count: number;
  on_close: () => void;
};

type fflags_import_modal_props = {
  on_close: () => void;
  on_import: (values: Record<string, unknown>) => Promise<boolean>;
};

type fflags_export_tab = "json" | "single";

/**begin fflags detail modal */
export function __fflags_detail_modal({
  name,
  on_close,
  value
}: {
  name: string;
  on_close: () => void;
  value: unknown;
}) {

  const __close_ref      = useRef<HTMLButtonElement>(null);
  const __reduced_motion = useReducedMotion();

  useEffect(() => {

    function close_on_escape(event: KeyboardEvent) {

      if (event.key !== "Escape") return;

      event.preventDefault();
      on_close();

    }

    __close_ref.current?.focus();
    window.addEventListener("keydown", close_on_escape);

    return () => window.removeEventListener("keydown", close_on_escape);

  }, [on_close]);

  return (

    <motion.div
      animate    = {{ opacity: 1 }}
      className  = "absolute inset-0 z-[60] grid place-items-center bg-v2-overlay px-5 py-6 font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] backdrop-blur-[6px]"
      exit       = {{ opacity: 0 }}
      initial    = {{ opacity: 0 }}
      transition = {{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}
    >
      <motion.button
        aria-label = "Close FFlag details"
        className  = "absolute inset-0 cursor-default border-0 bg-transparent"
        onClick    = {on_close}
        type       = "button"
      />
      <motion.section
        animate         = {{ opacity: 1, scale: 1 }}
        aria-labelledby = "fflags-detail-title"
        aria-modal      = "true"
        className       = "relative flex w-full max-w-[430px] flex-col overflow-hidden rounded-[14px] border border-settings-border bg-v2-panel text-settings-text-primary shadow-[0_28px_90px_rgba(0,0,0,0.34)] outline-none"
        exit            = {{ opacity: 0, scale: __reduced_motion ? 1 : 0.98 }}
        initial         = {{ opacity: 0, scale: __reduced_motion ? 1 : 1.04 }}
        role            = "dialog"
        transition      = {{ duration: __reduced_motion ? 0 : 0.25, ease: [0.22, 1, 0.36, 1] }}
      >
        <header className="flex min-h-[52px] shrink-0 items-center justify-between px-[14px]">
          <h2
            className = "m-0 text-[14px] leading-[18px] font-normal tracking-[-0.025em] text-settings-text-primary"
            id        = "fflags-detail-title"
          >
            FFlag details</h2>
          <motion.button
            aria-label = "Close FFlag details"
            className  = "grid size-8 cursor-pointer place-items-center rounded-full border-0 bg-transparent text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500"
            onClick    = {on_close}
            ref        = {__close_ref}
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
        <dl className="m-0 grid grid-cols-[58px_minmax(0,1fr)] gap-x-3 gap-y-3 px-[14px] pb-4 text-[13px] leading-5">
          <dt className="text-settings-text-secondary">Name</dt>
          <dd className="m-0 break-words text-settings-text-primary">{name}</dd>
          <dt className="text-settings-text-secondary">Value</dt>
          <dd className="m-0 break-words text-settings-text-primary">{flag_value(value)}</dd>
          <dt className="text-settings-text-secondary">Type</dt>
          <dd className="m-0 text-settings-text-primary">{flag_type(value)}</dd>
        </dl>
        <footer className="flex min-h-[54px] shrink-0 items-center justify-end border-t border-settings-separator px-[14px] py-3">
          <__Button label="Close" on_click={on_close} pill />
        </footer>
      </motion.section>
    </motion.div>

  );

}

/**begin fflags edit modal */
export function __fflags_edit_modal({
  name,
  on_close,
  on_save,
  value
}: {
  name: string;
  on_close: () => void;
  on_save: (value: unknown) => Promise<boolean>;
  value: unknown;
}) {

  const [error, set_error] = useState<string | null>(null);
  const [input, set_input] = useState(flag_value(value));
  const __close_ref        = useRef<HTMLButtonElement>(null);
  const __reduced_motion   = useReducedMotion();

  useEffect(() => {

    function close_on_escape(event: KeyboardEvent) {

      if (event.key !== "Escape") return;

      event.preventDefault();
      on_close();

    }

    window.addEventListener("keydown", close_on_escape);

    return () => window.removeEventListener("keydown", close_on_escape);

  }, [on_close]);

  async function save_value() {

    const next = parse_flag_value(input);

    if (!valid_flag_value(next)) {
      set_error("FastFlag values must be booleans or 32-bit integers.");
      return;
    }

    set_error(null);
    await on_save(next);

  }

  return (

    <motion.div
      animate    = {{ opacity: 1 }}
      className  = "absolute inset-0 z-[60] grid place-items-center bg-v2-overlay px-5 py-6 font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] backdrop-blur-[6px]"
      exit       = {{ opacity: 0 }}
      initial    = {{ opacity: 0 }}
      transition = {{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}
    >
      <motion.button
        aria-label = "Close FFlag editor"
        className  = "absolute inset-0 cursor-default border-0 bg-transparent"
        onClick    = {on_close}
        type       = "button"
      />
      <motion.section
        animate         = {{ opacity: 1, scale: 1 }}
        aria-labelledby = "fflags-edit-title"
        aria-modal      = "true"
        className       = "relative flex w-full max-w-[430px] flex-col overflow-hidden rounded-[14px] border border-settings-border bg-v2-panel text-settings-text-primary shadow-[0_28px_90px_rgba(0,0,0,0.34)] outline-none"
        exit            = {{ opacity: 0, scale: __reduced_motion ? 1 : 0.98 }}
        initial         = {{ opacity: 0, scale: __reduced_motion ? 1 : 1.04 }}
        role            = "dialog"
        transition      = {{ duration: __reduced_motion ? 0 : 0.25, ease: [0.22, 1, 0.36, 1] }}
      >
        <header className="flex min-h-[52px] shrink-0 items-center justify-between px-[14px]">
          <h2
            className = "m-0 text-[14px] leading-[18px] font-normal tracking-[-0.025em] text-settings-text-primary"
            id        = "fflags-edit-title"
          >
            Edit FFlag</h2>
          <motion.button
            aria-label = "Close FFlag editor"
            className  = "grid size-8 cursor-pointer place-items-center rounded-full border-0 bg-transparent text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500"
            onClick    = {on_close}
            ref        = {__close_ref}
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
        <div className="grid grid-cols-[58px_minmax(0,1fr)] items-center gap-x-3 gap-y-3 px-[14px] pb-4 text-[13px] leading-5">
          <span className="text-settings-text-secondary">Name</span>
          <span className="min-w-0 break-words text-settings-text-primary">{name}</span>
          <label className="text-settings-text-secondary" htmlFor="fflags-edit-value">
            Value</label>
          <input
            autoFocus
            autoComplete = "off"
            className    = "h-9 min-w-0 rounded-[9px] border border-settings-border bg-settings-primary px-3 text-[13px] leading-5 text-settings-text-primary outline-none focus:border-settings-border-hover focus:ring-2 focus:ring-settings-accent-500/20"
            id           = "fflags-edit-value"
            onChange     = {(event) => set_input(event.target.value)}
            value        = {input}
          />
          {error && (
            <span aria-live="polite" className="col-span-2 text-[12px] leading-4 text-[#ff8d8d]">
              {error}
            </span>
          )}
        </div>
        <footer className="flex min-h-[54px] shrink-0 items-center justify-end gap-2 border-t border-settings-separator px-[14px] py-3">
          <__Button label="Cancel" on_click={on_close} pill />
          <__Button label="Save" on_click={() => void save_value()} pill />
        </footer>
      </motion.section>
    </motion.div>

  );

}

/**begin fflags copy modal */
export function __fflags_copy_modal({
  content,
  count,
  on_close,
  on_notify
}: fflags_export_modal_props & { on_notify: (notification?: a7omic_notification) => void }) {

  const __FeedbackClock = __feedback_clock;

  const [copied, set_copied] = useState(false);
  const __close_ref          = useRef<HTMLButtonElement>(null);
  const __reduced_motion     = useReducedMotion();

  useEffect(() => {

    function close_on_escape(event: KeyboardEvent) {

      if (event.key !== "Escape") return;

      event.preventDefault();
      on_close();

    }

    __close_ref.current?.focus();
    window.addEventListener("keydown", close_on_escape);

    return () => {

      window.removeEventListener("keydown", close_on_escape);

    };

  }, [on_close]);

  async function copy_json() {

    try {
      await navigator.clipboard.writeText(content);
      set_copied(true);
      on_notify({
        description: `${count} configured FFlags copied to your clipboard.`,
        kind: "success",
        title: "FFlags copied"
      });
    } catch {
      on_notify({ description: "Clipboard access failed.", kind: "warning", title: "FFlags export failed" });
    }

  }

  return (

    <motion.div
      animate    = {{ opacity: 1 }}
      className  = "absolute inset-0 z-[60] grid place-items-center bg-v2-overlay px-5 py-6 font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] backdrop-blur-[6px]"
      exit       = {{ opacity: 0 }}
      initial    = {{ opacity: 0 }}
      transition = {{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}
    >
      <motion.button
        aria-label = "Close FFlags export confirmation"
        className  = "absolute inset-0 cursor-default border-0 bg-transparent"
        onClick    = {on_close}
        type       = "button"
      />
      <motion.section
        animate          = {{ opacity: 1, scale: 1 }}
        aria-describedby = "fflags-copy-description"
        aria-labelledby  = "fflags-copy-title"
        aria-modal       = "true"
        className        = "relative flex w-full max-w-[410px] flex-col overflow-hidden rounded-[14px] border border-settings-border bg-v2-panel text-settings-text-primary shadow-[0_28px_90px_rgba(0,0,0,0.34)] outline-none"
        exit             = {{ opacity: 0, scale: __reduced_motion ? 1 : 0.98 }}
        initial          = {{ opacity: 0, scale: __reduced_motion ? 1 : 1.04 }}
        role             = "dialog"
        transition       = {{ duration: __reduced_motion ? 0 : 0.25, ease: [0.22, 1, 0.36, 1] }}
      >
        <header className="flex shrink-0 items-start justify-between px-[14px] py-[13px]">
          <span className="min-w-0 pr-3">
            <h2
              className = "m-0 text-[14px] leading-[18px] font-normal tracking-[-0.025em] text-settings-text-primary"
              id        = "fflags-copy-title"
            >
              Export FFlags</h2>
            <p className="mt-1 mb-0 text-[13px] leading-5 text-settings-text-secondary" id="fflags-copy-description">
              Would you like to copy all {count} configured FFlags to your clipboard?</p>
          </span>
          <motion.button
            aria-label = "Close FFlags export confirmation"
            className  = "-mt-1 -mr-1 grid size-8 shrink-0 cursor-pointer place-items-center rounded-full border-0 bg-transparent text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500"
            onClick    = {on_close}
            ref        = {__close_ref}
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
        <footer className="flex min-h-[58px] shrink-0 items-center justify-end gap-2 border-t border-settings-separator px-[14px] py-3">
          <__Button label="Cancel" on_click={on_close} pill />
          <__Button
            animated_text_weight = {copied ? "normal" : "inherit"}
            aria_label           = {copied ? "Copied to clipboard" : "Copy to clipboard"}
            icon                 = {copied ? RiCheckboxCircleFill : RiFileCopyLine}
            label                = {copied ? "Copied" : "Copy"}
            on_click={() => {

              if (!copied) void copy_json();

            }}
            pill
            press_scale = {1.035}
            text_prefix = "Cop"
            tone        = {copied ? "success" : "primary"}
          />
          {copied ? <__FeedbackClock on_complete={() => set_copied(false)} /> : null}
        </footer>
      </motion.section>
    </motion.div>

  );

}

/**begin feedback clock */
export function __feedback_clock({ on_complete }: { on_complete: () => void }) {

  return (

    <motion.span
      animate             = {{ scaleX: 1 }}
      aria-hidden         = "true"
      className           = "pointer-events-none absolute size-px opacity-0"
      initial             = {{ scaleX: 0 }}
      onAnimationComplete = {on_complete}
      transition          = {{ duration: 2, ease: "linear" }}
    />

  );

}

/**begin fflags import modal */
export function __fflags_import_modal({ on_close, on_import }: fflags_import_modal_props) {

  const [error, set_error]                       = useState<string | null>(null);
  const [flag_name, set_flag_name]               = useState("");
  const [flag_value_input, set_flag_value_input] = useState("");
  const [json_input, set_json_input]             = useState("");
  const [tab, set_tab]                           = useState<fflags_export_tab>("single");
  const __close_ref                              = useRef<HTMLButtonElement>(null);
  const __reduced_motion                         = useReducedMotion();

  useEffect(() => {

    function close_on_escape(event: KeyboardEvent) {

      if (event.key !== "Escape") return;

      event.preventDefault();
      on_close();

    }

    __close_ref.current?.focus();
    window.addEventListener("keydown", close_on_escape);

    return () => window.removeEventListener("keydown", close_on_escape);

  }, [on_close]);

  function get_import_values() {

    if (tab === "single") {
      const __name  = flag_name.trim();
      const __value = parse_flag_value(flag_value_input);

      if (!__name) throw new Error("Enter a FastFlag name.");
      if (!valid_flag_name(__name)) throw new Error("Use a valid FastFlag name such as DFIntS2PhysicsSenderRate.");
      if (!valid_flag_value(__value)) throw new Error("FastFlag values must be booleans or 32-bit integers.");

      return { [__name]: __value };
    }

    if (!json_input.trim()) throw new Error("Paste a FastFlag JSON object.");

    const imported = JSON.parse(json_input) as unknown;

    if (!imported || Array.isArray(imported) || typeof imported !== "object")
      throw new Error("Import JSON must be an object of FastFlag names and values.");
    for (const [name, value] of Object.entries(imported)) {
      if (!valid_flag_name(name)) throw new Error(`Invalid FastFlag name: ${name}`);
      if (!valid_flag_value(value)) throw new Error(`${name} must use a boolean or 32-bit integer value.`);
    }

    return imported as Record<string, unknown>;

  }

  async function import_values() {

    try {
      set_error(null);
      await on_import(get_import_values());
    } catch (error) {
      set_error(error instanceof Error ? error.message : "Import failed");
    }

  }

  return (

    <motion.div
      animate    = {{ opacity: 1 }}
      className  = "absolute inset-0 z-[60] grid place-items-center bg-v2-overlay px-5 py-6 font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] backdrop-blur-[6px]"
      exit       = {{ opacity: 0 }}
      initial    = {{ opacity: 0 }}
      transition = {{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}
    >
      <motion.button
        aria-label = "Close FFlags import"
        className  = "absolute inset-0 cursor-default border-0 bg-transparent"
        onClick    = {on_close}
        type       = "button"
      />
      <motion.section
        animate          = {{ opacity: 1, scale: 1 }}
        aria-describedby = "fflags-export-description"
        aria-labelledby  = "fflags-export-title"
        aria-modal       = "true"
        className        = "relative flex w-full max-w-[482px] flex-col overflow-hidden rounded-[14px] border border-settings-border bg-v2-panel text-settings-text-primary shadow-[0_28px_90px_rgba(0,0,0,0.34)] outline-none"
        data-v2-frame    = "fflags-export-modal"
        exit             = {{ opacity: 0, scale: __reduced_motion ? 1 : 0.98 }}
        initial          = {{ opacity: 0, scale: __reduced_motion ? 1 : 1.04 }}
        role             = "dialog"
        transition       = {{ duration: __reduced_motion ? 0 : 0.25, ease: [0.22, 1, 0.36, 1] }}
      >
        <header className="flex min-h-[58px] shrink-0 items-center justify-between px-[14px]">
          <span>
            <h2
              className = "m-0 text-[14px] leading-[18px] font-normal tracking-[-0.025em] text-settings-text-primary"
              id        = "fflags-export-title"
            >
              Import FFlags</h2>
            <p
              className = "mt-1 mb-0 text-[12px] leading-4 tracking-[-0.015em] text-settings-text-secondary"
              id        = "fflags-export-description"
            >
              Add one flag or merge a JSON object.</p>
          </span>
          <motion.button
            aria-label = "Close FFlags import"
            className  = "grid size-8 cursor-pointer place-items-center rounded-full border-0 bg-transparent text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500"
            onClick    = {on_close}
            ref        = {__close_ref}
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
        <div
          className  = "mx-[14px] flex h-9 rounded-[10px] bg-settings-primary p-1"
          role       = "tablist"
          aria-label = "FFlags import input"
        >
          {(["single", "json"] as const).map((item) => {

            const __active = tab === item;
            const __label  = item === "single" ? "Add Single" : "Import JSON";

            return (

              <motion.button
                aria-controls = {`fflags-export-${item}`}
                aria-selected = {__active}
                className     = {`relative flex-1 cursor-pointer rounded-[7px] border-0 bg-transparent text-[12px] leading-4 font-medium outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500 ${__active ? "text-white" : "text-settings-text-secondary"}`}
                id            = {`fflags-export-${item}-tab`}
                key           = {item}
                onClick={() => {

                  set_tab(item);
                  set_error(null);

                }}
                role     = "tab"
                type     = "button"
                whileTap = {{ scale: __reduced_motion ? 1 : 0.98 }}
              >
                {__active ? (
                  <motion.span
                    className  = "absolute inset-0 rounded-[7px] bg-[#2a2a2a] shadow-[inset_0_1px_rgba(255,255,255,0.04)]"
                    layoutId   = "fflags-export-active-tab"
                    transition = {{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}
                  />
                ) : null}
                <span className="relative z-10">{__label}</span>
              </motion.button>

            );

          })}
        </div>
        <div className="min-h-[148px] px-[14px] py-4">
          <AnimatePresence initial={false} mode="wait">
            {tab === "single" ? (
              <motion.div
                animate         = {{ opacity: 1, y: 0 }}
                aria-labelledby = "fflags-export-single-tab"
                className       = "grid grid-cols-[78px_minmax(0,1fr)] items-center gap-x-3 gap-y-3"
                exit            = {{ opacity: 0, y: __reduced_motion ? 0 : -4 }}
                id              = "fflags-export-single"
                initial         = {{ opacity: 0, y: __reduced_motion ? 0 : 4 }}
                key             = "single"
                role            = "tabpanel"
                transition      = {{ duration: __reduced_motion ? 0 : 0.16, ease: "easeOut" }}
              >
                <label className="text-[13px] leading-5 text-settings-text-primary" htmlFor="fflags-export-name">
                  Name</label>
                <input
                  autoComplete = "off"
                  className    = "h-9 min-w-0 rounded-[9px] border border-settings-border bg-settings-primary px-3 text-[13px] leading-5 text-settings-text-primary outline-none placeholder:text-settings-text-tertiary focus:border-settings-border-hover focus:ring-2 focus:ring-settings-accent-500/20"
                  id           = "fflags-export-name"
                  onChange     = {(event) => set_flag_name(event.target.value)}
                  placeholder  = "DFIntS2PhysicsSenderRate"
                  value        = {flag_name}
                />
                <label className="text-[13px] leading-5 text-settings-text-primary" htmlFor="fflags-export-value">
                  Value</label>
                <input
                  autoComplete = "off"
                  className    = "h-9 min-w-0 rounded-[9px] border border-settings-border bg-settings-primary px-3 text-[13px] leading-5 text-settings-text-primary outline-none placeholder:text-settings-text-tertiary focus:border-settings-border-hover focus:ring-2 focus:ring-settings-accent-500/20"
                  id           = "fflags-export-value"
                  onChange     = {(event) => set_flag_value_input(event.target.value)}
                  placeholder  = "15"
                  value        = {flag_value_input}
                />
              </motion.div>
            ) : (
              <motion.div
                animate         = {{ opacity: 1, y: 0 }}
                aria-labelledby = "fflags-export-json-tab"
                exit            = {{ opacity: 0, y: __reduced_motion ? 0 : -4 }}
                id              = "fflags-export-json"
                initial         = {{ opacity: 0, y: __reduced_motion ? 0 : 4 }}
                key             = "json"
                role            = "tabpanel"
                transition      = {{ duration: __reduced_motion ? 0 : 0.16, ease: "easeOut" }}
              >
                <label className="sr-only" htmlFor="fflags-export-json-input">
                  FastFlag JSON</label>
                <textarea
                  className   = "min-h-[116px] w-full resize-none rounded-[9px] border border-settings-border bg-settings-primary px-3 py-2.5 font-sans text-[13px] leading-5 text-settings-text-primary outline-none placeholder:text-settings-text-tertiary focus:border-settings-border-hover focus:ring-2 focus:ring-settings-accent-500/20"
                  id          = "fflags-export-json-input"
                  onChange    = {(event) => set_json_input(event.target.value)}
                  placeholder = {'{\n  "FFlagDebugDisplayFPS": true\n}'}
                  spellCheck  = {false}
                  value       = {json_input}
                />
              </motion.div>
            )}
          </AnimatePresence>
        </div>
        <footer className="flex min-h-[58px] shrink-0 items-center justify-end gap-2 border-t border-settings-separator px-[14px] py-3">
          {error && (
            <span aria-live="polite" className="mr-auto text-[12px] leading-4 text-[#ff8d8d]">
              {error}
            </span>
          )}
          <__Button label="Cancel" on_click={on_close} pill />
          <__Button label="Import" on_click={() => void import_values()} pill tone="primary" />
        </footer>
      </motion.section>
    </motion.div>

  );

}
