import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { lazy, Suspense, useEffect, useRef, useState, type MouseEvent } from "react";

import __logo from "../../assets/icons/__logo.svg";
import { __loader_panel as LoaderPanel } from "../../components/feedback/__loader";
import {
  __signed_out_state,
  auth_error_is_unavailable,
  auth_error_message,
  auth_failure_message,
  get_auth_state,
  listen_auth_state,
  login_with_license,
  restore_saved_login,
  type auth_state
} from "../../lib/bridge/__auth";
import { get_runtime_mode, has_backend } from "../../lib/bridge/__bridge";
import { get_icon } from "../../lib/icons/__services";
import { report_launch_ready } from "../../lib/bridge/__launch";
import { use_auto_size, use_frame_fit, use_hit_regions } from "../../lib/__window";
import { __login as Login } from "../auth/__login";

const __App                    = lazy(() => import("./__app").then((module) => ({ default: module.__app })));
const __NotificationPage       = lazy(() =>
  import("../notifications/__notification_page").then((module) => ({ default: module.__notification_page }))
);
const __discord                = get_icon("discord");
const __loader_height          = 320;
const __loader_width           = 600;
const __restore_attempt_limit  = 3;
const __restore_retry_delay_ms = 2_000;

const __preview_state: auth_state = {

  build_id: "v2-preview",
  device_id: "preview-device",
  expires_at_s: String(Math.floor(Date.now() / 1_000) + 3_600),
  failure_code: null,
  generation: "preview",
  release_id: "preview-release",
  retryable: false,
  session_id: "preview-session",
  status: "active"

};

function get_preview_state() {

  if (get_runtime_mode() === "template") {
    const __show_login = new URLSearchParams(window.location.search).get("login") === "true";

    return __show_login ? null : __preview_state;
  }
  if (!import.meta.env.DEV) return null;
  return new URLSearchParams(window.location.search).get("preview") === "active" ? __preview_state : null;

}

function state_error(state: auth_state) {

  return auth_failure_message(state.failure_code);

}

function block_context_menu(event: MouseEvent<HTMLDivElement>) {

  event.preventDefault();

}

function __checking() {

  const __reduced_motion = useReducedMotion();
  const __panel_ref      = useRef<HTMLDivElement>(null);
  const __fit            = use_frame_fit(__loader_width, __loader_height);
  const __docked         = Boolean((window as Window & { __A7MC_V2_DOCKED__?: boolean }).__A7MC_V2_DOCKED__);

  use_auto_size(__panel_ref, "auth_checking", !__docked, 88);

  return (

    <motion.main
      animate    = {{ opacity: 1 }}
      aria-label = "Checking authentication"
      className  = "fixed inset-0 grid place-items-center bg-transparent"
      exit       = {{ opacity: 0 }}
      initial    = {{ opacity: 0 }}
      transition = {{ duration: __reduced_motion ? 0 : 0.24 }}
    >
      <div data-v2-frame="checking" ref={__panel_ref} style={{ height: __fit.height, width: __fit.width }}>
        <LoaderPanel
          brand        = "A7OMIC Bootstrapper"
          discord_icon = {__discord}
          fit_scale    = {__fit.scale}
          logo         = {__logo}
          progress     = {0.18}
          status       = "Checking session..."
        />
      </div>
    </motion.main>

  );

}

function __ready_app() {

  useEffect(() => {

    void report_launch_ready().catch(() => undefined);

  }, []);

  return <__App />;

}

