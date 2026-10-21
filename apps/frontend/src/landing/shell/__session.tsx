import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useState } from "react";

import __logo from "../../assets/icons/__logo.svg";
import { __icon as __Icon } from "../../components/icons/__icon";
import { __laser_effect as LaserEffect } from "../../components/effects/__laser";
import { __window_controls as __WindowControls } from "./__window_controls";
import type { auth_state } from "../../lib/bridge/__auth";
import { get_app_icon, get_icon } from "../../lib/icons/__services";

const __home_icon    = get_app_icon("home");
const __session_icon = get_icon("shield-keyhole");

type session_props = {
  auth: auth_state;
  on_sign_out: () => Promise<void>;
};

type session_page = "overview" | "session";

const __ease = [0.22, 1, 0.36, 1] as const;

const __pages: readonly { icon: string; id: session_page; label: string }[] = [

  { icon: __home_icon, id: "overview", label: "Overview" },
  { icon: __session_icon, id: "session", label: "Session" }

] as const;

function short_id(value: string | null) {

  if (!value) return "Not provided";
  if (value.length <= 16) return value;
  return `${value.slice(0, 8)}...${value.slice(-6)}`;

}

function format_expiry(value: string | null) {

  if (!value) return "Not provided";
  const __seconds = Number(value);

  if (!Number.isFinite(__seconds)) return "Not provided";

  return new Intl.DateTimeFormat("en", {
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    month: "short",
    year: "numeric"
  }).format(new Date(__seconds * 1_000));

}

function __status_row({ label, value }: { label: string; value: string }) {

  return (

    <div className="flex min-h-12 items-center justify-between gap-5 border-b border-settings-separator py-3 last:border-b-0">
      <span className="text-[12px] leading-4 font-medium tracking-[-0.015em] text-settings-text-secondary">
        {label}
      </span>
      <span
        className = "max-w-[230px] truncate text-right text-[12px] leading-4 font-semibold tracking-[-0.015em] text-settings-text-primary"
        title     = {value}
      >
        {value}
      </span>
    </div>

  );

}

function __overview() {

  return (

    <motion.div
      animate    = {{ filter: "blur(0px)", opacity: 1, x: 0 }}
      className  = "flex h-full flex-col"
      exit       = {{ filter: "blur(3px)", opacity: 0, x: -10 }}
      initial    = {{ filter: "blur(3px)", opacity: 0, x: 10 }}
      transition = {{ duration: 0.28, ease: __ease }}
    >
      <div className="mt-auto">
        <div className="mb-5 flex items-center gap-2 text-[11px] leading-none font-semibold tracking-[0.08em] text-[#77d8c2] uppercase">
          <span className="size-1.5 rounded-full bg-[#3be0bc] shadow-[0_0_14px_rgba(59,224,188,0.7)]" />
          Foundation build
        </div>
        <h1 className="m-0 max-w-[340px] text-[42px] leading-[0.98] font-medium tracking-[-0.055em] text-settings-text-primary">
          The new shell is ready.</h1>
        <p className="mt-5 mb-0 max-w-[360px] text-[13px] leading-[1.55] font-medium tracking-[-0.018em] text-settings-text-secondary">
          V2 now owns the interface and authentication flow. Game modules stay out of this build until their migration starts.
        </p>
      </div>

      <div className="mt-8 grid gap-2.5">
        <div className="flex items-center justify-between rounded-[18px] border border-settings-border bg-settings-primary px-4 py-3.5">
          <span className="text-[12px] font-medium tracking-[-0.015em] text-settings-text-secondary">
            Interface shell</span>
          <span className="text-[11px] font-semibold text-[#71cdb7]">Ready</span>
        </div>
        <div className="flex items-center justify-between rounded-[18px] border border-settings-border bg-settings-primary px-4 py-3.5">
          <span className="text-[12px] font-medium tracking-[-0.015em] text-settings-text-secondary">
            Authentication</span>
          <span className="text-[11px] font-semibold text-[#71cdb7]">Connected</span>
        </div>
        <div className="flex items-center justify-between rounded-[18px] border border-settings-border bg-settings-primary px-4 py-3.5">
          <span className="text-[12px] font-medium tracking-[-0.015em] text-settings-text-secondary">Game modules</span>
          <span className="text-[11px] font-semibold text-settings-text-tertiary">Next migration</span>
        </div>
      </div>
    </motion.div>

  );

}

