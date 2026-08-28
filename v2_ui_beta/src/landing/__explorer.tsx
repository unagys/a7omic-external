import {
  RiArrowDownSLine,
  RiArrowRightSLine,
  RiBox3Line,
  RiCameraLine,
  RiChat3Line,
  RiCloseLine,
  RiCodeBoxLine,
  RiCodeSSlashLine,
  RiDatabase2Line,
  RiEarthLine,
  RiBriefcaseLine,
  RiContractUpDownLine,
  RiExpandUpDownLine,
  RiFileCopy2Line,
  RiFileCopyLine,
  RiFolderLine,
  RiGroupLine,
  RiHardDrive2Line,
  RiLandscapeLine,
  RiLayoutGridLine,
  RiLightbulbFlashLine,
  RiMapPinLine,
  RiMore2Line,
  RiNetworkLine,
  RiPaletteLine,
  RiRouteLine,
  RiSearchLine,
  RiServerLine,
  RiShareForwardLine,
  RiShapeLine,
  RiTeamLine,
  RiText,
  RiUser3Line,
  RiUserSettingsLine,
  RiVolumeUpLine,
  RiWindowLine,
  type RemixiconComponentType,
} from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useMemo, useRef, useState, type KeyboardEvent as react_keyboard_event, type PointerEvent as react_pointer_event, type ReactNode as react_node, type RefObject as react_ref_object } from "react";
import { createPortal } from "react-dom";

import { has_backend, invoke_backend } from "../lib/__bridge";
import {
  __explorer_nodes,
  filter_explorer_nodes,
  find_explorer_node,
  find_explorer_parent,
  find_explorer_path,
  get_explorer_kind,
  type explorer_kind,
  type explorer_node,
  type explorer_property,
  type explorer_state,
} from "../lib/__explorer";

type explorer_props = {

  on_close: () => void;

};

type tree_node_props = {

  depth: number;
  expanded: ReadonlySet<string>;
  force_open: boolean;
  node: explorer_node;
  on_context_menu: (node: explorer_node, point: context_point) => void;
  on_select: (node: explorer_node) => void;
  on_toggle: (id: string) => void;
  selected_id: string;

};

type context_point = {

  x: number;
  y: number;

};

type context_menu_state = context_point & {

  node: explorer_node;
  submenu_side: "left" | "right";

};

type context_menu_props = {

  expanded: boolean;
  menu: context_menu_state;
  menu_ref: react_ref_object<HTMLDivElement | null>;
  on_close: () => void;
  on_copy: (value: string) => void;
  on_toggle: (id: string) => void;
  path: string;

};

type context_item_props = {

  children?: react_node;
  icon: RemixiconComponentType;
  label: string;
  on_click: () => void;
  shortcut?: string;

};

type frame_state = {

  height: number;
  width: number;
  x: number;
  y: number;

};

type frame_interaction = {

  frame: frame_state;
  kind: "drag" | "frame" | "panels";
  pointer_x: number;
  pointer_y: number;
  properties_height: number;

};

const __ease = [0.22, 1, 0.36, 1] as const;
const __frame_default_height = 614;
const __frame_default_width  = 560;
const __frame_min_height     = 420;
const __frame_min_width      = 440;
const __frame_padding        = 16;
const __properties_default   = 210;
const __properties_min       = 130;
const __properties_offset    = 258;
const __context_width        = 210;
const __context_height       = 136;
const __context_submenu      = 210;
const __context_gap          = 6;
const __context_padding      = 12;

const __indent = [

  "pl-2",
  "pl-7",
  "pl-12",
  "pl-[68px]",
  "pl-[92px]",

] as const;

const __kind_icons: Record<explorer_kind, RemixiconComponentType> = {

  camera: RiCameraLine,
  folder: RiFolderLine,
  model: RiBox3Line,
  part: RiShapeLine,
  player: RiUser3Line,
  script: RiCodeBoxLine,
  service: RiServerLine,
  terrain: RiLandscapeLine,

};

const __kind_tones: Record<explorer_kind, string> = {

  camera: "text-[#d9dde5]",
  folder: "text-[#e8bd58]",
  model: "text-[#55aafa]",
  part: "text-[#b6bcc8]",
  player: "text-[#67d08a]",
  script: "text-[#70d7b1]",
  service: "text-[#78a4fb]",
  terrain: "text-[#48bf83]",

};

