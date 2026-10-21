import { useId } from "react";

type draw_point = {
  x: number;
  y: number;
};

type draw_color = [number, number, number, number];

type draw_text_segment = {
  color: draw_color;
  text: string;
};

export type esp_draw_command =
  | {
      centered: boolean;
      font: "inter" | "inter_medium";
      kind: "text_line";
      outline: boolean;
      position: draw_point;
      segments: draw_text_segment[];
      size: number;
    }
  | { color: draw_color; end: draw_point; kind: "line"; start: draw_point; thickness: number }
  | { color: draw_color; kind: "rect"; max: draw_point; min: draw_point; thickness: number }
  | { color: draw_color; kind: "filled_rounded_rect"; max: draw_point; min: draw_point; radius: number }
  | { color: draw_color; indices: number[]; kind: "filled_mesh"; points: draw_point[] }
  | { alpha: number; center: draw_point; fallback_color: draw_color; kind: "avatar_circle"; radius: number }
  | { alpha: number; kind: "texture_rect"; max: draw_point; min: draw_point }
  | { center: draw_point; color: draw_color; kind: "circle"; radius: number; thickness: number }
  | { center: draw_point; color: draw_color; kind: "filled_circle"; radius: number }
  | { color: draw_color; filled: boolean; kind: "polygon"; points: draw_point[]; thickness: number };

export type esp_draw_frame = {
  commands: esp_draw_command[];
  height: number;
  width: number;
};

function color(value: draw_color, alpha = 1) {

  const __alpha = Math.min(1, Math.max(0, (value[3] / 255) * alpha));

  return `rgba(${value[0]}, ${value[1]}, ${value[2]}, ${__alpha})`;

}

function points(value: draw_point[]) {

  return value.map((point) => `${point.x},${point.y}`).join(" ");

}

