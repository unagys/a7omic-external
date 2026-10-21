import type { CSSProperties, ReactNode } from "react";

import __mock_avatar from "../../assets/fuckin_mock.av.png";
import type { avatar_preview_avatar } from "./__avatar_preview_scene";
import { clamp, type screen_box } from "./__esp_preview_scene";

export type esp_preview_settings = {
  arrow_distance?: number;
  arrow_opacity?: number;
  arrow_size?: number;
  box_enabled: boolean;
  box_fill_opacity?: number;
  box_filled?: boolean;
  box_mode?: "corner" | "full";
  box_outline?: boolean;
  box_thickness?: number;
  box_type?: "corner" | "cube" | "full";
  chams_enabled?: boolean;
  chams_fill?: boolean;
  chams_fill_opacity?: number;
  chams_hidden_fill_color?: string;
  chams_outline?: boolean;
  chams_outline_opacity?: number;
  chams_target_fill_color?: string;
  chams_team_fill_color?: string;
  chams_through_walls?: boolean;
  display_name: boolean;
  distance: boolean;
  direction_length?: number;
  enemy_esp?: boolean;
  enabled: boolean;
  fade_distance?: number;
  font?: "inter" | "inter_medium" | "monospace";
  font_size?: number;
  head_dot?: boolean;
  health_bar: boolean;
  health_bar_color: string;
  health_text: boolean;
  ignore_friends?: boolean;
  indicator?: boolean;
  joint_dots?: boolean;
  look_direction?: boolean;
  max_distance?: number;
  name: boolean;
  not_visible_color?: string;
  offscreen_style?: "avatar_chip" | "minimal_chevron" | "segmented_arc";
  opacity?: number;
  prediction_dot?: boolean;
  profile_picture?: boolean;
  skeleton?: boolean;
  skeleton_thickness?: number;
  snapline?: boolean;
  target_color?: string;
  target_highlight?: boolean;
  target_line?: boolean;
  target_part_dot?: boolean;
  team_check?: boolean;
  team_color?: string;
  team_esp?: boolean;
  team_label?: boolean;
  text_color: string;
  text_background?: boolean;
  text_background_color?: string;
  text_gradient?: boolean;
  text_gradient_color?: string;
  text_outline?: boolean;
  text_shadow?: boolean;
  tracer_origin?: "bottom" | "center" | "mouse";
  tracer_thickness?: number;
  tracers?: boolean;
  visible_color: string;
  wallcheck?: boolean;
  weapons: boolean;
};

export type esp_preview_state = "enemy" | "friend" | "hidden" | "offscreen" | "target" | "team";

type pill_style = CSSProperties & {
  text_gradient?: string | undefined;
};

function __pill({ avatar = false, children, style }: { avatar?: boolean; children: ReactNode; style: pill_style }) {

  const __avatar_size                           = typeof style.height === "number" ? Math.max(12, style.height - 6) : 14;
  const { text_gradient, ...__container_style } = style;
  const __text_style                            = text_gradient
    ? ({
        backgroundImage: text_gradient,
        WebkitBackgroundClip: "text",
        WebkitTextFillColor: "transparent"
      } satisfies CSSProperties)
    : undefined;

  return (

    <div
      className         = "flex items-center whitespace-nowrap rounded-full bg-[rgba(8,9,10,0.9)] font-semibold shadow-[0_1px_4px_rgba(0,0,0,0.34)]"
      data-esp-identity = {avatar || undefined}
      style             = {{ ...__container_style, gap: avatar ? Math.max(3, __avatar_size * 0.22) : undefined }}
    >
      {avatar ? (
        <img
          alt         = ""
          aria-hidden = "true"
          className   = "shrink-0 rounded-full object-contain"
          data-esp-avatar
          draggable = {false}
          height    = {__avatar_size}
          src       = {__mock_avatar}
          width     = {__avatar_size}
        />
      ) : null}
      <span style={__text_style}>{children}</span>
    </div>

  );

}

