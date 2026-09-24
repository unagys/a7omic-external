import { motion } from "motion/react";
import { useEffect, useState } from "react";

import { __Toggle } from "../../../components/controls/__toggle";
import { listen_ranked_tracker_state } from "../../../lib/__api";
import type { ranked_tracker_settings, ranked_tracker_state_dto, settings_patch } from "../../../lib/__types";

interface __ranked_tracker_panel_props {
  patch: (patch: settings_patch) => void;
  settings: ranked_tracker_settings;
}

const __styles = {

  __canvas: "relative size-full overflow-hidden",
  __content: "size-full overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
  __group: "overflow-hidden rounded-[15px] border border-white/[0.055] bg-[#242526] shadow-[0_9px_24px_rgba(0,0,0,0.14),inset_0_1px_rgba(255,255,255,0.022)]",
  __heading: "text-[28px] font-medium leading-[34px] tracking-[-0.035em] text-[#f0f0f1]",
  __inner: "mx-auto flex min-h-full w-[82%] max-w-[760px] flex-col pb-10 pt-10 max-[850px]:w-[90%]",
  __section: "relative mt-8",
  __section_title: "mb-2 px-3 text-[12px] font-semibold leading-4 text-[#898b8f]",

} as const;

/**begin __ranked_tracker_panel */
export function __RankedTrackerPanel({ patch, settings }: __ranked_tracker_panel_props) {

  const [runtime, set_runtime]     = useState<ranked_tracker_state_dto | null>(null);
  const [webhook, set_webhook]     = useState(settings.webhook_url);
  const [url_error, set_url_error] = useState("");

  useEffect(() => {

    set_webhook(settings.webhook_url);

  }, [settings.webhook_url]);

  useEffect(() => {

    let active = true;
    let stop: (() => void) | undefined;

    void listen_ranked_tracker_state((state) => {

      if (active) set_runtime(state);

    }).then((unlisten) => {

      if (active) stop = unlisten;
      else unlisten();

    });

    return () => {

      active = false;
      stop?.();

    };

  }, []);

  function save_webhook() {

    const value = webhook.trim();
    if (value && !value.startsWith("https://")) {
      set_url_error("Webhook must use HTTPS.");
      return;
    }
    set_url_error("");
    if (value !== settings.webhook_url) patch({ ranked_tracker: { webhook_url: value } });

  }

  return (

    <div className={__styles.__canvas}>
      <div className={__styles.__content}>
        <motion.div animate={{ opacity: 1, y: 0 }} className={__styles.__inner} initial={{ opacity: 0, y: 5 }} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
          <div className="flex items-end justify-between gap-4">
            <h1 className={__styles.__heading}>Ranked Tracker</h1>
            <span className="rounded-full border border-white/[0.07] bg-white/[0.035] px-2.5 py-1 text-[10px] font-semibold text-[#999b9e]">{runtime?.phase || "unavailable"}</span>
          </div>

          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Tracker</h2>
            <div className={__styles.__group}>
              <__Toggle checked={settings.enabled} label="Enable Ranked Tracker" note="Polls the recovered lobby and match places every 500 ms." on_change={(enabled) => patch({ ranked_tracker: { enabled } })} />
              <label className="flex min-h-[68px] items-center justify-between gap-5 border-t border-white/[0.055] px-4 py-2.5">
                <span className="grid gap-[3px]">
                  <span className="text-[13px] font-medium text-[#dededf]">Webhook URL</span>
                  <span className={`text-[11px] ${url_error ? "text-red-300" : "text-[#89898b]"}`}>{url_error || "Stored locally and redacted from runtime telemetry."}</span>
                </span>
                <input
                  aria-label="Ranked Tracker webhook URL"
                  className="h-9 w-[280px] rounded-[10px] border border-white/[0.085] bg-[#1d1e1f] px-3 text-[11px] text-[#e5e5e6] outline-none placeholder:text-[#66686b] focus:border-[#2ed5ad]/45"
                  onBlur={save_webhook}
                  onChange={(event) => set_webhook(event.currentTarget.value)}
                  onKeyDown={(event) => {

                    if (event.key === "Enter") event.currentTarget.blur();

                  }}
                  placeholder="https://discord.com/api/webhooks/..."
                  type="password"
                  value={webhook}
                />
              </label>
            </div>
          </section>

          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Live State</h2>
            <div className={`${__styles.__group} grid grid-cols-2 gap-px bg-[#191a1b] p-px`}>
              <__Metric label="Player" value={runtime?.display_name || "--"} />
              <__Metric label="Players" value={String(runtime?.player_count ?? 0)} />
              <__Metric label="Selected Game" value={String(runtime?.selected_game ?? 0)} />
              <__Metric label="Elo Before" value={format_value(runtime?.elo_before)} />
              <__Metric label="Elo Delta" value={format_value(runtime?.elo_delta)} />
              <__Metric label="Roster Samples" value={`${runtime?.stable_samples ?? 0} / 6`} />
              <__Metric label="Match Samples" value={`${runtime?.match_samples ?? 0} / 30`} />
              <__Metric label="Webhook" value={runtime?.webhook_status || "disabled"} />
              <__Metric label="Last Event" value={runtime?.last_event || "--"} />
            </div>
          </section>

          {runtime?.elo_status === "unavailable" ? <p className="mt-4 rounded-[12px] border border-amber-400/15 bg-amber-400/[0.055] px-3 py-2 text-[11px] leading-[1.5] text-amber-200">The current build has no verified Elo attribute. Phase and roster tracking remain active; no Elo value is invented.</p> : null}
          {runtime?.last_error ? <p className="mt-3 rounded-[12px] border border-red-400/15 bg-red-400/[0.055] px-3 py-2 text-[11px] text-red-300">{runtime.last_error}</p> : null}
        </motion.div>
      </div>
    </div>

  );

}

interface __metric_props {
  label: string;
  value: string;
}

function __Metric({ label, value }: __metric_props) {

  return (

    <div className="grid min-h-[58px] gap-1 bg-[#242526] px-4 py-3">
      <span className="text-[10px] font-semibold uppercase tracking-[0.08em] text-[#77797c]">{label}</span>
      <strong className="truncate text-[12px] font-medium text-[#dededf]">{value}</strong>
    </div>

  );

}

function format_value(value: number | null | undefined) {

  return value === null || value === undefined ? "N/A" : String(value);

}