function __session_details({ auth, on_sign_out }: session_props) {

  const __StatusRow = __status_row;

  const [signing_out, set_signing_out] = useState(false);
  const __reduced_motion               = useReducedMotion();

  async function handle_sign_out() {

    set_signing_out(true);

    try {
      await on_sign_out();
    } finally {
      set_signing_out(false);
    }

  }

  return (

    <motion.div
      animate    = {{ filter: "blur(0px)", opacity: 1, x: 0 }}
      className  = "flex h-full flex-col"
      exit       = {{ filter: "blur(3px)", opacity: 0, x: 10 }}
      initial    = {{ filter: "blur(3px)", opacity: 0, x: -10 }}
      transition = {{ duration: __reduced_motion ? 0 : 0.28, ease: __ease }}
    >
      <div>
        <p className="m-0 text-[11px] leading-none font-semibold tracking-[0.08em] text-settings-text-tertiary uppercase">
          Current device</p>
        <h1 className="mt-3 mb-0 text-[28px] leading-none font-medium tracking-[-0.045em] text-settings-text-primary">
          Authenticated session</h1>
        <p className="mt-3 mb-0 text-[12px] leading-[1.5] font-medium tracking-[-0.015em] text-settings-text-secondary">
          These values come from the active native auth lease.</p>
      </div>

      <div className="mt-7 rounded-[20px] border border-settings-border bg-settings-primary px-4">
        <__StatusRow label="Status" value="Active" />
        <__StatusRow label="Build" value={auth.build_id ?? "Not provided"} />
        <__StatusRow label="Device" value={short_id(auth.device_id)} />
        <__StatusRow label="Session" value={short_id(auth.session_id)} />
        <__StatusRow label="Expires" value={format_expiry(auth.expires_at_s)} />
      </div>

      <div className="mt-auto pt-7">
        <motion.button
          className  = "h-11 w-full cursor-pointer rounded-full border border-settings-border bg-settings-primary text-[12px] font-semibold tracking-[-0.015em] text-[#d44f5b] outline-none focus-visible:ring-2 focus-visible:ring-[#3be0bc]/70 disabled:cursor-wait disabled:opacity-50"
          disabled   = {signing_out}
          onClick    = {() => void handle_sign_out()}
          transition = {{ duration: __reduced_motion ? 0 : 0.15, ease: "easeOut" }}
          type       = "button"
          whileHover={
            signing_out
              ? {}
              : {
                  backgroundColor: "rgba(238,96,105,0.12)",
                  borderColor: "rgba(218,74,86,0.42)",
                  color: "rgb(187,45,58)"
                }
          }
          whileTap={signing_out ? {} : { scale: __reduced_motion ? 1 : 0.985 }}
        >
          {signing_out ? "Signing out..." : "Sign out"}
        </motion.button>
      </div>
    </motion.div>

  );

}

