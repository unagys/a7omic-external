import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent as react_pointer_event } from "react";

type bounds      = { width: number; height: number };
type frame       = bounds & { x: number; y: number };
type resize_kind = "frame" | "sidebar" | "console" | "drag" | "detached_drag" | "detached_resize";
type interaction = {
  kind: resize_kind;
  id: number;
  x: number;
  y: number;
  frame: frame;
  detached: frame;
  sidebar: number;
  console: number;
};

function clamp(value: number, min: number, max: number) {

  return Math.min(Math.max(value, Math.min(min, max)), max);

}

function viewport(): bounds {

  return { width: Math.max(1, window.innerWidth - 32), height: Math.max(1, window.innerHeight - 110) };

}

/**begin constrain lua frame */
export function constrain_frame(value: frame, bounds: bounds): frame {

  const width  = clamp(value.width, 560, bounds.width);
  const height = clamp(value.height, 420, bounds.height);

  return { width, height, x: clamp(value.x, 0, bounds.width - width), y: clamp(value.y, 0, bounds.height - height) };

}

/**begin resize lua frame */
export function resize_frame(value: frame, dx: number, dy: number, bounds: bounds): frame {

  return {
    ...value,
    width: clamp(value.width + dx, 560, bounds.width - value.x),
    height: clamp(value.height + dy, 420, bounds.height - value.y)
  };

}

/**begin constrain detached console */
export function constrain_console_window(value: frame, bounds: bounds): frame {

  const width  = clamp(value.width, Math.min(320, bounds.width), bounds.width);
  const height = clamp(value.height, Math.min(160, bounds.height), bounds.height);

  return { width, height, x: clamp(value.x, 0, bounds.width - width), y: clamp(value.y, 0, bounds.height - height) };

}

/**begin resize detached console */
export function resize_console_window(value: frame, dx: number, dy: number, bounds: bounds): frame {

  return {
    ...value,
    width: clamp(value.width + dx, Math.min(320, bounds.width), bounds.width - value.x),
    height: clamp(value.height + dy, Math.min(160, bounds.height), bounds.height - value.y)
  };

}

/**begin lua pane limits */
export function pane_limits(value: bounds) {

  const compact = value.width <= 760;

  return {
    sidebar: Math.max(160, Math.min(440, value.width - (compact ? 24 : 40) - 12 - 330)),
    console: Math.max(86, value.height - (compact ? 64 + 12 : 79 + 20) - 12 - 220 - 2)
  };

}

/**begin lua layout */
export function use_lua_layout() {

  const [bounds, set_bounds] = useState(viewport);
  const [frame, set_frame] = useState(() => {

    const size   = viewport();
    const width  = Math.min(871, size.width);
    const height = Math.min(614, size.height);

    return constrain_frame({ width, height, x: (size.width - width) / 2, y: (size.height - height) / 2 }, size);

  });
  const [maximized, set_maximized]  = useState(false);
  const [sidebar, set_sidebar]      = useState(274);
  const [console_size, set_console] = useState(126);
  const [console_window, set_console_window] = useState(() => {

    const size   = viewport();
    const width  = Math.min(520, Math.max(1, size.width - 24));
    const height = Math.min(240, Math.max(1, size.height - 24));

    return constrain_console_window({ width, height, x: size.width - width - 12, y: size.height - height - 12 }, size);

  });
  const [dragging, set_dragging] = useState<resize_kind | null>(null);
  const __interaction            = useRef<interaction | null>(null);
  const view                     = maximized ? { ...bounds, x: 0, y: 0 } : frame;
  const limits                   = pane_limits(view);
  const sidebar_width            = clamp(sidebar, 160, limits.sidebar);
  const console_height           = clamp(console_size, 86, limits.console);

  useEffect(() => {

    function stop() {

      __interaction.current = null;
      set_dragging(null);

    }

    function move(event: PointerEvent) {

      const start = __interaction.current;

      if (!start || event.pointerId !== start.id) return;
      event.preventDefault();
      const dx = event.clientX - start.x;
      const dy = event.clientY - start.y;

      if (start.kind === "frame") set_frame(resize_frame(start.frame, dx, dy, viewport()));
      else if (start.kind === "drag")
        set_frame(constrain_frame({ ...start.frame, x: start.frame.x + dx, y: start.frame.y + dy }, viewport()));
      else if (start.kind === "detached_drag")
        set_console_window(
          constrain_console_window(
            { ...start.detached, x: start.detached.x + dx, y: start.detached.y + dy },
            viewport()
          )
        );
      else if (start.kind === "detached_resize")
        set_console_window(resize_console_window(start.detached, dx, dy, viewport()));
      else if (start.kind === "sidebar") set_sidebar(clamp(start.sidebar + dx, 160, pane_limits(start.frame).sidebar));
      else set_console(clamp(start.console - dy, 86, pane_limits(start.frame).console));

    }

    function resize() {

      const next = viewport();

      stop();
      set_bounds(next);
      set_frame((current) => constrain_frame(current, next));
      set_console_window((current) => constrain_console_window(current, next));

    }

    window.addEventListener("pointermove", move, { passive: false });
    window.addEventListener("pointerup", stop);
    window.addEventListener("pointercancel", stop);
    window.addEventListener("blur", stop);
    window.addEventListener("resize", resize);

    return () => {

      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
      window.removeEventListener("pointercancel", stop);
      window.removeEventListener("blur", stop);
      window.removeEventListener("resize", resize);

    };

  }, []);

  function start(kind: resize_kind, event: react_pointer_event<HTMLElement>) {

    if (event.button !== 0 || (maximized && (kind === "frame" || kind === "drag"))) return;
    if ((kind === "drag" || kind === "detached_drag") && (event.target as HTMLElement).closest("button, input, select"))
      return;
    event.preventDefault();
    event.currentTarget.focus({ preventScroll: true });
    event.currentTarget.setPointerCapture?.(event.pointerId);
    __interaction.current = {
      kind,
      id: event.pointerId,
      x: event.clientX,
      y: event.clientY,
      frame: view,
      detached: console_window,
      sidebar: sidebar_width,
      console: console_height
    };
    set_dragging(kind);

  }

  function key_down(kind: resize_kind, event: KeyboardEvent<HTMLElement>) {

    const step = event.shiftKey ? 40 : 10;
    const dx   = event.key === "ArrowRight" ? step : event.key === "ArrowLeft" ? -step : 0;
    const dy   = event.key === "ArrowDown" ? step : event.key === "ArrowUp" ? -step : 0;

    if (!dx && !dy) return;
    event.preventDefault();
    if (kind === "frame" && !maximized) set_frame((current) => resize_frame(current, dx, dy, bounds));
    else if (kind === "detached_drag")
      set_console_window((current) =>
        constrain_console_window({ ...current, x: current.x + dx, y: current.y + dy }, bounds)
      );
    else if (kind === "detached_resize")
      set_console_window((current) => resize_console_window(current, dx, dy, bounds));
    else if (kind === "sidebar") set_sidebar(clamp(sidebar_width + dx, 160, limits.sidebar));
    else if (kind === "console") set_console(clamp(console_height - dy, 86, limits.console));

  }

  function toggle_maximized() {

    __interaction.current = null;
    set_dragging(null);
    set_maximized((current) => !current);

  }

  return {
    view,
    console_window,
    sidebar_width,
    console_height,
    limits,
    dragging,
    maximized,
    start,
    key_down,
    toggle_maximized
  };

}
