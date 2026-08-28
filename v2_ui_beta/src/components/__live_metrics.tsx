import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { motion, useReducedMotion } from "motion/react";
import { useEffect, useState } from "react";

import __clock_icon from "../assets/icons/central-icons-fill/clock.svg";
import __speed_icon from "../assets/icons/central-icons-fill/speed-high.svg";
import __ping_icon from "../assets/icons/central-icons-fill/wifi-full.svg";
import { get_runtime_mode, has_backend, invoke_backend } from "../lib/__bridge";
import { __Icon } from "./__icon";

type runtime_metrics = {

  ping_ms: number | null;
  roblox_fps: number | null;

};

type metric_props = {

  icon: string;
  label: string;
  value: string;

};

type live_metrics_props = {

  display_fps?: boolean | undefined;
  display_ping?: boolean | undefined;

};

const __enter = {

  duration: 0.42,
  ease: [0.16, 1, 0.3, 1],

} as const;

const __metric_interval_ms = 100;

/**begin live metrics */
export function __LiveMetrics({ display_fps = true, display_ping = true }: live_metrics_props) {

  const [clock, set_clock] = useState(() => new Date());
  const [fps, set_fps]     = useState<number | null>(null);
  const [ping, set_ping]   = useState<number | null>(null);
  const __reduced_motion   = useReducedMotion();
  const __motion           = __reduced_motion ? { duration: 0 } : __enter;

  useEffect(() => {

    const __timer = window.setInterval(() => set_clock(new Date()), 1000);

    return () => window.clearInterval(__timer);

  }, []);

  useEffect(() => {

    if (!has_backend()) return;
    let __active = true;
    let __syncing = false;
    const __unlisten: UnlistenFn[] = [];

    function apply_metrics(metrics: runtime_metrics) {

      set_ping(valid_metric(metrics.ping_ms));
      set_fps(valid_metric(metrics.roblox_fps));

    }

    async function sync_metrics() {

      if (__syncing) return;
      __syncing = true;
      try {

        const __metrics = await invoke_backend<runtime_metrics>("get_runtime_performance");
        if (__active) apply_metrics(__metrics);

      } catch {

        if (__active) apply_metrics({ ping_ms: null, roblox_fps: null });

      } finally {

        __syncing = false;

      }

    }

    void sync_metrics();
    if (get_runtime_mode() === "native") {

      void listen<runtime_metrics>("app://runtime-performance", ({ payload }) => apply_metrics(payload)).then((stop) => __unlisten.push(stop));

    }
    const __timer = window.setInterval(sync_metrics, __metric_interval_ms);

    return () => {

      __active = false;
      window.clearInterval(__timer);
      __unlisten.forEach((stop) => stop());

    };

  }, []);

  return (

    <motion.section
      animate={{ filter: "blur(0px)", opacity: 1, x: 0 }}
      aria-label="Live game metrics"
      className="absolute bottom-5 left-6 z-40 flex h-14 items-center gap-7 [filter:drop-shadow(0_3px_8px_rgba(0,0,0,0.72))]"
      initial={{ filter: "blur(4px)", opacity: 0, x: -10 }}
      transition={{ ...__motion, delay: __reduced_motion ? 0 : 0.06 }}
    >
      <__Metric icon={__clock_icon} label="Time" value={format_time(clock)} />
      {display_ping && <__Metric icon={__ping_icon} label="Ping" value={ping === null ? "-- ms" : `${Math.round(ping)} ms`} />}
      {display_fps && <__Metric icon={__speed_icon} label="FPS" value={fps === null ? "--" : String(Math.round(fps))} />}
    </motion.section>

  );

}

/**begin metric */
function __Metric({ icon, label, value }: metric_props) {

  return (

    <div className="flex min-w-[82px] items-center gap-2.5">
      <span className="text-white/88"><__Icon class_name="size-[17px]" src={icon} /></span>
      <span className="grid gap-px">
        <span className="text-[9px] leading-none font-medium text-white/30">{label}</span>
        <span className="whitespace-nowrap text-[13px] leading-tight font-medium tracking-[-0.02em] text-white/88">{value}</span>
      </span>
    </div>

  );

}

/**begin format time */
function format_time(date: Date) {

  return new Intl.DateTimeFormat("en-US", {

    hour: "numeric",
    minute: "2-digit",

  }).format(date);

}

function valid_metric(value: number | null) {

  return typeof value === "number" && Number.isFinite(value) && value > 0 ? value : null;

}
