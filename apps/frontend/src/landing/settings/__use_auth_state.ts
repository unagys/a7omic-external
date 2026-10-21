import type { UnlistenFn } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";

import { get_auth_state, listen_auth_state, type auth_state } from "../../lib/bridge/__auth";
import { get_runtime_mode } from "../../lib/bridge/__bridge";
import { error_text } from "./__settings_common";

/**begin use auth state */
export function use_auth_state() {

  const [state, set_state] = useState<auth_state | null>(() =>
    get_runtime_mode() === "template"
      ? {
          build_id: "preview",
          device_id: null,
          expires_at_s: null,
          failure_code: null,
          generation: null,
          release_id: null,
          retryable: false,
          session_id: null,
          status: "unavailable"
        }
      : null
  );
  const [error, set_error] = useState<string | null>(null);
  const request            = useRef(0);

  const load = useCallback(async () => {

    const current = ++request.current;

    try {
      const next = await get_auth_state();

      if (current !== request.current) return;
      set_state(next);
      set_error(null);
    } catch (error) {
      if (current !== request.current) return;
      set_error(error_text(error));
    }

  }, []);

  useEffect(() => {

    if (get_runtime_mode() === "template") return;
    let active                      = true;
    let unlisten: UnlistenFn | null = null;

    function accept(next: auth_state) {

      if (!active) return;

      request.current += 1;
      set_state(next);
      set_error(null);

    }

    void listen_auth_state(accept).then((stop) => {

      if (active) unlisten = stop;
      else stop();

    });
    void load();

    return () => {

      active = false;
      request.current += 1;
      unlisten?.();

    };

  }, [load]);

  return { error, load, state };

}
