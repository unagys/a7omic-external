import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useMemo, useRef, useState, type ChangeEvent } from "react";

import __logo from "../../assets/icons/__logo.svg";
import { __icon as __Icon } from "../../components/icons/__icon";
import { __lua_editor as __LuaEditor } from "./__editor";
import { __lua_console as __LuaConsole, type lua_notice, type lua_output } from "./__console";
import { get_icon } from "../../lib/icons/__services";
import { use_lua_layout } from "./__layout";
import { open_session, valid_file, type workspace_file } from "./__workspace_session";
import type { source_edit_callback } from "./__source_stats";
import type { source_json } from "./__source_json";
import type { source_compact } from "./__source_compact";

type props = {
  compact?: source_compact | undefined;
  can_execute: boolean;
  error: string | null;
  globals: readonly string[];
  name: string;
  on_change: (name: string, source: string) => void;
  on_edit?: source_edit_callback | undefined;
  on_close: () => void;
  on_minimize: () => void;
  on_execute: () => void;
  on_timeout: (value: string) => void;
  output: readonly lua_output[];
  pending: boolean;
  preview: boolean;
  run_error: string | null;
  run_status: string | null;
  source: string;
  source_json?: source_json | undefined;
  status: string;
  timeout: string;
};

const __files_key               = "a7omic.luavm.workspace.files.v1";
const __source_max              = 256 * 1_024;
export const __workspace_source = "";
const __window_ease             = [0.22, 1, 0.36, 1] as const;

const __styles = {

  __position: "pointer-events-none absolute inset-x-4 top-4 bottom-[94px]",
  __window:
    "pointer-events-auto @container/workspace absolute top-0 left-0 flex flex-col overflow-hidden rounded-[32px] bg-settings-full px-5 pb-5 text-[16px] font-medium text-settings-text-primary shadow-[0_26px_90px_#0008] data-[compact=true]:px-3 data-[compact=true]:pb-3 [&_svg]:size-[22px] [&_svg]:shrink-0 [&_button]:cursor-pointer [&_button:disabled]:cursor-default [&_button:hover:not(:disabled)]:text-settings-text-primary [&_button:focus-visible]:outline-2 [&_button:focus-visible]:outline-offset-3 [&_button:focus-visible]:outline-settings-accent-500 [&_input:focus-visible]:outline-2 [&_input:focus-visible]:outline-settings-accent-500 [&_select:focus-visible]:outline-2 [&_select:focus-visible]:outline-settings-accent-500 [&_h2]:m-0 [&_h2]:text-[14px] [&_h2]:font-semibold [&_h2]:text-settings-text-secondary",
  __header:
    "flex touch-none h-[79px] shrink-0 items-center gap-[38px] px-2 @max-[1000px]/workspace:gap-6 @max-[760px]/workspace:h-16 @max-[760px]/workspace:gap-[18px] @max-[760px]/workspace:px-0.5 @max-[540px]/workspace:gap-[15px]",
  __brand: "flex min-w-0 items-center gap-3.5",
  __logo: "v2-themed-logo size-6 object-contain",
  __navigation:
    "flex items-center gap-[31px] @max-[1000px]/workspace:gap-5 @max-[540px]/workspace:gap-[13px] [&_button]:flex [&_button]:items-center [&_button]:gap-[11px] [&_button]:font-semibold [&_button]:whitespace-nowrap [&_button]:text-settings-text-secondary [&_button[aria-current=page]]:text-settings-text-primary [&_button:disabled]:text-settings-text-tertiary ",
  __window_actions:
    "ml-auto flex items-center gap-[17px] text-settings-text-secondary @max-[1000px]/workspace:gap-2.5 @max-[540px]/workspace:gap-1.5 [&_button]:grid [&_button]:size-7 [&_button]:rounded-md [&_button:hover]:bg-settings-primary [&_button]:place-items-center [&_svg]:size-[19px]!",
  __layout: "relative grid min-h-0 flex-1",
  __panel: "rounded-[20px] bg-settings-secondary",
  __files:
    "col-start-1 row-start-1 flex min-h-0 flex-col px-[15px] pt-[17px] pb-[15px] @max-[760px]/workspace:px-2.5 @max-[760px]/workspace:pt-3",
  __search:
    "flex h-[45px] shrink-0 items-center gap-3 rounded-[16px] bg-settings-primary px-[14px] text-settings-text-secondary @max-[760px]/workspace:gap-[7px] @max-[760px]/workspace:px-2.5 [&_svg]:size-[21px]! [&_input]:min-w-0 [&_input]:w-full [&_input]:border-0 [&_input]:bg-transparent [&_input]:text-[16px] [&_input]:font-semibold [&_input]:outline-none [&_input::placeholder]:text-settings-text-secondary @max-[760px]/workspace:[&_input]:text-[12px]",
  __file_list: "min-h-0 flex-1 overflow-auto [scrollbar-color:#404040_transparent] [scrollbar-width:thin]",
  __file: "group flex min-h-16 w-full items-center gap-[18px] py-2 text-left @max-[1000px]/workspace:gap-3",
  __file_icon: "size-6 text-settings-text-tertiary",
  __file_name:
    "flex min-w-0 flex-1 flex-col [&_strong]:block [&_strong]:truncate [&_strong]:text-[17px] [&_strong]:leading-[23px] [&_strong]:font-medium [&_strong]:text-settings-text-primary [&_span]:truncate [&_span]:text-[16px] [&_span]:leading-[22px] [&_span]:text-settings-text-secondary @max-[760px]/workspace:[&_strong]:text-[14px] @max-[760px]/workspace:[&_span]:text-[12px]",
  __file_arrow: "ml-auto w-[19px]! text-settings-text-secondary group-hover:opacity-100 @max-[760px]/workspace:hidden",
  __empty:
    "grid h-full place-items-center px-3 py-6 text-center text-[13px] leading-[22px] text-settings-text-secondary",
  __editor_panel: "@container/editor relative row-start-1 flex min-h-0 min-w-0 flex-col overflow-hidden px-[13px] pt-4",
  __tabs: "flex h-9 shrink-0 items-stretch gap-1.5 overflow-x-auto [scrollbar-width:none]",
  __tab:
    "flex max-w-[190px] shrink-0 items-center gap-3 rounded-xl px-3 text-[14px] [&_[role=tab]]:min-w-[76px] [&_[role=tab]]:truncate [&_[role=tab]]:text-left @max-[760px]/workspace:[&_[role=tab]]:min-w-[60px]",
  __tab_close: "grid place-items-center text-settings-text-secondary",
  __new_tab: "grid w-7 shrink-0 place-items-center text-settings-text-secondary",
  __toolbar:
    "absolute bottom-[14px] left-[14px] z-20 grid h-12 grid-cols-4 items-center gap-1 self-start rounded-[17px] bg-settings-full p-1.5 text-settings-text-secondary @max-[480px]/editor:h-10 @max-[480px]/editor:p-1 [&_button]:flex [&_button]:h-9 [&_button]:min-w-[64px] [&_button]:items-center [&_button]:justify-center [&_button]:gap-1.5 [&_button]:rounded-[11px] [&_button]:px-1.5 [&_button]:text-[13px] [&_button]:font-medium [&_button]:whitespace-nowrap [&_button:hover:not(:disabled)]:bg-settings-primary [&_button:disabled]:text-settings-text-tertiary @max-[1000px]/workspace:[&_button]:min-w-[58px] @max-[480px]/editor:[&_button]:h-8 @max-[480px]/editor:[&_button]:min-w-7 @max-[480px]/editor:[&_button]:gap-0 @max-[480px]/editor:[&_button]:px-1 [&_svg]:size-[18px]! @max-[480px]/editor:[&_svg]:size-[17px]!",
  __console_actions:
    "ml-auto flex items-center gap-1 text-settings-text-secondary [&_button]:grid [&_button]:size-7 [&_button]:place-items-center [&_button]:rounded-[7px] [&_button:hover]:bg-settings-primary [&_button:hover]:text-settings-text-primary [&_button:focus-visible]:outline-2 [&_button:focus-visible]:outline-settings-accent-500 [&_img]:size-[17px]",
  __options:
    "min-h-0 flex-1 overflow-auto px-[14px] py-[22px] text-[14px] text-settings-text-secondary [&_h2]:mb-[22px] [&_h2]:text-[17px] [&_h2]:text-settings-text-primary [&_label]:mb-[14px] [&_label]:flex [&_label]:items-center [&_label]:justify-between [&_label]:gap-4 [&_input]:w-40 [&_input]:rounded-lg [&_input]:border [&_input]:border-settings-border [&_input]:bg-settings-primary [&_input]:px-2.5 [&_input]:py-2 [&_select]:w-40 [&_select]:rounded-lg [&_select]:border [&_select]:border-settings-border [&_select]:bg-settings-primary [&_select]:px-2.5 [&_select]:py-2 [&_p]:mt-4 [&_p]:leading-[21px] [&_p]:text-settings-text-secondary"

} as const;

