import { useEffect, useRef, useState } from "react";

import { invoke_backend } from "../../../../lib/bridge/__bridge";
import type { universal_server_state } from "./__server";

/**begin universal server state */
export function __use_server_state(enabled: boolean, target_generation: string | null | undefined, poll_ms: number) {

  const __generation                           = useRef(target_generation);
  const [home, set_home]                       = useState<universal_server_state | null>(null);
  const [home_error, set_home_error]           = useState<string | null>(null);
  const [home_generation, set_home_generation] = useState<string | null>(null);
  const [home_loading, set_home_loading]       = useState(false);

  const __home_ready = Boolean(home && !home_error && target_generation && home_generation === target_generation);

  __generation.current = target_generation;

  useEffect(() => {

    set_home(null);
    set_home_error(null);
    set_home_generation(null);
    set_home_loading(false);
    if (!enabled || !target_generation) return;
    const requested_generation = target_generation;
    let active                 = true;
    let loading                = false;
    let load_pending           = false;
    let request_version        = 0;
    const poll                 = window.setInterval(() => void load_home(), poll_ms);

    function is_current() {

      return active && __generation.current === requested_generation;

    }

    function fail_home(error: unknown, request: number) {

      if (!is_current() || request !== request_version) return;
      set_home(null);
      set_home_generation(null);
      set_home_error(error instanceof Error ? error.message : String(error));

    }

    async function load_home() {

      if (loading) {
        load_pending = true;
        return;
      }
      loading = true;
      load_pending = false;
      const request = ++request_version;
      if (is_current()) set_home_loading(true);

      try {
        const value = await invoke_backend<universal_server_state>("get_v2_home_state");

        if (!is_current() || request !== request_version) return;
        if (value.target_generation !== requested_generation) {
          fail_home("Server status response did not match the current target generation.", request);
          return;
        }
        set_home(value);
        set_home_generation(requested_generation);
        set_home_error(null);
      } catch (error) {
        fail_home(error, request);
      } finally {
        loading = false;
        if (is_current() && request === request_version) set_home_loading(false);
        if (is_current() && load_pending) void load_home();
      }

    }

    void load_home();
    return () => {

      active = false;
      window.clearInterval(poll);

    };

  }, [enabled, target_generation, poll_ms]);

  return { home, home_error, home_loading, home_ready: __home_ready };

}