function __command({
  avatar,
  clip_id,
  command,
  index
}: {
  avatar?: string | undefined;
  clip_id: string;
  command: esp_draw_command;
  index: number;
}) {

  const __key = `${command.kind}-${index}`;

  switch (command.kind) {
    case "text_line":
      return (

        <text
          data-draw-command = {command.kind}
          dominantBaseline  = "alphabetic"
          fill              = {color(command.segments[0]?.color ?? [255, 255, 255, 255])}
          fontFamily={
            command.font === "inter" ? "Inter Variable, Inter, sans-serif" : "Inter Variable, Inter, sans-serif"
          }
          fontSize       = {command.size}
          fontWeight     = {command.font === "inter" ? 400 : 600}
          key            = {__key}
          paintOrder     = {command.outline ? "stroke" : undefined}
          stroke         = {command.outline ? "rgba(0, 0, 0, 0.9)" : undefined}
          strokeLinejoin = "round"
          strokeWidth    = {command.outline ? 2 : undefined}
          textAnchor     = {command.centered ? "middle" : "start"}
          x              = {command.position.x}
          y              = {command.position.y}
        >
          {command.segments.map((segment, segment_index) => (
            <tspan fill={color(segment.color)} key={`${__key}-${segment_index}`}>
              {segment.text}
            </tspan>
          ))}
        </text>

      );
    case "line":
      return (

        <line
          data-draw-command = {command.kind}
          key               = {__key}
          stroke            = {color(command.color)}
          strokeLinecap     = "round"
          strokeWidth       = {command.thickness}
          x1                = {command.start.x}
          x2                = {command.end.x}
          y1                = {command.start.y}
          y2                = {command.end.y}
        />

      );
    case "rect":
      return (

        <rect
          data-draw-command = {command.kind}
          fill              = "none"
          height            = {command.max.y - command.min.y}
          key               = {__key}
          stroke            = {color(command.color)}
          strokeWidth       = {command.thickness}
          width             = {command.max.x - command.min.x}
          x                 = {command.min.x}
          y                 = {command.min.y}
        />

      );
    case "filled_rounded_rect":
      return (

        <rect
          data-draw-command = {command.kind}
          fill              = {color(command.color)}
          height            = {command.max.y - command.min.y}
          key               = {__key}
          rx                = {command.radius}
          ry                = {command.radius}
          width             = {command.max.x - command.min.x}
          x                 = {command.min.x}
          y                 = {command.min.y}
        />

      );
    case "filled_mesh": {
      const __triangles = [];

      for (let cursor = 0; cursor + 2 < command.indices.length; cursor += 3) {
        const __triangle = [
          command.points[command.indices[cursor]!],
          command.points[command.indices[cursor + 1]!],
          command.points[command.indices[cursor + 2]!]
        ].filter((point): point is draw_point => Boolean(point));

        if (__triangle.length === 3)
          __triangles.push(
            <polygon fill={color(command.color)} key={`${__key}-${cursor}`} points={points(__triangle)} />
          );
      }
      return (

        <g data-draw-command={command.kind} key={__key}>
          {__triangles}
        </g>

      );
    }
    case "avatar_circle": {
      if (!avatar)
        return (

          <circle
            cx                = {command.center.x}
            cy                = {command.center.y}
            data-draw-command = {command.kind}
            fill              = {color(command.fallback_color, command.alpha / 255)}
            key               = {__key}
            r                 = {command.radius}
          />

        );
      return (

        <g data-draw-command={command.kind} key={__key}>
          <defs>
            <clipPath id={clip_id}>
              <circle cx={command.center.x} cy={command.center.y} r={command.radius} />
            </clipPath>
          </defs>
          <circle
            cx   = {command.center.x}
            cy   = {command.center.y}
            fill = {color(command.fallback_color, command.alpha / 255)}
            r    = {command.radius}
          />
          <image
            aria-hidden = "true"
            clipPath    = {`url(#${clip_id})`}
            data-esp-avatar
            height              = {command.radius * 2}
            href                = {avatar}
            opacity             = {command.alpha / 255}
            preserveAspectRatio = "xMidYMid slice"
            width               = {command.radius * 2}
            x                   = {command.center.x - command.radius}
            y                   = {command.center.y - command.radius}
          />
        </g>

      );
    }
    case "texture_rect":
      return null;
    case "circle":
      return (

        <circle
          cx                = {command.center.x}
          cy                = {command.center.y}
          data-draw-command = {command.kind}
          fill              = "none"
          key               = {__key}
          r                 = {command.radius}
          stroke            = {color(command.color)}
          strokeWidth       = {command.thickness}
        />

      );
    case "filled_circle":
      return (

        <circle
          cx                = {command.center.x}
          cy                = {command.center.y}
          data-draw-command = {command.kind}
          fill              = {color(command.color)}
          key               = {__key}
          r                 = {command.radius}
        />

      );
    case "polygon":
      return (

        <polygon
          data-draw-command = {command.kind}
          fill              = {command.filled ? color(command.color) : "none"}
          key               = {__key}
          points            = {points(command.points)}
          stroke            = {color(command.color)}
          strokeLinejoin    = "round"
          strokeWidth       = {command.thickness}
        />

      );
  }

}

/**begin esp draw frame */
export function __esp_draw_frame({
  avatar,
  frame,
  opacity = 1
}: {
  avatar?: string;
  frame: esp_draw_frame;
  opacity?: number | undefined;
}) {

  const __Command = __command;

  const __clip_id = useId().replaceAll(":", "");

  return (

    <svg
      aria-label        = "ESP overlay preview"
      className         = "pointer-events-none absolute inset-0 z-20 size-full overflow-visible"
      data-esp-renderer = "native"
      data-testid       = "native-esp-frame"
      style             = {{ opacity: Math.min(1, Math.max(0, opacity)) }}
      viewBox           = {`0 0 ${frame.width} ${frame.height}`}
    >
      {frame.commands.map((command, index) => (
        <__Command
          avatar  = {avatar}
          clip_id = {`${__clip_id}-${index}`}
          command = {command}
          index   = {index}
          key     = {`${command.kind}-${index}`}
        />
      ))}
    </svg>

  );

}
