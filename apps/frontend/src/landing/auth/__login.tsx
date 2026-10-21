import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { lazy, Suspense, useEffect, useRef, useState, type FormEvent } from "react";

import __logo from "../../assets/icons/__logo.svg";
import { __central_icon as __CentralIcon } from "../../components/icons/__central_icon";
import { __window_controls as __WindowControls } from "../shell/__window_controls";
import { auth_error_message } from "../../lib/bridge/__auth";
import { use_auto_size } from "../../lib/__window";

const __LaserEffect = lazy(() =>
  import("../../components/effects/__laser").then((module) => ({ default: module.__laser_effect }))
);

type login_notice = {
  text: string;
  tone: "error" | "success";
};

const __ease = [0.22, 1, 0.36, 1] as const;

const __styles = {

  __brand:
    "absolute inset-x-0 top-[clamp(28px,4.5dvh,38px)] z-20 flex items-center justify-center gap-2.5 text-[18px] leading-none font-medium tracking-[-0.025em] text-settings-text-primary",
  __card:
    "relative flex h-[500px] w-[460px] overflow-hidden rounded-[clamp(26px,2.8vw,32px)] bg-settings-full text-settings-text-primary shadow-[0_1px_2px_rgba(0,0,0,0.18)]",
  __content:
    "relative z-10 mx-auto flex w-full max-w-[390px] min-w-0 flex-col justify-center px-[clamp(26px,4vw,40px)] py-[clamp(28px,4.5dvh,44px)]",
  __effect: "pointer-events-none absolute inset-0 size-full",
  __form: "mt-[clamp(16px,2.4dvh,20px)] grid min-w-0 grid-cols-[minmax(0,1fr)] gap-[10px]",
  __heading: "m-0 text-[clamp(24px,2.3vw,28px)] leading-[1.08] font-medium tracking-[-0.04em] text-[#f4f6f4]",
  __input:
    "h-[50px] w-full min-w-0 rounded-full border border-white/[0.09] bg-[#1a211f] pr-[18px] pl-[46px] text-[clamp(13px,1.2vw,14px)] leading-none font-semibold tracking-[-0.025em] text-[#f2f4f2] caret-[#3be0bc] shadow-[inset_0_1px_rgba(255,255,255,0.02)] outline-none placeholder:text-[#969c98] focus:border-[#3be0bc]/55 focus:ring-2 focus:ring-[#3be0bc]/15 disabled:cursor-wait disabled:opacity-60",
  __page:
    "fixed inset-0 z-[500] grid place-items-center overflow-hidden bg-transparent p-3 font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] text-[#f4f6f4]",
  __primary:
    "h-[42px] w-full cursor-pointer rounded-full border border-white bg-[#f4f4f3] px-4 text-[13px] leading-none font-semibold tracking-[-0.025em] text-[#111312] shadow-[0_10px_28px_rgba(0,0,0,0.24)] outline-none focus-visible:ring-2 focus-visible:ring-[#3be0bc]/80 focus-visible:ring-offset-2 focus-visible:ring-offset-[#0b100f] disabled:cursor-wait disabled:opacity-65",
  __subtitle:
    "mt-[clamp(7px,1.2dvh,10px)] mb-0 max-w-[460px] text-[clamp(12px,1.2vw,14px)] leading-[1.45] font-medium tracking-[-0.02em] text-[#8e9490]"

} as const;

type login_props = {
  auth_error: string | null;
  on_login: (license: string) => Promise<void>;
};

