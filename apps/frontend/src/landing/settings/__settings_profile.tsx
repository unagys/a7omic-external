import { RiCloseLine } from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  __settings_button as __Button,
  __settings_notice as __Notice
} from "../../components/controls/settings/__controls";
import { __central_icon as __CentralIcon } from "../../components/icons/__central_icon";
import { get_runtime_mode, invoke_backend } from "../../lib/bridge/__bridge";
import { sign_out as sign_out_auth, type auth_state } from "../../lib/bridge/__auth";
import type { application_settings } from "../../lib/settings/__store";
import { error_text } from "./__settings_common";
import { use_auth_state } from "./__use_auth_state";

type profile_state = {
  account_created_at_s: string | null;
  profile_available: boolean;
  session_since_s: string | null;
  identity_available: boolean;
  license_expires_at_s: string | null;
  license_available: boolean;
  discord_avatar_url?: string | null;
  discord_display_name?: string | null;
  discord_id?: string | null;
  discord_username: string | null;
  license_key: string | null;
  streak_days?: number | null;
};

const __dev_profile: profile_state = {

  account_created_at_s: null,
  profile_available: false,
  session_since_s: null,
  identity_available: true,
  license_expires_at_s: null,
  license_available: false,
  discord_avatar_url: null,
  discord_display_name: "L",
  discord_id: "1118453649727823974",
  discord_username: "shangenbao",
  license_key: null,
  streak_days: null

};

function format_profile_date(value: string | null | undefined) {

  if (!value) return "Unavailable";
  const seconds = Number(value);
  const date    = new Date(seconds * 1_000);

  if (!Number.isSafeInteger(seconds) || !Number.isFinite(date.getTime())) return "Unavailable";
  return new Intl.DateTimeFormat("en", {
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
    month: "short",
    year: "numeric"
  }).format(date);

}

function profile_auth_key(value: auth_state | null) {

  if (!value || value.status !== "active" || !value.session_id) return null;

  return [value.session_id, value.generation, value.expires_at_s, value.build_id, value.release_id].join(":");

}

function is_dev_profile(value: auth_state | null) {

  return (

    import.meta.env.DEV &&
    value?.status === "active" &&
    value.build_id === "a7mc-dev-bypass" &&
    value.release_id === "00000000-0000-4000-8000-00000000d003"

  );

}

function format_profile_status(value: auth_state["status"] | null | undefined) {

  if (!value) return "Unavailable";
  return value
    .split("_")
    .map((part) => `${part.charAt(0).toUpperCase()}${part.slice(1)}`)
    .join(" ");

}

function format_streak(value: number | null | undefined) {

  if (value === null || value === undefined || !Number.isFinite(value) || value < 0) return "Unavailable";
  const days = Math.round(value);

  return `${days.toLocaleString()} ${days === 1 ? "day" : "days"}`;

}

function get_profile_stack_shape(index: number, length: number) {

  if (length === 1) return "rounded-[18px]";
  if (index === 0) return "rounded-t-[18px] rounded-b-[8px]";
  if (index === length - 1) return "rounded-t-[8px] rounded-b-[18px]";
  return "rounded-[8px]";

}

