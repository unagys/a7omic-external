import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";

interface __color_picker_props {
  compact?: boolean;
  label: string;
  on_change: (value: string) => void;
  value: string;
}

type __hsv = readonly [number, number, number];

const __presets = [

  "#2FD4B1",
  "#4E8CFF",
  "#A77BFF",
  "#F467A5",
  "#FF6B6B",
  "#FFB84D",
  "#F4E96B",
  "#F2F2F2",

] as const;

const __styles = {

  __panel: "absolute right-0 top-[calc(100%+5px)] z-[80] w-[230px] rounded-[14px] border border-white/[0.09] bg-[#292a2b] p-2.5 shadow-[0_18px_42px_rgba(0,0,0,0.46),0_3px_12px_rgba(0,0,0,0.28),inset_0_1px_rgba(255,255,255,0.045)]",
  __compact_trigger: "grid size-8 cursor-pointer place-items-center rounded-[10px] border border-white/[0.085] bg-[#2b2c2d] p-0 shadow-[0_1px_2px_rgba(0,0,0,0.22),inset_0_1px_rgba(255,255,255,0.035)] outline-none focus-visible:ring-2 focus-visible:ring-[#3be0bc]/50",
  __trigger: "flex h-8 cursor-pointer items-center gap-2 rounded-[10px] border border-white/[0.085] bg-[#2b2c2d] px-2.5 text-[11px] font-medium tabular-nums text-[#e7e7e8] shadow-[0_1px_2px_rgba(0,0,0,0.22),inset_0_1px_rgba(255,255,255,0.035)] outline-none focus-visible:ring-2 focus-visible:ring-[#3be0bc]/50",

} as const;

function clamp(value: number, min: number, max: number) {

  return Math.min(max, Math.max(min, value));

}

