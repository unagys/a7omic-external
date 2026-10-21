import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";

import { get_runtime_mode } from "../../lib/bridge/__bridge";
import type { app_state } from "../../lib/settings/__store";

type fastflag_status = {
  custom_applied: boolean;
  custom_error: string | null;
  last_error: string | null;
  live_supported: boolean;
  rollback_status: string;
  status: string;
  target_version: string;
};

/**begin fastflag runtime status */
export function __fflags_status({ state }: { state: app_state }) {

  const mode                   = get_runtime_mode();
  const session                =
    state.connection === "attached" && state.profile_status === "active"
      ? `${state.state_epoch}:${state.target_generation ?? state.target_pid}:${state.selected_game}:${state.target_version}`
      : null;
  const [receipt, set_receipt] = useState<{ session: string; value: fastflag_status } | null>(null);
  const [failure, set_failure] = useState<string | null>(null);

  useEffect(() => {

    let active = true;
    let stop: UnlistenFn | undefined;

    set_failure(null);
    set_receipt(null);
    if (mode !== "native" || !session) return;

    void listen<fastflag_status>("app://fastflags-state", (event) => {

      if (active && event.payload.target_version === state.target_version)
        set_receipt({ session, value: event.payload });

    })
      .then((unlisten) => {

        if (active) stop = unlisten;
        else unlisten();

      })
      .catch((error: unknown) => {

        if (active) set_failure(error instanceof Error ? error.message : String(error));

      });

    return () => {

      active = false;
      stop?.();

    };

  }, [mode, session, state.target_version]);

  const status  = receipt?.session === session ? receipt.value : null;
  const message =
    mode === "template"
      ? "Preview only. No FFlags are applied."
      : !session
        ? "Saved flags apply when a supported client and profile are active."
        : mode !== "native"
          ? "Saved configuration shown. Live apply status is available in the desktop app."
          : failure
            ? `Apply status unavailable: ${failure}`
            : !status
              ? "Waiting for native apply status…"
              : (status.custom_error ??
                status.last_error ??
                (!status.live_supported
                  ? "Live application is unsupported for this client version."
                  : `Native status: ${status.status || "waiting"}. Custom flags: ${status.custom_applied ? "applied" : "not applied"}.`));

  return (

    <p
      aria-label = "FFlags runtime status"
      className  = "m-0 text-[12px] leading-5 text-settings-text-secondary"
      role       = "status"
    >
      {message}
    </p>

  );

}
