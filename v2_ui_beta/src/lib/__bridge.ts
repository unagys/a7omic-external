import { invoke as invoke_tauri } from "@tauri-apps/api/core";

export type runtime_mode = "app" | "native" | "template";

type bridge_health = {

  mode: "local";
  port: number;
  token: string;

};

let __bridge_token: Promise<string> | null = null;

/**begin runtime mode */
export function get_runtime_mode(): runtime_mode {

  if ("__TAURI_INTERNALS__" in window) return "native";

  const __params = new URLSearchParams(window.location.search);
  const __path   = window.location.pathname.replace(/\/+$/, "");

  return __params.get("mode") === "app" || __path === "/app" ? "app" : "template";

}

/**begin backend host */
export function has_backend() {

  return get_runtime_mode() !== "template";

}

async function get_token() {

  if (__bridge_token) return __bridge_token;

  __bridge_token = fetch("/api/health", {

    cache: "no-store",
    credentials: "same-origin",

  }).then(async (response) => {

    if (!response.ok) throw new Error(await response.text() || "Local backend is unavailable.");

    const __health = await response.json() as bridge_health;

    return __health.token;

  }).catch((error) => {

    __bridge_token = null;
    throw error;

  });

  return __bridge_token;

}

/**begin invoke backend */
export async function invoke_backend<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {

  const __mode = get_runtime_mode();

  if (__mode === "native") return invoke_tauri<T>(command, args);
  if (__mode === "template") throw new Error("The template route has no backend connection.");

  const __token    = await get_token();
  const __response = await fetch(`/api/invoke/${encodeURIComponent(command)}`, {

    body: JSON.stringify(args),
    cache: "no-store",
    credentials: "same-origin",
    headers: {

      "content-type": "application/json",
      "x-a7omic-bridge-token": __token,

    },
    method: "POST",

  });

  if (!__response.ok) throw new Error(await __response.text() || `Backend command failed (${__response.status}).`);
  if (__response.status === 204) return undefined as T;

  const __text = await __response.text();

  return (__text ? JSON.parse(__text) : undefined) as T;

}

/**begin invoke raw backend response */
export async function invoke_backend_buffer(command: string, args: Record<string, unknown> = {}): Promise<ArrayBuffer> {

  const mode = get_runtime_mode();
  if (mode === "native") return invoke_tauri<ArrayBuffer>(command, args);
  if (mode === "template") throw new Error("The template route has no backend connection.");
  const token = await get_token();
  const response = await fetch(`/api/invoke/${encodeURIComponent(command)}`, {

    body: JSON.stringify(args),
    cache: "no-store",
    credentials: "same-origin",
    headers: { "content-type": "application/json", "x-a7omic-bridge-token": token },
    method: "POST",

  });
  if (!response.ok) throw new Error(await response.text() || `Backend command failed (${response.status}).`);
  return response.arrayBuffer();

}
