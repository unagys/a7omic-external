import type { RemixiconComponentType } from "@remixicon/react";
import {
  AnimatePresence,
  LayoutGroup,
  motion,
  useMotionValue,
  useMotionValueEvent,
  useReducedMotion,
  useTransform
} from "motion/react";
import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent as react_keyboard_event,
  type PointerEvent as react_pointer_event,
  type ReactNode
} from "react";

import { __central_icon as __CentralIcon } from "../icons/__central_icon";

type settings_frame_icon = RemixiconComponentType | string;

function __icon_sidebar_hidden_left_wide({ className = "" }: { className?: string }) {

  return (

    <svg aria-hidden="true" className={className} data-sidebar-hidden-left-wide fill="none" viewBox="0 0 24 24">
      <rect height="15" rx="3" stroke="currentColor" strokeWidth="1.5" width="19" x="2.5" y="4.5" />
      <path d="M7 5.25V18.75" stroke="currentColor" strokeLinecap="round" strokeWidth="1.5" />
    </svg>

  );

}

const __IconSidebarHiddenLeftWide = __icon_sidebar_hidden_left_wide;

export type settings_frame_link<id extends string> = {
  aria_label?: string;
  icon: settings_frame_icon;
  id: id;
  label: string;
};

export type settings_frame_parent<id extends string> = {
  children: readonly settings_frame_link<id>[];
  icon: settings_frame_icon;
  id?: id;
  label: string;
};

export type settings_frame_item<id extends string> = settings_frame_link<id> | settings_frame_parent<id>;

export type settings_frame_group<id extends string> = {
  items: readonly settings_frame_item<id>[];
  label: string;
};

type settings_frame_props<id extends string> = {
  active_id: id;
  children: ReactNode;
  close_label: string;
  default_width?: number;
  dialog_label: string;
  footer?: ReactNode;
  groups: readonly settings_frame_group<id>[];
  layout_id: string;
  nav_label: string;
  on_close: () => void;
  on_navigate: (id: id) => void;
  overlay_label: string;
  reduced_motion?: boolean;
  side_frame?: settings_side_frame;
  title: string;
};

type settings_side_frame = {
  id: string;
  label: string;
  width?: number;
};

type settings_group_props = {
  action?: ReactNode;
  children: ReactNode;
  description?: string;
  label: string;
};

type settings_row_props = {
  children: ReactNode;
  description?: string;
  label: string;
  tooltip?: string;
};

type frame_state = {
  height: number;
  width: number;
  x: number;
  y: number;
};

type frame_interaction = {
  frame: frame_state;
  kind: "drag" | "frame" | "sidebar";
  pointer_x: number;
  pointer_y: number;
  sidebar_width: number;
};

const __frame_default_height = 614;
const __frame_default_width  = 871;
const __frame_min_height     = 420;
const __header_hide_distance = 36;
const __frame_min_width      = 640;
const __frame_padding        = 16;
const __frame_gap            = 16;
const __side_frame_width     = 340;
const __side_frame_min_width = 220;
const __sidebar_default      = 274;
const __sidebar_max          = 380;
const __sidebar_min          = 180;
const __content_min          = 360;

const __page_motion = {

  duration: 0.18,
  ease: [0.22, 1, 0.36, 1]

} as const;

function clamp(value: number, min: number, max: number) {

  return Math.min(Math.max(value, min), Math.max(min, max));

}

function get_sidebar_max(frame_width: number) {

  return Math.max(__sidebar_min, Math.min(__sidebar_max, frame_width - __content_min));

}

function get_side_frame_width(side_frame?: settings_side_frame) {

  if (!side_frame) return 0;
  const __available = Math.max(__side_frame_min_width, window.innerWidth - 320 - __frame_gap - __frame_padding * 2);

  return Math.min(side_frame.width ?? __side_frame_width, __available);

}

function get_reserved_width(side_width: number) {

  return side_width > 0 ? side_width + __frame_gap : 0;

}

