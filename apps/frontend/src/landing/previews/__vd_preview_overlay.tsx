import { __icon as __Icon } from "../../components/icons/__icon";
import { get_icon } from "../../lib/icons/__services";
import type { violence_district_settings } from "../../lib/settings/__store";
import { get_generator_style } from "./__generator_esp";
import { __vd_preview_identity as __VdPreviewIdentity, type preview_health } from "./__vd_preview_hud";
import { get_world_label, hex_value, type preview_model } from "./__vd_preview_models";
import { clamp, type model_projection } from "./__vd_preview_scene";

export type player_hud_style = {
  avatar_gap: number;
  font_size: number;
  gap: number;
  height: number;
  icon_gap: number;
  icon_size: number;
  padding: number;
};

const __r6_bones = [

  ["Head", "Torso"],
  ["Torso", "Left Arm"],
  ["Torso", "Right Arm"],
  ["Torso", "Left Leg"],
  ["Torso", "Right Leg"]

] as const;

const __hook_icon = get_icon("hook");

/**begin player hud style */
export function get_player_hud_style(avatar_height: number): player_hud_style {

  const __height = clamp(avatar_height * 0.13, 18, 24);

  return {
    avatar_gap: clamp(avatar_height * 0.12, 8, 18),
    font_size: Math.round(clamp(__height * 0.56, 10, 12)),
    gap: clamp(__height * 0.22, 4, 5),
    height: __height,
    icon_gap: __height * 0.2,
    icon_size: __height * 0.56,
    padding: __height * 0.34
  };

}

function estimated_text_width(text: string, font_size: number) {

  return Array.from(text).reduce((width, character) => {

    if (/[ijlI.,:;!|]/.test(character)) return width + 0.28 * font_size;
    if (/[mwMW@]/.test(character)) return width + 0.86 * font_size;
    if (character === " ") return width + 0.32 * font_size;
    if (/[A-Z]/.test(character)) return width + 0.66 * font_size;
    return width + 0.56 * font_size;

  }, 0);

}

/**begin player pill width */
export function get_player_pill_width(text: string, style: player_hud_style) {

  return style.padding * 2 + style.icon_size + style.icon_gap + estimated_text_width(text, style.font_size);

}

function rgba_from_hex(hex: string, opacity: number) {

  const __value = hex_value(hex);
  const __red   = (__value >> 16) & 0xff;
  const __green = (__value >> 8) & 0xff;
  const __blue  = __value & 0xff;

  return `rgba(${__red}, ${__green}, ${__blue}, ${clamp(opacity, 0, 1)})`;

}

/**begin player hud */
export function __player_hud({
  health = "Healthy",
  model,
  projection,
  settings
}: {
  health?: preview_health;
  model: preview_model;
  projection: model_projection;
  settings: violence_district_settings["visuals"];
}) {

  const __box         = projection.box;
  const __opacity     = clamp(settings.esp_opacity / 100, 0, 1);
  const __model_color = rgba_from_hex(
    health === "Downed" && model.id === "survivor" && settings.downed_indicator
      ? settings.downed_survivor_color
      : String(settings[model.color_key]),
    __opacity
  );
  const __text_color  = rgba_from_hex("#F5F5F5", __opacity);
  const __corner_x    = __box.width * 0.3;
  const __corner_y    = __box.height * 0.2;
  const __complete_r6 = __r6_bones.every(([from, to]) => projection.parts[from] && projection.parts[to]);

  if (!settings.esp || !Boolean(settings[model.enabled_key])) return null;
  return (

    <div
      aria-label = "Violence District player ESP preview"
      className  = "pointer-events-none absolute inset-0 z-20"
      style      = {{ color: __text_color }}
    >
      {settings.tracer ? (
        <svg className="absolute inset-0 size-full overflow-visible">
          <line
            stroke      = {__model_color}
            strokeWidth = {settings.tracer_thickness}
            x1          = "50%"
            x2          = {(__box.left + __box.right) * 0.5}
            y1          = "100%"
            y2          = {__box.bottom}
          />
        </svg>
      ) : null}
      {settings.box_enabled && settings.box_mode === "full" ? (
        <div
          className="absolute"
          style={{
            border: `${settings.box_thickness}px solid ${__model_color}`,
            height: __box.height,
            left: __box.left,
            top: __box.top,
            width: __box.width
          }}
        />
      ) : null}
      {settings.box_enabled && settings.box_mode === "corner" ? (
        <svg className="absolute inset-0 size-full overflow-visible">
          {[
            [__box.left, __box.top, __box.left + __corner_x, __box.top],
            [__box.left, __box.top, __box.left, __box.top + __corner_y],
            [__box.right, __box.top, __box.right - __corner_x, __box.top],
            [__box.right, __box.top, __box.right, __box.top + __corner_y],
            [__box.left, __box.bottom, __box.left + __corner_x, __box.bottom],
            [__box.left, __box.bottom, __box.left, __box.bottom - __corner_y],
            [__box.right, __box.bottom, __box.right - __corner_x, __box.bottom],
            [__box.right, __box.bottom, __box.right, __box.bottom - __corner_y]
          ].map(([x1, y1, x2, y2], index) => (
            <line
              key         = {index}
              stroke      = {__model_color}
              strokeWidth = {settings.box_thickness}
              x1          = {x1}
              x2          = {x2}
              y1          = {y1}
              y2          = {y2}
            />
          ))}
        </svg>
      ) : null}
      {settings.skeleton && __complete_r6 ? (
        <svg className="absolute inset-0 size-full overflow-visible">
          {__r6_bones.map(([from, to]) => (
            <line
              key         = {`${from}-${to}`}
              stroke      = {__model_color}
              strokeWidth = {settings.skeleton_thickness}
              x1          = {projection.parts[from]!.x}
              x2          = {projection.parts[to]!.x}
              y1          = {projection.parts[from]!.y}
              y2          = {projection.parts[to]!.y}
            />
          ))}
        </svg>
      ) : null}
      {settings.esp_preset === "detailed" ? (
        <__VdPreviewIdentity
          box      = {__box}
          health   = {health}
          id       = {model.id === "killer" ? "killer" : "survivor"}
          meters   = {Math.round(model.distance * 0.28)}
          settings = {settings}
        />
      ) : null}
    </div>

  );

}