/**begin esp hud */
export function __esp_hud({
  avatar,
  box,
  preview_state,
  settings
}: {
  avatar: avatar_preview_avatar;
  box: screen_box;
  preview_state: esp_preview_state;
  settings: esp_preview_settings;
}) {

  const __Pill               = __pill;
  const __OffscreenIndicator = __offscreen_indicator;

  if (!settings.enabled) return null;
  const __is_team        = preview_state === "team";
  const __is_friend      = preview_state === "friend";
  const __is_target      = preview_state === "target";
  const __is_offscreen   = preview_state === "offscreen";
  const __team_blocked   = __is_team && settings.team_check !== false && settings.team_esp !== true;
  const __enemy_blocked  = !__is_team && settings.enemy_esp === false;
  const __friend_blocked = __is_friend && settings.ignore_friends === true;
  const __max_distance   = settings.max_distance ?? Number.POSITIVE_INFINITY;

  if (__team_blocked || __enemy_blocked || __friend_blocked || avatar.distance > __max_distance) return null;
  const __fade_distance  = Math.min(settings.fade_distance ?? __max_distance, __max_distance);
  const __distance_alpha =
    Number.isFinite(__max_distance) && __max_distance > __fade_distance && avatar.distance > __fade_distance
      ? clamp((__max_distance - avatar.distance) / (__max_distance - __fade_distance), 0, 1)
      : 1;
  const __height         = box.height;
  const __pill_height    = clamp(__height * 0.105, 18, 23);
  const __font_size      = settings.font_size ?? Math.round(clamp(__pill_height * 0.54, 9, 12));
  const __gap            = clamp(__pill_height * 0.2, 3, 5);
  const __label_gap      = clamp(__height * 0.07, 7, 14);
  const __bar_width      = clamp(__height * 0.028, 4, 6);
  const __bar_gap        = clamp(__height * 0.014, 3, 5);
  const __box_thickness  = settings.box_thickness ?? 1.2;
  const __skeleton_width = settings.skeleton_thickness ?? 1;
  const __tracer_width   = settings.tracer_thickness ?? 1;
  const __box_mode       = settings.box_type ?? settings.box_mode ?? "full";
  const __health_percent = clamp(
    avatar.max_health > 0 ? (avatar.health / avatar.max_health) * 100 : avatar.health,
    0,
    100
  );

  const __target_color = settings.target_color ?? "#FFD166";
  const __color        =
    __is_target && settings.target_highlight
      ? __target_color
      : __is_team
        ? (settings.team_color ?? settings.visible_color)
        : preview_state === "hidden" && settings.wallcheck === true
          ? (settings.not_visible_color ?? settings.visible_color)
          : settings.visible_color;
  const __pill_style = {

    backgroundColor: settings.text_background ? (settings.text_background_color ?? "#000000") : undefined,
    color: settings.text_color,
    fontFamily: "Inter Variable, Inter, sans-serif",
    fontSize: __font_size,
    fontWeight: settings.font === "inter" ? 400 : 600,
    height: __pill_height,
    lineHeight: `${__pill_height}px`,
    paddingInline: __pill_height * 0.34,
    textShadow: settings.text_shadow ? "0 1px 3px rgba(0,0,0,0.95)" : "none",
    WebkitTextStroke: settings.text_outline ? "0.65px rgba(0,0,0,0.95)" : "0 transparent",
    text_gradient: settings.text_gradient
      ? `linear-gradient(90deg, ${settings.text_color}, ${settings.text_gradient_color ?? settings.visible_color})`
      : undefined

  } satisfies pill_style;
  const __names         = [
    settings.display_name ? avatar.display_name || avatar.username : null,
    settings.name ? `@${avatar.username}` : null
  ].filter((value): value is string => Boolean(value));
  const __center_x      = (box.left + box.right) * 0.5;
  const __center_y      = (box.top + box.bottom) * 0.5;
  const __corner_path   = `M 0 ${box.height * 0.22} V 0 H ${box.width * 0.3} M ${box.width * 0.7} 0 H ${box.width} V ${box.height * 0.22} M ${box.width} ${box.height * 0.78} V ${box.height} H ${box.width * 0.7} M ${box.width * 0.3} ${box.height} H 0 V ${box.height * 0.78}`;
  const __tracer_origin =
    settings.tracer_origin === "center"
      ? [box.viewport_width * 0.5, box.viewport_height * 0.5]
      : settings.tracer_origin === "mouse"
        ? [box.viewport_width * 0.72, box.viewport_height * 0.62]
        : [box.viewport_width * 0.5, box.viewport_height];
  const __head          = box.rig.points.find(({ name }) => name === "Head")?.point;
  const __direction = box.rig.direction
    ? (() => {

        const __delta_x = box.rig.direction.end.x - box.rig.direction.start.x;
        const __delta_y = box.rig.direction.end.y - box.rig.direction.start.y;
        const __length  = Math.hypot(__delta_x, __delta_y);
        const __size    = settings.direction_length ?? 24;

        if (!Number.isFinite(__length) || __length <= Number.EPSILON) return null;
        return {
          end: {
            x: box.rig.direction.start.x + (__delta_x / __length) * __size,
            y: box.rig.direction.start.y + (__delta_y / __length) * __size
          },
          start: box.rig.direction.start
        };

      })()
    : null;

  if (__is_offscreen)
    return (

      <div
        aria-label = "ESP overlay preview"
        className  = "pointer-events-none absolute inset-0 z-20"
        style      = {{ opacity: clamp((settings.opacity ?? 1) * __distance_alpha, 0, 1) }}
      >
        {settings.indicator ? (
          <__OffscreenIndicator
            avatar     = {avatar}
            box        = {box}
            color      = {__color}
            pill_style = {__pill_style}
            settings   = {settings}
          />
        ) : null}
      </div>

    );

  return (

    <div
      aria-label         = "ESP overlay preview"
      className          = "pointer-events-none absolute inset-0 z-20"
      data-preview-state = {preview_state}
      style              = {{ opacity: clamp((settings.opacity ?? 1) * __distance_alpha, 0, 1) }}
    >
      {settings.box_enabled && settings.box_filled ? (
        <div
          data-esp-box-fill
          className="absolute"
          style={{
            backgroundColor: __color,
            height: box.height,
            left: box.left,
            opacity: clamp(settings.box_fill_opacity ?? 0.12, 0, 1),
            top: box.top,
            width: box.width
          }}
        />
      ) : null}
      {settings.box_enabled && __box_mode === "corner" ? (
        <svg
          className    = "absolute overflow-visible"
          data-esp-box = "corner"
          height       = {box.height}
          style        = {{ left: box.left, top: box.top }}
          viewBox      = {`0 0 ${box.width} ${box.height}`}
          width        = {box.width}
        >
          {settings.box_outline !== false ? (
            <path
              d             = {__corner_path}
              fill          = "none"
              stroke        = "rgba(0,0,0,0.82)"
              strokeLinecap = "square"
              strokeWidth   = {__box_thickness + 3}
            />
          ) : null}
          <path d={__corner_path} fill="none" stroke={__color} strokeLinecap="square" strokeWidth={__box_thickness} />
        </svg>
      ) : settings.box_enabled ? (
        <div
          data-esp-box = "full"
          className    = "absolute"
          style={{
            border: `${__box_thickness}px solid ${__color}`,
            boxShadow: settings.box_outline === false ? "none" : "0 0 0 2px rgba(0,0,0,0.82)",
            height: box.height,
            left: box.left,
            top: box.top,
            width: box.width
          }}
        />
      ) : null}
      {__is_target && settings.target_highlight ? (
        <div
          data-esp-target-highlight
          className="absolute"
          style={{
            boxShadow: `0 0 18px 2px ${__target_color}`,
            height: box.height,
            left: box.left,
            top: box.top,
            width: box.width
          }}
        />
      ) : null}
      {settings.skeleton ||
      settings.head_dot ||
      settings.joint_dots ||
      settings.look_direction ||
      (__is_target && (settings.target_part_dot || settings.prediction_dot)) ? (
        <svg
          className="absolute inset-0 size-full overflow-visible"
          data-esp-rig
          viewBox={`0 0 ${box.viewport_width} ${box.viewport_height}`}
        >
          {settings.skeleton ? (
            <g data-esp-skeleton stroke={__color} strokeLinecap="round" strokeWidth={__skeleton_width}>
              {box.rig.lines.map((line) => (
                <line
                  data-from = {line.from}
                  data-to   = {line.to}
                  key       = {`${line.from}-${line.to}`}
                  x1        = {line.start.x}
                  x2        = {line.end.x}
                  y1        = {line.start.y}
                  y2        = {line.end.y}
                />
              ))}
            </g>
          ) : null}
          {settings.joint_dots ? (
            <g data-esp-joint-dots fill={__color}>
              {box.rig.points.map(({ name, point }) => (
                <circle
                  cx         = {point.x}
                  cy         = {point.y}
                  data-joint = {name}
                  key        = {name}
                  r          = {Math.max(1, __skeleton_width * 0.9)}
                />
              ))}
            </g>
          ) : null}
          {settings.head_dot && __head ? (
            <circle
              cx = {__head.x}
              cy = {__head.y}
              data-esp-head-dot
              fill        = {__color}
              r           = "3.2"
              stroke      = "rgba(0,0,0,0.82)"
              strokeWidth = "1.2"
            />
          ) : null}
          {settings.look_direction && __direction ? (
            <line
              data-esp-look-direction
              stroke        = {__color}
              strokeLinecap = "round"
              strokeWidth   = {__skeleton_width}
              x1            = {__direction.start.x}
              x2            = {__direction.end.x}
              y1            = {__direction.start.y}
              y2            = {__direction.end.y}
            />
          ) : null}
          {__is_target && settings.target_part_dot && __head ? (
            <circle
              cx = {__head.x}
              cy = {__head.y}
              data-esp-target-part-dot
              fill        = {__target_color}
              r           = "2.4"
              stroke      = "rgba(0,0,0,0.82)"
              strokeWidth = "1"
            />
          ) : null}
          {__is_target && settings.prediction_dot && __head ? (
            <circle
              cx = {__head.x + 8}
              cy = {__head.y - 3}
              data-esp-prediction-dot
              fill        = "none"
              r           = "3"
              stroke      = {__target_color}
              strokeWidth = "1.4"
            />
          ) : null}
        </svg>
      ) : null}
      {settings.tracers || settings.snapline || (__is_target && settings.target_line) ? (
        <svg
          className="absolute inset-0 size-full overflow-visible"
          data-esp-lines
          viewBox={`0 0 ${box.viewport_width} ${box.viewport_height}`}
        >
          {settings.tracers ? (
            <line
              data-esp-tracer
              stroke      = {__color}
              strokeWidth = {__tracer_width}
              x1          = {__tracer_origin[0]}
              x2          = {__center_x}
              y1          = {__tracer_origin[1]}
              y2          = {__center_y}
            />
          ) : null}
          {settings.snapline ? (
            <line
              data-esp-snapline
              stroke          = {__color}
              strokeDasharray = "4 3"
              strokeWidth     = {__tracer_width}
              x1              = {box.viewport_width * 0.5}
              x2              = {__center_x}
              y1              = {box.viewport_height}
              y2              = {box.bottom}
            />
          ) : null}
          {__is_target && settings.target_line ? (
            <line
              data-esp-target-line
              stroke          = {__target_color}
              strokeDasharray = "2 3"
              strokeWidth     = {Math.max(1, __tracer_width)}
              x1              = {box.viewport_width * 0.5}
              x2              = {__center_x}
              y1              = {box.viewport_height * 0.5}
              y2              = {__center_y}
            />
          ) : null}
        </svg>
      ) : null}
      {settings.health_bar ? (
        <div
          data-esp-health-bar
          className="absolute overflow-hidden rounded-full bg-[#121416] shadow-[0_0_0_1px_rgba(0,0,0,0.86)]"
          style={{
            height: box.height + 2,
            left: box.left - __bar_gap - __bar_width,
            top: box.top - 1,
            width: __bar_width
          }}
        >
          <div
            className = "absolute inset-x-[1px] bottom-[1px] rounded-full"
            style     = {{ backgroundColor: settings.health_bar_color, height: `calc(${__health_percent}% - 2px)` }}
          />
        </div>
      ) : null}
      {__names.length > 0 || settings.health_text ? (
        <div
          className="absolute flex flex-wrap items-center justify-center"
          data-esp-top-labels
          style={{
            gap: __gap,
            left: __center_x,
            top: box.top - __label_gap - __pill_height,
            transform: "translateX(-50%)",
            width: Math.max(box.width * 1.8, 190)
          }}
        >
          {__names.map((name, index) => (
            <__Pill avatar={settings.profile_picture === true && index === 0} key={name} style={__pill_style}>
              {name}
            </__Pill>
          ))}
          {settings.health_text ? (
            <__Pill style={{ ...__pill_style, color: settings.health_bar_color }}>
              {Math.round(avatar.health).toString()}
            </__Pill>
          ) : null}
        </div>
      ) : null}
      {settings.distance || settings.weapons || settings.team_label ? (
        <div
          className="absolute flex items-center"
          data-esp-bottom-labels
          style={{ gap: __gap, left: __center_x, top: box.bottom + __label_gap, transform: "translateX(-50%)" }}
        >
          {settings.distance ? <__Pill style={__pill_style}>{`${Math.round(avatar.distance)} studs`}</__Pill> : null}
          {settings.weapons ? <__Pill style={__pill_style}>{avatar.weapon || "Unarmed"}</__Pill> : null}
          {settings.team_label ? (
            <__Pill style={{ ...__pill_style, color: __color }}>
              {__is_team ? "Blue Team" : __is_friend ? "Friend" : __is_target ? "Target" : "Enemy"}
            </__Pill>
          ) : null}
        </div>
      ) : null}
    </div>

  );

}

