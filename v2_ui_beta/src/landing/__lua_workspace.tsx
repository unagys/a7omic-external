import { motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState, type ChangeEvent } from "react";

import __logo from "../assets/__logo.svg";
import { __Icon } from "../components/__icon";
import { __LuaEditor } from "../components/__lua_editor";
import { __LuaConsole, type lua_notice, type lua_output } from "../components/__lua_console";
import { get_icon } from "../lib/__icon_services";
import { use_lua_layout } from "../lib/__lua_layout";

type workspace_file = { id: string; name: string; source: string };
type workspace_session = { active: string; tabs: workspace_file[]; closed: workspace_file[] };
type props = {

  can_execute: boolean;
  error: string | null;
  globals: readonly string[];
  name: string;
  on_change: (name: string, source: string) => void;
  on_close: () => void;
  on_minimize: () => void;
  on_execute: () => void;
  on_stop: (() => void) | undefined;
  on_timeout: (value: string) => void;
  output: readonly lua_output[];
  pending: boolean;
  preview: boolean;
  run_error: string | null;
  run_status: string | null;
  source: string;
  status: string;
  timeout: string;

};

const __files_key   = "a7omic.luavm.workspace.files.v1";
const __session_key = "a7omic.luavm.workspace.session.v1";
const __source_max  = 256 * 1_024;
export const __workspace_source = "";