/**begin world hud */
export function __world_hud({
  model,
  projection,
  settings
}: {
  model: preview_model;
  projection: model_projection;
  settings: violence_district_settings["visuals"];
}) {

  const __label   = get_world_label(model.id, settings);
  const __opacity = clamp(settings.esp_opacity / 100, 0, 1);
  const __outline = settings.text_outline
    ? "-1px -1px 0 rgba(0,0,0,.9), 1px -1px 0 rgba(0,0,0,.9), -1px 1px 0 rgba(0,0,0,.9), 1px 1px 0 rgba(0,0,0,.9)"
    : "none";

  if (!__label) return null;
  if (model.id === "window") {
    return (

      <svg
        aria-label          = "Violence District window ESP preview"
        className           = "pointer-events-none absolute z-20 overflow-visible"
        preserveAspectRatio = "none"
        style={{
          color: rgba_from_hex(__label.color, __opacity),
          filter: "drop-shadow(0 0 2px currentColor) drop-shadow(0 0 7px currentColor)",
          height: projection.box.height,
          left: projection.box.left,
          top: projection.box.top,
          width: projection.box.width
        }}
        viewBox="0 0 100 100"
      >
        <rect
          fill         = "none"
          height       = "96"
          rx           = "1"
          stroke       = "currentColor"
          strokeWidth  = "1.8"
          vectorEffect = "non-scaling-stroke"
          width        = "96"
          x            = "2"
          y            = "2"
        />
        <path
          d              = "M50 92 V55 M50 55 L36 68 M50 55 L64 68"
          fill           = "none"
          stroke         = "currentColor"
          strokeLinecap  = "square"
          strokeLinejoin = "miter"
          strokeWidth    = "2.4"
          vectorEffect   = "non-scaling-stroke"
        />
      </svg>

    );
  }
  if (model.id === "hook") {
    return (

      <div
        aria-label = "Violence District hook ESP preview"
        className  = "pointer-events-none absolute z-20 flex flex-col items-center whitespace-nowrap font-medium"
        style={{
          color: rgba_from_hex(__label.color, __opacity),
          filter: settings.text_outline
            ? "drop-shadow(0 1px 1px rgba(0,0,0,.95)) drop-shadow(0 0 2px rgba(0,0,0,.9))"
            : "none",
          fontFamily: "Inter Variable, Inter, sans-serif",
          left: (projection.box.left + projection.box.right) * 0.5,
          top: Math.max(64, projection.box.top - 8),
          transform: "translate(-50%, -100%)"
        }}
      >
        <span className="relative grid size-[24px] place-items-center rounded-full border-[2px] border-current">
          <__Icon class_name="size-[12px] text-[#F5F5F8]" src={__hook_icon} />
          <span className="absolute top-[19px] left-1/2 size-0 -translate-x-1/2 border-x-[7px] border-t-[10px] border-x-transparent border-t-current" />
        </span>
        {__label.text ? (
          <span
            className = "mt-[12px] text-[#DADAE0]"
            style     = {{ fontSize: clamp(settings.text_size, 12, 14), lineHeight: 1 }}
          >
            {__label.text}
          </span>
        ) : null}
      </div>

    );
  }
  if (model.id === "pallet" || model.id === "pallet_dropped") {
    if (!__label.text) return null;
    return (

      <div
        aria-label = {`Violence District ${model.id === "pallet" ? "available" : "dropped"} pallet ESP preview`}
        className  = "pointer-events-none absolute z-20 flex flex-col items-center whitespace-nowrap font-medium"
        style={{
          color: rgba_from_hex(__label.color, __opacity),
          filter: settings.text_outline
            ? "drop-shadow(0 1px 1px rgba(0,0,0,.95)) drop-shadow(0 0 2px rgba(0,0,0,.9))"
            : "none",
          fontFamily: "Inter Variable, Inter, sans-serif",
          fontSize: settings.text_size,
          left: (projection.box.left + projection.box.right) * 0.5,
          top: Math.max(50, projection.box.top - 5),
          transform: "translate(-50%, -100%)"
        }}
      >
        <span style={{ lineHeight: 1 }}>{__label.text}</span>
        <svg aria-hidden="true" className="mt-1 h-5 w-4 overflow-visible" viewBox="0 0 16 20">
          <circle cx="8" cy="3" fill="currentColor" r="2" />
          <path
            d              = "M8 5 L8 16 M5 13 L8 17 L11 13"
            fill           = "none"
            stroke         = "currentColor"
            strokeLinecap  = "round"
            strokeLinejoin = "round"
            strokeWidth    = "1.8"
          />
        </svg>
      </div>

    );
  }
  if (model.id === "generator") {
    if (!settings.esp) return null;
    const __style       = get_generator_style(__label.color, settings.text_size, settings.esp_opacity);
    const __rail_height = clamp(projection.box.height * 0.62, 20, 96);
    const __rail_width  = clamp(__rail_height * 0.075, 3, 6);
    const __rail_left   = projection.box.right + clamp(projection.box.width * 0.08, 8, 18);
    const __rail_top    = (projection.box.top + projection.box.bottom - __rail_height) * 0.5;

    return (

      <>
        <div
          aria-label = "Violence District generator ESP preview"
          className  = "pointer-events-none absolute z-20 flex flex-col items-center whitespace-nowrap font-medium"
          style={{
            color: rgba_from_hex(__style.color, __style.opacity),
            fontFamily: "Inter Variable, Inter, sans-serif",
            left: (projection.box.left + projection.box.right) * 0.5,
            textShadow: __outline,
            top: projection.box.top - 8,
            transform: "translate(-50%, -100%)"
          }}
        >
          <span style={{ color: __style.label_color, fontSize: __style.label_size, lineHeight: 1.2 }}>
            {__label.text}
          </span>
          <svg aria-hidden="true" className="mt-[5px] h-1 w-[10px] overflow-visible" viewBox="0 0 10 4">
            <path d="M0 0 L5 4 L10 0" fill="none" stroke="currentColor" strokeWidth="1.5" />
          </svg>
        </div>
        {__label.detail ? (
          <div
            aria-label = "Violence District generator progress preview"
            className  = "pointer-events-none absolute z-20 flex flex-col items-center whitespace-nowrap font-medium"
            style={{
              color: rgba_from_hex(__label.color, __style.opacity),
              fontFamily: "Inter Variable, Inter, sans-serif",
              left: __rail_left + __rail_width * 0.5,
              textShadow: __outline,
              top: __rail_top,
              transform: "translateX(-50%)"
            }}
          >
            <span
              style={{ color: __style.progress_color, fontSize: __style.progress_size, lineHeight: 1, marginBottom: 5 }}
            >
              {__label.detail}
            </span>
            <span
              className = "relative overflow-hidden border border-current bg-[#070B10]/60"
              style     = {{ borderRadius: __rail_width * 0.35, height: __rail_height, width: __rail_width }}
            >
              <span
                className = "absolute right-0 bottom-0 left-0 bg-current"
                style     = {{ boxShadow: "0 0 8px currentColor", height: "63%" }}
              />
            </span>
          </div>
        ) : null}
      </>

    );
  }
  return (

    <div
      aria-label = "Violence District world ESP preview"
      className  = "pointer-events-none absolute z-20 whitespace-nowrap font-medium"
      style={{
        color: rgba_from_hex(__label.color, __opacity),
        fontFamily: "Inter Variable, Inter, sans-serif",
        fontSize: settings.text_size,
        left: (projection.box.left + projection.box.right) * 0.5,
        textShadow: __outline,
        top: (projection.box.top + projection.box.bottom) * 0.5,
        transform: "translate(-50%, -50%)"
      }}
    >
      {__label.text}
    </div>

  );

}
