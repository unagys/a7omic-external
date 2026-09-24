import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";

interface __range_slider_props {
  label: string;
  max: number;
  min: number;
  on_change: (value: readonly [number, number]) => void;
  step?: number;
  suffix?: string;
  value: readonly [number, number];
}

type __active_thumb = "lower" | "upper" | null;

const __styles = {

  __input: "absolute inset-0 z-30 h-6 w-full appearance-none bg-transparent pointer-events-none [&::-moz-range-thumb]:size-5 [&::-moz-range-thumb]:cursor-pointer [&::-moz-range-thumb]:border-0 [&::-moz-range-thumb]:bg-transparent [&::-moz-range-thumb]:pointer-events-auto [&::-webkit-slider-thumb]:size-5 [&::-webkit-slider-thumb]:cursor-pointer [&::-webkit-slider-thumb]:appearance-none [&::-webkit-slider-thumb]:bg-transparent [&::-webkit-slider-thumb]:pointer-events-auto",
  __popover: "absolute bottom-[calc(100%+8px)] left-1/2 min-w-8 -translate-x-1/2 rounded-[8px] border border-white/[0.085] bg-[#2b2c2d] px-2 py-1 text-center text-[10px] font-medium tabular-nums text-[#e5e5e6] shadow-[0_7px_18px_rgba(0,0,0,0.34),inset_0_1px_rgba(255,255,255,0.035)]",
  __thumb: "absolute top-1/2 z-20 size-5 -translate-x-1/2 -translate-y-1/2",
  __thumb_face: "relative block size-full rounded-full border border-black/25 bg-[#f3f3f4] p-[3px] shadow-[0_2px_7px_rgba(0,0,0,0.42),inset_0_1px_rgba(255,255,255,0.9)]",

} as const;

/**begin __range_slider */
export function __RangeSlider({ label, max, min, on_change, step = 1, suffix = "", value }: __range_slider_props) {

  const [active_thumb, set_active_thumb] = useState<__active_thumb>(null);
  const range                            = max - min;
  const lower_percent                    = range > 0 ? Math.min(100, Math.max(0, ((value[0] - min) / range) * 100)) : 0;
  const upper_percent                    = range > 0 ? Math.min(100, Math.max(0, ((value[1] - min) / range) * 100)) : 0;
  const precision                        = step < 0.1 ? 2 : step < 1 ? 1 : 0;
  const lower_value                      = `${value[0].toFixed(precision)}${suffix}`;
  const upper_value                      = `${value[1].toFixed(precision)}${suffix}`;

  function set_lower(next_value: number) {

    const next = Math.min(value[1] - step, Math.max(min, next_value));
    on_change([Number(next.toFixed(10)), value[1]]);

  }

  function set_upper(next_value: number) {

    const next = Math.max(value[0] + step, Math.min(max, next_value));
    on_change([value[0], Number(next.toFixed(10))]);

  }

  function render_thumb(kind: Exclude<__active_thumb, null>, percent: number, formatted_value: string) {

    const active = active_thumb === kind;

    return (

      <motion.span
        animate={{ left: `${percent}%` }}
        className={__styles.__thumb}
        data-slot={`range-slider-${kind}-thumb`}
        transition={{ duration: 0.12, ease: [0.4, 0, 0.2, 1] }}
      >
        <motion.span animate={{ scale: active ? 1.08 : 1 }} className={__styles.__thumb_face} transition={{ duration: 0.12, ease: [0.4, 0, 0.2, 1] }}>
          <span className="block size-full rounded-full bg-gradient-to-b from-[#36dcb7] to-[#14b993] shadow-[inset_0_1px_rgba(255,255,255,0.28)]" />
          <AnimatePresence>
            {active ? (
              <motion.output
                animate={{ opacity: 1, scale: 1, y: 0 }}
                className={__styles.__popover}
                data-slot="range-slider-popover"
                exit={{ opacity: 0, scale: 0.94, y: 2 }}
                initial={{ opacity: 0, scale: 0.94, y: 2 }}
                transition={{ duration: 0.12, ease: [0.4, 0, 0.2, 1] }}
              >
                {formatted_value}
                <span aria-hidden="true" className="absolute left-1/2 top-full size-1.5 -translate-x-1/2 -translate-y-1/2 rotate-45 border-b border-r border-white/[0.085] bg-[#2b2c2d]" />
              </motion.output>
            ) : null}
          </AnimatePresence>
        </motion.span>
      </motion.span>

    );

  }

  return (

    <fieldset className="flex min-h-[64px] flex-col justify-center border-t border-white/[0.055] px-4 py-2 first:border-t-0">
      <legend className="sr-only">{label}</legend>
      <span className="flex items-center justify-between gap-4">
        <span className="text-[13px] font-medium text-[#dededf]">{label}</span>
        <output className="text-[11px] font-medium tabular-nums text-[#8d8f93]" data-slot="range-slider-value">{lower_value} – {upper_value}</output>
      </span>
      <span className="relative mt-1 block h-6">
        <span className="absolute inset-x-0 top-1/2 h-1.5 -translate-y-1/2 overflow-hidden rounded-full bg-[#111213] shadow-[inset_0_1px_2px_rgba(0,0,0,0.72),0_1px_rgba(255,255,255,0.035)]" data-slot="range-slider-track">
          <motion.span
            animate={{ left: `${lower_percent}%`, right: `${100 - upper_percent}%` }}
            className="absolute inset-y-0 rounded-full bg-gradient-to-r from-[#29d8b2] to-[#10b994] shadow-[0_0_10px_rgba(28,202,164,0.2),inset_0_1px_rgba(255,255,255,0.22)]"
            data-slot="range-slider-range"
            transition={{ duration: 0.12, ease: [0.4, 0, 0.2, 1] }}
          />
        </span>
        {render_thumb("lower", lower_percent, lower_value)}
        {render_thumb("upper", upper_percent, upper_value)}
        <input
          aria-label={`${label} minimum`}
          className={__styles.__input}
          max={max}
          min={min}
          onBlur={() => set_active_thumb(null)}
          onChange={(event) => set_lower(event.currentTarget.valueAsNumber)}
          onLostPointerCapture={() => set_active_thumb(null)}
          onPointerCancel={() => set_active_thumb(null)}
          onPointerDown={() => set_active_thumb("lower")}
          onPointerUp={() => set_active_thumb(null)}
          step={step}
          type="range"
          value={value[0]}
        />
        <input
          aria-label={`${label} maximum`}
          className={__styles.__input}
          max={max}
          min={min}
          onBlur={() => set_active_thumb(null)}
          onChange={(event) => set_upper(event.currentTarget.valueAsNumber)}
          onLostPointerCapture={() => set_active_thumb(null)}
          onPointerCancel={() => set_active_thumb(null)}
          onPointerDown={() => set_active_thumb("upper")}
          onPointerUp={() => set_active_thumb(null)}
          step={step}
          type="range"
          value={value[1]}
        />
      </span>
    </fieldset>

  );

}