const __class_icons: Partial<Record<string, RemixiconComponentType>> = {

  Camera: RiCameraLine,
  Folder: RiFolderLine,
  Frame: RiLayoutGridLine,
  Lighting: RiLightbulbFlashLine,
  MaterialService: RiPaletteLine,
  Model: RiBox3Line,
  NetworkClient: RiNetworkLine,
  Part: RiShapeLine,
  Player: RiUser3Line,
  Players: RiGroupLine,
  ReplicatedFirst: RiShareForwardLine,
  ReplicatedStorage: RiDatabase2Line,
  ScreenGui: RiWindowLine,
  Script: RiCodeBoxLine,
  ServerScriptService: RiCodeSSlashLine,
  ServerStorage: RiHardDrive2Line,
  SoundService: RiVolumeUpLine,
  SpawnLocation: RiMapPinLine,
  StarterGui: RiWindowLine,
  StarterPack: RiBriefcaseLine,
  StarterPlayer: RiUserSettingsLine,
  Teams: RiTeamLine,
  Terrain: RiLandscapeLine,
  TextChatService: RiChat3Line,
  Workspace: RiEarthLine,

};

const __class_tones: Partial<Record<string, string>> = {

  Lighting: "text-[#f0cf68]",
  MaterialService: "text-[#dc82e6]",
  NetworkClient: "text-[#62b8d8]",
  Players: "text-[#67d08a]",
  ReplicatedFirst: "text-[#789af7]",
  ReplicatedStorage: "text-[#e8bd58]",
  ServerScriptService: "text-[#70d7b1]",
  ServerStorage: "text-[#b68bea]",
  SoundService: "text-[#df8fb0]",
  SpawnLocation: "text-[#ee8d67]",
  StarterGui: "text-[#62b8e8]",
  StarterPack: "text-[#e4a863]",
  StarterPlayer: "text-[#67d08a]",
  Teams: "text-[#ef8d93]",
  TextChatService: "text-[#82b0ef]",
  Workspace: "text-[#78a4fb]",

};

function clamp(value: number, min: number, max: number) {

  return Math.min(Math.max(value, min), Math.max(min, max));

}

function constrain_frame(frame: frame_state) {

  const __max_width  = Math.max(320, window.innerWidth - __frame_padding * 2);
  const __max_height = Math.max(280, window.innerHeight - __frame_padding * 2);
  const __min_width  = Math.min(__frame_min_width, __max_width);
  const __min_height = Math.min(__frame_min_height, __max_height);
  const __width      = clamp(frame.width, __min_width, __max_width);
  const __height     = clamp(frame.height, __min_height, __max_height);
  const __max_x      = Math.max(0, (window.innerWidth - __width) / 2 - __frame_padding);
  const __max_y      = Math.max(0, (window.innerHeight - __height) / 2 - __frame_padding);

  return {

    height: __height,
    width: __width,
    x: clamp(frame.x, -__max_x, __max_x),
    y: clamp(frame.y, -__max_y, __max_y),

  };

}

function get_initial_frame() {

  return constrain_frame({

    height: __frame_default_height,
    width: __frame_default_width,
    x: 0,
    y: 0,

  });

}

function resize_frame(frame: frame_state, width_delta: number, height_delta: number) {

  const __left       = (window.innerWidth - frame.width) / 2 + frame.x;
  const __top        = (window.innerHeight - frame.height) / 2 + frame.y;
  const __max_width  = Math.max(320, window.innerWidth - __frame_padding - __left);
  const __max_height = Math.max(280, window.innerHeight - __frame_padding - __top);
  const __min_width  = Math.min(__frame_min_width, __max_width);
  const __min_height = Math.min(__frame_min_height, __max_height);
  const __width      = clamp(frame.width + width_delta, __min_width, __max_width);
  const __height     = clamp(frame.height + height_delta, __min_height, __max_height);

  return constrain_frame({

    height: __height,
    width: __width,
    x: __left - (window.innerWidth - __width) / 2,
    y: __top - (window.innerHeight - __height) / 2,

  });

}

function get_context_position(point: context_point): Omit<context_menu_state, "node"> {

  const __x = clamp(point.x, __context_padding, window.innerWidth - __context_width - __context_padding);
  const __y = clamp(point.y, __context_padding, window.innerHeight - __context_height - __context_padding);
  const __submenu_right = __x + __context_width + __context_gap + __context_submenu <= window.innerWidth - __context_padding;

  return {

    submenu_side: __submenu_right ? "right" : "left",
    x: __x,
    y: __y,

  };

}

async function write_clipboard(value: string) {

  try {

    await navigator.clipboard.writeText(value);

  } catch {

    return;

  }

}

