import type { ReactNode } from "react";
import { motion, useReducedMotion } from "motion/react";

import type { universal_crosshair_settings } from "../../../../../lib/__universal";

type props = {
  controls: ReactNode;
  settings: universal_crosshair_settings;
  targeted: boolean;
};

const __center = 120;
const __scale  = 3;

/**begin universal crosshair preview */
export function __universal_crosshair_preview({ controls, settings, targeted }: props) {

  const __reduced_motion = useReducedMotion();
  const __preview_center = settings.follow_target && targeted ? { x: 148, y: 92 } : { x: __center, y: __center };
  const __gap            = settings.gap * __scale;
  const __length         = settings.size * __scale;
  const __thickness      = settings.thickness * __scale;
  const __outline        = settings.outline_thickness * __scale * 2;
  const __dot_radius     = Math.max(settings.thickness, 1) * settings.dot_scale * __scale;
  const __color          = targeted && settings.target_color_enabled ? settings.target_color : settings.color;
  const __transition     = { duration: __reduced_motion ? 0 : 0.18, ease: "easeOut" as const };
  const __line_coordinates = Array.from(
    { length: Math.max(2, Math.min(12, Math.round(settings.segments))) },
    (_, index) => {

      const __angle = (Math.PI * 2 * index) / Math.max(2, Math.min(12, Math.round(settings.segments)));
      const __x     = Math.cos(__angle);
      const __y     = Math.sin(__angle);

      return [
        __preview_center.x + __x * __gap,
        __preview_center.y + __y * __gap,
        __preview_center.x + __x * (__gap + __length),
        __preview_center.y + __y * (__gap + __length)
      ] as const;

    }
  );
  const __rotation_transition =
    settings.spin_enabled && !__reduced_motion
      ? { duration: 360 / Math.max(1, settings.spin_speed), ease: "linear" as const, repeat: Infinity }
      : __transition;

  return (

    <section
      className="flex size-full flex-col overflow-hidden bg-settings-full text-settings-text-primary"
      data-crosshair-preview
    >
      <header className="flex h-[70px] shrink-0 items-center justify-between gap-3 px-6">
        <h2 className="m-0 text-[18px] leading-[26px] font-medium tracking-[-0.01em] text-settings-text-primary">
          Preview</h2>
        {controls}
      </header>

      <div className="relative mx-3 mb-3 flex min-h-0 flex-1 items-center justify-center overflow-hidden rounded-2xl bg-settings-secondary">
        <div className="absolute inset-0 opacity-45 [background-image:linear-gradient(var(--color-settings-separator)_1px,transparent_1px),linear-gradient(90deg,var(--color-settings-separator)_1px,transparent_1px)] [background-size:24px_24px]" />
        <div className="absolute size-[132px] rounded-full border border-settings-border/70" />
        <div className="absolute size-[52px] rounded-full border border-dashed border-settings-border/60" />
        <svg
          aria-label = "Universal crosshair preview"
          className  = "relative z-10 block size-[240px]"
          role       = "img"
          viewBox    = "0 0 240 240"
        >
          <motion.g
            animate={{
              rotate: settings.spin_enabled && !__reduced_motion ? settings.rotation + 360 : settings.rotation
            }}
            initial    = {false}
            style      = {{ originX: `${__preview_center.x}px`, originY: `${__preview_center.y}px` }}
            transition = {__rotation_transition}
          >
            {settings.lines && settings.outline
              ? __line_coordinates.map(([x1, y1, x2, y2], index) => (
                  <motion.line
                    animate       = {{ x1, x2, y1, y2 }}
                    initial       = {false}
                    key           = {`outline-${index}`}
                    stroke        = {settings.outline_color}
                    strokeLinecap = "round"
                    strokeOpacity = {settings.opacity}
                    strokeWidth   = {__thickness + __outline}
                    transition    = {__transition}
                  />
                ))
              : null}
            {settings.lines
              ? __line_coordinates.map(([x1, y1, x2, y2], index) => (
                  <motion.line
                    animate       = {{ x1, x2, y1, y2 }}
                    initial       = {false}
                    key           = {`line-${index}`}
                    stroke        = {__color}
                    strokeLinecap = "round"
                    strokeOpacity = {settings.opacity}
                    strokeWidth   = {__thickness}
                    transition    = {__transition}
                  />
                ))
              : null}
          </motion.g>
          {settings.dot && settings.outline ? (
            <motion.circle
              animate={{
                cx: __preview_center.x,
                cy: __preview_center.y,
                r: __dot_radius + settings.outline_thickness * __scale + 1.5
              }}
              fill        = {settings.outline_color}
              fillOpacity = {settings.opacity}
              initial     = {false}
              transition  = {__transition}
            />
          ) : null}
          {settings.dot ? (
            <motion.circle
              animate     = {{ cx: __preview_center.x, cy: __preview_center.y, r: __dot_radius }}
              fill        = {__color}
              fillOpacity = {settings.opacity}
              initial     = {false}
              transition  = {__transition}
            />
          ) : null}
        </svg>
        <span className="absolute right-3 bottom-3 rounded-full bg-settings-full/80 px-2.5 py-1 text-[11px] leading-4 font-medium text-settings-text-secondary backdrop-blur-sm">
          3× preview</span>
      </div>
    </section>

  );

}