function normalize_hex(value: string) {

  const raw = value.trim().replace(/^#/, "").toUpperCase();

  if (/^[0-9A-F]{3}$/.test(raw)) return `#${raw.split("").map((character) => character.repeat(2)).join("")}`;
  if (/^[0-9A-F]{6}$/.test(raw)) return `#${raw}`;
  return null;

}

function hex_to_hsv(value: string): __hsv {

  const normalized = normalize_hex(value) ?? "#FFFFFF";
  const red        = Number.parseInt(normalized.slice(1, 3), 16) / 255;
  const green      = Number.parseInt(normalized.slice(3, 5), 16) / 255;
  const blue       = Number.parseInt(normalized.slice(5, 7), 16) / 255;
  const max        = Math.max(red, green, blue);
  const min        = Math.min(red, green, blue);
  const delta      = max - min;
  let hue          = 0;

  if (delta !== 0) {

    if (max === red) hue = 60 * (((green - blue) / delta) % 6);
    else if (max === green) hue = 60 * ((blue - red) / delta + 2);
    else hue = 60 * ((red - green) / delta + 4);

  }

  if (hue < 0) hue += 360;

  return [hue, max === 0 ? 0 : (delta / max) * 100, max * 100];

}

function hsv_to_hex(hue: number, saturation: number, brightness: number) {

  const chroma      = (brightness / 100) * (saturation / 100);
  const hue_section = hue / 60;
  const secondary   = chroma * (1 - Math.abs((hue_section % 2) - 1));
  const match       = brightness / 100 - chroma;
  let red           = 0;
  let green         = 0;
  let blue          = 0;

  if (hue_section < 1) [red, green, blue] = [chroma, secondary, 0];
  else if (hue_section < 2) [red, green, blue] = [secondary, chroma, 0];
  else if (hue_section < 3) [red, green, blue] = [0, chroma, secondary];
  else if (hue_section < 4) [red, green, blue] = [0, secondary, chroma];
  else if (hue_section < 5) [red, green, blue] = [secondary, 0, chroma];
  else [red, green, blue] = [chroma, 0, secondary];

  return `#${[red, green, blue].map((channel) => Math.round((channel + match) * 255).toString(16).padStart(2, "0")).join("").toUpperCase()}`;

}

/**begin __color_picker */
export function __ColorPicker({ compact = false, label, on_change, value }: __color_picker_props) {

  const [draft, set_draft] = useState(value);
  const [open, set_open]    = useState(false);
  const root_ref            = useRef<HTMLDivElement>(null);
  const [hue, saturation, brightness] = hex_to_hsv(value);
  const pure_hue = hsv_to_hex(hue, 100, 100);

  useEffect(() => {

    set_draft(value);

  }, [value]);

  useEffect(() => {

    if (!open) return;

    function handle_pointer(event: PointerEvent) {

      if (!root_ref.current?.contains(event.target as Node)) set_open(false);

    }

    function handle_key(event: KeyboardEvent) {

      if (event.key === "Escape") set_open(false);

    }

    document.addEventListener("pointerdown", handle_pointer);
    document.addEventListener("keydown", handle_key);

    return () => {

      document.removeEventListener("pointerdown", handle_pointer);
      document.removeEventListener("keydown", handle_key);

    };

  }, [open]);

  function update_sv(event: ReactPointerEvent<HTMLDivElement>) {

    const bounds          = event.currentTarget.getBoundingClientRect();
    const next_saturation = clamp(((event.clientX - bounds.left) / bounds.width) * 100, 0, 100);
    const next_brightness = clamp(100 - ((event.clientY - bounds.top) / bounds.height) * 100, 0, 100);

    on_change(hsv_to_hex(hue, next_saturation, next_brightness));

  }

  function start_sv(event: ReactPointerEvent<HTMLDivElement>) {

    event.currentTarget.setPointerCapture(event.pointerId);
    update_sv(event);

  }

  function move_sv(event: ReactPointerEvent<HTMLDivElement>) {

    if (event.buttons === 1) update_sv(event);

  }

  function commit_hex() {

    const normalized = normalize_hex(draft);

    if (normalized) on_change(normalized);
    else set_draft(value);

  }

  return (

    <div className={compact ? `relative ${open ? "z-[100]" : "z-[70]"}` : "relative z-[70] flex min-h-[62px] items-center justify-between gap-[18px] border-t border-white/[0.055] px-4 first:border-t-0"}>
      {compact ? null : <span className="text-[13px] font-medium text-[#dededf]">{label}</span>}
      <div className="relative" ref={root_ref}>
        <motion.button
          aria-expanded={open}
          aria-haspopup="dialog"
          aria-label={`${label}: ${value}`}
          className={compact ? __styles.__compact_trigger : __styles.__trigger}
          data-slot="color-picker-trigger"
          onClick={() => set_open((current) => !current)}
          type="button"
          whileTap={{ scale: 0.98 }}
        >
          <motion.span animate={{ backgroundColor: value }} className={`${compact ? "size-[18px]" : "size-4"} rounded-[5px] border border-white/15 shadow-[inset_0_1px_rgba(255,255,255,0.2),0_1px_3px_rgba(0,0,0,0.3)]`} />
          {compact ? null : value}
        </motion.button>

        <AnimatePresence>
          {open ? (
            <motion.div
              animate={{ filter: "blur(0px)", opacity: 1, scale: 1, y: 0 }}
              aria-label={`${label} picker`}
              className={__styles.__panel}
              data-slot="color-picker-panel"
              exit={{ filter: "blur(3px)", opacity: 0, scale: 0.97, y: -3 }}
              initial={{ filter: "blur(3px)", opacity: 0, scale: 0.97, y: -3 }}
              role="dialog"
              transition={{ duration: 0.15, ease: [0.4, 0, 0.2, 1] }}
            >
              <motion.div
                animate={{ backgroundColor: pure_hue }}
                aria-label={`${label} saturation and brightness`}
                className="relative h-[116px] cursor-crosshair touch-none overflow-hidden rounded-[10px] border border-white/[0.075]"
                data-slot="color-field"
                onPointerDown={start_sv}
                onPointerMove={move_sv}
              >
                <span className="absolute inset-0 bg-[linear-gradient(to_right,#fff,transparent)]" />
                <span className="absolute inset-0 bg-[linear-gradient(to_bottom,transparent,#000)]" />
                <motion.span
                  animate={{ left: `${saturation}%`, top: `${100 - brightness}%` }}
                  className="absolute size-3.5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white bg-transparent shadow-[0_1px_5px_rgba(0,0,0,0.8)]"
                  data-slot="color-field-thumb"
                />
              </motion.div>

              <div className="relative mt-2 h-5">
                <span className="absolute inset-x-0 top-1/2 h-2.5 -translate-y-1/2 rounded-full border border-white/[0.08] bg-[linear-gradient(to_right,#f00,#ff0,#0f0,#0ff,#00f,#f0f,#f00)] shadow-[inset_0_1px_2px_rgba(0,0,0,0.35)]" />
                <motion.span animate={{ left: `${(hue / 360) * 100}%` }} className="pointer-events-none absolute top-1/2 size-4 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white bg-transparent shadow-[0_1px_5px_rgba(0,0,0,0.68)]" data-slot="hue-thumb" />
                <input aria-label={`${label} hue`} className="absolute inset-0 size-full cursor-pointer appearance-none opacity-0" max={360} min={0} onChange={(event) => on_change(hsv_to_hex(event.currentTarget.valueAsNumber, saturation, brightness))} type="range" value={hue} />
              </div>

              <input aria-label={`${label} saturation`} className="sr-only" max={100} min={0} onChange={(event) => on_change(hsv_to_hex(hue, event.currentTarget.valueAsNumber, brightness))} type="range" value={saturation} />
              <input aria-label={`${label} brightness`} className="sr-only" max={100} min={0} onChange={(event) => on_change(hsv_to_hex(hue, saturation, event.currentTarget.valueAsNumber))} type="range" value={brightness} />

              <div className="mt-2 flex items-center gap-2">
                <motion.span animate={{ backgroundColor: value }} className="size-8 shrink-0 rounded-[9px] border border-white/[0.1] shadow-[inset_0_1px_rgba(255,255,255,0.2)]" />
                <input
                  aria-label={`${label} hex value`}
                  className="h-8 min-w-0 flex-1 rounded-[9px] border border-white/[0.08] bg-[#222324] px-2.5 text-[11px] font-medium uppercase tabular-nums text-[#e5e5e6] outline-none focus:border-[#3be0bc]/40 focus:ring-2 focus:ring-[#3be0bc]/15"
                  maxLength={7}
                  onBlur={commit_hex}
                  onChange={(event) => set_draft(event.currentTarget.value)}
                  onKeyDown={(event) => {

                    if (event.key === "Enter") commit_hex();

                  }}
                  spellCheck={false}
                  value={draft}
                />
              </div>

              <div className="mt-2 grid grid-cols-8 gap-1.5" data-slot="color-presets">
                {__presets.map((preset) => (
                  <motion.button
                    aria-label={`Use color ${preset}`}
                    className="grid aspect-square cursor-pointer place-items-center rounded-[7px] border border-white/[0.08] bg-white/[0.025] p-1"
                    key={preset}
                    onClick={() => on_change(preset)}
                    type="button"
                    whileHover={{ scale: 1.08 }}
                    whileTap={{ scale: 0.94 }}
                  >
                    <motion.span animate={{ backgroundColor: preset }} className="size-full rounded-[4px] shadow-[inset_0_1px_rgba(255,255,255,0.2)]" />
                  </motion.button>
                ))}
              </div>
            </motion.div>
          ) : null}
        </AnimatePresence>
      </div>
    </div>

  );

}