const __styles = {

  __position: "pointer-events-none absolute inset-x-4 top-4 bottom-[94px]",
  __window: "pointer-events-auto @container/workspace absolute top-0 left-0 flex flex-col overflow-hidden rounded-[32px] bg-settings-full px-5 pb-5 text-[16px] font-medium text-settings-text-primary shadow-[0_26px_90px_#0008] data-[compact=true]:px-3 data-[compact=true]:pb-3 [&_svg]:size-[22px] [&_svg]:shrink-0 [&_button]:cursor-pointer [&_button:disabled]:cursor-default [&_button:hover:not(:disabled)]:text-settings-text-primary [&_button:focus-visible]:outline-2 [&_button:focus-visible]:outline-offset-3 [&_button:focus-visible]:outline-settings-accent-500 [&_input:focus-visible]:outline-2 [&_input:focus-visible]:outline-settings-accent-500 [&_select:focus-visible]:outline-2 [&_select:focus-visible]:outline-settings-accent-500 [&_h2]:m-0 [&_h2]:text-[14px] [&_h2]:font-semibold [&_h2]:text-settings-text-secondary",
  __header: "flex touch-none h-[79px] shrink-0 items-center gap-[38px] px-2 @max-[1000px]/workspace:gap-6 @max-[760px]/workspace:h-16 @max-[760px]/workspace:gap-[18px] @max-[760px]/workspace:px-0.5 @max-[540px]/workspace:gap-[15px]",
  __logo: "size-6 object-contain",
  __navigation: "flex items-center gap-[31px] @max-[1000px]/workspace:gap-5 @max-[540px]/workspace:gap-[13px] [&_button]:flex [&_button]:items-center [&_button]:gap-[11px] [&_button]:font-semibold [&_button]:whitespace-nowrap [&_button]:text-settings-text-secondary [&_button[aria-current=page]]:text-settings-text-primary [&_button:disabled]:text-settings-text-tertiary ",
  __window_actions: "ml-auto flex items-center gap-[17px] text-settings-text-secondary @max-[1000px]/workspace:gap-2.5 @max-[540px]/workspace:gap-1.5 [&_button]:grid [&_button]:size-7 [&_button]:rounded-md [&_button:hover]:bg-settings-primary [&_button]:place-items-center [&_button:first-child]:mr-[11px] @max-[540px]/workspace:[&_button:first-child]:mr-0 [&_svg]:size-[19px]! [&_button:first-child_svg]:size-6!",
  __layout: "relative grid min-h-0 flex-1",
  __panel: "rounded-[20px] bg-settings-secondary",
  __files: "col-start-1 row-start-1 flex min-h-0 flex-col px-[15px] pt-[17px] pb-[15px] @max-[760px]/workspace:px-2.5 @max-[760px]/workspace:pt-3 [&_h2]:mt-[21px] [&_h2]:mb-[13px]",
  __search: "flex h-[45px] shrink-0 items-center gap-3 rounded-[16px] bg-settings-primary px-[14px] text-settings-text-secondary @max-[760px]/workspace:gap-[7px] @max-[760px]/workspace:px-2.5 [&_svg]:size-[21px]! [&_input]:min-w-0 [&_input]:w-full [&_input]:border-0 [&_input]:bg-transparent [&_input]:text-[16px] [&_input]:font-semibold [&_input]:outline-none [&_input::placeholder]:text-settings-text-secondary @max-[760px]/workspace:[&_input]:text-[12px]",
  __file_list: "min-h-0 flex-1 overflow-auto [scrollbar-color:#404040_transparent] [scrollbar-width:thin]",
  __file: "group flex min-h-16 w-full items-center gap-[18px] py-2 text-left @max-[1000px]/workspace:gap-3",
  __file_icon: "size-6 text-settings-text-tertiary",
  __file_name: "flex min-w-0 flex-1 flex-col [&_strong]:block [&_strong]:truncate [&_strong]:text-[17px] [&_strong]:leading-[23px] [&_strong]:font-medium [&_strong]:text-settings-text-primary [&_span]:truncate [&_span]:text-[16px] [&_span]:leading-[22px] [&_span]:text-settings-text-secondary @max-[760px]/workspace:[&_strong]:text-[14px] @max-[760px]/workspace:[&_span]:text-[12px]",
  __file_arrow: "ml-auto w-[19px]! text-settings-text-secondary group-hover:opacity-100 @max-[760px]/workspace:hidden",
  __empty: "grid h-full place-items-center px-3 py-6 text-center text-[13px] leading-[22px] text-settings-text-secondary",
  __editor_panel: "@container/editor relative row-start-1 flex min-h-0 min-w-0 flex-col overflow-hidden px-[13px] pt-4",
  __tabs: "flex h-9 shrink-0 items-stretch gap-1.5 overflow-x-auto [scrollbar-width:none]",
  __tab: "flex max-w-[190px] shrink-0 items-center gap-3 rounded-xl px-3 text-[14px] [&_[role=tab]]:min-w-[76px] [&_[role=tab]]:truncate [&_[role=tab]]:text-left @max-[760px]/workspace:[&_[role=tab]]:min-w-[60px]",
  __tab_close: "grid place-items-center text-settings-text-secondary",
  __new_tab: "grid w-7 shrink-0 place-items-center text-settings-text-secondary",
  __toolbar: "absolute bottom-[14px] left-[14px] z-20 flex h-16 items-center gap-[25px] self-start rounded-[22px] bg-settings-full px-7 text-settings-text-secondary @max-[1000px]/workspace:gap-[17px] @max-[1000px]/workspace:px-[17px] @max-[480px]/editor:h-[50px] @max-[480px]/editor:gap-4 @max-[480px]/editor:px-[13px] [&_button]:flex [&_button]:items-center [&_button]:gap-[11px] [&_button]:text-[16px] [&_button]:font-medium [&_button]:whitespace-nowrap [&_button:disabled]:text-settings-text-tertiary [&_svg]:size-[23px]! @max-[480px]/editor:[&_button]:gap-0  @max-[480px]/editor:[&_svg]:size-[21px]!",
  __options: "min-h-0 flex-1 overflow-auto px-[14px] py-[22px] text-[14px] text-settings-text-secondary [&_h2]:mb-[22px] [&_h2]:text-[17px] [&_h2]:text-settings-text-primary [&_label]:mb-[14px] [&_label]:flex [&_label]:items-center [&_label]:justify-between [&_label]:gap-4 [&_input]:w-40 [&_input]:rounded-lg [&_input]:border [&_input]:border-settings-border [&_input]:bg-settings-primary [&_input]:px-2.5 [&_input]:py-2 [&_select]:w-40 [&_select]:rounded-lg [&_select]:border [&_select]:border-settings-border [&_select]:bg-settings-primary [&_select]:px-2.5 [&_select]:py-2 [&_p]:mt-4 [&_p]:leading-[21px] [&_p]:text-settings-text-secondary",

} as const;
function filename(value: string) {

  const name = value.trim().replace(/[<>:"/\\|?*\x00-\x1f]/g, "_") || "unnamed";

  return /\.(lua|luau|txt)$/i.test(name) ? name : `${name}.lua`;

}

function new_file(name = "untitled.lua", source = ""): workspace_file {

  const bytes = crypto.getRandomValues(new Uint8Array(16));
  const id    = Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");

  return { id, name, source };

}

function valid_file(value: unknown): value is workspace_file {

  if (!value || typeof value !== "object") return false;
  const file = value as Partial<workspace_file>;

  return typeof file.id === "string" && typeof file.name === "string"
    && typeof file.source === "string" && file.source.length <= __source_max;

}

function load_session(fallback: workspace_file): workspace_session {

  try {

    const value = JSON.parse(window.localStorage.getItem(__session_key) ?? "null") as Partial<workspace_session> | null;
    const tabs  = Array.isArray(value?.tabs) ? value.tabs.filter(valid_file).slice(0, 24) : [];

    if (tabs.length) return { active: tabs.some((file) => file.id === value?.active) ? value!.active! : tabs[0]!.id, tabs, closed: Array.isArray(value?.closed) ? value.closed.filter(valid_file).slice(-10) : [] };

  } catch {

    // a broken draft must not prevent opening the editor

  }

  return { active: fallback.id, tabs: [fallback], closed: [] };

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

/**BEGIN lua workspace */
export function __LuaWorkspace({ can_execute, error, globals, name, on_change, on_close, on_minimize, on_execute, on_stop, on_timeout, output, pending, preview, run_error, run_status, source, status, timeout }: props) {

  const __reduced_motion                = useReducedMotion();
  const __layout                       = use_lua_layout();
  const [__session]                    = useState(() => load_session(new_file(filename(name), source)));
  const __initialized                  = useRef(false);
  const __file_input                   = useRef<HTMLInputElement>(null);
  const __search                       = useRef<HTMLInputElement>(null);
  const [tabs, set_tabs]               = useState(__session.tabs);
  const [active, set_active]           = useState(__session.active);
  const [closed, set_closed]           = useState(__session.closed);
  const [files, set_files]             = useState(load_files);
  const [query, set_query]             = useState("");
  const [section, set_section]         = useState("overview");
  const [sidebar, set_sidebar]         = useState(true);
  const [mobile_files, set_mobile_files] = useState(false);
  const [message, set_message]         = useState<string | null>(null);
  const [file_error, set_file_error]   = useState<string | null>(null);
  const [font_size, set_font_size]     = useState("16");
  const [save_name, set_save_name]     = useState<string | null>(null);
  const __filtered                     = files.filter((file) => file.name.toLowerCase().includes(query.toLowerCase()));
  const __narrow                       = __layout.view.width - (__layout.view.width <= 760 ? 24 : 40) <= 540;
  const __show_sidebar                 = sidebar && !__narrow;
  const __notices: lua_notice[]         = [{ id: "connection", level: "info", message: status }];

  if (run_status) __notices.push({ id: "run", level: run_error ? "error" : "info", message: run_status });
  if (message) __notices.push({ id: "workspace", level: "info", message });
  if (error || file_error || run_error) __notices.push({ id: "error", level: "error", message: (error ?? file_error ?? run_error)! });
  if (!output.length && __notices.length === 1) __notices.push({ id: "hint", level: "info", message: preview ? "Open a script or start writing in the editor." : "Script output will appear here." });

  useEffect(() => {

    if (!__initialized.current) {

      __initialized.current = true;
      const file = __session.tabs.find((item) => item.id === __session.active)!;

      on_change(file.name, file.source);
      return;

    }
    set_tabs((current) => current.map((file) => file.id === active ? { ...file, name: filename(name), source } : file));

  }, [active, name, source]);

  useEffect(() => {

    try {

      window.localStorage.setItem(__session_key, JSON.stringify({ tabs, active, closed } satisfies workspace_session));

    } catch {

      set_file_error("Could not preserve your open tabs. Copy your scripts before closing this app.");

    }

  }, [active, closed, tabs]);

  function select_tab(file: workspace_file) {

    set_active(file.id);
    on_change(file.name, file.source);
    set_section("overview");
    set_mobile_files(false);

  }

  function add_tab(file?: workspace_file) {

    const next = file ?? new_file(`untitled-${tabs.length + 1}.lua`);
    const open = tabs.find((item) => item.id === next.id);

    if (!open && tabs.length >= 24) { set_file_error("Close a tab before opening another script."); return false; }
    if (!open) set_tabs((current) => [...current, next]);
    select_tab(open ?? next);
    return true;

  }

  function close_tab(id: string) {

    const closing = tabs.find((file) => file.id === id);
    const remaining = tabs.filter((file) => file.id !== id);

    if (closing) set_closed((current) => [...current, closing].slice(-10));
    if (!remaining.length) remaining.push(new_file());
    set_tabs(remaining);
    if (id === active) select_tab(remaining[Math.max(0, tabs.findIndex((file) => file.id === id) - 1)] ?? remaining[0]!);

  }

  function save_file() {

    if (!files.some((file) => file.id === active)) { set_save_name(filename(name)); return; }
    persist_file({ id: active, name: filename(name), source });

  }

  function persist_file(file: workspace_file) {

    if (files.length >= 50 && !files.some((item) => item.id === file.id)) { set_file_error("Workspace storage supports up to 50 saved scripts."); return false; }
    if (new TextEncoder().encode(file.source).byteLength > __source_max) { set_file_error("Scripts must be smaller than 256 KB."); return false; }
    if (files.some((item) => item.name.toLowerCase() === file.name.toLowerCase() && item.id !== file.id)) { set_file_error("A file with this name already exists. Choose a different name."); return false; }
    const next = files.some((item) => item.id === file.id)
      ? files.map((item) => item.id === file.id ? file : item) : [...files, file];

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

      if (existing?.source === content) { add_tab(existing); return; }
      if (existing) imported.name = filename(`${file.name.replace(/\.(lua|luau|txt)$/i, "")}-${imported.id.slice(0, 6)}`);
      persist_file(imported);
      add_tab(imported);
      set_message(`Opened ${file.name}`);

    } catch {

      set_file_error("Could not read this file.");

    }

  }

  return (

    <div className={__styles.__position}>
      <motion.section
        animate    = {{ ...__layout.view, opacity: 1 }}
        aria-label = "LuaVM workspace"
        className  = {`${__styles.__window} ${__layout.dragging ? "select-none" : ""}`}
        data-compact={__layout.view.width <= 760}
        data-lua-workspace="true"
        initial    = {{ ...__layout.view, opacity: 0 }}
        onKeyDown  = {(event) => {

          if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {

            event.preventDefault();
            save_file();

          }
          if ((event.ctrlKey || event.metaKey) && event.shiftKey && event.key.toLowerCase() === "t") {

            event.preventDefault();
            reopen_tab();

          }

        }}
        transition = {{ duration: 0, opacity: { duration: __reduced_motion ? 0 : 0.18 } }}
      >
        <header className={`${__styles.__header} ${__layout.maximized ? "" : "cursor-grab active:cursor-grabbing"}`} onPointerDown={(event) => __layout.start("drag", event)} onDoubleClick={(event) => {

          if (!(event.target as HTMLElement).closest("button, input, select")) __layout.toggle_maximized();

        }} title="Drag to move. Double-click to maximize or restore.">
          <img alt="A7OMIC" className={__styles.__logo} src={__logo} />
          <nav aria-label="Workspace navigation" className={__styles.__navigation}>
            <button aria-label="Overview" aria-current={section === "overview" ? "page" : undefined} onClick={() => set_section("overview")} type="button"><__Icon class_name="size-[22px]" src={get_icon("home-line")} /> <span className="@max-[760px]/workspace:sr-only">Overview</span></button>
            <button aria-label="Scripts" aria-current={section === "scripts" ? "page" : undefined} onClick={() => { set_section("scripts"); set_sidebar(true); set_mobile_files(true); requestAnimationFrame(() => __search.current?.focus()); }} type="button"><__Icon class_name="size-[22px]" src={get_icon("code")} /> <span className="@max-[760px]/workspace:sr-only">Scripts</span></button>
            <button aria-label="Options" aria-current={section === "options" ? "page" : undefined} onClick={() => set_section((current) => current === "options" ? "overview" : "options")} type="button"><__Icon class_name="size-[22px]" src={get_icon("settings-gear-2")} /> <span className="@max-[760px]/workspace:sr-only">Options</span></button>
          </nav>
          <div className={__styles.__window_actions}>
            <button aria-label="Toggle workspace sidebar" aria-pressed={__narrow ? mobile_files : sidebar} onClick={() => { if (__narrow) { set_sidebar(true); set_mobile_files((value) => !value); } else set_sidebar((value) => !value); }} title={(__narrow ? mobile_files : sidebar) ? "Hide sidebar" : "Show sidebar"} type="button"><__Icon class_name="size-[22px]" src={get_icon((__narrow ? mobile_files : sidebar) ? "sidebar-simple-left-wide" : "sidebar-hidden-left-wide")} /></button>
            <button aria-label="Minimize LuaVM" onClick={on_minimize} title="Minimize to dock" type="button"><__Icon class_name="size-[22px]" src={get_icon("minus-large")} /></button>
            <button aria-label={__layout.maximized ? "Restore LuaVM" : "Maximize LuaVM"} onClick={__layout.toggle_maximized} title={__layout.maximized ? "Restore previous size" : "Maximize workspace"} type="button"><__Icon class_name="size-[22px]" src={get_icon(__layout.maximized ? "layout-window" : "expand-simple")} /></button>
            <button aria-label="Close LuaVM" onClick={on_close} title="Close workspace. Drafts are preserved." type="button"><__Icon class_name="size-[22px]" src={get_icon("cross-large")} /></button>
          </div>
        </header>
        <motion.div animate={{ gridTemplateColumns: __show_sidebar ? `${__layout.sidebar_width}px 12px minmax(0, 1fr)` : "minmax(0, 1fr)", gridTemplateRows: `minmax(0, 1fr) 12px ${__layout.console_height}px` }} className={__styles.__layout} initial={false} transition={{ duration: 0 }}>
          <aside aria-label="Workspace files" className={`${__styles.__panel} ${__styles.__files} ${sidebar ? "" : "hidden"} ${mobile_files ? "@max-[540px]/workspace:absolute @max-[540px]/workspace:inset-y-0 @max-[540px]/workspace:left-0 @max-[540px]/workspace:z-30 @max-[540px]/workspace:flex @max-[540px]/workspace:w-[230px]" : "@max-[540px]/workspace:hidden"}`}>
            <label className={__styles.__search}><__Icon class_name="size-[22px]" src={get_icon("magnifying-glass", "reversed")} /><input aria-label="Search workspace" onChange={(event) => set_query(event.target.value)} placeholder="Search workspace" ref={__search} value={query} /></label>
            <div className="flex items-center justify-between">
              <h2>Workspace files</h2>
              <div className="flex gap-2 text-settings-text-secondary">
                <button aria-label="Create workspace script" onClick={() => add_tab()} type="button"><__Icon class_name="size-4" src={get_icon("plus-large")} /></button>
                <button aria-label="Import workspace script" onClick={() => __file_input.current?.click()} type="button"><__Icon class_name="size-4" src={get_icon("folder-open")} /></button>
              </div>
            </div>
            <div className={__styles.__file_list}>
              {__filtered.map((file) => <button aria-label={`Open ${file.name}`} aria-pressed={file.id === active} className={`${__styles.__file} ${file.id === active ? "[&_strong]:text-settings-text-primary!" : ""}`} key={file.id} onClick={() => add_tab(file)} type="button">
                <__Icon class_name={__styles.__file_icon} src={get_icon("file-bend")} />
                <span className={__styles.__file_name}><strong>{file.name.replace(/\.(lua|luau|txt)$/i, "")}</strong><span>{file.name}</span></span>
                <__Icon src={get_icon("arrow-right")} class_name={`${__styles.__file_arrow} ${file.id === active ? "opacity-100" : "opacity-0"}`} />
              </button>)}
              {!__filtered.length && <div className={__styles.__empty}>
                <p>{query ? "No matching files" : "No saved scripts"}</p>
              </div>}
            </div>
          </aside>
          {__show_sidebar && <div aria-label="Resize workspace sidebar" aria-orientation="vertical" aria-valuemax={__layout.limits.sidebar} aria-valuemin={160} aria-valuenow={Math.round(__layout.sidebar_width)} className="group col-start-2 row-start-1 flex cursor-col-resize touch-none items-center justify-center outline-none focus-visible:bg-settings-primary" onKeyDown={(event) => __layout.key_down("sidebar", event)} onPointerDown={(event) => __layout.start("sidebar", event)} role="separator" tabIndex={0} title="Drag to resize sidebar. Arrow keys also adjust width."><span className="h-9 w-[3px] rounded-full bg-settings-border group-hover:bg-settings-text-secondary group-focus-visible:bg-settings-accent-500" /></div>}
          <main className={`${__styles.__panel} ${__styles.__editor_panel} ${__show_sidebar ? "col-start-3" : "col-start-1"}`}>
            <div className={__styles.__tabs} role="tablist" aria-label="Open scripts">
              {tabs.map((file) => <div className={`${__styles.__tab} ${active === file.id ? "bg-settings-primary text-settings-text-secondary" : "text-settings-text-tertiary"}`} key={file.id}>
                <button aria-controls="lua-source-panel" aria-selected={active === file.id} id={`lua-${file.id}`} onClick={() => select_tab(file)} role="tab" type="button">{file.name}<span aria-hidden="true" className="ml-1 text-settings-accent-500">{file.source && !files.some((saved) => saved.id === file.id && saved.source === file.source && saved.name === file.name) ? " *" : ""}</span></button>
                <button aria-label={`Close ${file.name}`} className={__styles.__tab_close} onClick={() => close_tab(file.id)} type="button"><__Icon class_name="size-4" src={get_icon("cross-large")} /></button>
              </div>)}
              <button aria-label="New script" className={__styles.__new_tab} onClick={() => add_tab()} type="button"><__Icon class_name="size-[18px]" src={get_icon("plus-large")} /></button>
            </div>
            {section === "options" ? <div className={__styles.__options}>
              <h2>Workspace options</h2>
              <label>Script name<input aria-label="Workspace script name" maxLength={64} onChange={(event) => on_change(event.target.value, source)} value={name} /></label>
              <label>Runtime<select aria-label="Workspace runtime" onChange={(event) => on_timeout(event.target.value)} value={timeout}>{["Persistent", "5 seconds", "15 seconds", "60 seconds"].map((value) => <option key={value}>{value}</option>)}</select></label>
              <label>Editor size<select aria-label="Editor size" onChange={(event) => set_font_size(event.target.value)} value={font_size}>{["14", "16", "18"].map((value) => <option key={value} value={value}>{value} px</option>)}</select></label>
              <div className="flex flex-wrap gap-3">
                <button className="rounded-lg border border-settings-border px-3 py-2 disabled:opacity-40" disabled={!closed.length} onClick={reopen_tab} type="button">Reopen closed tab</button>
              </div>
              <p>{preview ? "Execution requires an attached client. Your scripts are saved locally." : status}</p>
              <p>Ctrl+Space: autocomplete · Ctrl+Enter: execute · Ctrl+S: save · Ctrl+Shift+T: reopen tab</p>
              <p>LuaVM runs in A7OMIC's external Luau runtime. Saved files stay in this app's local workspace.</p>
            </div> : <div aria-labelledby={`lua-${active}`} className="relative min-h-0 flex-1 pt-[26px]" id="lua-source-panel" role="tabpanel">
              <__LuaEditor document_id={active} font_size={Number(font_size)} globals={globals} on_change={(value) => on_change(name, value)} on_execute={can_execute ? on_execute : undefined} value={source} />
            </div>}
            <div className={__styles.__toolbar} aria-label="Script actions">
              {on_stop ? <button disabled={pending} onClick={on_stop} type="button"><__Icon class_name="size-[22px]" src={get_icon("stop")} /><span className="@max-[480px]/editor:sr-only">Stop</span></button> : <button disabled={!can_execute} onClick={on_execute} title={can_execute ? "Execute script" : status} type="button"><__Icon class_name="size-[22px]" src={get_icon("play")} /><span className="@max-[480px]/editor:sr-only">{pending ? "Starting…" : "Execute"}</span></button>}
              <button onClick={() => __file_input.current?.click()} type="button"><__Icon class_name="size-[22px]" src={get_icon("folder-open")} /><span className="@max-[480px]/editor:sr-only">Open</span></button>
              <button onClick={save_file} type="button"><__Icon class_name="size-[22px]" src={get_icon("floppy-disk-1")} /><span className="@max-[480px]/editor:sr-only">Save</span></button>
              <button onClick={() => { on_change(name, ""); }} type="button"><__Icon class_name="size-[22px]" src={get_icon("trash-can")} /><span className="@max-[480px]/editor:sr-only">Clear</span></button>
              <input accept=".lua,.luau,.txt" aria-label="Open script file" hidden onChange={(event) => void open_file(event)} ref={__file_input} type="file" />
            </div>
          </main>
          <div aria-label="Resize LuaVM console" aria-orientation="horizontal" aria-valuemax={__layout.limits.console} aria-valuemin={86} aria-valuenow={Math.round(__layout.console_height)} className="group col-span-full row-start-2 flex cursor-row-resize touch-none items-center justify-center outline-none focus-visible:bg-settings-primary" onKeyDown={(event) => __layout.key_down("console", event)} onPointerDown={(event) => __layout.start("console", event)} role="separator" tabIndex={0} title="Drag to resize console. Arrow keys also adjust height."><span className="h-[3px] w-9 rounded-full bg-settings-border group-hover:bg-settings-text-secondary group-focus-visible:bg-settings-accent-500" /></div>
          <__LuaConsole notices={__notices} output={output} />
        </motion.div>
        {!__layout.maximized && <button aria-label="Resize LuaVM window" className="absolute right-0 bottom-0 z-40 size-7 cursor-nwse-resize! touch-none border-0 bg-transparent p-0 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-settings-accent-500" onKeyDown={(event) => __layout.key_down("frame", event)} onPointerDown={(event) => __layout.start("frame", event)} title="Drag to resize window. Arrow keys also adjust size." type="button">
          <span aria-hidden="true" className="absolute right-2 bottom-2 size-2.5 rounded-br-[7px] border-r border-b border-white/35" />
          <span aria-hidden="true" className="absolute right-2 bottom-2 size-4 rounded-br-[10px] border-r border-b border-white/12" />
        </button>}
        {save_name !== null && <div className="absolute inset-0 z-50 grid place-items-center rounded-[32px] bg-settings-full p-5">
          <form aria-label="Save script" aria-modal="true" onKeyDown={(event) => {

            if (event.key === "Escape") { event.stopPropagation(); set_save_name(null); return; }
            if (event.key !== "Tab") return;
            const controls = event.currentTarget.querySelectorAll<HTMLElement>("input, button");
            const first = controls[0];
            const last = controls[controls.length - 1];

            if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last?.focus(); }
            else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first?.focus(); }

          }} className="w-full max-w-[380px] rounded-2xl border border-settings-border bg-settings-full p-6 shadow-2xl" onSubmit={(event) => {

            event.preventDefault();
            const next_name = filename(save_name);

            if (!persist_file({ id: active, name: next_name, source })) return;
            on_change(next_name, source);
            set_save_name(null);

          }} role="dialog">
            <h2>Save to workspace</h2>
            <label className="mt-5 block text-[13px] text-settings-text-secondary">File name<input aria-label="File name" autoFocus className="mt-2 block w-full rounded-lg border border-settings-border bg-settings-secondary px-3 py-2.5 text-settings-text-primary outline-none" maxLength={64} onChange={(event) => set_save_name(event.target.value)} value={save_name} /></label>
            {file_error && <p className="mt-3 text-[12px] text-[#e77777]">{file_error}</p>}
            <div className="mt-6 flex justify-end gap-3">
              <button className="rounded-lg px-3 py-2 text-settings-text-secondary" onClick={() => { set_save_name(null); set_file_error(null); }} type="button">Cancel</button>
              <button className="rounded-lg bg-settings-accent-500 px-4 py-2 text-white" type="submit">Save script</button>
            </div>
          </form>
        </div>}
      </motion.section>
    </div>

  );

}
