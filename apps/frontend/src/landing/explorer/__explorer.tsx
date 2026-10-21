import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent as react_keyboard_event,
  type PointerEvent as react_pointer_event
} from "react";
import { createPortal } from "react-dom";

import { __central_icon as __CentralIcon } from "../../components/icons/__central_icon";
import { __settings_select as __SettingsSelect } from "../../components/controls/settings/__controls";
import { has_backend, invoke_backend } from "../../lib/bridge/__bridge";
import {
  __explorer_nodes,
  can_decompile,
  filter_explorer_nodes,
  find_explorer_node,
  find_explorer_parent,
  find_explorer_path,
  type explorer_node,
  type explorer_property,
  type explorer_state
} from "./__api";
import {
  __context_width,
  __ease,
  __frame_padding,
  __properties_default,
  __properties_min,
  __properties_offset,
  __script_gap,
  __script_max_width,
  __script_min_width,
  clamp,
  constrain_frame,
  get_context_position,
  get_initial_frame,
  resize_frame,
  type context_point,
  type frame_state
} from "./__layout";
import { __explorer_script as __ExplorerScript, type explorer_decompile } from "./__script";
import { __tree_node as __TreeNode } from "./__tree_node";

type explorer_props = {
  on_close: () => void;
  target_generation?: string | null;
};

type context_menu_state = context_point & {
  node: explorer_node;
};

type frame_interaction = {
  frame: frame_state;
  kind: "drag" | "frame" | "panels";
  pointer_x: number;
  pointer_y: number;
  properties_height: number;
};

type script_panel_state = {
  error: string | null;
  loading: boolean;
  node: explorer_node;
  result: explorer_decompile | null;
};

async function write_clipboard(value: string) {

  try {
    await navigator.clipboard.writeText(value);
    return true;
  } catch {
    const __active = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const field    = document.createElement("textarea");

    field.value = value;
    field.style.position = "fixed";
    field.style.opacity = "0";
    field.style.pointerEvents = "none";
    document.body.appendChild(field);
    field.focus();
    field.select();

    const copied = document.execCommand("copy");

    field.remove();
    __active?.focus({ preventScroll: true });

    return copied;
  }

}

function preview_decompile(node: explorer_node): explorer_decompile {

  const source = `-- A7OMIC Luau Decompiler\n-- structured preview for ${node.path ?? node.name}\n\nlocal controller = {\n    name = ${JSON.stringify(node.name)},\n    enabled = true,\n}\n\nfunction controller:set_enabled(enabled)\n    self.enabled = enabled\nend\n\nreturn controller`;

  return {
    bytecodeBytes: 384,
    decompiler: "A7OMIC Luau Decompiler",
    hash: "preview",
    source,
    sourceBytes: new TextEncoder().encode(source).byteLength
  };

}

