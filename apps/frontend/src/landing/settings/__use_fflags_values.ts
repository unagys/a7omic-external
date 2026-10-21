import { useCallback, useEffect, useRef, useState } from "react";

import { get_runtime_mode, invoke_backend } from "../../lib/bridge/__bridge";
import type { app_state } from "../../lib/settings/__store";
import { error_text } from "./__settings_common";

const __template_fastflags: Record<string, unknown> = {

  DFFlagDebugPauseVoxelizer: true,
  DFIntClientPacketMaxFrameMicroseconds: 200,
  FFlagDebugGraphicsPreferD3D11: true,
  FFlagDisablePostFx: true,
  FFlagMovePrerender: true,
  FIntDebugForceMSAASamples: 1,
  FIntDebugFRMQualityLevelOverride: 1,
  FIntDebugTextureManagerSkipMips: 44

};

/**begin use fastflag values */
export function use_fastflag_values(
  revision: number,
  profile: app_state["selected_game"],
  custom_values: Record<string, unknown>,
  excluded_flags: readonly string[]
) {

  const [values, set_values] = useState<Record<string, unknown>>(() =>
    get_runtime_mode() === "template" ? __template_fastflags : {}
  );
  const [error, set_error]   = useState<string | null>(null);
  const request_generation   = useRef(0);

  const load = useCallback(async () => {

    const request = ++request_generation.current;

    if (get_runtime_mode() === "template") {
      const next = { ...__template_fastflags, ...custom_values };

      for (const name of excluded_flags) delete next[name];

      set_values(next);
      set_error(null);
      return;
    }

    try {
      const next = {

        ...(await invoke_backend<Record<string, unknown>>("get_fastflag_values")),
        ...custom_values

      };

      for (const name of excluded_flags) delete next[name];

      if (request !== request_generation.current) return;
      set_values(next);
      set_error(null);
    } catch (error) {
      if (request === request_generation.current) set_error(error_text(error));
    }

  }, [custom_values, excluded_flags]);

  useEffect(() => {

    void load();

    return () => {

      request_generation.current += 1;

    };

  }, [load, revision, profile]);

  return { error, load, values };

}