/**begin session */
export function __session({ auth, on_sign_out }: session_props) {

  const __Overview       = __overview;
  const __SessionDetails = __session_details;

  const [page, set_page] = useState<session_page>("overview");
  const __reduced_motion = useReducedMotion();

  return (

    <motion.main
      animate    = {{ opacity: 1 }}
      className  = "fixed inset-0 z-[500] grid place-items-center overflow-hidden bg-transparent p-3 font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] text-settings-text-primary"
      exit       = {{ opacity: 0 }}
      initial    = {{ opacity: 0 }}
      transition = {{ duration: __reduced_motion ? 0 : 0.32, ease: __ease }}
    >
      <motion.section
        animate       = {{ opacity: 1, scale: 1, y: 0 }}
        aria-label    = "A7OMIC V2 foundation"
        className     = "relative flex h-[min(650px,calc(100dvh-40px))] w-[min(460px,calc(100vw-40px))] overflow-hidden rounded-[32px] bg-settings-full shadow-[0_1px_2px_rgba(0,0,0,0.22)] max-[500px]:h-[calc(100dvh-24px)] max-[500px]:w-[calc(100vw-24px)]"
        data-v2-frame = "session"
        initial       = {{ opacity: 0, scale: __reduced_motion ? 1 : 0.99, y: __reduced_motion ? 0 : 8 }}
        transition    = {{ duration: __reduced_motion ? 0 : 0.38, ease: __ease }}
      >
        <__WindowControls />
        <div
          aria-hidden = "true"
          className   = "pointer-events-none absolute inset-x-0 top-0 h-[245px] overflow-hidden opacity-40 [mask-image:linear-gradient(to_bottom,black,transparent)]"
        >
          <LaserEffect class_name="block h-[500px] w-full -translate-y-[180px]" preset="nxtgen" />
        </div>

        <header
          className="absolute inset-x-0 top-[30px] z-20 flex items-center justify-center gap-2.5 text-[18px] leading-none font-medium tracking-[-0.025em] text-settings-text-primary"
          data-tauri-drag-region
        >
          <img
            alt         = ""
            aria-hidden = "true"
            className   = "v2-themed-logo size-6 object-contain"
            draggable   = {false}
            src         = {__logo}
          />
          <span>A7OMIC</span>
        </header>

        <div className="relative z-10 flex min-h-0 w-full flex-col px-9 pt-[94px] pb-6 max-[500px]:px-7">
          <div className="min-h-0 flex-1">
            <AnimatePresence initial={false} mode="wait">
              {page === "overview" ? (
                <__Overview key="overview" />
              ) : (
                <__SessionDetails auth={auth} key="session" on_sign_out={on_sign_out} />
              )}
            </AnimatePresence>
          </div>

          <nav
            aria-label = "V2 foundation navigation"
            className  = "mx-auto mt-6 grid h-12 w-[176px] grid-cols-2 rounded-[14px] border border-settings-border bg-v2-panel-strong p-1 shadow-[0_12px_34px_rgba(0,0,0,0.22)]"
          >
            {__pages.map((item) => {

              const __active = item.id === page;

              return (

                <motion.button
                  aria-current = {__active ? "page" : undefined}
                  aria-label   = {item.label}
                  className    = {`relative grid cursor-pointer place-items-center rounded-[10px] border-0 bg-transparent outline-none focus-visible:ring-2 focus-visible:ring-[#3be0bc]/70 ${__active ? "text-settings-text-primary" : "text-settings-text-tertiary"}`}
                  key          = {item.id}
                  onClick      = {() => set_page(item.id)}
                  transition   = {{ duration: __reduced_motion ? 0 : 0.16, ease: "easeOut" }}
                  type         = "button"
                  whileHover   = {{ color: "var(--color-settings-text-primary)" }}
                  whileTap     = {{ scale: __reduced_motion ? 1 : 0.94 }}
                >
                  {__active && (
                    <motion.span
                      className = "absolute inset-0 rounded-[10px] bg-settings-primary"
                      layoutId  = "foundation-active-page"
                      transition={
                        __reduced_motion ? { duration: 0 } : { damping: 25, mass: 0.72, stiffness: 330, type: "spring" }
                      }
                    />
                  )}
                  <__Icon class_name="relative z-10 size-[18px]" src={item.icon} />
                </motion.button>

              );

            })}
          </nav>
        </div>
      </motion.section>
    </motion.main>

  );

}
