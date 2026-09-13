import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useState } from "react";

import { get_runtime_mode, has_backend, invoke_backend } from "../lib/__bridge";
import { get_icon } from "../lib/__icon_services";
import { __Icon } from "./__icon";

const __clock_icon = get_icon("clock");
const __speed_icon = get_icon("speed-high");
const __ping_icon  = get_icon("wifi-full");

type runtime_metrics = {

  alerts?: { level: "critical" | "normal" | "warning"; metric: string; threshold: number; value: number }[];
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
  lag_notifier?: boolean | undefined;

};

const __enter = {

  duration: 0.42,
  ease: [0.16, 1, 0.3, 1],

} as const;

const __metric_interval_ms = 100;
const __time_format = new Intl.DateTimeFormat("en-US", { hour: "numeric", minute: "2-digit" });

/**begin live metrics */
export function __LiveMetrics({ display_fps = true, display_ping = true, lag_notifier = false }: live_metrics_props) {

  const [clock, set_clock] = useState(() => format_time(new Date()));
  const [fps, set_fps]     = useState<number | null>(null);
  const [ping, set_ping]   = useState<number | null>(null);
  const [ping_alert, set_ping_alert] = useState<runtime_metrics["alerts"] extends (infer value)[] | undefined ? value | null : never>(null);
  const __reduced_motion   = useReducedMotion();
  const __motion           = __reduced_motion ? { duration: 0 } : __enter;

  useEffect(() => {

    const __timer = window.setInterval(() => set_clock(format_time(new Date())), 1000);

    return () => window.clearInterval(__timer);

  }, []);

  useEffect(() => {

    if (!has_backend() || (!display_fps && !display_ping && !lag_notifier)) return;
    let __active = true;
    let __syncing = false;
    const __unlisten: UnlistenFn[] = [];
    let __timer: number | undefined;

    function apply_metrics(metrics: runtime_metrics) {

      if (!__active || document.hidden) return;
      set_ping(display_ping ? rounded_metric(metrics.ping_ms) : null);
      set_fps(display_fps ? rounded_metric(metrics.roblox_fps) : null);
      set_ping_alert(lag_notifier ? metrics.alerts?.find((alert) => alert.metric === "ping" && alert.level !== "normal") ?? null : null);

    }

    async function sync_metrics() {

      if (__syncing || document.hidden) return;
      __syncing = true;
      try {

        const __metrics = await invoke_backend<runtime_metrics>("get_runtime_performance");
        if (__active) apply_metrics(__metrics);

      } catch {

        if (__active) apply_metrics({ alerts: [], ping_ms: null, roblox_fps: null });

      } finally {

        __syncing = false;

      }

    }

    function start_polling() {

      if (__active && __timer === undefined) __timer = window.setInterval(sync_metrics, __metric_interval_ms);

    }

    function restore_metrics() {

      if (!document.hidden) void sync_metrics();

    }

    if (get_runtime_mode() === "native") {

      void listen<runtime_metrics>("app://runtime-performance", ({ payload }) => apply_metrics(payload)).then((stop) => {

        if (__active) __unlisten.push(stop);
        else stop();

      }).catch(start_polling);

    } else start_polling();
    void sync_metrics();
    document.addEventListener("visibilitychange", restore_metrics);

    return () => {

      __active = false;
      if (__timer !== undefined) window.clearInterval(__timer);
      document.removeEventListener("visibilitychange", restore_metrics);
      __unlisten.forEach((stop) => stop());

    };

  }, [display_fps, display_ping, lag_notifier]);

  return (

    <>
    <AnimatePresence initial={false}>
      {lag_notifier && ping_alert ? <motion.aside
        animate={{ filter: "blur(0px)", opacity: 1, y: 0 }}
        aria-label="Lag notifier"
        className={`absolute bottom-24 left-6 z-40 rounded-xl border px-3.5 py-2.5 text-[12px] shadow-[0_10px_28px_rgba(0,0,0,0.34)] backdrop-blur-lg ${ping_alert.level === "critical" ? "border-red-300/20 bg-red-950/72 text-red-100" : "border-amber-300/20 bg-amber-950/72 text-amber-100"}`}
        exit={{ filter: __reduced_motion ? "blur(0px)" : "blur(3px)", opacity: 0, y: __reduced_motion ? 0 : 5 }}
        initial={{ filter: __reduced_motion ? "blur(0px)" : "blur(3px)", opacity: 0, y: __reduced_motion ? 0 : 5 }}
        transition={{ duration: __reduced_motion ? 0 : 0.18 }}
      ><span className="font-semibold">Network lag</span><span className="ml-2 opacity-70">{Math.round(ping_alert.value)} ms</span></motion.aside> : null}
    </AnimatePresence>
    <motion.section
      animate={{ filter: "blur(0px)", opacity: 1, x: 0 }}
      aria-label="Live game metrics"
      className="absolute bottom-5 left-6 z-40 flex h-14 items-center gap-7 [filter:drop-shadow(0_3px_8px_rgba(0,0,0,0.72))]"
      initial={{ filter: "blur(4px)", opacity: 0, x: -10 }}
      transition={{ ...__motion, delay: __reduced_motion ? 0 : 0.06 }}
    >
      <__Metric icon={__clock_icon} label="Time" value={clock} />
      {display_ping && <__Metric icon={__ping_icon} label="Ping" value={ping === null ? "-- ms" : `${Math.round(ping)} ms`} />}
      {display_fps && <__Metric icon={__speed_icon} label="FPS" value={fps === null ? "--" : String(Math.round(fps))} />}
    </motion.section>
    </>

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

  return __time_format.format(date);

}

function rounded_metric(value: number | null) {

  return typeof value === "number" && Number.isFinite(value) && value > 0 ? Math.round(value) : null;

}