function constrain_frame(frame: frame_state, side_width = 0) {

  const __reserved    = get_reserved_width(side_width);
  const __max_width   = Math.max(320, window.innerWidth - __frame_padding * 2 - __reserved);
  const __max_height  = Math.max(280, window.innerHeight - __frame_padding * 2);
  const __min_width   = Math.min(__frame_min_width, __max_width);
  const __min_height  = Math.min(__frame_min_height, __max_height);
  const __width       = clamp(frame.width, __min_width, __max_width);
  const __height      = clamp(frame.height, __min_height, __max_height);
  const __group_width = __width + __reserved;
  const __max_x       = Math.max(0, (window.innerWidth - __group_width) / 2 - __frame_padding);
  const __max_y       = Math.max(0, (window.innerHeight - __height) / 2 - __frame_padding);

  return {
    height: __height,
    width: __width,
    x: clamp(frame.x, -__max_x, __max_x),
    y: clamp(frame.y, -__max_y, __max_y)
  };

}

function get_initial_frame(default_width = __frame_default_width, side_width = 0) {

  return constrain_frame(
    {
      height: __frame_default_height,
      width: default_width,
      x: 0,
      y: 0
    },
    side_width
  );

}

function resize_frame(frame: frame_state, width_delta: number, height_delta: number, side_width = 0) {

  const __reserved   = get_reserved_width(side_width);
  const __left       = (window.innerWidth - frame.width - __reserved) / 2 + frame.x;
  const __top        = (window.innerHeight - frame.height) / 2 + frame.y;
  const __max_width  = Math.max(320, window.innerWidth - __frame_padding - __left - __reserved);
  const __max_height = Math.max(280, window.innerHeight - __frame_padding - __top);
  const __min_width  = Math.min(__frame_min_width, __max_width);
  const __min_height = Math.min(__frame_min_height, __max_height);
  const __width      = clamp(frame.width + width_delta, __min_width, __max_width);
  const __height     = clamp(frame.height + height_delta, __min_height, __max_height);

  return constrain_frame(
    {
      height: __height,
      width: __width,
      x: __left - (window.innerWidth - __width - __reserved) / 2,
      y: __top - (window.innerHeight - __height) / 2
    },
    side_width
  );

}

function is_parent<id extends string>(item: settings_frame_item<id>): item is settings_frame_parent<id> {

  return "children" in item;

}

function get_parent_keys<id extends string>(groups: readonly settings_frame_group<id>[], active_id: id) {

  return groups.flatMap((group) =>
    group.items
      .filter(is_parent)
      .filter((item) => item.children.some((child) => child.id === active_id))
      .map((item) => `${group.label}/${item.label}`)
  );

}

function has_page<id extends string>(groups: readonly settings_frame_group<id>[], active_id: id) {

  return groups.some((group) =>
    group.items.some((item) =>
      is_parent(item)
        ? item.id === active_id || item.children.some((child) => child.id === active_id)
        : item.id === active_id
    )
  );

}

function first_page<id extends string>(groups: readonly settings_frame_group<id>[]) {

  const item = groups[0]?.items[0];

  if (!item) return null;
  return is_parent(item) ? (item.id ?? item.children[0]?.id ?? null) : item.id;

}

function render_icon(icon: settings_frame_icon, class_name: string) {

  if (typeof icon === "string") return <__CentralIcon class_name={class_name} icon_name={icon} tint />;
  const __ItemIcon = icon;

  return <__ItemIcon aria-hidden="true" className={class_name} />;

}

