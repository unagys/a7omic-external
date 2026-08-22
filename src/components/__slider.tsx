import { AnimatePresence, motion } from "motion/react";
import { useState, type KeyboardEvent } from "react";

interface __slider_props {
  label: string;
  max: number;
  min: number;
  note?: string;
  on_change: (value: number) => void;
  step?: number;
  suffix?: string;
  value: number;
}

/**begin __slider */
export function __Slider({ label, max, min, note, on_change, step = 1, suffix = "", value }: __slider_props) {

  const [sliding, set_sliding] = useState(false);
  const range                  = max - min;
  const percent                = range > 0 ? Math.min(100, Math.max(0, ((value - min) / range) * 100)) : 0;
  const precision              = step < 0.1 ? 2 : step < 1 ? 1 : 0;
  const formatted_value        = `${value.toFixed(precision)}${suffix}`;

  function handle_key(event: KeyboardEvent<HTMLInputElement>) {

    let next_value = value;

    if (event.key === "ArrowLeft" || event.key === "ArrowDown") next_value -= step;
    else if (event.key === "ArrowRight" || event.key === "ArrowUp") next_value += step;
    else if (event.key === "Home") next_value = min;
    else if (event.key === "End") next_value = max;
    else return;

    event.preventDefault();
    on_change(Math.min(max, Math.max(min, Number(next_value.toFixed(10)))));

  }

  return (

    <label className="flex min-h-[64px] flex-col justify-center border-t border-white/[0.055] px-4 py-2 first:border-t-0">
      <span className="flex items-start justify-between gap-4">
        <span className="grid gap-[3px]">
          <span className="text-[13px] font-medium text-[#dededf]">{label}</span>
          {note ? <span className="max-w-[420px] text-[11px] leading-[1.45] text-[#89898b]">{note}</span> : null}
        </span>
        <output className="text-[11px] font-medium tabular-nums text-[#8d8f93]" data-slot="slider-value">{formatted_value}</output>
      </span>
      <span className="relative mt-1 block h-6">
        <input
          aria-label={label}
          className="absolute inset-0 z-30 h-6 w-full cursor-pointer appearance-none opacity-0"
          max={max}
          min={min}
          onBlur={() => set_sliding(false)}
          onChange={(event) => on_change(event.currentTarget.valueAsNumber)}
          onKeyDown={handle_key}
          onLostPointerCapture={() => set_sliding(false)}
          onPointerCancel={() => set_sliding(false)}
          onPointerDown={() => set_sliding(true)}
          onPointerUp={() => set_sliding(false)}
          step={step}
          type="range"
          value={value}
        />
        <span className="absolute inset-x-0 top-1/2 h-1.5 -translate-y-1/2 overflow-hidden rounded-full bg-[#111213] shadow-[inset_0_1px_2px_rgba(0,0,0,0.72),0_1px_rgba(255,255,255,0.035)]" data-slot="slider-track">
          <motion.span
            animate={{ width: `${percent}%` }}
            className="block h-full rounded-full bg-gradient-to-r from-[#29d8b2] to-[#10b994] shadow-[0_0_10px_rgba(28,202,164,0.2),inset_0_1px_rgba(255,255,255,0.22)]"
            data-slot="slider-range"
            transition={{ duration: 0.12, ease: [0.4, 0, 0.2, 1] }}
          />
        </span>
        <motion.span
          animate={{ left: `${percent}%` }}
          className="absolute top-1/2 z-20 size-5 -translate-x-1/2 -translate-y-1/2"
          data-slot="slider-thumb"
          transition={{ duration: 0.12, ease: [0.4, 0, 0.2, 1] }}
        >
          <motion.span animate={{ scale: sliding ? 1.08 : 1 }} className="relative block size-full rounded-full border border-black/25 bg-[#f3f3f4] p-[3px] shadow-[0_2px_7px_rgba(0,0,0,0.42),inset_0_1px_rgba(255,255,255,0.9)]" transition={{ duration: 0.12, ease: [0.4, 0, 0.2, 1] }}>
            <span className="block size-full rounded-full bg-gradient-to-b from-[#36dcb7] to-[#14b993] shadow-[inset_0_1px_rgba(255,255,255,0.28)]" />
            <AnimatePresence>
              {sliding ? (
                <motion.output
                  animate={{ opacity: 1, scale: 1, y: 0 }}
                  className="absolute bottom-[calc(100%+8px)] left-1/2 min-w-8 -translate-x-1/2 rounded-[8px] border border-white/[0.085] bg-[#2b2c2d] px-2 py-1 text-center text-[10px] font-medium tabular-nums text-[#e5e5e6] shadow-[0_7px_18px_rgba(0,0,0,0.34),inset_0_1px_rgba(255,255,255,0.035)]"
                  data-slot="slider-popover"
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
      </span>
    </label>

  );

}
