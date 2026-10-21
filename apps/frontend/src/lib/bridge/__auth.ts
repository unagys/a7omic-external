import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import { get_runtime_mode, invoke_backend } from "./__bridge";

const __auth_unavailable_error = "Authentication service is unavailable.";

export type auth_status = "active" | "authenticating" | "denied" | "expired" | "signed_out" | "unavailable";

export type auth_state = {
  build_id: string | null;
  device_id: string | null;
  expires_at_s: string | null;
  failure_code: string | null;
  generation: string | null;
  release_id: string | null;
  retryable: boolean;
  session_id: string | null;
  status: auth_status;
};

export const __signed_out_state: auth_state = {

  build_id: null,
  device_id: null,
  expires_at_s: null,
  failure_code: null,
  generation: null,
  release_id: null,
  retryable: false,
  session_id: null,
  status: "signed_out"

};

/**begin auth failure message */
export function auth_failure_message(code: string | null) {

  switch (code) {
    case null:
      return null;
    case "AUTH_DENIED":
      return "This license is invalid or is not assigned to this client.";
    case "ENTITLEMENT_BANNED":
      return "This license is banned.";
    case "ENTITLEMENT_EXPIRED":
      return "This license has expired.";
    case "ENTITLEMENT_FROZEN":
      return "This license is frozen.";
    case "DEVICE_ALREADY_BOUND":
    case "DEVICE_MISMATCH":
      return "This license is bound to another device.";
    case "DEVICE_REVOKED":
      return "This device has been revoked.";
    case "SCRIPT_DISABLED":
      return "This client is disabled on the authentication server.";
    case "RELEASE_REVOKED":
      return "This client release has been revoked.";
    case "CLIENT_OUTDATED":
      return "This client must be updated.";
    case "CLIENT_NOT_CONFIGURED":
      return "This client release is not configured.";
    case "RATE_LIMITED":
      return "Too many authentication attempts. Try again shortly.";
    case "AUTH_UNAVAILABLE":
      return "Could not sign in. Please try again.";
    case "SESSION_EXPIRED":
    case "lease_expired":
      return "Your session expired. Sign in again.";
    default:
      return `Authentication failed (${code}).`;
  }

}

/**begin auth error message */
export function auth_error_message(failure: unknown) {

  const __message = failure instanceof Error ? failure.message : String(failure);

  return __message === __auth_unavailable_error ? "Could not sign in. Please try again." : __message;

}

/**begin auth unavailable */
export function auth_error_is_unavailable(failure: unknown) {

  return (failure instanceof Error ? failure.message : String(failure)) === __auth_unavailable_error;

}

/**begin get auth state */
export async function get_auth_state(): Promise<auth_state> {

  return invoke_backend<auth_state>("get_auth_state");

}

/**begin restore saved login */
export async function restore_saved_login(): Promise<auth_state> {

  return invoke_backend<auth_state>("restore_saved_login");

}

/**begin login with license */
export async function login_with_license(license: string): Promise<auth_state> {

  return invoke_backend<auth_state>("login_with_license", { license });

}

/**begin sign out */
export async function sign_out(): Promise<auth_state> {

  return invoke_backend<auth_state>("sign_out");

}

/**begin listen auth state */
export async function listen_auth_state(callback: (state: auth_state) => void): Promise<UnlistenFn> {

  if (get_runtime_mode() === "native") {
    return listen<auth_state>("app://auth-state", ({ payload }) => callback(payload));
  }

  let __active  = true;
  let __reading = false;
  const __timer = window.setInterval(async () => {

    if (!__active || __reading) return;
    __reading = true;

    try {
      const __state = await get_auth_state();

      if (__active) callback(__state);
    } catch {
      // backend may still be starting
    } finally {
      __reading = false;
    }

  }, 1_000);

  return () => {

    __active = false;
    window.clearInterval(__timer);

  };

}