function __swap_icon({
  class_name = "size-[19px]",
  motion_key,
  reduced,
  src
}: {
  class_name?: string;
  motion_key: string;
  reduced: boolean;
  src: string;
}) {

  return (

    <AnimatePresence initial={false} mode="popLayout">
      <motion.span
        animate    = {{ filter: "blur(0px)", opacity: 1, scale: 1 }}
        className  = {`grid place-items-center leading-none ${class_name}`}
        exit       = {{ filter: reduced ? "blur(0px)" : "blur(2px)", opacity: 0, scale: reduced ? 1 : 0.55 }}
        initial    = {{ filter: reduced ? "blur(0px)" : "blur(2px)", opacity: 0, scale: reduced ? 1 : 0.55 }}
        key        = {motion_key}
        transition = {{ duration: reduced ? 0 : 0.18, ease: __window_ease }}
      >
        <__Icon class_name="size-full" src={src} />
      </motion.span>
    </AnimatePresence>

  );

}

function filename(value: string) {

  const name = value.trim().replace(/[<>:"/\\|?*\x00-\x1f]/g, "_") || "unnamed";

  return /\.(lua|luau|txt)$/i.test(name) ? name : `${name}.lua`;

}

function new_file(name = "untitled.lua", source = ""): workspace_file {

  const bytes = crypto.getRandomValues(new Uint8Array(16));
  const id    = Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");

  return { id, name, source };

}

function load_files(): workspace_file[] {

  try {
    const saved: unknown = JSON.parse(window.localStorage.getItem(__files_key) ?? "null");

    if (Array.isArray(saved)) return saved.filter(valid_file).slice(0, 50);
  } catch {
    // storage may be unavailable in the webview
  }

  return [];

}

/**begin lua workspace */
export function __lua_workspace({
  compact,
  can_execute,
  error,
  globals,
  name,
  on_change,
  on_edit,
  on_close,
  on_minimize,
  on_execute,
  on_timeout,
  output,
  pending,
  preview,
  run_error,
  run_status,
  source,
  source_json,
  status,
  timeout
}: props) {

  const __SwapIcon = __swap_icon;

  const __reduced_motion                         = useReducedMotion();
  const __layout                                 = use_lua_layout();
  const __workspace_bounds                       = useRef<HTMLDivElement>(null);
  const [__session_store]                        = useState(() => open_session(new_file(filename(name), source), compact));
  const __session                                = __session_store.session;
  const __session_stamp                          = __session_store.stamp();
  const __initialized                            = useRef(false);
  const __file_input                             = useRef<HTMLInputElement>(null);
  const __search                                 = useRef<HTMLInputElement>(null);
  const [tabs, set_tabs]                         = useState(__session.tabs);
  const [active, set_active]                     = useState(__session.active);
  const [closed, set_closed]                     = useState(__session.closed);
  const [files, set_files]                       = useState(load_files);
  const [query, set_query]                       = useState("");
  const [section, set_section]                   = useState("overview");
  const [sidebar, set_sidebar]                   = useState(true);
  const [mobile_files, set_mobile_files]         = useState(false);
  const [message, set_message]                   = useState<string | null>(null);
  const [file_error, set_file_error]             = useState<string | null>(
    __session_store.error ? "Could not preserve your open tabs. Copy your scripts before closing this app." : null
  );
  const [font_size, set_font_size]               = useState("16");
  const [rename_id, set_rename_id]               = useState<string | null>(null);
  const [rename_value, set_rename_value]         = useState("");
  const [console_open, set_console_open]         = useState(true);
  const [console_detached, set_console_detached] = useState(false);
  const [console_clear, set_console_clear]       = useState<{ notices: string; run: string | null; sequence: number } | null>(
    null
  );
  const __filtered                               = files.filter((file) => file.name.toLowerCase().includes(query.toLowerCase()));
  const __narrow                                 = __layout.view.width - (__layout.view.width <= 760 ? 24 : 40) <= 540;
  const __show_sidebar                           = sidebar && !__narrow;
  const __files_visible                          = __narrow ? mobile_files : sidebar;
  const __notices: lua_notice[]                  = [{ id: "connection", level: "info", message: status }];
  const __frame_transition                       =
    __reduced_motion || __layout.dragging
      ? { duration: 0 }
      : { damping: 38, mass: 0.82, stiffness: 360, type: "spring" as const };

  useEffect(() => () => compact?.invalidate("workspace"), [compact]);

  if (run_status) __notices.push({ id: "run", level: run_error ? "error" : "info", message: run_status });
  if (message) __notices.push({ id: "workspace", level: "info", message });
  if (error || file_error || run_error)
    __notices.push({ id: "error", level: "error", message: (error ?? file_error ?? run_error)! });
  if (!output.length && __notices.length === 1)
    __notices.push({
      id: "hint",
      level: "info",
      message: preview ? "Open a script or start writing in the editor." : "Script output will appear here."
    });
  const __notice_key      = JSON.stringify(__notices);
  const __last_output     = output.at(-1);
  const __console_output  = console_clear
    ? output.filter((line) => line.runId !== console_clear.run || line.sequence > console_clear.sequence)
    : output;
  const __console_notices = console_clear?.notices === __notice_key ? [] : __notices;
  const __document_ids    = useMemo(() => new Set([...tabs, ...closed].map((file) => file.id)), [tabs, closed]);

  useEffect(() => {

    if (!__initialized.current) {
      __initialized.current = true;
      const file = __session.tabs.find((item) => item.id === __session.active)!;

      on_change(file.name, file.source);
      return;
    }
    set_tabs((current) => {

      const next_name = filename(name);
      const file      = current.find((item) => item.id === active);
      if (!file || (file.name === next_name && file.source === source)) return current;

      return current.map((item) => (item.id === active ? { ...item, name: next_name, source } : item));

    });

  }, [active, name, source]);

  useEffect(() => {

    const file = tabs.find((item) => item.id === active);

    if (!file || file.source !== source || file.name !== filename(name)) return;
    try {
      __session_store.save_effect({ tabs, active, closed }, source_json, __session_stamp);
    } catch {
      set_file_error("Could not preserve your open tabs. Copy your scripts before closing this app.");
    }

  }, [active, closed, tabs, __session_store, __session_stamp, name, source, source_json]);

  function select_tab(file: workspace_file) {

    set_active(file.id);
    on_change(file.name, file.source);
    set_section("overview");
    set_mobile_files(false);

  }

  function add_tab(file?: workspace_file) {

    const next = file ?? new_file(`untitled-${tabs.length + 1}.lua`);
    const open = tabs.find((item) => item.id === next.id);

    if (!open && tabs.length >= 24) {
      set_file_error("Close a tab before opening another script.");
      return false;
    }
    if (!open) set_tabs((current) => [...current, next]);
    select_tab(open ?? next);
    return true;

  }

  function close_tab(id: string) {

    const closing   = tabs.find((file) => file.id === id);
    const remaining = tabs.filter((file) => file.id !== id);

    if (closing) set_closed((current) => [...current, closing].slice(-10));
    if (!remaining.length) remaining.push(new_file());
    set_tabs(remaining);
    if (id === active)
      select_tab(remaining[Math.max(0, tabs.findIndex((file) => file.id === id) - 1)] ?? remaining[0]!);

  }

  function save_file() {

    const next_name = filename(name);

    if (!persist_file({ id: active, name: next_name, source })) return;
    if (next_name !== name) on_change(next_name, source);

  }

  function persist_file(file: workspace_file) {

    if (files.length >= 50 && !files.some((item) => item.id === file.id)) {
      set_file_error("Workspace storage supports up to 50 saved scripts.");
      return false;
    }
    if (new TextEncoder().encode(file.source).byteLength > __source_max) {
      set_file_error("Scripts must be smaller than 256 KB.");
      return false;
    }
    if (files.some((item) => item.name.toLowerCase() === file.name.toLowerCase() && item.id !== file.id)) {
      set_file_error("A file with this name already exists. Choose a different name.");
      return false;
    }
    const next = files.some((item) => item.id === file.id)
      ? files.map((item) => (item.id === file.id ? file : item))
      : [...files, file];

    try {
      window.localStorage.setItem(__files_key, JSON.stringify(next));
      set_files(next);
      set_file_error(null);
      set_message(`Saved ${file.name} to workspace`);
      return true;
    } catch {
      set_file_error("Could not save this file. Workspace storage is full or unavailable.");
      return false;
    }

  }

  function reopen_tab() {

    const file = closed.at(-1);

    if (!file) return;
    if (add_tab(file)) set_closed((current) => current.slice(0, -1));

  }

  function start_rename(file: workspace_file) {

    if (file.id !== active) select_tab(file);
    set_rename_id(file.id);
    set_rename_value(file.name);

  }

  function finish_rename(id: string) {

    const file = tabs.find((item) => item.id === id);

    if (!file) {
      set_rename_id(null);
      return;
    }
    const next_name   = filename(rename_value);
    const next_source = id === active ? source : file.source;

    if (tabs.some((item) => item.id !== id && item.name.toLowerCase() === next_name.toLowerCase())) {
      set_file_error("An open tab already uses this name.");
      return;
    }
    if (files.some((item) => item.id === id) && !persist_file({ ...file, name: next_name, source: next_source }))
      return;
    set_tabs((current) =>
      current.map((item) => (item.id === id ? { ...item, name: next_name, source: next_source } : item))
    );
    if (id === active) on_change(next_name, next_source);
    set_file_error(null);
    set_rename_id(null);

  }

  async function open_file(event: ChangeEvent<HTMLInputElement>) {

    const file = event.target.files?.[0];

    event.target.value = "";
    if (!file) return;
    if (file.size > __source_max) {
      set_file_error("Choose a script smaller than 256 KB.");
      return;
    }

    try {
      const content = await file.text();

      const imported = new_file(filename(file.name), content);
      const existing = files.find((item) => item.name.toLowerCase() === imported.name.toLowerCase());

      if (existing?.source === content) {
        add_tab(existing);
        return;
      }
      if (existing)
        imported.name = filename(`${file.name.replace(/\.(lua|luau|txt)$/i, "")}-${imported.id.slice(0, 6)}`);
      persist_file(imported);
      add_tab(imported);
      set_message(`Opened ${file.name}`);
    } catch {
      set_file_error("Could not read this file.");
    }

  }

  function clear_console() {

    set_console_clear({
      notices: __notice_key,
      run: __last_output?.runId ?? null,
      sequence: __last_output?.sequence ?? -1
    });

  }

  function console_actions(detached: boolean) {

    return (

      <>
        <motion.button
          aria-label = "Clear console"
          onClick    = {clear_console}
          title      = "Clear console"
          type       = "button"
          whileTap   = {{ scale: __reduced_motion ? 1 : 0.86 }}
        >
          <__Icon src={get_icon("trash-can")} />
        </motion.button>
        <motion.button
          aria-label = {detached ? "Attach console" : "Open console window"}
          onClick    = {() => set_console_detached(!detached)}
          title      = {detached ? "Attach console to workspace" : "Open console in a separate frame"}
          type       = "button"
          whileTap   = {{ scale: __reduced_motion ? 1 : 0.86 }}
        >
          <__Icon src={get_icon(detached ? "layout-window" : "full-screen")} />
        </motion.button>
      </>

    );

  }

  return (

    <div className={__styles.__position} ref={__workspace_bounds}>
      <motion.section
        animate            = {{ ...__layout.view, borderRadius: __layout.maximized ? 20 : 32, opacity: 1 }}
        aria-label         = "LuaVM workspace"
        className          = {`${__styles.__window} ${__layout.dragging ? "select-none" : ""}`}
        data-compact       = {__layout.view.width <= 760}
        data-lua-workspace = "true"
        data-v2-frame      = "lua-workspace"
        initial            = {false}
        onKeyDown={(event) => {

          if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
            event.preventDefault();
            save_file();
          }
          if ((event.ctrlKey || event.metaKey) && event.shiftKey && event.key.toLowerCase() === "t") {
            event.preventDefault();
            reopen_tab();
          }

        }}
        transition={__frame_transition}
      >
        <header
          className     = {`${__styles.__header} ${__layout.maximized ? "" : "cursor-grab active:cursor-grabbing"}`}
          onPointerDown = {(event) => __layout.start("drag", event)}
          onDoubleClick={(event) => {

            if (!(event.target as HTMLElement).closest("button, input, select")) __layout.toggle_maximized();

          }}
          title="Drag to move. Double-click to maximize or restore."
        >
          <div className={__styles.__brand}>
            <img alt="A7OMIC" className={__styles.__logo} src={__logo} />
            <span className="truncate text-[18px] leading-6 font-medium tracking-[-0.01em] text-settings-text-primary">
              A7OMIC</span>
          </div>
          {/* temporarily archived until the workspace sections return.
          <nav aria-label="Workspace navigation" className={__styles.__navigation}>
            <button aria-label="Overview" aria-current={section === "overview" ? "page" : undefined} onClick={() => set_section("overview")} type="button"><__Icon class_name="size-[22px]" src={get_icon("home-line")} /> <span className="@max-[760px]/workspace:sr-only">Overview</span></button>
            <button aria-label="Scripts" aria-current={section === "scripts" ? "page" : undefined} onClick={() => { set_section("scripts"); set_sidebar(true); set_mobile_files(true); requestAnimationFrame(() => __search.current?.focus()); }} type="button"><__Icon class_name="size-[22px]" src={get_icon("code")} /> <span className="@max-[760px]/workspace:sr-only">Scripts</span></button>
            <button aria-label="Options" aria-current={section === "options" ? "page" : undefined} onClick={() => set_section((current) => current === "options" ? "overview" : "options")} type="button"><__Icon class_name="size-[22px]" src={get_icon("settings-gear-2")} /> <span className="@max-[760px]/workspace:sr-only">Options</span></button>
          </nav>
          */}
          <div className={__styles.__window_actions}>
            <span className="mr-[11px] grid h-7 grid-cols-2 items-center gap-[17px] @max-[1000px]/workspace:gap-2.5 @max-[540px]/workspace:mr-0 @max-[540px]/workspace:gap-1.5">
              <motion.button
                aria-label   = "Toggle workspace terminal"
                aria-pressed = {console_open}
                className    = "grid size-7 place-items-center"
                onClick      = {() => set_console_open((value) => !value)}
                title        = {console_open ? "Hide terminal" : "Show terminal"}
                type         = "button"
                whileTap     = {{ scale: __reduced_motion ? 1 : 0.9 }}
              >
                <__SwapIcon
                  class_name = "size-[18px]"
                  motion_key = {console_open ? "terminal-solid" : "terminal-outline"}
                  reduced    = {Boolean(__reduced_motion)}
                  src        = {get_icon("console", console_open ? "fill" : "reversed")}
                />
              </motion.button>
              <motion.button
                aria-label   = "Toggle workspace sidebar"
                aria-pressed = {__narrow ? mobile_files : sidebar}
                className    = "grid size-7 place-items-center"
                onClick={() => {

                  if (__narrow) {
                    set_sidebar(true);
                    set_mobile_files((value) => !value);
                  } else set_sidebar((value) => !value);

                }}
                title    = {(__narrow ? mobile_files : sidebar) ? "Hide sidebar" : "Show sidebar"}
                type     = "button"
                whileTap = {{ scale: __reduced_motion ? 1 : 0.9 }}
              >
                <__SwapIcon
                  motion_key = {(__narrow ? mobile_files : sidebar) ? "sidebar-open" : "sidebar-closed"}
                  reduced    = {Boolean(__reduced_motion)}
                  src={get_icon(
                    (__narrow ? mobile_files : sidebar) ? "sidebar-simple-left-wide" : "sidebar-hidden-left-wide"
                  )}
                />
              </motion.button>
            </span>
            <motion.button
              aria-label = "Minimize LuaVM"
              onClick    = {on_minimize}
              title      = "Minimize to dock"
              type       = "button"
              whileTap   = {{ scale: __reduced_motion ? 1 : 0.86, y: __reduced_motion ? 0 : 1 }}
            >
              <__Icon class_name="size-[22px]" src={get_icon("minus-large")} />
            </motion.button>
            <motion.button
              aria-label = {__layout.maximized ? "Restore LuaVM" : "Maximize LuaVM"}
              onClick    = {__layout.toggle_maximized}
              title      = {__layout.maximized ? "Restore previous size" : "Maximize workspace"}
              type       = "button"
              whileTap   = {{ scale: __reduced_motion ? 1 : 0.88 }}
            >
              <__SwapIcon
                motion_key = {__layout.maximized ? "restore" : "maximize"}
                reduced    = {Boolean(__reduced_motion)}
                src        = {get_icon(__layout.maximized ? "layout-window" : "expand-simple")}
              />
            </motion.button>
            <motion.button
              aria-label = "Close LuaVM"
              onClick    = {on_close}
              title      = "Close workspace. Drafts are preserved."
              type       = "button"
              whileTap   = {{ rotate: __reduced_motion ? 0 : 7, scale: __reduced_motion ? 1 : 0.86 }}
            >
              <__Icon class_name="size-[22px]" src={get_icon("cross-large")} />
            </motion.button>
          </div>
        </header>
        <motion.div
          animate={{
            gridTemplateColumns: __show_sidebar
              ? `${__layout.sidebar_width}px 12px minmax(0, 1fr)`
              : "0px 0px minmax(0, 1fr)",
            gridTemplateRows:
              !console_open || console_detached
                ? "minmax(0, 1fr) 0px 0px"
                : `minmax(0, 1fr) 12px ${__layout.console_height}px`
          }}
          className  = {__styles.__layout}
          initial    = {false}
          transition = {__reduced_motion || __layout.dragging ? { duration: 0 } : { duration: 0.24, ease: __window_ease }}
        >
          <motion.aside
            animate     = {{ opacity: __files_visible ? 1 : 0, x: __files_visible || __reduced_motion ? 0 : -14 }}
            aria-hidden = {!__files_visible}
            aria-label  = "Workspace files"
            className   = {`${__styles.__panel} ${__styles.__files} overflow-hidden ${mobile_files ? "@max-[540px]/workspace:absolute @max-[540px]/workspace:inset-y-0 @max-[540px]/workspace:left-0 @max-[540px]/workspace:z-30 @max-[540px]/workspace:w-[230px]" : "@max-[540px]/workspace:pointer-events-none @max-[540px]/workspace:absolute @max-[540px]/workspace:inset-y-0 @max-[540px]/workspace:left-0 @max-[540px]/workspace:z-30 @max-[540px]/workspace:w-[230px]"}`}
            inert       = {!__files_visible}
            initial     = {false}
            transition  = {{ duration: __reduced_motion ? 0 : 0.2, ease: __window_ease }}
          >
            <label className={__styles.__search}>
              <__Icon class_name="size-[22px]" src={get_icon("magnifying-glass", "reversed")} />
              <input
                aria-label  = "Search workspace"
                onChange    = {(event) => set_query(event.target.value)}
                placeholder = "Search workspace"
                ref         = {__search}
                value       = {query}
              />
            </label>
            <div className="mt-2.5 flex h-9 shrink-0 items-center justify-between">
              <h2>Workspace files</h2>
              <div className="flex h-9 items-center gap-1 text-settings-text-secondary">
                <button
                  aria-label = "Create workspace script"
                  className  = "grid size-7 place-items-center"
                  onClick    = {() => add_tab()}
                  type       = "button"
                >
                  <__Icon class_name="size-4" src={get_icon("plus-large")} />
                </button>
                <button
                  aria-label = "Import workspace script"
                  className  = "grid size-7 place-items-center"
                  onClick    = {() => __file_input.current?.click()}
                  type       = "button"
                >
                  <__Icon class_name="size-4" src={get_icon("folder-open")} />
                </button>
              </div>
            </div>
            <div className={__styles.__file_list}>
              {__filtered.map((file) => (
                <button
                  aria-label   = {`Open ${file.name}`}
                  aria-pressed = {file.id === active}
                  className    = {`${__styles.__file} ${file.id === active ? "[&_strong]:text-settings-text-primary!" : ""}`}
                  key          = {file.id}
                  onClick      = {() => add_tab(file)}
                  type         = "button"
                >
                  <__Icon class_name={__styles.__file_icon} src={get_icon("file-bend")} />
                  <span className={__styles.__file_name}>
                    <strong>{file.name.replace(/\.(lua|luau|txt)$/i, "")}</strong>
                    <span>{file.name}</span>
                  </span>
                  <__Icon
                    src        = {get_icon("arrow-right")}
                    class_name = {`${__styles.__file_arrow} ${file.id === active ? "opacity-100" : "opacity-0"}`}
                  />
                </button>
              ))}
              {!__filtered.length && (
                <div className={__styles.__empty}>
                  <p>{query ? "No matching files" : "No saved scripts"}</p>
                </div>
              )}
            </div>
          </motion.aside>
          <AnimatePresence initial={false}>
            {__show_sidebar && (
              <motion.div
                animate          = {{ opacity: 1, scaleY: 1 }}
                aria-label       = "Resize workspace sidebar"
                aria-orientation = "vertical"
                aria-valuemax    = {__layout.limits.sidebar}
                aria-valuemin    = {160}
                aria-valuenow    = {Math.round(__layout.sidebar_width)}
                className        = "group col-start-2 row-start-1 flex cursor-col-resize touch-none items-center justify-center outline-none"
                exit             = {{ opacity: 0, scaleY: __reduced_motion ? 1 : 0.65 }}
                initial          = {{ opacity: 0, scaleY: __reduced_motion ? 1 : 0.65 }}
                onKeyDown        = {(event) => __layout.key_down("sidebar", event)}
                onPointerDown    = {(event) => __layout.start("sidebar", event)}
                role             = "separator"
                tabIndex         = {0}
                title            = "Drag to resize sidebar. Arrow keys also adjust width."
                transition       = {{ duration: __reduced_motion ? 0 : 0.16, ease: __window_ease }}
              >
                <span className="h-9 w-[3px] rounded-full bg-settings-text-secondary opacity-0 group-hover:opacity-100 group-focus-visible:bg-settings-accent-500 group-focus-visible:opacity-100 group-active:opacity-100" />
              </motion.div>
            )}
          </AnimatePresence>
          <main className={`${__styles.__panel} ${__styles.__editor_panel} col-start-3`}>
            <div className={__styles.__tabs} role="tablist" aria-label="Open scripts">
              {tabs.map((file) => (
                <div
                  className = {`${__styles.__tab} ${active === file.id ? "bg-settings-primary text-settings-text-secondary" : "text-settings-text-tertiary"}`}
                  key       = {file.id}
                >
                  {rename_id === file.id ? (
                    <input
                      aria-label={`Rename ${file.name}`}
                      autoFocus
                      className = "min-w-0 flex-1 bg-transparent text-settings-text-primary outline-none"
                      maxLength = {64}
                      onBlur    = {() => finish_rename(file.id)}
                      onChange  = {(event) => set_rename_value(event.target.value)}
                      onFocus   = {(event) => event.currentTarget.select()}
                      onKeyDown={(event) => {

                        if (event.key === "Enter") event.currentTarget.blur();
                        if (event.key === "Escape") set_rename_id(null);

                      }}
                      value={rename_value}
                    />
                  ) : (
                    <button
                      aria-controls = "lua-source-panel"
                      aria-selected = {active === file.id}
                      id            = {`lua-${file.id}`}
                      onClick       = {() => select_tab(file)}
                      onDoubleClick = {() => start_rename(file)}
                      role          = "tab"
                      type          = "button"
                    >
                      {file.name}
                    </button>
                  )}
                  <button
                    aria-label = {`Close ${file.name}`}
                    className  = {__styles.__tab_close}
                    onClick    = {() => close_tab(file.id)}
                    type       = "button"
                  >
                    <__Icon class_name="size-4" src={get_icon("cross-large")} />
                  </button>
                </div>
              ))}
              <button aria-label="New script" className={__styles.__new_tab} onClick={() => add_tab()} type="button">
                <__Icon class_name="size-[18px]" src={get_icon("plus-large")} />
              </button>
            </div>
            <AnimatePresence initial={false} mode="wait">
              {section === "options" ? (
                <motion.div
                  animate   = {{ filter: "blur(0px)", opacity: 1, x: 0 }}
                  className = {__styles.__options}
                  exit={{
                    filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
                    opacity: 0,
                    x: __reduced_motion ? 0 : 8
                  }}
                  initial={{
                    filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
                    opacity: 0,
                    x: __reduced_motion ? 0 : -8
                  }}
                  key        = "options"
                  transition = {{ duration: __reduced_motion ? 0 : 0.18, ease: __window_ease }}
                >
                  <h2>Workspace options</h2>
                  <label>
                    Script name<input
                      aria-label = "Workspace script name"
                      maxLength  = {64}
                      onChange   = {(event) => on_change(event.target.value, source)}
                      value      = {name}
                    />
                  </label>
                  <label>
                    Runtime<select
                      aria-label = "Workspace runtime"
                      onChange   = {(event) => on_timeout(event.target.value)}
                      value      = {timeout}
                    >
                      {["Persistent", "5 seconds", "15 seconds", "60 seconds"].map((value) => (
                        <option key={value}>{value}</option>
                      ))}
                    </select>
                  </label>
                  <label>
                    Editor size<select
                      aria-label = "Editor size"
                      onChange   = {(event) => set_font_size(event.target.value)}
                      value      = {font_size}
                    >
                      {["14", "16", "18"].map((value) => (
                        <option key={value} value={value}>
                          {value} px</option>
                      ))}
                    </select>
                  </label>
                  <div className="flex flex-wrap gap-3">
                    <button
                      className = "rounded-lg border border-settings-border px-3 py-2 disabled:opacity-40"
                      disabled  = {!closed.length}
                      onClick   = {reopen_tab}
                      type      = "button"
                    >
                      Reopen closed tab</button>
                  </div>
                  <p>{preview ? "Execution requires an attached client. Your scripts are saved locally." : status}</p>
                  <p>Ctrl+Space: autocomplete · Ctrl+Enter: execute · Ctrl+S: save · Ctrl+Shift+T: reopen tab</p>
                  <p>LuaVM runs in A7OMIC's external Luau runtime. Saved files stay in this app's local workspace.</p>
                </motion.div>
              ) : (
                <motion.div
                  animate         = {{ filter: "blur(0px)", opacity: 1, x: 0 }}
                  aria-labelledby = {`lua-${active}`}
                  className       = "relative min-h-0 flex-1 pt-[26px]"
                  exit={{
                    filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
                    opacity: 0,
                    x: __reduced_motion ? 0 : -8
                  }}
                  id="lua-source-panel"
                  initial={{
                    filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
                    opacity: 0,
                    x: __reduced_motion ? 0 : 8
                  }}
                  key        = "editor"
                  role       = "tabpanel"
                  transition = {{ duration: __reduced_motion ? 0 : 0.18, ease: __window_ease }}
                >
                  <__LuaEditor
                    document_id = {active}
                    font_size   = {Number(font_size)}
                    globals     = {globals}
                    on_change   = {(value) => on_change(name, value)}
                    on_edit={(before, next, changes, info) => {

                      if (info) {
                        try {
                          __session_store.edit(filename(name), before, next, changes, info);
                        } catch {
                          set_file_error(
                            "Could not preserve your open tabs. Copy your scripts before closing this app."
                          );
                        }
                        on_edit?.(before, next, changes, info);
                      } else on_edit?.(before, next, changes);

                    }}
                    on_execute   = {can_execute ? on_execute : undefined}
                    on_save      = {save_file}
                    retained_ids = {__document_ids}
                    value        = {source}
                  />
                </motion.div>
              )}
            </AnimatePresence>
            <div className={__styles.__toolbar} aria-label="Script actions">
              <button
                disabled = {!can_execute}
                onClick  = {on_execute}
                title    = {can_execute ? "Execute script" : status}
                type     = "button"
              >
                <__Icon class_name="size-[22px]" src={get_icon("play")} />
                <span className="@max-[480px]/editor:sr-only">{pending ? "Starting…" : "Execute"}</span>
              </button>
              <button onClick={() => __file_input.current?.click()} type="button">
                <__Icon class_name="size-[22px]" src={get_icon("folder-open")} />
                <span className="@max-[480px]/editor:sr-only">Open</span>
              </button>
              <button onClick={save_file} type="button">
                <__Icon class_name="size-[22px]" src={get_icon("floppy-disk-1")} />
                <span className="@max-[480px]/editor:sr-only">Save</span>
              </button>
              <button
                onClick={() => {

                  on_change(name, "");

                }}
                type="button"
              >
                <__Icon class_name="size-[22px]" src={get_icon("trash-can")} />
                <span className="@max-[480px]/editor:sr-only">Clear</span>
              </button>
              <input
                accept     = ".lua,.luau,.txt"
                aria-label = "Open script file"
                hidden
                onChange = {(event) => void open_file(event)}
                ref      = {__file_input}
                type     = "file"
              />
            </div>
          </main>
          <AnimatePresence initial={false}>
            {console_open && !console_detached && (
              <motion.div
                animate    = {{ opacity: 1, scaleY: 1 }}
                className  = "col-span-full row-start-2"
                exit       = {{ opacity: 0, scaleY: __reduced_motion ? 1 : 0.6 }}
                initial    = {{ opacity: 0, scaleY: __reduced_motion ? 1 : 0.6 }}
                transition = {{ duration: __reduced_motion ? 0 : 0.16, ease: __window_ease }}
              >
                <div
                  aria-label       = "Resize LuaVM console"
                  aria-orientation = "horizontal"
                  aria-valuemax    = {__layout.limits.console}
                  aria-valuemin    = {86}
                  aria-valuenow    = {Math.round(__layout.console_height)}
                  className        = "group flex h-full cursor-row-resize touch-none items-center justify-center outline-none"
                  onKeyDown        = {(event) => __layout.key_down("console", event)}
                  onPointerDown    = {(event) => __layout.start("console", event)}
                  role             = "separator"
                  tabIndex         = {0}
                  title            = "Drag to resize console. Arrow keys also adjust height."
                >
                  <span className="h-[3px] w-9 rounded-full bg-settings-text-secondary opacity-0 group-hover:opacity-100 group-focus-visible:bg-settings-accent-500 group-focus-visible:opacity-100 group-active:opacity-100" />
                </div>
              </motion.div>
            )}
          </AnimatePresence>
          <AnimatePresence initial={false}>
            {console_open && !console_detached && (
              <motion.div
                animate    = {{ opacity: 1, y: 0 }}
                className  = "col-span-full row-start-3 min-h-0"
                exit       = {{ opacity: 0, y: __reduced_motion ? 0 : 12 }}
                initial    = {{ opacity: 0, y: __reduced_motion ? 0 : 12 }}
                transition = {{ duration: __reduced_motion ? 0 : 0.2, ease: __window_ease }}
              >
                <__LuaConsole
                  actions={console_actions(false)}
                  floating
                  notices = {__console_notices}
                  output  = {__console_output}
                />
              </motion.div>
            )}
          </AnimatePresence>
        </motion.div>
        <AnimatePresence initial={false}>
          {!__layout.maximized && (
            <motion.button
              animate       = {{ opacity: 1, scale: 1 }}
              aria-label    = "Resize LuaVM window"
              className     = "absolute right-0 bottom-0 z-40 size-7 cursor-nwse-resize! touch-none border-0 bg-transparent p-0 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-settings-accent-500"
              exit          = {{ opacity: 0, scale: __reduced_motion ? 1 : 0.7 }}
              initial       = {{ opacity: 0, scale: __reduced_motion ? 1 : 0.7 }}
              onKeyDown     = {(event) => __layout.key_down("frame", event)}
              onPointerDown = {(event) => __layout.start("frame", event)}
              title         = "Drag to resize window. Arrow keys also adjust size."
              transition    = {{ duration: __reduced_motion ? 0 : 0.16, ease: __window_ease }}
              type          = "button"
            >
              <span
                aria-hidden = "true"
                className   = "absolute right-2 bottom-2 size-2.5 rounded-br-[7px] border-r border-b border-settings-border-hover"
              />
              <span
                aria-hidden = "true"
                className   = "absolute right-2 bottom-2 size-4 rounded-br-[10px] border-r border-b border-settings-border"
              />
            </motion.button>
          )}
        </AnimatePresence>
      </motion.section>
      <AnimatePresence>
        {console_open && console_detached && (
          <motion.aside
            animate       = {{ ...__layout.console_window, filter: "blur(0px)", opacity: 1, scale: 1 }}
            aria-label    = "LuaVM console window"
            data-v2-frame = "lua-console"
            aria-modal    = "false"
            className     = "pointer-events-auto absolute top-0 left-0 z-50 flex flex-col overflow-hidden rounded-[22px] border border-settings-border bg-settings-full p-2 shadow-[0_26px_80px_#0006]"
            exit={{
              ...__layout.console_window,
              filter: __reduced_motion ? "blur(0px)" : "blur(3px)",
              opacity: 0,
              scale: __reduced_motion ? 1 : 0.95,
              y: __layout.console_window.y + (__reduced_motion ? 0 : 14)
            }}
            initial={{
              ...__layout.console_window,
              filter: __reduced_motion ? "blur(0px)" : "blur(3px)",
              opacity: 0,
              scale: __reduced_motion ? 1 : 0.95,
              y: __layout.console_window.y + (__reduced_motion ? 0 : 14)
            }}
            role="dialog"
            transition={
              __reduced_motion || __layout.dragging ? { duration: 0 } : { duration: 0.24, ease: __window_ease }
            }
          >
            <header
              className     = "flex h-10 shrink-0 touch-none select-none cursor-grab items-center gap-2 px-2 active:cursor-grabbing"
              onPointerDown = {(event) => __layout.start("detached_drag", event)}
            >
              <__Icon class_name="size-[18px] text-settings-text-secondary" src={get_icon("console")} />
              <span className="text-[13px] font-normal text-settings-text-primary">Console</span>
              <div
                aria-label    = "Console actions"
                className     = {__styles.__console_actions}
                onPointerDown = {(event) => event.stopPropagation()}
              >
                {console_actions(true)}
              </div>
            </header>
            <div className="min-h-0 flex-1">
              <__LuaConsole floating notices={__console_notices} output={__console_output} />
            </div>
            <motion.button
              aria-label    = "Resize console window"
              className     = "absolute right-0 bottom-0 z-40 size-7 cursor-nwse-resize! touch-none border-0 bg-transparent p-0 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-settings-accent-500"
              onKeyDown     = {(event) => __layout.key_down("detached_resize", event)}
              onPointerDown = {(event) => __layout.start("detached_resize", event)}
              title         = "Drag to resize console. Arrow keys also adjust size."
              type          = "button"
              whileTap      = {{ scale: __reduced_motion ? 1 : 0.88 }}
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
          </motion.aside>
        )}
      </AnimatePresence>
    </div>

  );

}