function __offscreen_indicator({
  avatar,
  box,
  color,
  pill_style,
  settings
}: {
  avatar: avatar_preview_avatar;
  box: screen_box;
  color: string;
  pill_style: pill_style;
  settings: esp_preview_settings;
}) {

  const __Pill = __pill;

  const __size           = clamp(settings.arrow_size ?? 12, 6, 32);
  const __scale          = __size / 12;
  const __distance       = `${Math.round(avatar.distance)} studs`;
  const __health         = clamp(avatar.max_health > 0 ? avatar.health / avatar.max_health : 0, 0, 1);
  const __right          = Math.max(8, settings.arrow_distance ?? 18);
  const __glow           = `drop-shadow(0 0 ${5 * __scale}px ${color}) drop-shadow(0 0 ${12 * __scale}px ${color})`;
  const __style          = settings.offscreen_style ?? "minimal_chevron";
  const __segment_angles = [-64, -48, -32, -16, 0, 16, 32, 48, 64];

  if (__style === "avatar_chip")
    return (

      <div
        className="absolute flex flex-col items-center"
        data-esp-offscreen-avatar
        style={{
          opacity: clamp(settings.arrow_opacity ?? 1, 0, 1),
          right: __right,
          top: box.viewport_height * 0.35,
          transform: `scale(${__scale})`,
          transformOrigin: "right center"
        }}
      >
        <div className="relative size-[70px]" style={{ filter: __glow }}>
          <div className="absolute inset-[5px] overflow-hidden rounded-full border-[3px] border-[#30333a] bg-[#0d0e11] shadow-[inset_0_0_18px_rgba(0,0,0,0.8)]">
            <img alt="" aria-hidden="true" className="size-full object-cover" draggable={false} src={__mock_avatar} />
          </div>
          <svg aria-hidden="true" className="absolute inset-0 size-full -rotate-90" viewBox="0 0 70 70">
            <circle cx="35" cy="35" fill="none" r="31" stroke="rgba(80,84,94,0.82)" strokeWidth="5" />
            <circle
              cx              = "35"
              cy              = "35"
              fill            = "none"
              r               = "31"
              stroke          = {color}
              strokeDasharray = {`${194.8 * __health} 194.8`}
              strokeLinecap   = "round"
              strokeWidth     = "5"
            />
          </svg>
          <svg
            aria-hidden = "true"
            className   = "absolute left-[61px] top-[21px] size-8 overflow-visible"
            data-esp-offscreen-arrow
            viewBox="0 0 32 32"
          >
            <path
              d              = "M 6 4 L 27 16 L 6 28 Z"
              fill           = {color}
              stroke         = "rgba(255,255,255,0.7)"
              strokeLinejoin = "round"
              strokeWidth    = "1.2"
            />
          </svg>
        </div>
        {settings.distance ? <__Pill style={{ ...pill_style, marginTop: 3 }}>{__distance}</__Pill> : null}
        {settings.health_bar ? (
          <div
            className="mt-1 h-[7px] w-[68px] overflow-hidden rounded-full border border-white/20 bg-[#30343c] p-[1px] shadow-[0_0_8px_rgba(0,0,0,0.65)]"
            data-esp-offscreen-health
          >
            <div className="h-full rounded-full" style={{ backgroundColor: color, width: `${__health * 100}%` }} />
          </div>
        ) : null}
      </div>

    );

  if (__style === "segmented_arc")
    return (

      <div
        className="absolute flex items-center"
        style={{
          filter: __glow,
          opacity: clamp(settings.arrow_opacity ?? 1, 0, 1),
          right: __right,
          top: box.viewport_height * 0.3,
          transform: `scale(${__scale})`,
          transformOrigin: "right center"
        }}
      >
        <svg aria-hidden="true" className="h-[126px] w-[86px] overflow-visible" viewBox="0 0 86 126">
          <g data-esp-offscreen-segments>
            {__segment_angles.map((angle, index) => {

              const __radians = (angle * Math.PI) / 180;
              const __x       = 7 + Math.cos(__radians) * 43;
              const __y       = 63 + Math.sin(__radians) * 57;
              const __alpha   = 0.34 + (1 - Math.abs(index - 4) / 4) * 0.66;

              return (

                <rect
                  fill      = {color}
                  height    = "19"
                  key       = {angle}
                  opacity   = {__alpha}
                  rx        = "2"
                  transform = {`translate(${__x} ${__y}) rotate(${angle})`}
                  width     = "10"
                  x         = "-5"
                  y         = "-9.5"
                />

              );

            })}
          </g>
          <path
            d="M 50 48 L 76 63 L 50 78 Z"
            data-esp-offscreen-arrow
            fill           = {color}
            stroke         = "rgba(255,255,255,0.55)"
            strokeLinejoin = "round"
            strokeWidth    = "1"
          />
        </svg>
        {settings.distance ? <__Pill style={pill_style}>{__distance}</__Pill> : null}
      </div>

    );

  return (

    <div
      className="absolute flex items-center gap-1.5"
      data-esp-offscreen-minimal
      style={{
        filter: __glow,
        opacity: clamp(settings.arrow_opacity ?? 1, 0, 1),
        right: __right,
        top: box.viewport_height * 0.44
      }}
    >
      {settings.distance ? <__Pill style={pill_style}>{__distance}</__Pill> : null}
      <svg aria-hidden="true" data-esp-offscreen-arrow height={__size * 2.2} viewBox="0 0 24 32" width={__size * 1.65}>
        <path
          d              = "M 4 3 L 19 16 L 4 29"
          fill           = "none"
          stroke         = "rgba(255,255,255,0.92)"
          strokeLinecap  = "round"
          strokeLinejoin = "round"
          strokeWidth    = "3"
        />
      </svg>
    </div>

  );

}
