import {
  RiCloseLine,
  RiDoorOpenLine,
  RiFlashlightLine,
  RiFocus3Line,
  RiGroupLine,
  RiLayoutGridLine,
  RiLockLine,
  RiMap2Line,
  RiStackLine
} from "@remixicon/react";
import { motion } from "motion/react";

import type { radar_layer, vd_radar_settings } from "../../lib/__vd_radar";

type props = {
  canvas_height: number;
  canvas_width: number;
  layers?: readonly radar_layer[] | undefined;
  on_change?: ((patch: Partial<vd_radar_settings>) => void) | undefined;
  settings: vd_radar_settings;
};

const __layer_icons = {

  players: RiGroupLine,
  generators: RiFlashlightLine,
  pallets: RiLayoutGridLine,
  windows: RiMap2Line,
  gates: RiDoorOpenLine,
  specials: RiFocus3Line

} as const;

/**begin radar surface controls */
export function __radar_surface_controls({ canvas_height, canvas_width, layers, on_change, settings }: props) {

  const __interactive = Boolean(on_change);
  const __radius      = Math.max(1, (Math.min(canvas_width, canvas_height) - 10) / 2);
  const __cx          = 44 + canvas_width / 2;
  const __cy          = canvas_height / 2;
  const __inner       = __radius + 3;
  const __outer       = __radius + 36;
  const __controls    = ["lock", "view", "close", ...(layers ?? settings.quick_layers)] as const;

  return (

    <svg
      aria-label = "A7OMIC radar controls"
      className  = "pointer-events-none absolute inset-0 size-full overflow-visible"
      role       = "group"
    >
      {__controls.map((control, index) => {

        const __left    = index < 3;
        const __layer   = __left ? null : (control as radar_layer);
        const __slot    = __left ? 2 - index : index - 3;
        const __start   = (((__left ? -231 : -51) + __slot * 34 + 1) * Math.PI) / 180;
        const __end     = (((__left ? -231 : -51) + (__slot + 1) * 34 - 1) * Math.PI) / 180;
        const __point   = (radius: number, angle: number) =>
          `${__cx + Math.cos(angle) * radius},${__cy + Math.sin(angle) * radius}`;
        const __path    = `M${__point(__inner, __start)} L${__point(__outer, __start)} A${__outer},${__outer} 0 0 1 ${__point(__outer, __end)} L${__point(__inner, __end)} A${__inner},${__inner} 0 0 0 ${__point(__inner, __start)} Z`;
        const __x       = __cx + (Math.cos((__start + __end) / 2) * (__inner + __outer)) / 2;
        const __y       = __cy + (Math.sin((__start + __end) / 2) * (__inner + __outer)) / 2;
        const __Icon    = __layer
          ? __layer_icons[__layer]
          : control === "lock"
            ? RiLockLine
            : control === "close"
              ? RiCloseLine
              : settings.view === "chase"
                ? RiMap2Line
                : RiStackLine;
        const __enabled = __layer
          ? settings[__layer] && (__layer === "players" || settings.objectives)
          : control === "lock"
            ? settings.locked
            : control === "view" && settings.view === "explore";
        const __label   = __layer
          ? `Toggle ${__layer}`
          : control === "lock"
            ? "Lock radar"
            : control === "close"
              ? "Close radar"
              : "Switch map view";

        function activate() {

          if (!on_change) return;
          if (__layer)
            on_change({ [__layer]: !__enabled, ...(__layer !== "players" && !__enabled ? { objectives: true } : {}) });
          else if (control === "lock") on_change({ locked: !settings.locked });
          else if (control === "close") on_change({ enabled: false });
          else on_change({ view: settings.view === "chase" ? "explore" : "chase" });

        }

        return (

          <g
            aria-disabled = {!__interactive}
            aria-label    = {__label}
            aria-pressed  = {__enabled}
            className     = {`group outline-none ${__interactive ? "pointer-events-auto cursor-pointer" : "pointer-events-none"}`}
            key           = {control}
            onClick       = {activate}
            onKeyDown={(event) => {

              if (__interactive && (event.key === "Enter" || event.key === " ")) {
                event.preventDefault();
                activate();
              }

            }}
            role     = "button"
            tabIndex = {__interactive ? 0 : -1}
          >
            <title>
              {control === "lock"
                ? settings.locked
                  ? "Unlock position"
                  : "Lock position"
                : control === "view"
                  ? `Switch to ${settings.view === "chase" ? "3D / Explore" : "2D / Chase"}`
                  : __label}
            </title>
            <motion.path
              className   = "group-focus-visible:stroke-white"
              d           = {__path}
              fill        = {__enabled ? "var(--color-settings-primary)" : "var(--color-settings-full)"}
              stroke      = "var(--color-settings-border)"
              strokeWidth = {1}
              whileHover  = {__interactive ? { fill: "var(--color-settings-tertiary-hover)" } : {}}
            />
            {control === "view" ? (
              <text
                className        = "pointer-events-none text-[11px] font-semibold"
                dominantBaseline = "central"
                fill             = "#e5e5e5"
                textAnchor       = "middle"
                x                = {__x}
                y                = {__y}
              >
                {settings.view === "explore" ? "3D" : "2D"}
              </text>
            ) : (
              <__Icon
                className = "pointer-events-none"
                color     = {__enabled ? "#e5e5e5" : "#777777"}
                size      = {18}
                x         = {__x - 9}
                y         = {__y - 9}
              />
            )}
          </g>

        );

      })}
    </svg>

  );

}