/**begin explorer */
export function __Explorer({ on_close }: explorer_props) {

  const __backend                                   = has_backend();
  const [expanded, set_expanded]                    = useState<ReadonlySet<string>>(() => new Set(["workspace", "replicated-storage", "starter-gui", "starter-gui/sirius"]));
  const [query, set_query]                          = useState("");
  const [nodes, set_nodes]                          = useState<readonly explorer_node[]>(() => __backend ? [] : __explorer_nodes);
  const [selected_id, set_selected_id]              = useState<string | null>(() => __backend ? null : __explorer_nodes[0]!.id);
  const [properties, set_properties]                = useState<readonly explorer_property[]>([]);
  const [sync_error, set_sync_error]                = useState<string | null>(null);
  const [syncing, set_syncing]                      = useState(__backend);
  const [closed_categories, set_closed_categories] = useState<ReadonlySet<string>>(() => new Set());
  const [frame, set_frame]                          = useState<frame_state>(get_initial_frame);
  const [properties_height, set_properties_height]  = useState(__properties_default);
  const [interaction_kind, set_interaction_kind]    = useState<frame_interaction["kind"] | null>(null);
  const [context_menu, set_context_menu]            = useState<context_menu_state | null>(null);
  const selected                                    = find_explorer_node(nodes, selected_id ?? "") ?? nodes[0] ?? __explorer_nodes[0]!;
  const __filtered                                  = useMemo(() => filter_explorer_nodes(nodes, query), [nodes, query]);
  const __parent                                    = find_explorer_parent(nodes, selected.id);
  const __context_path                              = context_menu ? find_explorer_path(nodes, context_menu.node.id) : "";
  const __shown_properties                          = useMemo(
    () => properties.length > 0 || __backend ? properties : get_preview_properties(selected, __parent),
    [__backend, __parent, properties, selected],
  );
  const __property_groups                           = useMemo(() => group_properties(__shown_properties), [__shown_properties]);
  const __reduced_motion                            = useReducedMotion();
  const __search_ref                                = useRef<HTMLInputElement>(null);
  const __menu_ref                                  = useRef<HTMLDivElement>(null);
  const __interaction_ref                           = useRef<frame_interaction | null>(null);
  const __frame_motion                              = interaction_kind !== null || __reduced_motion ? { duration: 0 } : { duration: 0.22, ease: __ease };
  const __properties_motion                         = interaction_kind === "panels" || __reduced_motion ? { duration: 0 } : { duration: 0.18, ease: __ease };

  useEffect(() => {

    __search_ref.current?.focus();

  }, []);

  useEffect(() => {

    if (!__backend) return;

    let __cancelled = false;
    let __timer     = 0;

    async function sync_explorer() {

      try {

        const __state = await invoke_backend<explorer_state>("get_v2_explorer_state", {

          request: {

            expanded_ids: [...expanded],
            query,
            selected_id,

          },

        });

        if (__cancelled) return;

        set_nodes(__state.nodes);
        set_properties(__state.properties);
        set_syncing(false);
        set_sync_error(__state.errors[0] ?? (__state.truncated ? "Explorer results were truncated." : null));
        set_expanded((current) => {

          if (__state.nodes.some((node) => current.has(node.id))) return current;

          const __workspace = __state.nodes.find((node) => node.class_name === "Workspace" && (node.child_count ?? 0) > 0);

          return __workspace ? new Set([__workspace.id]) : current;

        });

        const __next_id = __state.selected_id ?? __state.nodes[0]?.id;

        if (__next_id) set_selected_id(__next_id);

      } catch (error) {

        if (__cancelled) return;
        set_syncing(false);
        set_sync_error(error instanceof Error ? error.message : "Explorer is unavailable.");

      } finally {

        if (!__cancelled && typeof window !== "undefined") __timer = window.setTimeout(sync_explorer, 750);

      }

    }

    __timer = window.setTimeout(sync_explorer, query ? 140 : 0);

    return () => {

      __cancelled = true;
      window.clearTimeout(__timer);

    };

  }, [__backend, expanded, query, selected_id]);

  useEffect(() => {

    function handle_context_key(event: KeyboardEvent) {

      if (context_menu && (event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "c") {

        event.preventDefault();
        copy_context_value(context_menu.node.name);
        return;

      }

      if (event.key !== "Escape") return;

      event.preventDefault();

      if (context_menu) {
        set_context_menu(null);
        return;
      }

      on_close();

    }

    window.addEventListener("keydown", handle_context_key);

    return () => window.removeEventListener("keydown", handle_context_key);

  }, [context_menu, on_close]);

  useEffect(() => {

    if (!context_menu) return;

    function close_context_menu(event: PointerEvent) {

      if (__menu_ref.current?.contains(event.target as Node)) return;

      set_context_menu(null);

    }

    function close_context_menu_on_layout() {

      set_context_menu(null);

    }

    document.addEventListener("pointerdown", close_context_menu);
    document.addEventListener("scroll", close_context_menu_on_layout, true);
    window.addEventListener("resize", close_context_menu_on_layout);

    return () => {

      document.removeEventListener("pointerdown", close_context_menu);
      document.removeEventListener("scroll", close_context_menu_on_layout, true);
      window.removeEventListener("resize", close_context_menu_on_layout);

    };

  }, [context_menu]);

  useEffect(() => {

    function handle_pointer_move(event: PointerEvent) {

      const __interaction = __interaction_ref.current;

      if (!__interaction) return;
      event.preventDefault();

      const __delta_x = event.clientX - __interaction.pointer_x;
      const __delta_y = event.clientY - __interaction.pointer_y;

      if (__interaction.kind === "drag") {
        set_frame(constrain_frame({

          ...__interaction.frame,
          x: __interaction.frame.x + __delta_x,
          y: __interaction.frame.y + __delta_y,

        }));
        return;
      }

      if (__interaction.kind === "frame") {
        set_frame(resize_frame(__interaction.frame, __delta_x, __delta_y));
        return;
      }

      set_properties_height(clamp(
        __interaction.properties_height - __delta_y,
        __properties_min,
        Math.max(__properties_min, __interaction.frame.height - __properties_offset),
      ));

    }

    function handle_pointer_end() {

      if (!__interaction_ref.current) return;

      __interaction_ref.current = null;
      set_interaction_kind(null);

    }

    function handle_window_resize() {

      set_frame((current) => constrain_frame(current));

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

  }, []);

  useEffect(() => {

    set_properties_height((current) => clamp(
      current,
      __properties_min,
      Math.max(__properties_min, frame.height - __properties_offset),
    ));

  }, [frame.height]);

  function start_interaction(kind: frame_interaction["kind"], event: react_pointer_event<HTMLElement>) {

    if (event.button !== 0) return;

    const __target = event.target as HTMLElement;

    if (kind === "drag" && __target.closest("button, input")) return;

    event.preventDefault();
    event.stopPropagation();
    set_context_menu(null);
    event.currentTarget.setPointerCapture(event.pointerId);
    __interaction_ref.current = {

      frame,
      kind,
      pointer_x: event.clientX,
      pointer_y: event.clientY,
      properties_height,

    };
    set_interaction_kind(kind);

  }

  function handle_resize_key(event: react_keyboard_event<HTMLButtonElement>) {

    const __width_delta  = event.key === "ArrowLeft" ? -16 : event.key === "ArrowRight" ? 16 : 0;
    const __height_delta = event.key === "ArrowUp" ? -16 : event.key === "ArrowDown" ? 16 : 0;

    if (__width_delta === 0 && __height_delta === 0) return;

    event.preventDefault();
    set_frame((current) => resize_frame(current, __width_delta, __height_delta));

  }

  function handle_panels_key(event: react_keyboard_event<HTMLDivElement>) {

    const __delta = event.key === "ArrowUp" ? 12 : event.key === "ArrowDown" ? -12 : 0;

    if (__delta === 0) return;

    event.preventDefault();
    set_properties_height((current) => clamp(
      current + __delta,
      __properties_min,
      Math.max(__properties_min, frame.height - __properties_offset),
    ));

  }

  function toggle_node(id: string) {

    set_expanded((current) => {

      const __next = new Set(current);

      if (__next.has(id)) __next.delete(id);
      else __next.add(id);

      return __next;

    });

  }

  function toggle_category(category: string) {

    set_closed_categories((current) => {

      const __next = new Set(current);

      if (__next.has(category)) __next.delete(category);
      else __next.add(category);

      return __next;

    });

  }

  function open_context_menu(node: explorer_node, point: context_point) {

    set_selected_id(node.id);
    set_context_menu({

      ...get_context_position(point),
      node,

    });

  }

  function copy_context_value(value: string) {

    void write_clipboard(value);
    set_context_menu(null);

  }

  return (

    <motion.section
      animate={{ opacity: 1 }}
      aria-label="Explorer overlay"
      className={`absolute inset-0 z-30 flex items-center justify-center p-4 ${interaction_kind ? "select-none" : ""}`}
      exit={{ opacity: 0 }}
      initial={{ opacity: 0 }}
      transition={{ duration: __reduced_motion ? 0 : 0.18, ease: "easeOut" }}
    >
      <motion.button aria-label="Close explorer" className="absolute inset-0 cursor-default border-0 bg-black/70" onClick={on_close} type="button" />
      <motion.div
        animate={{ filter: "blur(0px)", height: frame.height, opacity: 1, scale: 1, width: frame.width, x: frame.x, y: frame.y }}
        aria-label="Explorer"
        aria-modal="true"
        className="relative flex origin-center flex-col overflow-hidden rounded-3xl bg-settings-full text-settings-text-primary shadow-[0_1px_2px_rgba(0,0,0,0.18)] outline-none"
        data-v2-frame="explorer"
        exit={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, scale: __reduced_motion ? 1 : 0.96 }}
        initial={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", height: frame.height, opacity: 0, scale: __reduced_motion ? 1 : 0.96, width: frame.width, x: frame.x, y: frame.y }}
        role="dialog"
        transition={__frame_motion}
      >
        <header
          className={`flex h-14 shrink-0 touch-none items-center justify-between border-b border-settings-separator px-4 ${interaction_kind === "drag" ? "cursor-grabbing" : "cursor-grab"}`}
          onPointerDown={(event) => start_interaction("drag", event)}
        >
          <span className="flex items-center gap-2.5">
            <RiEarthLine aria-hidden="true" className="size-[19px] text-[#78a4fb]" />
            <span className="text-[18px] leading-[22px] font-medium tracking-[-0.01em]">Explorer</span>
          </span>
          <span className="flex items-center">
            <motion.button aria-label="Close explorer" className="grid size-8 cursor-pointer place-items-center border-0 bg-transparent p-0 text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]" onClick={on_close} type="button" whileHover={{ color: "lab(98.26% 0 0)" }} whileTap={{ scale: __reduced_motion ? 1 : 0.9 }}><RiCloseLine aria-hidden="true" className="size-5" /></motion.button>
          </span>
        </header>
        <div className="flex h-[52px] shrink-0 items-center gap-2 px-3">
          <label className="relative min-w-0 flex-1">
            <RiSearchLine aria-hidden="true" className="pointer-events-none absolute top-1/2 left-3 size-[18px] -translate-y-1/2 text-settings-text-tertiary" />
            <input aria-label="Search explorer" className="h-9 w-full rounded-full border border-settings-border bg-settings-tertiary pl-9 text-[14px] leading-5 text-settings-text-primary outline-none placeholder:text-settings-text-tertiary focus:border-[#5790f7] focus:ring-2 focus:ring-[#478af7]/30" onChange={(event) => set_query(event.target.value)} placeholder="Search instances" ref={__search_ref} value={query} />
          </label>
          <motion.button
            aria-label="Explorer actions"
            className="grid size-9 cursor-pointer place-items-center rounded-full border border-settings-border bg-settings-tertiary text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]"
            disabled={__backend && nodes.length === 0}
            onClick={(event) => {

              const __rect = event.currentTarget.getBoundingClientRect();

              open_context_menu(selected, { x: __rect.right - __context_width, y: __rect.bottom + 4 });

            }}
            type="button"
            whileHover={{ backgroundColor: "lab(31% 0 0)", color: "lab(98.26% 0 0)" }}
            whileTap={{ scale: __reduced_motion ? 1 : 0.94 }}
          >
            <RiMore2Line aria-hidden="true" className="size-[18px]" />
          </motion.button>
        </div>
        <div className="flex min-h-0 flex-1 flex-col p-2.5 pt-1.5">
          <div className="min-h-0 w-full flex-1 overflow-y-auto rounded-2xl bg-settings-primary py-1.5 [scrollbar-color:lab(48.496%_0_0)_transparent] [scrollbar-width:thin]">
            {__filtered.length > 0 ? __filtered.map((node) => (

              <__TreeNode
                depth={0}
                expanded={expanded}
                force_open={query.trim().length > 0}
                key={node.id}
                node={node}
                on_context_menu={open_context_menu}
                on_select={(next) => set_selected_id(next.id)}
                on_toggle={toggle_node}
                selected_id={selected.id}
              />

            )) : (

              <div className="grid h-full min-h-28 place-items-center px-6 text-center text-[14px] leading-5 text-settings-text-tertiary">{syncing ? "Loading instances..." : sync_error ?? "No matching instances"}</div>

            )}
          </div>
          <div
            aria-label="Resize Explorer and Properties"
            aria-orientation="horizontal"
            aria-valuemax={Math.round(Math.max(__properties_min, frame.height - __properties_offset))}
            aria-valuemin={__properties_min}
            aria-valuenow={Math.round(properties_height)}
            className="relative h-2.5 w-full shrink-0 cursor-row-resize touch-none outline-none"
            onKeyDown={handle_panels_key}
            onPointerDown={(event) => start_interaction("panels", event)}
            role="separator"
            tabIndex={0}
          >
          </div>
          <motion.section
            animate={{ height: properties_height }}
            aria-label="Properties"
            className="flex w-full shrink-0 flex-col overflow-hidden rounded-2xl bg-settings-primary ring-1 ring-inset ring-settings-separator"
            transition={__properties_motion}
          >
            <header className="shrink-0 border-b border-settings-separator px-3 py-3">
              <span className="block text-[16px] leading-6 font-medium">Properties</span>
            </header>
            <div className="min-h-0 flex-1 overflow-y-auto [scrollbar-width:thin]">
              {__property_groups.map((group) => {

                const __open = !closed_categories.has(group.category);

                return (

                  <div key={group.category}>
                    <motion.button
                      aria-expanded={__open}
                      className={`flex h-8 w-full cursor-pointer items-center gap-1.5 border-0 bg-settings-primary px-3 text-left text-[13px] leading-[18px] font-semibold text-settings-text-secondary outline-none hover:text-settings-text-primary focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#478af7] ${__open ? "border-b border-settings-separator" : ""}`}
                      onClick={() => toggle_category(group.category)}
                      type="button"
                      whileTap={{ scale: __reduced_motion ? 1 : 0.995 }}
                    >
                      <motion.span animate={{ rotate: __open ? 0 : -90 }} aria-hidden="true" className="grid size-4 place-items-center" transition={{ duration: __reduced_motion ? 0 : 0.16, ease: __ease }}><RiArrowDownSLine className="size-4" /></motion.span>
                      {group.category}
                    </motion.button>
                    <AnimatePresence initial={false}>
                      {__open ? (

                        <motion.div animate={{ height: "auto", opacity: 1 }} className="overflow-hidden" exit={{ height: 0, opacity: 0 }} initial={{ height: 0, opacity: 0 }} transition={{ duration: __reduced_motion ? 0 : 0.18, ease: __ease }}>
                          {group.properties.map((property) => <__Property key={`${group.category}-${property.name}`} label={property.name} readable={property.readable} value={property.value} />)}
                        </motion.div>

                      ) : null}
                    </AnimatePresence>
                  </div>

                );

              })}
              {__property_groups.length === 0 && <div className="grid min-h-20 place-items-center px-5 text-center text-[13px] text-settings-text-tertiary">{sync_error ?? "Waiting for properties..."}</div>}
            </div>
          </motion.section>
        </div>
        <motion.button
          aria-label="Resize Explorer"
          className="absolute right-0 bottom-0 z-40 size-7 cursor-nwse-resize touch-none border-0 bg-transparent p-0 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#478af7]"
          onKeyDown={handle_resize_key}
          onPointerDown={(event) => start_interaction("frame", event)}
          type="button"
        >
          <span aria-hidden="true" className="absolute right-1.5 bottom-1.5 size-2.5 rounded-br-[7px] border-r border-b border-white/35" />
          <span aria-hidden="true" className="absolute right-1.5 bottom-1.5 size-4 rounded-br-[10px] border-r border-b border-white/12" />
        </motion.button>
      </motion.div>
      {createPortal(

        <AnimatePresence>
          {context_menu ? (

            <__ExplorerContextMenu
              expanded={expanded.has(context_menu.node.id)}
              key={`${context_menu.node.id}-${context_menu.x}-${context_menu.y}`}
              menu={context_menu}
              menu_ref={__menu_ref}
              on_close={() => set_context_menu(null)}
              on_copy={copy_context_value}
              on_toggle={toggle_node}
              path={__context_path}
            />

          ) : null}
        </AnimatePresence>,
        document.body,

      )}
    </motion.section>

  );

}

function __TreeNode({ depth, expanded, force_open, node, on_context_menu, on_select, on_toggle, selected_id }: tree_node_props) {

  const __kind           = node.kind ?? get_explorer_kind(node.class_name);
  const __Icon           = __class_icons[node.class_name] ?? __kind_icons[__kind];
  const __icon_tone      = __class_tones[node.class_name] ?? __kind_tones[__kind];
  const __children       = node.children ?? [];
  const __child_count    = node.child_count ?? __children.length;
  const __has_children   = __child_count > 0;
  const __open           = force_open || expanded.has(node.id) || find_explorer_node(__children, selected_id) !== null;
  const __selected       = selected_id === node.id;
  const __indent_class   = __indent[Math.min(depth, __indent.length - 1)];
  const __reduced_motion = useReducedMotion();

  return (

    <div>
      <motion.button
        aria-expanded={__has_children ? __open : undefined}
        aria-label={node.name}
        aria-selected={__selected}
        className={`flex h-8 w-full cursor-pointer items-center gap-1.5 border-0 pr-3 text-left text-[15px] leading-5 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#478af7] ${__indent_class} ${__selected ? "bg-settings-secondary-hover text-settings-text-primary" : "bg-transparent text-settings-text-secondary"}`}
        onClick={() => on_select(node)}
        onContextMenu={(event) => {

          event.preventDefault();
          event.stopPropagation();
          on_context_menu(node, { x: event.clientX, y: event.clientY });

        }}
        onDoubleClick={() => {

          if (__has_children) on_toggle(node.id);

        }}
        onKeyDown={(event) => {

          if (event.key !== "ContextMenu" && !(event.shiftKey && event.key === "F10")) return;

          const __rect = event.currentTarget.getBoundingClientRect();

          event.preventDefault();
          on_context_menu(node, { x: __rect.left + 24, y: __rect.bottom });

        }}
        type="button"
        whileHover={{ backgroundColor: __selected ? "lab(27.036% 0 0)" : "color-mix(in srgb, lab(27.036% 0 0) 56%, transparent)", color: "lab(98.26% 0 0)" }}
      >
        <span
          aria-hidden="true"
          className={`grid size-4 shrink-0 place-items-center ${__has_children ? "text-settings-text-secondary" : "text-transparent"}`}
          onClick={(event) => {

            event.preventDefault();
            event.stopPropagation();
            if (__has_children) on_toggle(node.id);

          }}
        >
          {__open ? <RiArrowDownSLine className="size-4" /> : <RiArrowRightSLine className="size-4" />}
        </span>
        <__Icon aria-hidden="true" className={`size-[18px] shrink-0 ${__icon_tone}`} />
        <span className="min-w-0 flex-1 truncate">{node.name}</span>
        {__has_children && <span className="text-[12px] tabular-nums text-settings-text-tertiary">{__child_count}</span>}
      </motion.button>
      <AnimatePresence initial={false}>
        {__has_children && __open ? (

          <motion.div animate={{ height: "auto", opacity: 1 }} exit={{ height: 0, opacity: 0 }} initial={{ height: 0, opacity: 0 }} transition={{ duration: __reduced_motion ? 0 : 0.18, ease: __ease }}>
            {__children.map((child) => (

              <__TreeNode
                depth={depth + 1}
                expanded={expanded}
                force_open={force_open}
                key={child.id}
                node={child}
                on_context_menu={on_context_menu}
                on_select={on_select}
                on_toggle={on_toggle}
                selected_id={selected_id}
              />

            ))}
          </motion.div>

        ) : null}
      </AnimatePresence>
    </div>

  );

}

function __ExplorerContextMenu({ expanded, menu, menu_ref, on_close, on_copy, on_toggle, path }: context_menu_props) {

  const [copy_as_open, set_copy_as_open] = useState(false);
  const __reduced_motion                 = useReducedMotion();
  const __has_children                  = (menu.node.child_count ?? menu.node.children?.length ?? 0) > 0;
  const __submenu_position              = menu.submenu_side === "right" ? "left-[calc(100%+6px)]" : "right-[calc(100%+6px)]";
  const __submenu_origin                = menu.submenu_side === "right" ? "origin-top-left" : "origin-top-right";

  useEffect(() => {

    menu_ref.current?.querySelector<HTMLButtonElement>("button")?.focus();

  }, [menu_ref]);

  return (

    <motion.div
      animate={{ filter: "blur(0px)", opacity: 1, scale: 1, x: menu.x, y: menu.y }}
      aria-label={`${menu.node.name} context menu`}
      className="fixed top-0 left-0 z-[140] w-[210px] origin-top-left rounded-[18px] border border-white/10 bg-[#17181c] p-1.5 text-white shadow-[0_1px_1px_rgba(0,0,0,0.22),0_12px_32px_rgba(0,0,0,0.46)]"
      data-v2-frame="explorer-menu"
      exit={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, scale: __reduced_motion ? 1 : 0.99, x: menu.x, y: menu.y }}
      initial={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, scale: __reduced_motion ? 1 : 0.97, x: menu.x, y: menu.y }}
      onContextMenu={(event) => event.preventDefault()}
      onPointerDown={(event) => event.stopPropagation()}
      ref={menu_ref}
      role="menu"
      transition={{ duration: __reduced_motion ? 0 : 0.18, ease: __ease }}
    >
      <div className="flex flex-col gap-0.5">
        <__ContextItem icon={RiFileCopyLine} label="Copy" on_click={() => on_copy(menu.node.name)} shortcut="⌘ C" />
        <div className="relative" onMouseEnter={() => set_copy_as_open(true)} onMouseLeave={() => set_copy_as_open(false)}>
          <motion.button
            aria-expanded={copy_as_open}
            className="flex h-9 w-full cursor-pointer items-center justify-between rounded-[12px] border-0 bg-transparent px-3 text-left text-[14px] leading-5 font-medium tracking-[-0.01em] text-white outline-none focus-visible:bg-[#30323a]"
            onClick={() => set_copy_as_open((current) => !current)}
            onFocus={() => set_copy_as_open(true)}
            role="menuitem"
            type="button"
            whileHover={{ backgroundColor: "rgba(48,50,58,1)" }}
          >
            <span className="flex min-w-0 items-center gap-3">
              <RiFileCopy2Line aria-hidden="true" className="size-[17px] shrink-0 text-[#a7a8b3]" />
              <span className="truncate">Copy As</span>
            </span>
            <RiArrowRightSLine aria-hidden="true" className="size-4 shrink-0 text-[#a7a8b3]" />
          </motion.button>
          <AnimatePresence>
            {copy_as_open ? (

              <motion.div
                animate={{ filter: "blur(0px)", opacity: 1, scale: 1, x: 0 }}
                aria-label="Copy options"
                className={`absolute top-0 z-[141] w-[210px] rounded-[18px] border border-white/10 bg-[#17181c] p-1.5 shadow-[0_1px_1px_rgba(0,0,0,0.22),0_12px_32px_rgba(0,0,0,0.46)] ${__submenu_position} ${__submenu_origin}`}
                data-v2-frame="explorer-submenu"
                exit={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, scale: __reduced_motion ? 1 : 0.99, x: menu.submenu_side === "right" ? -2 : 2 }}
                initial={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, scale: __reduced_motion ? 1 : 0.97, x: menu.submenu_side === "right" ? -2 : 2 }}
                role="menu"
                transition={{ duration: __reduced_motion ? 0 : 0.15, ease: __ease }}
              >
                <div className="flex flex-col gap-0.5">
                  <__ContextItem icon={RiText} label="Copy Name" on_click={() => on_copy(menu.node.name)} />
                  <__ContextItem icon={RiRouteLine} label="Copy Path" on_click={() => on_copy(path)} />
                  <__ContextItem icon={RiCodeBoxLine} label="Copy Class Name" on_click={() => on_copy(menu.node.class_name)} />
                </div>
              </motion.div>

            ) : null}
          </AnimatePresence>
        </div>
        {__has_children ? (

          <>
            <div aria-hidden="true" className="mx-1.5 my-1 h-px bg-white/8" />
            <__ContextItem
              icon={expanded ? RiContractUpDownLine : RiExpandUpDownLine}
              label={expanded ? "Collapse" : "Expand"}
              on_click={() => {

                on_toggle(menu.node.id);
                on_close();

              }}
            />
          </>

        ) : null}
      </div>
    </motion.div>

  );

}