function __sign_out_modal({ on_close, on_confirm }: { on_close: () => void; on_confirm: () => Promise<void> }) {

  const [busy, set_busy] = useState(false);
  const __close_ref      = useRef<HTMLButtonElement>(null);
  const __reduced_motion = Boolean(useReducedMotion());

  useEffect(() => {

    function close_on_escape(event: KeyboardEvent) {

      if (event.key !== "Escape" || busy) return;

      event.preventDefault();
      on_close();

    }

    __close_ref.current?.focus();
    window.addEventListener("keydown", close_on_escape);

    return () => window.removeEventListener("keydown", close_on_escape);

  }, [busy, on_close]);

  async function confirm_sign_out() {

    set_busy(true);

    try {
      await on_confirm();
      on_close();
    } finally {
      set_busy(false);
    }

  }

  return (

    <motion.div
      animate    = {{ opacity: 1 }}
      className  = "absolute inset-0 z-[70] grid place-items-center bg-v2-overlay px-5 py-6 font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] backdrop-blur-[6px]"
      exit       = {{ opacity: 0 }}
      initial    = {{ opacity: 0 }}
      transition = {{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}
    >
      <motion.button
        aria-label = "Close sign out confirmation"
        className  = "absolute inset-0 cursor-default border-0 bg-transparent"
        disabled   = {busy}
        onClick    = {on_close}
        type       = "button"
      />
      <motion.section
        animate          = {{ opacity: 1, scale: 1 }}
        aria-describedby = "sign-out-description"
        aria-labelledby  = "sign-out-title"
        aria-modal       = "true"
        className        = "relative flex w-full max-w-[410px] flex-col overflow-hidden rounded-[14px] border border-settings-border bg-settings-primary text-settings-text-primary shadow-[0_28px_90px_rgba(0,0,0,0.36)] outline-none"
        exit             = {{ opacity: 0, scale: __reduced_motion ? 1 : 0.98 }}
        initial          = {{ opacity: 0, scale: __reduced_motion ? 1 : 1.04 }}
        role             = "dialog"
        transition       = {{ duration: __reduced_motion ? 0 : 0.25, ease: [0.22, 1, 0.36, 1] }}
      >
        <header className="flex shrink-0 items-start justify-between px-[14px] py-[13px]">
          <span className="min-w-0 pr-3">
            <h2
              className = "m-0 text-[14px] leading-[18px] font-normal tracking-[-0.025em] text-settings-text-primary"
              id        = "sign-out-title"
            >
              Sign out?</h2>
            <p className="mt-1 mb-0 text-[13px] leading-5 text-settings-text-secondary" id="sign-out-description">
              This ends the local session and detaches the active runtime.</p>
          </span>
          <motion.button
            aria-label = "Close sign out confirmation"
            className  = "-mt-1 -mr-1 grid size-8 shrink-0 cursor-pointer place-items-center rounded-full border-0 bg-transparent text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] disabled:cursor-default disabled:opacity-40"
            disabled   = {busy}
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
        <footer className="flex min-h-[58px] shrink-0 items-center justify-end gap-2 px-[14px] py-3">
          <__Button disabled={busy} label="Cancel" on_click={on_close} pill />
          <__Button
            aria_label = "Confirm sign out"
            disabled   = {busy}
            label      = {busy ? "Signing out" : "Sign out"}
            on_click   = {() => void confirm_sign_out()}
            pill
            tone="danger"
          />
        </footer>
      </motion.section>
    </motion.div>

  );

}

function use_profile_state(hidden: boolean, auth: auth_state | null) {

  const [state, set_state]           = useState<profile_state | null>(() =>
    get_runtime_mode() === "template"
      ? {
          account_created_at_s: null,
          profile_available: false,
          session_since_s: null,
          identity_available: false,
          license_expires_at_s: null,
          license_available: false,
          discord_avatar_url: null,
          discord_display_name: null,
          discord_id: null,
          discord_username: null,
          license_key: null,
          streak_days: null
        }
      : null
  );
  const [error, set_error]           = useState<string | null>(null);
  const [loaded_key, set_loaded_key] = useState<string | null>(null);
  const auth_key                     = profile_auth_key(auth);
  const request                      = useRef(0);
  const active                       = auth_key !== null;
  const dev_profile                  = is_dev_profile(auth);

  const load = useCallback(async () => {

    const current = ++request.current;
    if (hidden || !active || !auth_key) {
      set_state(null);
      set_loaded_key(null);
      set_error(null);
      return;
    }
    try {
      const next = await invoke_backend<profile_state>("get_profile_state");

      if (dev_profile && next.discord_id && next.discord_id !== __dev_profile.discord_id) {
        throw new Error("The backend returned a different Discord account.");
      }

      if (current !== request.current) return;
      set_state(
        dev_profile
          ? next.profile_available && next.discord_id === __dev_profile.discord_id
            ? {
                ...next,
                discord_display_name: next.discord_display_name || __dev_profile.discord_display_name || null,
                discord_username: next.discord_username || __dev_profile.discord_username
              }
            : __dev_profile
          : next
      );
      set_loaded_key(auth_key);
      set_error(null);
    } catch (error) {
      if (current !== request.current) return;
      set_state(null);
      set_loaded_key(auth_key);
      set_error(error_text(error));
    }

  }, [active, auth_key, dev_profile, hidden]);

  useEffect(() => {

    if (get_runtime_mode() === "template") return;
    void load();
    return () => {

      request.current += 1;

    };

  }, [load]);

  return {
    error: active && !hidden && loaded_key === auth_key ? error : null,
    load,
    state: active && !hidden && loaded_key === auth_key ? state : null
  };

}

/**begin profile page */
export function __profile_page({ security }: { security: application_settings["security"] }) {

  const __reduced_motion                   = Boolean(useReducedMotion());
  const hidden                             = security.streamer_mode || security.hide_account_details;
  const auth                               = use_auth_state();
  const dev_profile                        = is_dev_profile(auth.state);
  const profile                            = use_profile_state(hidden, auth.state);
  const [avatar_failed, set_avatar_failed] = useState(false);
  const avatar_url_ref                     = useRef<string | null>(null);
  const [confirm_open, set_confirm_open]   = useState(false);
  const [key_visible, set_key_visible]     = useState(false);
  const profile_available                  = profile.state?.profile_available === true;
  const identity_available                 = !hidden && profile.state?.identity_available === true;
  const display_name                       = hidden
    ? "Private account"
    : identity_available
      ? profile.state?.discord_display_name?.trim() || profile.state?.discord_username?.trim() || "A7OMIC Account"
      : "A7OMIC Account";
  const username                           = hidden
    ? "Account details hidden"
    : identity_available && profile.state?.discord_username?.trim()
      ? `@${profile.state.discord_username.trim()}`
      : !profile_available
        ? "Profile unavailable"
        : "Discord not linked";
  const avatar_url                         = identity_available ? profile.state?.discord_avatar_url?.trim() || null : null;
  const key                                = hidden ? null : (profile.state?.license_key ?? null);
  const key_label                          = key ? (key_visible ? key : "•".repeat(Math.min(key.length, 18))) : "Unavailable";
  const streak_days                        = profile.state?.streak_days;
  const __details = [

    {
      icon: "people-id-card",
      label: "Discord ID",
      value: hidden
        ? "Hidden"
        : identity_available
          ? profile.state?.discord_id?.trim() || "Unavailable"
          : !profile_available
            ? "Unavailable"
            : "Not linked"
    },
    {
      icon: "calendar-clock",
      label: "Session since",
      value: hidden ? "Hidden" : format_profile_date(profile.state?.session_since_s ?? null)
    },
    {
      icon: "hourglass",
      label: "Session expires",
      value: hidden
        ? "Hidden"
        : dev_profile
          ? "No lease in bypass"
          : format_profile_date(auth.state?.expires_at_s ?? null)
    },
    {
      icon: "hourglass",
      label: "License expires",
      value: hidden
        ? "Hidden"
        : !profile_available
          ? "Unavailable"
          : profile.state?.license_expires_at_s === null
            ? "Lifetime"
            : format_profile_date(profile.state?.license_expires_at_s)
    },
    {
      icon: "calendar-clock",
      label: "Account created",
      value: hidden
        ? "Hidden"
        : !profile_available
          ? "Unavailable"
          : format_profile_date(profile.state?.account_created_at_s)
    },
    ...(streak_days === null || streak_days === undefined
      ? []
      : [{ icon: "fire-1", label: "Streak", value: hidden ? "Hidden" : format_streak(streak_days) }]),
    {
      icon: "shield-check",
      label: "Status",
      value: dev_profile ? "Development bypass" : format_profile_status(auth.state?.status)
    }

  ] as const;
  const __modal_root = document.querySelector<HTMLElement>('[data-v2-frame="settings-sections"]') ?? document.body;

  useEffect(() => {

    if (key_visible) set_key_visible(false);

  }, [hidden, profile.state?.license_key]);

  useEffect(() => {

    if (avatar_url_ref.current === avatar_url) return;
    avatar_url_ref.current = avatar_url;
    set_avatar_failed(false);

  }, [avatar_url]);

  async function sign_out() {

    await sign_out_auth();
    await auth.load();

  }

  return (

    <div className="flex h-full flex-col gap-4">
      {auth.error ? (
        <__Notice
          description = {auth.error}
          on_close    = {() => void auth.load()}
          title       = "Authentication state unavailable"
          tone        = "warning"
        />
      ) : null}
      {profile.error ? (
        <__Notice
          description = {profile.error}
          on_close    = {() => void profile.load()}
          title       = "Profile state unavailable"
          tone        = "warning"
        />
      ) : null}
      <motion.section
        animate    = {{ opacity: 1, y: 0 }}
        aria-label = "Account profile"
        className  = "flex h-full w-full flex-col"
        initial    = {{ opacity: 0, y: __reduced_motion ? 0 : 8 }}
        transition = {{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}
      >
        <div className="flex flex-col items-center pt-1">
          <div className="size-[92px] overflow-hidden rounded-full border border-settings-border bg-settings-secondary p-[3px] shadow-[0_14px_32px_rgba(0,0,0,0.18)]">
            <div className="grid size-full place-items-center overflow-hidden rounded-full bg-[#202225] text-white/82">
              {avatar_url && !avatar_failed ? (
                <img
                  alt       = {`${display_name} avatar`}
                  className = "size-full object-cover"
                  onError   = {() => set_avatar_failed(true)}
                  src       = {avatar_url}
                />
              ) : (
                <span
                  aria-label = {`${display_name} default avatar`}
                  className  = "grid size-full place-items-center text-settings-text-tertiary"
                  role       = "img"
                >
                  <__CentralIcon class_name="size-10" icon_name="user" tint />
                </span>
              )}
            </div>
          </div>
          <p className="mt-[10px] mb-0 max-w-full truncate text-[24px] leading-[30px] font-medium tracking-[-0.035em] text-settings-text-primary">
            {display_name}
          </p>
          <p className="mt-0.5 mb-0 max-w-full truncate text-[13px] leading-[17px] font-normal text-settings-text-secondary">
            {username}
          </p>
          {!hidden && dev_profile ? (
            <p className="mt-2 max-w-[360px] text-center text-[12px] text-settings-text-secondary">
              {profile_available
                ? "Development bypass. Account data loaded from the backend."
                : "Development bypass. Waiting for account data from the backend."}
            </p>
          ) : null}
          {!hidden && !dev_profile && !profile_available ? (
            <p className="mt-2 max-w-[360px] text-center text-[12px] text-settings-text-secondary">
              Verified profile metadata is unavailable. Session expiry is not your license expiry.</p>
          ) : null}
          {!hidden && profile_available && !identity_available ? (
            <p className="mt-2 max-w-[360px] text-center text-[12px] text-settings-text-secondary">
              Discord identity is not linked. Session expiry is not your license expiry.</p>
          ) : null}
        </div>

        <div className="mt-[12px] grid gap-[2px]" data-profile-fields>
          {__details.map((detail, index) => (
            <div
              className          = {`flex h-[48px] items-center gap-2.5 bg-settings-secondary px-3.5 text-[12px] leading-none ${get_profile_stack_shape(index, __details.length)}`}
              data-profile-field = {detail.label}
              key                = {detail.label}
            >
              <span className="grid shrink-0 place-items-center text-settings-text-tertiary">
                <__CentralIcon class_name="size-[18px]" icon_name={detail.icon} tint />
              </span>
              <span className="shrink-0 font-normal text-settings-text-secondary">{detail.label}</span>
              <span
                className = "ml-auto min-w-0 truncate text-right font-medium text-settings-text-primary"
                title     = {detail.value}
              >
                {detail.value}
              </span>
            </div>
          ))}
        </div>

        <div className="mt-[12px]">
          <p className="mb-[7px] text-[11px] leading-none font-normal text-settings-text-secondary">Actions</p>
          <div className="grid gap-[2px]" data-profile-actions>
            <div className="flex h-[50px] items-center gap-2.5 rounded-t-[18px] rounded-b-[8px] bg-settings-secondary px-3.5">
              <span className="text-settings-text-tertiary">
                <__CentralIcon class_name="size-[17px]" icon_name="key-3" tint />
              </span>
              <span className="text-[12px] font-normal text-settings-text-primary">License Key</span>
              <span
                className = "ml-auto max-w-[160px] truncate text-right text-[12px] font-medium text-settings-text-secondary"
                title     = {key_visible && key ? key : undefined}
              >
                {key_label}
              </span>
              <motion.button
                aria-label = {key_visible ? "Hide key" : "Show key"}
                className  = "grid size-7 shrink-0 cursor-pointer place-items-center border-0 bg-transparent p-0 text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#4e8cff] disabled:cursor-default disabled:opacity-[0.35]"
                disabled   = {!key}
                onClick    = {() => set_key_visible((current) => !current)}
                transition = {{ duration: __reduced_motion ? 0 : 0.14, ease: "easeOut" }}
                type       = "button"
                whileHover = {{ color: "var(--color-settings-text-primary)" }}
                whileTap   = {{ scale: __reduced_motion ? 1 : 0.92 }}
              >
                <__CentralIcon class_name="size-4" icon_name={key_visible ? "eye-closed" : "eye-open"} tint />
              </motion.button>
            </div>
            <motion.button
              aria-label = "Sign out"
              className  = "flex h-[50px] w-full cursor-pointer items-center gap-2.5 rounded-t-[8px] rounded-b-[18px] border-0 bg-settings-secondary px-3.5 text-left outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#4e8cff]"
              onClick    = {() => set_confirm_open(true)}
              transition = {{ duration: __reduced_motion ? 0 : 0.14, ease: "easeOut" }}
              type       = "button"
              whileHover = {{ backgroundColor: "var(--color-settings-secondary-hover)" }}
              whileTap   = {{ scale: __reduced_motion ? 1 : 0.99 }}
            >
              <span className="text-settings-text-tertiary">
                <__CentralIcon class_name="size-[17px]" icon_name="door" tint />
              </span>
              <span className="text-[12px] font-normal text-settings-text-primary">Sign out</span>
              <span className="ml-auto text-[12px] font-medium text-[#e77777]">End session</span>
              <span className="text-[#e77777]/65">
                <__CentralIcon class_name="size-[15px]" icon_name="arrow-right" tint />
              </span>
            </motion.button>
          </div>
        </div>
        <div className="mt-[12px]">
          <p className="mb-[7px] text-[11px] leading-none font-normal text-settings-text-secondary">A7OMIC</p>
          <motion.a
            aria-label = "Join A7OMIC Discord"
            className  = "flex h-[50px] w-full items-center gap-2.5 rounded-[18px] bg-settings-secondary px-3.5 text-left no-underline outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#4e8cff]"
            href       = "https://discord.gg/getsades"
            rel        = "noopener noreferrer"
            target     = "_blank"
            transition = {{ duration: __reduced_motion ? 0 : 0.14, ease: "easeOut" }}
            whileHover = {{ backgroundColor: "var(--color-settings-secondary-hover)" }}
            whileTap   = {{ scale: __reduced_motion ? 1 : 0.99 }}
          >
            <span className="text-settings-text-tertiary">
              <__CentralIcon class_name="size-[17px]" icon_name="discord" tint />
            </span>
            <span className="text-[12px] font-normal text-settings-text-primary">Join Discord</span>
            <span className="ml-auto text-[12px] font-medium text-settings-text-secondary">Join</span>
            <span className="text-settings-text-tertiary">
              <__CentralIcon class_name="size-[15px]" icon_name="arrow-out-of-box" tint />
            </span>
          </motion.a>
        </div>
        <footer
          className  = "mt-auto pt-8 pb-5 text-[11px] leading-[16px] font-normal text-settings-text-tertiary"
          aria-label = "Profile credits"
        >
          <p className="m-0">© 2026 A7OMIC — Backed by 7Conductor</p>
          <p className="mt-0.5 mb-0">UI Made by Tibo</p>
        </footer>
      </motion.section>
      {createPortal(
        <AnimatePresence>
          {confirm_open && <__sign_out_modal on_close={() => set_confirm_open(false)} on_confirm={sign_out} />}
        </AnimatePresence>,
        __modal_root
      )}
    </div>

  );

}
