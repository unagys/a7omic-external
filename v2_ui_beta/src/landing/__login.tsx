import { invoke } from "@tauri-apps/api/core";
import { RiKey2Line } from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useRef, useState, type FormEvent } from "react";

import __logo from "../assets/__logo.svg";
import { __LaserEffect } from "../components/__laser_effect";

type auth_state = {

  status: "active" | "authenticating" | "denied" | "expired" | "signed_out" | "unavailable";

};

type login_notice = {

  text: string;
  tone: "error" | "success";

};

const __ease = [0.22, 1, 0.36, 1] as const;

const __styles = {

  __brand: "absolute inset-x-0 top-[clamp(28px,4.5dvh,38px)] z-20 flex items-center justify-center gap-2.5 text-[18px] leading-none font-medium tracking-[-0.025em] text-settings-text-primary",
  __card: "relative flex h-[min(500px,calc(100dvh-40px))] w-[min(460px,calc(100vw-40px))] overflow-hidden rounded-[clamp(26px,2.8vw,32px)] bg-settings-full text-settings-text-primary shadow-[0_1px_2px_rgba(0,0,0,0.18)] max-[500px]:h-[min(500px,calc(100dvh-24px))] max-[500px]:w-[calc(100vw-24px)]",
  __content: "relative z-10 mx-auto flex w-full max-w-[390px] min-w-0 flex-col justify-center px-[clamp(26px,4vw,40px)] py-[clamp(28px,4.5dvh,44px)]",
  __effect: "pointer-events-none absolute inset-0 size-full",
  __form: "mt-[clamp(16px,2.4dvh,20px)] grid min-w-0 grid-cols-[minmax(0,1fr)] gap-[10px]",
  __heading: "m-0 text-[clamp(24px,2.3vw,28px)] leading-[1.08] font-medium tracking-[-0.04em] text-[#f4f6f4]",
  __input: "h-[50px] w-full min-w-0 rounded-full border border-white/[0.09] bg-[#1a211f] pr-[18px] pl-[46px] text-[clamp(13px,1.2vw,14px)] leading-none font-semibold tracking-[-0.025em] text-[#f2f4f2] caret-[#3be0bc] shadow-[inset_0_1px_rgba(255,255,255,0.02)] outline-none placeholder:text-[#969c98] focus:border-[#3be0bc]/55 focus:ring-2 focus:ring-[#3be0bc]/15 disabled:cursor-wait disabled:opacity-60",
  __page: "fixed inset-0 z-[500] grid place-items-center overflow-hidden bg-transparent p-3 font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] text-[#f4f6f4]",
  __primary: "h-[42px] w-full cursor-pointer rounded-full border border-white bg-[#f4f4f3] px-4 text-[13px] leading-none font-semibold tracking-[-0.025em] text-[#111312] shadow-[0_10px_28px_rgba(0,0,0,0.24)] outline-none focus-visible:ring-2 focus-visible:ring-[#3be0bc]/80 focus-visible:ring-offset-2 focus-visible:ring-offset-[#0b100f] disabled:cursor-wait disabled:opacity-65",
  __subtitle: "mt-[clamp(7px,1.2dvh,10px)] mb-0 max-w-[460px] text-[clamp(12px,1.2vw,14px)] leading-[1.45] font-medium tracking-[-0.02em] text-[#8e9490]",

} as const;

function get_error(failure: unknown) {

  return failure instanceof Error ? failure.message : String(failure);

}

