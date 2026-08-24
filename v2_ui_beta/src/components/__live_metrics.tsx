import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { motion, useReducedMotion } from "motion/react";
import { useEffect, useState } from "react";

import __clock_icon from "../assets/icons/central-icons-fill/clock.svg";
import __speed_icon from "../assets/icons/central-icons-fill/speed-high.svg";
import __ping_icon from "../assets/icons/central-icons-fill/wifi-full.svg";
import { __Icon } from "./__icon";

type ball_state = {

  ping_ms: number | null;

};

type metric_props = {

  icon: string;
  label: string;
  value: string;

};

const __enter = {

  duration: 0.42,
  ease: [0.16, 1, 0.3, 1],

} as const;

/**begin live metrics */
export function __LiveMetrics() {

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

    let __frame = 0;
    let __frames = 0;
    let __started = performance.now();

    function sample_fps(now: number) {

      __frames += 1;
      const __elapsed = now - __started;
      if (__elapsed >= 500) {

        set_fps(Math.round((__frames * 1000) / __elapsed));
        __frames = 0;
        __started = now;

      }
      __frame = window.requestAnimationFrame(sample_fps);

    }

    __frame = window.requestAnimationFrame(sample_fps);

    return () => window.cancelAnimationFrame(__frame);

  }, []);

  useEffect(() => {

    if (!("__TAURI_INTERNALS__" in window)) return;
    const __unlisten: UnlistenFn[] = [];

    void listen<ball_state>("app://ball-state", ({ payload }) => set_ping(payload.ping_ms)).then((stop) => __unlisten.push(stop));

    return () => __unlisten.forEach((stop) => stop());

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
      <__Metric icon={__ping_icon} label="Ping" value={ping === null ? "-- ms" : `${Math.round(ping)} ms`} />
      <__Metric icon={__speed_icon} label="FPS" value={fps === null ? "--" : String(fps)} />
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