function __ContextItem({ children, icon: __Icon, label, on_click, shortcut }: context_item_props) {

  const __reduced_motion = useReducedMotion();

  return (

    <motion.button
      className="flex h-9 w-full cursor-pointer items-center justify-between rounded-[12px] border-0 bg-transparent px-3 text-left text-[14px] leading-5 font-medium tracking-[-0.01em] text-white outline-none focus-visible:bg-[#30323a]"
      onClick={on_click}
      role="menuitem"
      transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
      type="button"
      whileHover={{ backgroundColor: "rgba(48,50,58,1)" }}
      whileTap={{ scale: __reduced_motion ? 1 : 0.99 }}
    >
      <span className="flex min-w-0 items-center gap-3">
        <__Icon aria-hidden="true" className="size-[17px] shrink-0 text-[#a7a8b3]" />
        <span className="truncate">{label}</span>
      </span>
      {children ?? (shortcut ? <span className="shrink-0 text-[15px] leading-5 font-medium tracking-[0.02em] text-[#a7a8b3]">{shortcut}</span> : null)}
    </motion.button>

  );

}

function group_properties(properties: readonly explorer_property[]) {

  const __groups = new Map<string, explorer_property[]>();

  for (const property of properties) {

    const __group = __groups.get(property.category) ?? [];

    __group.push(property);
    __groups.set(property.category, __group);

  }

  return [...__groups].map(([category, grouped]) => ({ category, properties: grouped }));

}

function get_preview_properties(node: explorer_node, parent: string): readonly explorer_property[] {

  return [

    { category: "Data", name: "Name", readable: true, value: node.name, value_type: "string" },
    { category: "Data", name: "ClassName", readable: true, value: node.class_name, value_type: "string" },
    { category: "Data", name: "Parent", readable: true, value: parent, value_type: "Instance" },
    { category: "Data", name: "Children", readable: true, value: String(node.child_count ?? node.children?.length ?? 0), value_type: "number" },

  ];

}

function __Property({ label, readable, value }: { label: string; readable: boolean; value: string }) {

  return (

    <div className="grid min-h-9 grid-cols-[42%_58%] border-b border-settings-separator last:border-b-0">
      <span className="flex min-w-0 items-center truncate px-3 text-[13px] leading-[18px] text-settings-text-secondary">{label}</span>
      <span className={`flex min-w-0 items-center truncate border-l border-settings-separator px-3 text-[13px] leading-[18px] ${readable ? "text-settings-text-primary" : "text-settings-text-tertiary italic"}`} title={value}>{value}</span>
    </div>

  );

}