/**begin root */
export function __root() {

  const __Checking = __checking;
  const __ReadyApp = __ready_app;

  use_hit_regions();

  const __notification_view                      = new URLSearchParams(window.location.search).get("view") === "notifications";
  const [auth, set_auth]                         = useState<auth_state | null>(null);
  const [auth_error, set_auth_error]             = useState<string | null>(null);
  const [bootstrapped, set_bootstrapped]         = useState(false);
  const [checking_session, set_checking_session] = useState(true);
  const __suppress_restore_outage                = useRef(true);

  useEffect(() => {

    if (__notification_view) return;

    __suppress_restore_outage.current = true;

    let __disposed = false;
    let __stop: (() => void) | undefined;
    let __retry_timer: number | undefined;
    let __restoring        = false;
    let __restore_attempts = 0;
    const __preview        = get_preview_state();

    const __schedule_restore = () => {

      if (__disposed || __retry_timer !== undefined) return;
      __retry_timer = window.setTimeout(() => {

        __retry_timer = undefined;
        void __restore();

      }, __restore_retry_delay_ms);

    };

    const __apply_state = (state: auth_state, __finish_bootstrap = false) => {

      if (__disposed) return;
      set_auth(state);
      set_auth_error(state_error(state));
      if (__finish_bootstrap) set_bootstrapped(true);

    };

    const __finish_restore = (state: auth_state) => {

      if (state.status === "unavailable" && state.retryable && __restore_attempts < __restore_attempt_limit) {
        __apply_state(state, true);
        __schedule_restore();
        return;
      }
      if (state.status === "unavailable" && state.retryable) {
        __apply_state(__signed_out_state, true);
        set_checking_session(false);
        return;
      }
      __suppress_restore_outage.current = false;
      __apply_state(state, true);
      set_checking_session(false);

    };

    const __restore = async () => {

      if (__disposed) return;
      __restoring = true;
      __restore_attempts += 1;
      set_checking_session(true);
      const __request = restore_saved_login();
      try {
        __finish_restore(await __request);
      } catch (failure) {
        const __latest = await get_auth_state().catch(() => null);
        const __state  = __latest ?? {
          ...__signed_out_state,
          failure_code: "AUTH_UNAVAILABLE",
          retryable: auth_error_is_unavailable(failure),
          status: "unavailable" as const
        };
        __finish_restore(__state);
      } finally {
        __restoring = false;
      }

    };

    if (__preview) {
      __suppress_restore_outage.current = false;
      set_auth(__preview);
      set_bootstrapped(true);
      set_checking_session(false);
      return;
    }

    if (!has_backend()) {
      __suppress_restore_outage.current = false;
      set_auth(__signed_out_state);
      set_bootstrapped(true);
      set_checking_session(false);
      return;
    }

    void __restore();

    void listen_auth_state((state) => {

      if (__disposed) return;
      if (__restoring) return;
      if (__suppress_restore_outage.current && state.status === "unavailable" && state.retryable) return;
      __suppress_restore_outage.current = false;
      if (__retry_timer !== undefined) {
        window.clearTimeout(__retry_timer);
        __retry_timer = undefined;
      }
      set_checking_session(false);
      __apply_state(state);

    })
      .then((stop) => {

        if (__disposed) stop();
        else __stop = stop;

      })
      .catch(() => undefined);

    return () => {

      __disposed = true;
      if (__retry_timer !== undefined) window.clearTimeout(__retry_timer);
      __stop?.();

    };

  }, [__notification_view]);

  async function handle_login(license: string) {

    if (!has_backend()) throw new Error("Authentication is unavailable on the template route.");

    __suppress_restore_outage.current = false;
    set_auth_error(null);
    set_auth((current) => (current ? { ...current, failure_code: null, status: "authenticating" } : current));

    try {
      const __state = await login_with_license(license);

      if (__state.status !== "active") {
        const __message = state_error(__state) ?? "Authentication did not activate this client.";

        set_auth(__state);
        set_auth_error(__message);
        throw new Error(__message);
      }

      set_auth(__state);
    } catch (failure) {
      const __latest  = await get_auth_state().catch(() => null);
      const __message = __latest ? state_error(__latest) : null;

      if (__latest) set_auth(__latest);
      set_auth_error(__message ?? auth_error_message(failure));
      throw new Error(__message ?? auth_error_message(failure));
    }

  }

  return (

    <div className="size-full" data-context-menu-guard onContextMenu={block_context_menu}>
      {__notification_view ? (
        <Suspense fallback={null}>
          <__NotificationPage />
        </Suspense>
      ) : (
        <AnimatePresence initial={false} mode="wait">
          {!bootstrapped || !auth || checking_session ? (
            <__Checking key="checking" />
          ) : auth.status === "active" ? (
            <Suspense fallback={<__Checking />} key="app">
              <__ReadyApp />
            </Suspense>
          ) : (
            <Login auth_error={auth_error} key="login" on_login={handle_login} />
          )}
        </AnimatePresence>
      )}
    </div>

  );

}