/**begin explorer */
export function __explorer({ on_close, target_generation = null }: explorer_props) {

  const __Property = __property;

  const __backend                                    = has_backend();
  const [expanded, set_expanded]                     = useState<ReadonlySet<string>>(
    () => new Set(["workspace", "replicated-storage", "starter-gui", "starter-gui/sirius"])
  );
  const [query, set_query]                           = useState("");
  const [nodes, set_nodes]                           = useState<readonly explorer_node[]>(() => (__backend ? [] : __explorer_nodes));
  const [selected_id, set_selected_id]               = useState<string | null>(() => (__backend ? null : __explorer_nodes[0]!.id));
  const [properties, set_properties]                 = useState<readonly explorer_property[]>([]);
  const [sync_error, set_sync_error]                 = useState<string | null>(null);
  const [syncing, set_syncing]                       = useState(__backend);
  const [closed_categories, set_closed_categories]   = useState<ReadonlySet<string>>(() => new Set());
  const [frame, set_frame]                           = useState<frame_state>(get_initial_frame);
  const [properties_height, set_properties_height]   = useState(__properties_default);
  const [interaction_kind, set_interaction_kind]     = useState<frame_interaction["kind"] | null>(null);
  const [context_menu, set_context_menu]             = useState<context_menu_state | null>(null);
  const [script_panel, set_script_panel]             = useState<script_panel_state | null>(null);
  const [content_generation, set_content_generation] = useState(target_generation);

  const __target_current       = !__backend || content_generation === target_generation;
  const selected               = __target_current
    ? (find_explorer_node(nodes, selected_id ?? "") ?? nodes[0] ?? __explorer_nodes[0]!)
    : __explorer_nodes[0]!;
  const __filtered             = useMemo(
    () => (__target_current ? filter_explorer_nodes(nodes, query) : []),
    [__target_current, nodes, query]
  );
  const __parent               = __target_current ? find_explorer_parent(nodes, selected.id) : "";
  const __context_path         = __target_current && context_menu ? find_explorer_path(nodes, context_menu.node.id) : "";
  const __shown_properties     = useMemo(
    () =>
      !__target_current
        ? []
        : properties.length > 0 || __backend
          ? properties
          : get_preview_properties(selected, __parent),
    [__backend, __parent, __target_current, properties, selected]
  );
  const __property_groups      = useMemo(() => group_properties(__shown_properties), [__shown_properties]);
  const __reduced_motion       = useReducedMotion();
  const __search_ref           = useRef<HTMLInputElement>(null);
  const __interaction_ref      = useRef<frame_interaction | null>(null);
  const __decompile_generation = useRef(0);
  const __frame_motion         =
    interaction_kind !== null || __reduced_motion ? { duration: 0 } : { duration: 0.22, ease: __ease };
  const __properties_motion    =
    interaction_kind === "panels" || __reduced_motion ? { duration: 0 } : { duration: 0.18, ease: __ease };
  const __script_width         = Math.min(
    __script_max_width,
    Math.max(__script_min_width, window.innerWidth - frame.width - __frame_padding * 3)
  );
  const __script_shift         = __target_current && script_panel ? (__script_width + __script_gap) / 2 : 0;

  useEffect(() => {

    __search_ref.current?.focus();

  }, []);

  useEffect(() => {

    __decompile_generation.current += 1;
    set_script_panel(null);
    set_context_menu(null);

    if (__backend) {
      set_nodes([]);
      set_properties([]);
      set_selected_id(null);
      set_expanded(new Set());
      set_syncing(true);
      set_sync_error(null);
    }
    set_content_generation(target_generation);

    return () => {

      __decompile_generation.current += 1;

    };

  }, [__backend, target_generation]);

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
            selected_id
          }
        });

        if (__cancelled) return;

        set_nodes(__state.nodes);
        set_properties(__state.properties);
        set_syncing(false);
        set_sync_error(__state.errors[0] ?? (__state.truncated ? "Explorer results were truncated." : null));
        set_expanded((current) => {

          if (__state.nodes.some((node) => current.has(node.id))) return current;

          const __workspace = __state.nodes.find(
            (node) => node.class_name === "Workspace" && (node.child_count ?? 0) > 0
          );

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

  }, [__backend, expanded, query, selected_id, target_generation]);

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

    function handle_pointer_move(event: PointerEvent) {

      const __interaction = __interaction_ref.current;

      if (!__interaction) return;
      event.preventDefault();

      const __delta_x = event.clientX - __interaction.pointer_x;
      const __delta_y = event.clientY - __interaction.pointer_y;

      if (__interaction.kind === "drag") {
        set_frame(
          constrain_frame({
            ...__interaction.frame,
            x: __interaction.frame.x + __delta_x,
            y: __interaction.frame.y + __delta_y
          })
        );
        return;
      }

      if (__interaction.kind === "frame") {
        set_frame(resize_frame(__interaction.frame, __delta_x, __delta_y));
        return;
      }

      set_properties_height(
        clamp(
          __interaction.properties_height - __delta_y,
          __properties_min,
          Math.max(__properties_min, __interaction.frame.height - __properties_offset)
        )
      );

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

    set_properties_height((current) =>
      clamp(current, __properties_min, Math.max(__properties_min, frame.height - __properties_offset))
    );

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
      properties_height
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
    set_properties_height((current) =>
      clamp(current + __delta, __properties_min, Math.max(__properties_min, frame.height - __properties_offset))
    );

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
      node
    });

  }

  function copy_context_value(value: string) {

    void write_clipboard(value);
    set_context_menu(null);

  }

  async function decompile_script(node: explorer_node) {

    if (!can_decompile(node)) return;

    const __generation = ++__decompile_generation.current;

    set_selected_id(node.id);
    set_context_menu(null);
    set_script_panel({ error: null, loading: true, node, result: null });
    if (!__backend) {
      set_script_panel({ error: null, loading: false, node, result: preview_decompile(node) });
      return;
    }
    if (!target_generation) {
      set_script_panel({
        error: "The current Roblox target is unavailable. Reattach before decompiling this script.",
        loading: false,
        node,
        result: null
      });
      return;
    }
    try {
      const result = await invoke_backend<explorer_decompile>("decompile_external_luavm_script", {
        scriptAddress: `0x${node.id}`,
        targetGeneration: target_generation
      });

      if (__generation !== __decompile_generation.current) return;
      set_script_panel({ error: null, loading: false, node, result });
    } catch (error) {
      if (__generation !== __decompile_generation.current) return;
      set_script_panel({
        error: error instanceof Error ? error.message : "This script could not be decompiled.",
        loading: false,
        node,
        result: null
      });
    }

  }

  return (

    <motion.section
      animate    = {{ opacity: 1 }}
      aria-label = "Explorer overlay"
      className  = {`absolute inset-0 z-30 flex items-center justify-center p-4 ${interaction_kind ? "select-none" : ""}`}
      exit       = {{ opacity: 0 }}
      initial    = {{ opacity: 0 }}
      transition = {{ duration: __reduced_motion ? 0 : 0.18, ease: "easeOut" }}
    >
      <motion.button
        aria-label = "Close explorer"
        className  = "absolute inset-0 cursor-default border-0 bg-v2-overlay"
        onClick    = {on_close}
        type       = "button"
      />
      <motion.div
        animate={{
          filter: "blur(0px)",
          height: frame.height,
          opacity: 1,
          scale: 1,
          width: frame.width,
          x: frame.x - __script_shift,
          y: frame.y
        }}
        aria-label    = "Explorer"
        aria-modal    = "true"
        className     = "relative flex origin-center flex-col overflow-hidden rounded-3xl bg-settings-full text-settings-text-primary shadow-[0_1px_2px_rgba(0,0,0,0.18)] outline-none"
        data-v2-frame = "explorer"
        exit          = {{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, scale: __reduced_motion ? 1 : 0.96 }}
        initial={{
          filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
          height: frame.height,
          opacity: 0,
          scale: __reduced_motion ? 1 : 0.96,
          width: frame.width,
          x: frame.x,
          y: frame.y
        }}
        role       = "dialog"
        transition = {__frame_motion}
      >
        <header
          className     = {`flex h-14 shrink-0 touch-none items-center justify-between border-b border-settings-separator px-4 ${interaction_kind === "drag" ? "cursor-grabbing" : "cursor-grab"}`}
          onPointerDown = {(event) => start_interaction("drag", event)}
        >
          <span className="flex items-center gap-2.5">
            <__CentralIcon class_name="size-[19px] text-[#78a4fb]" icon_name="earth" tint />
            <span className="text-[18px] leading-[22px] font-medium tracking-[-0.01em]">Explorer</span>
          </span>
          <span className="flex items-center">
            <motion.button
              aria-label = "Close explorer"
              className  = "grid size-8 cursor-pointer place-items-center border-0 bg-transparent p-0 text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]"
              onClick    = {on_close}
              type       = "button"
              whileHover={{
                backgroundColor: "var(--color-settings-primary-hover)",
                color: "var(--color-settings-text-primary)"
              }}
              whileTap={{ scale: __reduced_motion ? 1 : 0.9 }}
            >
              <__CentralIcon class_name="size-5" icon_name="cross-small" icon_style="reversed" tint />
            </motion.button>
          </span>
        </header>
        <div className="flex h-[52px] shrink-0 items-center gap-2 px-3">
          <label className="relative min-w-0 flex-1">
            <span className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-settings-text-tertiary">
              <__CentralIcon class_name="size-[18px]" icon_name="magnifying-glass" icon_style="reversed" tint />
            </span>
            <input
              aria-label  = "Search explorer"
              className   = "h-9 w-full rounded-full border border-settings-border bg-settings-tertiary pl-9 text-[14px] leading-5 text-settings-text-primary outline-none placeholder:text-settings-text-tertiary focus:border-[#5790f7] focus:ring-2 focus:ring-[#478af7]/30"
              onChange    = {(event) => set_query(event.target.value)}
              placeholder = "Search instances"
              ref         = {__search_ref}
              value       = {query}
            />
          </label>
          <motion.button
            aria-label = "Explorer actions"
            className  = "grid size-9 cursor-pointer place-items-center text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]"
            disabled   = {__backend && (!__target_current || nodes.length === 0)}
            onClick={(event) => {

              const __rect = event.currentTarget.getBoundingClientRect();

              open_context_menu(selected, { x: __rect.right - __context_width, y: __rect.bottom + 4 });

            }}
            type="button"
            whileHover={{
              backgroundColor: "var(--color-settings-primary-hover)",
              color: "var(--color-settings-text-primary)"
            }}
            whileTap={{ scale: __reduced_motion ? 1 : 0.94 }}
          >
            <__CentralIcon
              class_name = "size-[18px]"
              icon_name  = "dot-grid-1x3-vertical-tight"
              icon_style = "reversed"
              tint
            />
          </motion.button>
        </div>
        <div className="flex min-h-0 flex-1 flex-col p-2.5 pt-1.5">
          <div className="min-h-0 w-full flex-1 overflow-y-auto rounded-2xl bg-settings-primary py-1.5 [scrollbar-color:var(--color-settings-border-hover)_transparent] [scrollbar-width:thin]">
            {__filtered.length > 0 ? (
              __filtered.map((node) => (
                <__TreeNode
                  depth           = {0}
                  expanded        = {expanded}
                  force_open      = {query.trim().length > 0}
                  key             = {node.id}
                  node            = {node}
                  on_context_menu = {open_context_menu}
                  on_decompile    = {(next) => void decompile_script(next)}
                  on_select       = {(next) => set_selected_id(next.id)}
                  on_toggle       = {toggle_node}
                  selected_id     = {selected.id}
                />
              ))
            ) : (
              <div className="grid h-full min-h-28 place-items-center px-6 text-center text-[14px] leading-5 text-settings-text-tertiary">
                {!__target_current || syncing ? "Loading instances..." : (sync_error ?? "No matching instances")}
              </div>
            )}
          </div>
          <div
            aria-label       = "Resize Explorer and Properties"
            aria-orientation = "horizontal"
            aria-valuemax    = {Math.round(Math.max(__properties_min, frame.height - __properties_offset))}
            aria-valuemin    = {__properties_min}
            aria-valuenow    = {Math.round(properties_height)}
            className        = "relative h-2.5 w-full shrink-0 cursor-row-resize touch-none outline-none"
            onKeyDown        = {handle_panels_key}
            onPointerDown    = {(event) => start_interaction("panels", event)}
            role             = "separator"
            tabIndex         = {0}
          ></div>
          <motion.section
            animate    = {{ height: properties_height }}
            aria-label = "Properties"
            className  = "flex w-full shrink-0 flex-col overflow-hidden rounded-2xl bg-settings-primary ring-1 ring-inset ring-settings-separator"
            transition = {__properties_motion}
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
                      aria-expanded = {__open}
                      className     = {`flex h-8 w-full cursor-pointer items-center gap-1.5 border-0 bg-settings-primary px-3 text-left text-[13px] leading-[18px] font-semibold text-settings-text-secondary outline-none hover:text-settings-text-primary focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#478af7] ${__open ? "border-b border-settings-separator" : ""}`}
                      onClick       = {() => toggle_category(group.category)}
                      type          = "button"
                      whileTap      = {{ scale: __reduced_motion ? 1 : 0.995 }}
                    >
                      <motion.span
                        animate     = {{ rotate: __open ? 0 : -90 }}
                        aria-hidden = "true"
                        className   = "grid size-4 place-items-center text-settings-text-secondary"
                        transition  = {{ duration: __reduced_motion ? 0 : 0.16, ease: __ease }}
                      >
                        <__CentralIcon class_name="size-4" icon_name="chevron-down-small" icon_style="reversed" tint />
                      </motion.span>
                      {group.category}
                    </motion.button>
                    <AnimatePresence initial={false}>
                      {__open ? (
                        <motion.div
                          animate    = {{ height: "auto", opacity: 1 }}
                          className  = "overflow-hidden"
                          exit       = {{ height: 0, opacity: 0 }}
                          initial    = {{ height: 0, opacity: 0 }}
                          transition = {{ duration: __reduced_motion ? 0 : 0.18, ease: __ease }}
                        >
                          {group.properties.map((property) => (
                            <__Property
                              key      = {`${group.category}-${property.name}`}
                              label    = {property.name}
                              readable = {property.readable}
                              value    = {property.value}
                            />
                          ))}
                        </motion.div>
                      ) : null}
                    </AnimatePresence>
                  </div>

                );

              })}
              {__property_groups.length === 0 && (
                <div className="grid min-h-20 place-items-center px-5 text-center text-[13px] text-settings-text-tertiary">
                  {(__target_current ? sync_error : null) ?? "Waiting for properties..."}
                </div>
              )}
            </div>
          </motion.section>
        </div>
        <motion.button
          aria-label    = "Resize Explorer"
          className     = "absolute right-0 bottom-0 z-40 size-7 cursor-nwse-resize touch-none border-0 bg-transparent p-0 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#478af7]"
          onKeyDown     = {handle_resize_key}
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
      <AnimatePresence key={target_generation ?? "unattached"}>
        {__target_current && script_panel ? (
          <__ExplorerScript
            error   = {script_panel.error}
            height  = {frame.height}
            key     = {script_panel.node.id}
            left    = {window.innerWidth / 2 + frame.x - __script_shift + frame.width / 2 + __script_gap}
            loading = {script_panel.loading}
            node    = {script_panel.node}
            on_close={() => {

              __decompile_generation.current += 1;
              set_script_panel(null);

            }}
            on_copy = {() => (script_panel.result ? write_clipboard(script_panel.result.source) : Promise.resolve(false))}
            result  = {script_panel.result}
            top     = {window.innerHeight / 2 + frame.y}
            width   = {__script_width}
          />
        ) : null}
      </AnimatePresence>
      {createPortal(
        <AnimatePresence key={target_generation ?? "unattached"}>
          {__target_current && context_menu ? (
            <__SettingsSelect
              context_position = {{ x: context_menu.x, y: context_menu.y }}
              key              = {`${context_menu.node.id}-${context_menu.x}-${context_menu.y}`}
              label            = {`${context_menu.node.name} context menu`}
              on_change={(action) => {

                if (action === "Copy" || action === "Copy Name") copy_context_value(context_menu.node.name);
                else if (action === "Copy Path") copy_context_value(__context_path);
                else if (action === "Copy Class Name") copy_context_value(context_menu.node.class_name);
                else if (action === "Expand" || action === "Collapse") {
                  toggle_node(context_menu.node.id);
                  set_context_menu(null);
                }

              }}
              on_close          = {() => set_context_menu(null)}
              option_icon_style = "reversed"
              option_icons={{
                Collapse: "arrows-hide",
                Copy: "clipboard-2",
                "Copy Class Name": "code",
                "Copy Name": "text-1",
                "Copy Path": "arrow-path-right",
                Expand: "expand-simple"
              }}
              options={[
                "Copy",
                "Copy Name",
                "Copy Path",
                "Copy Class Name",
                ...((context_menu.node.child_count ?? context_menu.node.children?.length ?? 0) > 0
                  ? [expanded.has(context_menu.node.id) ? "Collapse" : "Expand"]
                  : [])
              ]}
              value="Actions"
            />
          ) : null}
        </AnimatePresence>,
        document.body
      )}
    </motion.section>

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
    {
      category: "Data",
      name: "Children",
      readable: true,
      value: String(node.child_count ?? node.children?.length ?? 0),
      value_type: "number"
    }
  ];

}

function __property({ label, readable, value }: { label: string; readable: boolean; value: string }) {

  return (

    <div className="grid min-h-9 grid-cols-[42%_58%] border-b border-settings-separator last:border-b-0">
      <span className="flex min-w-0 items-center truncate px-3 text-[13px] leading-[18px] text-settings-text-secondary">
        {label}
      </span>
      <span
        className = {`flex min-w-0 items-center truncate border-l border-settings-separator px-3 text-[13px] leading-[18px] ${readable ? "text-settings-text-primary" : "text-settings-text-tertiary italic"}`}
        title     = {value}
      >
        {value}
      </span>
    </div>

  );

}