/**BEGIN login */
export function __Login() {

  const [license_key, set_license_key] = useState("");
  const [submitting, set_submitting]   = useState(false);
  const [notice, set_notice]           = useState<login_notice | null>(null);
  const __license_ref                  = useRef<HTMLInputElement>(null);
  const __reduced_motion               = useReducedMotion();

  async function handle_submit(event: FormEvent<HTMLFormElement>) {

    event.preventDefault();
    const __license = license_key.trim();

    if (!/^[a-z0-9]{32}$/i.test(__license)) {
      set_notice({ text: "Enter a valid 32-character license key.", tone: "error" });
      __license_ref.current?.focus();
      return;
    }

    set_notice(null);
    set_submitting(true);

    try {
      if ("__TAURI_INTERNALS__" in window) {
        const __state = await invoke<auth_state>("login_with_license", { license: __license });

        if (__state.status !== "active") throw new Error("Authentication did not activate this client.");
        set_license_key("");
        set_notice({ text: "Client authenticated.", tone: "success" });
      } else {
        set_notice({ text: "License accepted. Continue in the desktop app.", tone: "success" });
      }
    } catch (failure) {
      set_notice({ text: get_error(failure), tone: "error" });
    } finally {
      set_submitting(false);
    }

  }

  return (

    <motion.main
      animate={{ opacity: 1 }}
      className={__styles.__page}
      data-login-page
      exit={{ opacity: 0 }}
      initial={{ opacity: 0 }}
      transition={{ duration: __reduced_motion ? 0 : 0.34, ease: __ease }}
    >
      <motion.section
        animate={{ opacity: 1, scale: 1, y: 0 }}
        aria-labelledby="login-title"
        className={__styles.__card}
        data-login-card
        initial={{ opacity: 0, scale: __reduced_motion ? 1 : 0.99, y: __reduced_motion ? 0 : 8 }}
        transition={{ duration: __reduced_motion ? 0 : 0.38, ease: __ease }}
      >
        <div aria-hidden="true" className={__styles.__effect}>
          <__LaserEffect
            class_name = "block h-full w-full"
            preset     = "nxtgen"
          />
        </div>

        <div aria-label="A7omic" className={__styles.__brand}>
          <img alt="" aria-hidden="true" className="size-6 object-contain" draggable={false} src={__logo} />
          <span>A7omic</span>
        </div>

        <div className={__styles.__content}>
          <h1 className={__styles.__heading} id="login-title">Good Afternoon.</h1>
          <p className={__styles.__subtitle} id="login-description">Use your A7omic license to authenticate this device.</p>

          <form aria-describedby="login-description login-notice" className={__styles.__form} onSubmit={handle_submit}>
            <div className="relative min-w-0">
              <RiKey2Line
                aria-hidden="true"
                className="pointer-events-none absolute top-1/2 left-[18px] size-4 -translate-y-1/2 text-[#969c98]"
              />
              <input
                aria-label="License key"
                autoComplete="off"
                className={__styles.__input}
                disabled={submitting}
                maxLength={32}
                onChange={(event) => set_license_key(event.currentTarget.value)}
                placeholder="Enter license key"
                ref={__license_ref}
                spellCheck={false}
                type="password"
                value={license_key}
              />
            </div>

            <motion.button
              className={__styles.__primary}
              disabled={submitting}
              transition={{ duration: __reduced_motion ? 0 : 0.15, ease: "easeOut" }}
              type="submit"
              whileHover={submitting ? {} : { backgroundColor: "#ffffff" }}
              whileTap={submitting ? {} : { scale: __reduced_motion ? 1 : 0.985 }}
            >
              {submitting ? "Authenticating..." : "Sign in"}
            </motion.button>

            <div className="min-h-[18px] min-w-0 overflow-hidden" id="login-notice">
              <AnimatePresence initial={false} mode="wait">
                {notice && (

                  <motion.p
                    animate={{ opacity: 1, y: 0 }}
                    aria-live="polite"
                    className={`m-0 w-full min-w-0 truncate text-center text-[11px] leading-[18px] font-medium ${notice.tone === "error" ? "text-[#ee8f94]" : "text-[#71cdb7]"}`}
                    exit={{ opacity: 0, y: __reduced_motion ? 0 : -2 }}
                    initial={{ opacity: 0, y: __reduced_motion ? 0 : 2 }}
                    key={`${notice.tone}:${notice.text}`}
                  >
                    {notice.text}
                  </motion.p>

                )}
              </AnimatePresence>
            </div>
          </form>
        </div>
      </motion.section>
    </motion.main>

  );

}