/**begin login */
export function __login({ auth_error, on_login }: login_props) {

  const [license_key, set_license_key] = useState("");
  const [submitting, set_submitting]   = useState(false);
  const [notice, set_notice]           = useState<login_notice | null>(null);
  const __card_ref                     = useRef<HTMLElement>(null);
  const __license_ref                  = useRef<HTMLInputElement>(null);
  const __reduced_motion               = useReducedMotion();

  use_auto_size(__card_ref, "login", true, 24);

  useEffect(() => {

    set_notice(auth_error ? { text: auth_error, tone: "error" } : null);

  }, [auth_error]);

  async function handle_submit(event: FormEvent<HTMLFormElement>) {

    event.preventDefault();
    const __license = license_key.trim();

    if (!__license) {
      set_notice({ text: "Enter your license key.", tone: "error" });
      __license_ref.current?.focus();
      return;
    }

    set_notice(null);
    set_submitting(true);

    try {
      await on_login(__license);
      set_license_key("");
    } catch (failure) {
      set_notice({ text: auth_error_message(failure), tone: "error" });
    } finally {
      set_submitting(false);
    }

  }

  return (

    <motion.main
      animate   = {{ opacity: 1 }}
      className = {__styles.__page}
      data-login-page
      exit       = {{ opacity: 0 }}
      initial    = {{ opacity: 0 }}
      transition = {{ duration: __reduced_motion ? 0 : 0.34, ease: __ease }}
    >
      <motion.section
        animate         = {{ opacity: 1, scale: 1, y: 0 }}
        aria-labelledby = "login-title"
        className       = {__styles.__card}
        data-login-card
        data-v2-frame = "login"
        initial       = {{ opacity: 0, scale: __reduced_motion ? 1 : 0.99, y: __reduced_motion ? 0 : 8 }}
        ref           = {__card_ref}
        transition    = {{ duration: __reduced_motion ? 0 : 0.38, ease: __ease }}
      >
        <__WindowControls />
        <div aria-hidden="true" className={__styles.__effect}>
          <Suspense fallback={<div className="size-full bg-[#0d1211]" />}>
            <__LaserEffect class_name="block h-full w-full" preset="nxtgen" />
          </Suspense>
        </div>

        <div aria-label="A7OMIC" className={__styles.__brand} data-tauri-drag-region>
          <img alt="" aria-hidden="true" className="size-6 object-contain" draggable={false} src={__logo} />
          <span>A7OMIC</span>
        </div>

        <div className={__styles.__content}>
          <h1 className={__styles.__heading} id="login-title">
            Welcome back.</h1>
          <p className={__styles.__subtitle} id="login-description">
            Use your A7OMIC license to authenticate this device.</p>

          <form aria-describedby="login-description login-notice" className={__styles.__form} onSubmit={handle_submit}>
            <div className="relative min-w-0">
              <__CentralIcon
                class_name = "pointer-events-none absolute top-1/2 left-[18px] size-4 -translate-y-1/2 opacity-55"
                icon_name  = "IconKey2"
              />
              <input
                aria-label   = "License key"
                autoComplete = "off"
                className    = {__styles.__input}
                disabled     = {submitting}
                maxLength    = {256}
                onChange     = {(event) => set_license_key(event.currentTarget.value)}
                placeholder  = "Enter license key"
                ref          = {__license_ref}
                spellCheck   = {false}
                type         = "password"
                value        = {license_key}
              />
            </div>

            <motion.button
              className  = {__styles.__primary}
              disabled   = {submitting}
              transition = {{ duration: __reduced_motion ? 0 : 0.15, ease: "easeOut" }}
              type       = "submit"
              whileHover = {submitting ? {} : { backgroundColor: "#ffffff" }}
              whileTap   = {submitting ? {} : { scale: __reduced_motion ? 1 : 0.985 }}
            >
              {submitting ? "Authenticating..." : "Sign in"}
            </motion.button>

            <div className="flex min-h-5 items-center justify-center gap-1.5 text-[11px] leading-none font-medium tracking-[-0.015em] text-[#777f7b]">
              <span>Powered by</span>
              <motion.a
                aria-label = "LuaAegis"
                className  = "flex items-center gap-1.5 text-[#cbd2cf] outline-none focus-visible:rounded-sm focus-visible:ring-2 focus-visible:ring-[#3be0bc]/75 focus-visible:ring-offset-2 focus-visible:ring-offset-[#0b100f]"
                href       = "https://luaegis.net"
                rel        = "noreferrer"
                target     = "_blank"
                transition = {{ duration: __reduced_motion ? 0 : 0.15, ease: "easeOut" }}
                whileHover = {{ color: "#79e6cd" }}
                whileTap   = {{ scale: __reduced_motion ? 1 : 0.97 }}
              >
                <svg
                  aria-hidden = "true"
                  className   = "h-[11px] w-[10px] drop-shadow-[0_0_5px_rgba(59,224,188,0.26)]"
                  fill        = "none"
                  viewBox     = "0 0 86 101"
                  xmlns       = "http://www.w3.org/2000/svg"
                >
                  <path
                    d    = "M2.989 74.263L3.49402 72.0265C3.49791 72.0092 3.50698 71.9936 3.52001 71.9816L39.1619 39.2692C39.4825 38.9749 40 39.2024 40 39.6376V56.8868C40 63.6693 37.2442 70.1608 32.3649 74.8719L11.0224 95.4783C11.0095 95.4909 10.9894 95.4923 10.9748 95.4817C4.31466 90.6379 1.17511 82.296 2.989 74.263Z"
                    fill = "currentColor"
                  />
                  <path
                    d    = "M38.5502 79.8544C34.8103 83.3585 24.653 92.8763 17.8387 99.2704C17.1779 99.8905 17.6201 100.996 18.5263 100.996H61.8621C63.2276 100.996 64.5336 100.438 65.477 99.4504L83.8597 80.2127C84.4712 79.5727 84.0201 78.5112 83.1349 78.5183C69.8452 78.6259 48.5482 78.5376 41.988 78.5062C40.7088 78.5 39.4838 78.9797 38.5502 79.8544Z"
                    fill = "currentColor"
                  />
                  <path
                    d    = "M32.897 34.656L27.2757 39.2735C17.7898 47.0655 9.22856 55.9193 1.75953 65.6615C1.67539 65.7712 1.5 65.7117 1.5 65.5734V44.6904C1.5 37.2818 4.78597 30.2548 10.4715 25.5048L39.3668 1.36443C40.0148 0.82311 41 1.28382 41 2.12813V17.5138C41 24.1524 38.0269 30.4422 32.897 34.656Z"
                    fill = "currentColor"
                  />
                </svg>
                <span>LuaAegis</span>
              </motion.a>
            </div>

            <div className="min-h-[18px] min-w-0 overflow-hidden" id="login-notice">
              <AnimatePresence initial={false} mode="wait">
                {notice && (
                  <motion.p
                    animate   = {{ opacity: 1, y: 0 }}
                    aria-live = "polite"
                    className = {`m-0 w-full min-w-0 truncate text-center text-[11px] leading-[18px] font-medium ${notice.tone === "error" ? "text-[#ee8f94]" : "text-[#71cdb7]"}`}
                    exit      = {{ opacity: 0, y: __reduced_motion ? 0 : -2 }}
                    initial   = {{ opacity: 0, y: __reduced_motion ? 0 : 2 }}
                    key       = {`${notice.tone}:${notice.text}`}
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