/**begin settings frame */
export function __settings_frame<id extends string>({
  active_id,
  children,
  close_label,
  default_width = __frame_default_width,
  dialog_label,
  footer,
  groups,
  layout_id,
  nav_label,
  on_close,
  on_navigate,
  overlay_label,
  reduced_motion = false,
  side_frame,
  title
}: settings_frame_props<id>) {

  const __reduced_motion  = Boolean(useReducedMotion() || reduced_motion);
  const __side_width      = get_side_frame_width(side_frame);
  const __scroll_ref      = useRef<HTMLDivElement>(null);
  const __interaction_ref = useRef<frame_interaction | null>(null);
  const __scroll_y        = useMotionValue(0);
  const __header_opacity  = useTransform(__scroll_y, [0, __header_hide_distance], [1, 0]);
  const __header_y        = useTransform(__scroll_y, [0, __header_hide_distance], [0, -16]);

  const [frame, set_frame]                         = useState<frame_state>(() => get_initial_frame(default_width, __side_width));
  const [sidebar_width, set_sidebar_width]         = useState(__sidebar_default);
  const [sidebar_collapsed, set_sidebar_collapsed] = useState(false);
  const [header_hidden, set_header_hidden]         = useState(false);
  const [interaction_kind, set_interaction_kind]   = useState<frame_interaction["kind"] | null>(null);
  const [open_parents, set_open_parents]           = useState(() => new Set(get_parent_keys(groups, active_id)));
  const __direct_motion                            = interaction_kind !== null || __reduced_motion;
  const __frame_motion                             = __direct_motion ? { duration: 0 } : { duration: 0.22, ease: [0.22, 1, 0.36, 1] as const };
  const __sidebar_motion                           =
    interaction_kind === "sidebar" || __reduced_motion
      ? { duration: 0 }
      : { duration: 0.18, ease: [0.22, 1, 0.36, 1] as const };

  useMotionValueEvent(__scroll_y, "change", (value) => {

    set_header_hidden(value >= __header_hide_distance);

  });

  useLayoutEffect(() => {

    set_header_hidden(false);
    __scroll_y.set(0);
    __scroll_ref.current?.scrollTo?.({ top: 0 });

  }, [active_id, __scroll_y]);

  useEffect(() => {

    function handle_pointer_move(event: PointerEvent) {

      const __interaction = __interaction_ref.current;

      if (!__interaction) return;
      event.preventDefault();

      const __delta_x = event.clientX - __interaction.pointer_x;
      const __delta_y = event.clientY - __interaction.pointer_y;

      if (__interaction.kind === "drag") {
        set_frame(
          constrain_frame(
            {
              ...__interaction.frame,
              x: __interaction.frame.x + __delta_x,
              y: __interaction.frame.y + __delta_y
            },
            __side_width
          )
        );
        return;
      }

      if (__interaction.kind === "frame") {
        set_frame(resize_frame(__interaction.frame, __delta_x, __delta_y, __side_width));
        return;
      }

      set_sidebar_width(
        clamp(__interaction.sidebar_width + __delta_x, __sidebar_min, get_sidebar_max(__interaction.frame.width))
      );

    }

    function handle_pointer_end() {

      if (!__interaction_ref.current) return;

      __interaction_ref.current = null;
      set_interaction_kind(null);

    }

    function handle_window_resize() {

      set_frame((current) => constrain_frame(current, __side_width));

    }

    window.addEventListener("pointermove", handle_pointer_move, { passive: false });
    window.addEventListener("pointerup", handle_pointer_end);
    window.addEventListener("pointercancel", handle_pointer_end);
    window.addEventListener("blur", handle_pointer_end);
    window.addEventListener("resize", handle_window_resize);

    return () => {

      window.removeEventListener("pointermove", handle_pointer_move);
      window.removeEventListener("pointerup", handle_pointer_end);
      window.removeEventListener("pointercancel", handle_pointer_end);
      window.removeEventListener("blur", handle_pointer_end);
      window.removeEventListener("resize", handle_window_resize);

    };

  }, [__side_width]);

  useEffect(() => {

    set_frame((current) => constrain_frame(current, __side_width));

  }, [__side_width]);

  useEffect(() => {

    set_sidebar_width((current) => clamp(current, __sidebar_min, get_sidebar_max(frame.width)));

  }, [frame.width]);

  useEffect(() => {

    if (has_page(groups, active_id)) return;
    const fallback = first_page(groups);

    if (fallback) on_navigate(fallback);

  }, [active_id, groups, on_navigate]);

  useEffect(() => {

    const __active_parents = get_parent_keys(groups, active_id);

    if (__active_parents.length === 0) return;

    set_open_parents((current) => {

      const __next = new Set(current);

      for (const key of __active_parents) __next.add(key);

      return __next;

    });

  }, [active_id, groups]);

  function start_interaction(kind: frame_interaction["kind"], event: react_pointer_event<HTMLElement>) {

    if (event.button !== 0) return;

    const __target = event.target as HTMLElement;

    if (kind === "drag" && __target.closest("button, input, select, textarea, [role='separator']")) return;

    event.preventDefault();
    event.stopPropagation();
    if (kind === "drag") event.currentTarget.setPointerCapture(event.pointerId);
    __interaction_ref.current = {
      frame,
      kind,
      pointer_x: event.clientX,
      pointer_y: event.clientY,
      sidebar_width
    };
    set_interaction_kind(kind);

  }

  function handle_sidebar_key(event: react_keyboard_event<HTMLDivElement>) {

    const __delta = event.key === "ArrowLeft" ? -12 : event.key === "ArrowRight" ? 12 : 0;

    if (__delta === 0) return;

    event.preventDefault();
    set_sidebar_width((current) => clamp(current + __delta, __sidebar_min, get_sidebar_max(frame.width)));

  }

  function handle_frame_key(event: react_keyboard_event<HTMLButtonElement>) {

    const __width_delta  = event.key === "ArrowLeft" ? -16 : event.key === "ArrowRight" ? 16 : 0;
    const __height_delta = event.key === "ArrowUp" ? -16 : event.key === "ArrowDown" ? 16 : 0;

    if (__width_delta === 0 && __height_delta === 0) return;

    event.preventDefault();
    set_frame((current) => resize_frame(current, __width_delta, __height_delta, __side_width));

  }

  function toggle_parent(key: string) {

    set_open_parents((current) => {

      const __next = new Set(current);

      if (__next.has(key)) __next.delete(key);
      else __next.add(key);

      return __next;

    });

  }

  function render_link(item: settings_frame_link<id>, nested = false) {

    const __active = active_id === item.id;

    return (

      <motion.button
        aria-label   = {item.aria_label}
        aria-current = {__active ? "page" : undefined}
        className    = {`relative isolate flex w-full cursor-pointer items-center overflow-hidden rounded-[10px] border-0 bg-transparent text-left font-normal outline-none hover:bg-settings-secondary-hover/60 hover:text-settings-text-primary focus-visible:ring-2 focus-visible:ring-[#478af7] ${nested ? "h-8 gap-2 px-2 text-[14px] leading-5" : "h-9 gap-2 p-2 text-[16px] leading-6"} ${__active ? "text-settings-text-primary" : "text-settings-text-secondary"}`}
        key          = {item.id}
        onClick      = {() => on_navigate(item.id)}
        type         = "button"
        whileTap     = {{ scale: __reduced_motion ? 1 : 0.985 }}
      >
        {__active ? (
          <motion.span
            aria-hidden = "true"
            className   = "pointer-events-none absolute inset-0 -z-10 rounded-[10px] bg-settings-secondary-hover"
            layoutId    = {`${layout_id}-active-section`}
            transition  = {{ duration: __reduced_motion ? 0 : 0.25, ease: [0.22, 1, 0.36, 1] }}
          />
        ) : null}
        {render_icon(item.icon, `relative z-10 shrink-0 ${nested ? "size-4" : "size-[18px]"}`)}
        <span className="relative z-10 truncate">{item.label}</span>
      </motion.button>

    );

  }

  return (

    <motion.section
      animate    = {{ opacity: 1 }}
      aria-label = {overlay_label}
      className  = {`absolute inset-0 z-10 flex items-center justify-center p-4 ${interaction_kind ? "select-none" : ""}`}
      exit       = {{ opacity: 0 }}
      initial    = {{ opacity: 0 }}
      transition = {{ duration: __reduced_motion ? 0 : 0.18, ease: "easeOut" }}
    >
      <motion.button
        aria-label = {close_label}
        className  = "absolute inset-0 cursor-default border-0 bg-v2-overlay"
        onClick    = {on_close}
        type       = "button"
      />
      <motion.div
        animate    = {{ x: frame.x, y: frame.y }}
        className  = "relative flex items-start gap-4"
        initial    = {{ x: frame.x, y: frame.y }}
        transition = {__frame_motion}
      >
        <motion.div
          animate       = {{ filter: "blur(0px)", height: frame.height, opacity: 1, scale: 1, width: frame.width }}
          aria-label    = {dialog_label}
          aria-modal    = "true"
          className     = "relative flex origin-center overflow-clip rounded-3xl bg-settings-full text-settings-text-primary shadow-[0_1px_2px_rgba(0,0,0,0.18)] outline-none"
          data-v2-frame = {layout_id}
          exit={{
            filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
            opacity: 0,
            scale: __reduced_motion ? 1 : 0.96
          }}
          initial={{
            filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
            height: frame.height,
            opacity: 0,
            scale: __reduced_motion ? 1 : 0.96,
            width: frame.width
          }}
          role       = "dialog"
          transition = {__frame_motion}
        >
          <motion.button
            animate       = {{ left: sidebar_collapsed ? 28 : sidebar_width - 38, top: sidebar_collapsed ? 28 : 10 }}
            aria-controls = {`${layout_id}-sidebar`}
            aria-expanded = {!sidebar_collapsed}
            aria-label    = {`${sidebar_collapsed ? "Show" : "Hide"} ${nav_label}`}
            className     = "absolute z-50 grid size-7 cursor-pointer place-items-center rounded-lg border-0 bg-transparent p-0 text-settings-text-secondary hover:bg-settings-primary-hover hover:text-settings-text-primary focus-visible:ring-2 focus-visible:ring-[#478af7]"
            onClick       = {() => set_sidebar_collapsed((current) => !current)}
            title         = {`${sidebar_collapsed ? "Show" : "Hide"} sidebar`}
            transition    = {__sidebar_motion}
            type          = "button"
          >
            {sidebar_collapsed ? (
              <__CentralIcon class_name="size-[18px]" icon_name="sidebar-simple-left-wide" tint />
            ) : (
              <__IconSidebarHiddenLeftWide className="size-[18px]" />
            )}
          </motion.button>
          <motion.div
            animate            = {{ width: sidebar_collapsed ? 0 : sidebar_width }}
            className          = "relative shrink-0 overflow-hidden bg-settings-secondary"
            data-sidebar-state = {sidebar_collapsed ? "collapsed" : "expanded"}
            transition         = {__sidebar_motion}
          >
            <motion.nav
              animate       = {{ opacity: sidebar_collapsed ? 0 : 1, x: sidebar_collapsed ? -10 : 0 }}
              aria-hidden   = {sidebar_collapsed}
              aria-label    = {nav_label}
              className     = {`flex h-full flex-col gap-5 overflow-y-auto p-2.5 [scrollbar-width:none] ${sidebar_collapsed ? "pointer-events-none" : ""} ${interaction_kind === "drag" ? "cursor-grabbing" : "cursor-grab"}`}
              id            = {`${layout_id}-sidebar`}
              inert         = {sidebar_collapsed}
              onPointerDown = {(event) => start_interaction("drag", event)}
              style         = {{ width: sidebar_width }}
              transition    = {__sidebar_motion}
            >
              <LayoutGroup id={layout_id}>
                {groups.length === 0 ? (
                  <div className="rounded-[10px] border border-settings-border bg-settings-primary p-3 text-[13px] leading-[18px] text-settings-text-secondary">
                    No sections available.
                </div>
                ) : null}
                {groups.map((group) => (
                  <div className="flex w-full flex-col gap-1.5 pt-1" key={group.label}>
                    <p className="m-0 pl-2 text-[14px] leading-5 font-medium text-settings-text-secondary">
                      {group.label}
                    </p>
                    <div className="flex w-full flex-col gap-1">
                      {group.items.map((item) => {

                        if (!is_parent(item)) return render_link(item);

                        const __key           = `${group.label}/${item.label}`;
                        const __open          = open_parents.has(__key);
                        const __parent_active =
                          item.id === active_id || item.children.some((child) => child.id === active_id);

                        return (

                          <div className="flex w-full flex-col gap-1" key={__key}>
                            <motion.button
                              aria-expanded = {__open}
                              className     = {`relative flex h-9 w-full cursor-pointer items-center gap-2 rounded-[10px] border-0 p-2 text-left text-[16px] leading-6 font-normal outline-none hover:bg-settings-secondary-hover/60 hover:text-settings-text-primary focus-visible:ring-2 focus-visible:ring-[#478af7] ${__parent_active ? "bg-settings-secondary-hover/45 text-settings-text-primary" : "bg-transparent text-settings-text-secondary"}`}
                              onClick={() => {

                                if (item.id) on_navigate(item.id);
                                else if (!__open && item.children[0]) on_navigate(item.children[0].id);
                                toggle_parent(__key);

                              }}
                              type     = "button"
                              whileTap = {{ scale: __reduced_motion ? 1 : 0.985 }}
                            >
                              {render_icon(item.icon, "size-[18px] shrink-0")}
                              <span className="min-w-0 flex-1 truncate">{item.label}</span>
                              <motion.span
                                animate     = {{ rotate: __open ? 0 : -90 }}
                                aria-hidden = "true"
                                className   = "grid size-5 shrink-0 place-items-center"
                                transition  = {{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }}
                              >
                                <__CentralIcon class_name="size-4" icon_name="chevron-down-small" tint />
                              </motion.span>
                            </motion.button>
                            <AnimatePresence initial={false}>
                              {__open ? (
                                <motion.div
                                  animate    = {{ opacity: 1, y: 0 }}
                                  className  = "relative ml-[18px] flex flex-col gap-1 pl-3"
                                  exit       = {{ opacity: 0, y: __reduced_motion ? 0 : -3 }}
                                  initial    = {{ opacity: 0, y: __reduced_motion ? 0 : -3 }}
                                  transition = {{ duration: __reduced_motion ? 0 : 0.16, ease: [0.22, 1, 0.36, 1] }}
                                >
                                  {item.children.map((child, index) => (
                                    <div className="relative pl-1" key={child.id}>
                                      <span
                                        aria-hidden         = "true"
                                        className           = {`pointer-events-none absolute -left-3 w-[14px] rounded-bl-[7px] border-b border-l ${index === 0 ? "-top-1 h-5" : "-top-5 h-9"} ${active_id === child.id ? "border-settings-border-hover" : "border-settings-border"}`}
                                        data-tree-connector = "elbow"
                                      />
                                      {render_link(child, true)}
                                    </div>
                                  ))}
                                </motion.div>
                              ) : null}
                            </AnimatePresence>
                          </div>

                        );

                      })}
                    </div>
                  </div>
                ))}
              </LayoutGroup>
            </motion.nav>
            {!sidebar_collapsed ? (
              <motion.div
                aria-label       = {`Resize ${nav_label}`}
                aria-orientation = "vertical"
                aria-valuemax    = {Math.round(get_sidebar_max(frame.width))}
                aria-valuemin    = {__sidebar_min}
                aria-valuenow    = {Math.round(sidebar_width)}
                className        = "absolute top-0 right-0 bottom-0 z-30 w-[10px] cursor-col-resize touch-none outline-none focus-visible:bg-[#478af7]/20"
                onKeyDown        = {handle_sidebar_key}
                onPointerDown    = {(event) => start_interaction("sidebar", event)}
                role             = "separator"
                tabIndex         = {0}
              >
                <motion.span
                  aria-hidden = "true"
                  className   = {`absolute inset-y-0 right-0 w-px ${interaction_kind === "sidebar" ? "bg-[#478af7]" : "bg-settings-border"}`}
                  transition  = {{ duration: __reduced_motion ? 0 : 0.16, ease: "easeOut" }}
                />
              </motion.div>
            ) : null}
          </motion.div>
          <div className="relative flex min-w-0 flex-1">
            <motion.header
              aria-hidden          = {header_hidden || undefined}
              className            = {`absolute inset-x-0 top-0 z-20 flex h-[70px] touch-none items-center justify-between overflow-hidden bg-settings-full px-8 pt-8 pb-3 ${interaction_kind === "drag" ? "cursor-grabbing" : "cursor-grab"}`}
              data-settings-header = "scroll-aware"
              onPointerDown        = {(event) => start_interaction("drag", event)}
              style={{
                opacity: __reduced_motion ? (header_hidden ? 0 : 1) : __header_opacity,
                pointerEvents: header_hidden ? "none" : "auto",
                y: __reduced_motion ? 0 : __header_y
              }}
            >
              <motion.div
                animate    = {{ x: sidebar_collapsed ? 36 : 0 }}
                className  = "flex min-w-0 items-center"
                transition = {__sidebar_motion}
              >
                <h2 className="m-0 truncate text-[18px] leading-[26px] font-medium tracking-[-0.01em]">{title}</h2>
              </motion.div>
              <motion.button
                aria-label = {close_label}
                className  = "grid size-6 cursor-pointer place-items-center rounded-full border-0 bg-settings-tertiary p-0 text-settings-text-secondary outline-none hover:bg-settings-tertiary-hover hover:text-settings-text-primary focus-visible:ring-2 focus-visible:ring-[#478af7]"
                onClick    = {on_close}
                transition = {{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
                tabIndex   = {header_hidden ? -1 : undefined}
                type       = "button"
                whileTap   = {{ scale: __reduced_motion ? 1 : 0.9 }}
              >
                <__CentralIcon class_name="size-4" icon_name="cross-small" tint />
              </motion.button>
            </motion.header>
            <div className="relative min-h-0 flex-1">
              <AnimatePresence initial={false} mode="wait">
                <motion.div
                  animate              = {{ filter: "blur(0px)", opacity: 1, x: 0 }}
                  className            = {`absolute inset-0 overflow-y-auto px-8 pt-[70px] [scrollbar-color:var(--color-settings-border-hover)_transparent] [scrollbar-width:thin] ${footer ? "pb-24" : "pb-8"}`}
                  data-settings-scroll = "content"
                  exit={{
                    filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
                    opacity: 0,
                    x: __reduced_motion ? 0 : -5
                  }}
                  initial={{
                    filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
                    opacity: 0,
                    x: __reduced_motion ? 0 : 5
                  }}
                  key        = {active_id}
                  onScroll   = {(event) => __scroll_y.set(event.currentTarget.scrollTop)}
                  ref        = {__scroll_ref}
                  transition = {__reduced_motion ? { duration: 0 } : __page_motion}
                >
                  {children}
                </motion.div>
              </AnimatePresence>
              <AnimatePresence initial={false}>
                {footer ? (
                  <motion.div
                    animate   = {{ filter: "blur(0px)", opacity: 1, scale: 1, y: 0 }}
                    className = "pointer-events-none absolute right-8 bottom-8 z-20"
                    exit={{
                      filter: __reduced_motion ? "blur(0px)" : "blur(3px)",
                      opacity: 0,
                      scale: __reduced_motion ? 1 : 0.97,
                      y: __reduced_motion ? 0 : 5
                    }}
                    initial={{
                      filter: __reduced_motion ? "blur(0px)" : "blur(3px)",
                      opacity: 0,
                      scale: __reduced_motion ? 1 : 0.97,
                      y: __reduced_motion ? 0 : 5
                    }}
                    key        = "settings-footer"
                    transition = {{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }}
                  >
                    {footer}
                  </motion.div>
                ) : null}
              </AnimatePresence>
            </div>
          </div>
          <motion.button
            aria-label    = {`Resize ${dialog_label}`}
            className     = "absolute right-0 bottom-0 z-40 size-7 cursor-nwse-resize touch-none border-0 bg-transparent p-0 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#478af7]"
            onKeyDown     = {handle_frame_key}
            onPointerDown = {(event) => start_interaction("frame", event)}
            type          = "button"
          >
            <span
              aria-hidden = "true"
              className   = "absolute right-1.5 bottom-1.5 size-2.5 rounded-br-[7px] border-r border-b border-settings-border-hover"
            />
            <span
              aria-hidden = "true"
              className   = "absolute right-1.5 bottom-1.5 size-4 rounded-br-[10px] border-r border-b border-settings-border"
            />
          </motion.button>
        </motion.div>
        {side_frame ? (
          <motion.aside
            animate       = {{ filter: "blur(0px)", height: frame.height, opacity: 1, scale: 1, width: __side_width }}
            aria-label    = {side_frame.label}
            className     = "relative shrink-0 origin-center overflow-hidden rounded-3xl bg-settings-full text-settings-text-primary shadow-[0_1px_2px_rgba(0,0,0,0.18)]"
            data-v2-frame = {side_frame.id}
            exit={{
              filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
              opacity: 0,
              scale: __reduced_motion ? 1 : 0.96
            }}
            id={side_frame.id}
            initial={{
              filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
              height: frame.height,
              opacity: 0,
              scale: __reduced_motion ? 1 : 0.96,
              width: __side_width
            }}
            transition={__frame_motion}
          />
        ) : null}
      </motion.div>
    </motion.section>

  );

}

/**begin settings group */
export function __settings_group({ action, children, label }: settings_group_props) {

  return (

    <section className="flex w-full flex-col gap-2">
      <div className="flex items-center justify-between gap-3 px-3">
        <div>
          <p className="m-0 text-[13px] leading-[18px] font-medium text-settings-text-secondary">{label}</p>
        </div>
        {action}
      </div>
      {children}
    </section>

  );

}

/**begin settings card */
export function __settings_card({ children }: { children: ReactNode }) {

  return <div className="flex w-full flex-col overflow-hidden rounded-2xl bg-settings-secondary pl-3">{children}</div>;

}

/**begin settings row */
export function __settings_row({ children, description, label, tooltip }: settings_row_props) {

  return (

    <div
      className = "flex min-h-[52px] w-full items-center justify-between gap-4 border-b border-settings-separator py-2.5 pr-2.5 last:border-b-0"
      title     = {tooltip ?? description}
    >
      <div className="min-w-0 flex-1">
        <p className="m-0 truncate text-[14px] leading-5 font-normal text-settings-text-primary">{label}</p>
        {description && (
          <p className="m-0 max-w-[404px] truncate text-[13px] leading-[18px] text-settings-text-secondary">
            {description}
          </p>
        )}
      </div>
      <div className="shrink-0">{children}</div>
    </div>

  );

}
