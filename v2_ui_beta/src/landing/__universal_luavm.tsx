import {
  RiCodeSSlashLine,
  RiDeleteBinLine,
  RiFileCodeLine,
  RiPlayFill,
  RiRefreshLine,
  RiStopFill,
} from "@remixicon/react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import {
  __SettingsButton as __Button,
  __SettingsNotice as __Notice,
  __SettingsSelect as __Select,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __Row,
} from "../components/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../lib/__bridge";
import { __LuaVmControls } from "./__luavm_controls";
import type { settings_snapshot, settings_store } from "../lib/__settings_state";
import { shallow_equal, use_settings } from "../lib/__use_settings";
import __input_monitor_source from "../lib/__input_monitor.luau?raw";
import { __LuaWorkspace, __workspace_source } from "./__lua_workspace";

type luavm_tab = "capabilities" | "controls" | "editor" | "scripts";
type luavm_status = "cancelled" | "failed" | "queued" | "running" | "succeeded" | "timed_out";
type output_level = "error" | "info" | "warning";

type luavm_output = {

  level: output_level;
  message: string;
  runId: string;
  sequence: number;
  timestampMs: number;

};

type luavm_run = {

  cancelRequested: boolean;
  error: string | null;
  finishedAtMs: number | null;
  id: string;
  name: string;
  output: luavm_output[];
  outputDropped: number;
  startedAtMs: number | null;
  status: luavm_status;
  submittedAtMs: number;
  targetGeneration: string;
  timeoutMs: number | null;
  unsafeMode: boolean;
  usedMemoryBytes: number | null;
  workspaceDelete: boolean;
  workspaceWrite: boolean;

};

type luavm_state = {

  activeRunId: string | null;
  activeRunIds: string[];
  queued: number;
  running: number;
  runs: luavm_run[];
  updatedAtMs: number;

};

type luavm_limits = {

  clipboardBytes: number;
    concurrentRuns: number;
    continuousVmSlices: number;
  defaultRuntimeMs: number | null;
  descendantNodes: number;
  hostCalls: number;
  httpResponseBytes: number;
  maximumRuntimeMs: number;
  memoryBytes: number;
  outputLines: number;
  queuedRuns: number;
  sourceBytes: number;
  workspaceBytes: number;
  workspaceFileBytes: number;

};

type luavm_capabilities = {

  classes: string[];
  dataTypes: string[];
  engine: string;
  globals: string[];
  libraries: string[];
  limits: luavm_limits;
  mode: string;
  readOnly: boolean;
  safeByDefault: boolean;
  sandboxed: boolean;
  targetBound: boolean;
  unavailable: string[];
  unsafeModeAvailable: boolean;
  workspaceDeleteAvailable: boolean;
  workspaceWriteAvailable: boolean;

};

type live_script = {

  address: string;
  className: string;
  name: string;
  path: string;

};

type script_scan = {

  scannedNodes: number;
  scripts: live_script[];
  skippedNodes: number;
  truncated: boolean;

};

type script_hash = {

  bytecodeBytes: number;
  hash: string;
  script: live_script;

};

type script_bytecode = script_hash & {

  bytecode: string;
  compressedBytes: number;
  encoding: string;

};

type script_decompile = script_hash & {

  decompiler: string;
  source: string;
  sourceBytes: number;

};

type script_inspection = {

  bytecode: script_bytecode | null;
  decompile: script_decompile | null;
  hash: script_hash | null;

};

type draft = {

  name: string;
  source: string;
  timeout: string;

};

type props = {

  store?: settings_store | undefined;
  workspace?: boolean;
  on_close?: () => void;
  on_minimize?: () => void;

};

const __empty_state: luavm_state = {

  activeRunId: null,
  activeRunIds: [],
  queued: 0,
  running: 0,
  runs: [],
  updatedAtMs: 0,

};

const __empty_inspection: script_inspection = {

  bytecode: null,
  decompile: null,
  hash: null,

};

const __starter_source = `local players = game:GetService("Players")

print("executor", identifyexecutor())
print("players", #players:GetPlayers())`;

const __draft_key = "a7omic.external_luavm.draft.v1";
const __timeout_options = ["Persistent", "5 seconds", "15 seconds", "60 seconds"] as const;
const __tabs: readonly { id: luavm_tab; label: string }[] = [

  { id: "editor", label: "Editor" },
  { id: "scripts", label: "Live scripts" },
  { id: "controls", label: "Controls" },
  { id: "capabilities", label: "Capabilities" },

];

const __status_labels: Record<luavm_status, string> = {

  cancelled: "Cancelled",
  failed: "Failed",
  queued: "Queued",
  running: "Running",
  succeeded: "Succeeded",
  timed_out: "Timed out",

};

function select_luavm(snapshot: settings_snapshot) {

  const app = snapshot.state;

  return app ? {

    connection: app.connection,
    profile_status: app.profile_status,
    selected_game: app.selected_game,
    target_generation: app.target_generation,
    target_pid: app.target_pid,

  } : null;

}

function load_draft(workspace = false): draft {

  const fallback = { name: workspace ? "tab1" : "main", source: workspace ? __workspace_source : __starter_source, timeout: "15 seconds" };

  try {

    const value = JSON.parse(window.localStorage.getItem(__draft_key) ?? "null") as Partial<draft> | null;

    return {

      name: typeof value?.name === "string" ? value.name : fallback.name,
      source: typeof value?.source === "string" ? value.source : fallback.source,
      timeout: __timeout_options.includes(value?.timeout as typeof __timeout_options[number]) ? value!.timeout! : fallback.timeout,

    };

  } catch {

    return fallback;

  }

}

function timeout_value(value: string) {

  if (value === "5 seconds") return 5_000;
  if (value === "15 seconds") return 15_000;
  if (value === "60 seconds") return 60_000;

  return null;

}

function format_bytes(value: number | null | undefined) {

  if (value === null || value === undefined) return "—";
  if (value < 1_024) return `${value} B`;
  if (value < 1_024 * 1_024) return `${(value / 1_024).toFixed(value < 10 * 1_024 ? 1 : 0)} KB`;

  return `${(value / (1_024 * 1_024)).toFixed(1)} MB`;

}

function format_time(value: number) {

  return new Date(value).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });

}

function status_tone(status: luavm_status) {

  if (status === "succeeded") return "border-v2-success/30 bg-v2-success/10 text-v2-success";
  if (status === "failed" || status === "timed_out") return "border-v2-danger/30 bg-v2-danger/10 text-v2-danger";
  if (status === "cancelled") return "border-settings-border bg-settings-primary text-settings-text-secondary";
  if (status === "running") return "border-v2-info/35 bg-v2-info/12 text-v2-info";

  return "border-v2-warning/30 bg-v2-warning/10 text-v2-warning";

}

function merge_run(current: luavm_state | null, run: luavm_run) {

  const state = current ?? __empty_state;
  const found = state.runs.some((item) => item.id === run.id);
  const runs  = found ? state.runs.map((item) => item.id === run.id ? run : item) : [...state.runs, run];

  return { ...state, runs, updatedAtMs: Math.max(state.updatedAtMs, run.submittedAtMs) };

}

function append_output(current: luavm_state | null, output: luavm_output) {

  if (!current) return current;
  let changed = false;
  const runs  = current.runs.map((run) => {

    if (run.id !== output.runId || run.output.some((item) => item.sequence === output.sequence)) return run;
    changed = true;

    return { ...run, output: [...run.output, output] };

  });

  return changed ? { ...current, runs, updatedAtMs: Math.max(current.updatedAtMs, output.timestampMs) } : current;

}

function request_args(mode: ReturnType<typeof get_runtime_mode>, args: Record<string, unknown>) {

  return mode === "native" ? { request: args } : args;

}

function decode_bytecode(value: string) {

  const binary = window.atob(value);
  const bytes  = new Uint8Array(binary.length);

  for (let index = 0; index < binary.length; index += 1) bytes[index] = binary.charCodeAt(index);

  return bytes;

}

function download_bytecode(value: script_bytecode) {

  const blob = new Blob([decode_bytecode(value.bytecode)], { type: "application/octet-stream" });
  const url  = URL.createObjectURL(blob);
  const link = document.createElement("a");

  link.download = `${value.script.name || "script"}.luac`;
  link.href = url;
  link.click();
  URL.revokeObjectURL(url);

}

function __Tabs({ active, on_change }: { active: luavm_tab; on_change: (tab: luavm_tab) => void }) {

  const __reduced_motion = useReducedMotion();

  return (

    <div aria-label="LuaVM views" className="relative grid grid-cols-4 rounded-[11px] bg-settings-primary-hover p-1" role="tablist">
      {__tabs.map((tab) => {

        const selected = tab.id === active;

        return <motion.button
          aria-controls={`luavm-${tab.id}-panel`}
          aria-selected={selected}
          className={`relative z-10 h-8 cursor-pointer rounded-lg border-0 bg-transparent px-3 text-[12px] font-medium outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${selected ? "text-settings-text-primary" : "text-settings-text-secondary"}`}
          id={`luavm-${tab.id}-tab`}
          key={tab.id}
          onClick={() => on_change(tab.id)}
          role="tab"
          type="button"
          whileTap={{ scale: __reduced_motion ? 1 : 0.98 }}
        >
          {selected ? <motion.span className="absolute inset-0 -z-10 rounded-lg border border-settings-border bg-settings-primary" layoutId="luavm-tab" transition={__reduced_motion ? { duration: 0 } : { damping: 28, stiffness: 420, type: "spring" }} /> : null}
          {tab.label}
        </motion.button>;

      })}
    </div>

  );

}

function __Status({ status }: { status: luavm_status }) {

  return <span className={`inline-flex h-6 items-center rounded-full border px-2 text-[11px] font-medium ${status_tone(status)}`}>{__status_labels[status]}</span>;

}

function __Empty({ children }: { children: string }) {

  return <div className="grid min-h-28 place-items-center px-5 text-center text-[12px] leading-5 text-settings-text-secondary">{children}</div>;

}

function __ScriptList({ scripts, selected, on_select }: {

  scripts: live_script[] | null;
  selected: string | undefined;
  on_select: (script: live_script) => void;

}) {

  const viewport                          = useRef<HTMLDivElement>(null);
  const pending_focus                     = useRef<number | null>(null);
  const [scroll_top, set_scroll_top]       = useState(0);
  const [focused, set_focused]             = useState<number | null>(null);
  const [size, set_size]                   = useState({ height: 320, row: 54 });
  const count                             = scripts?.length ?? 0;
  const start                             = Math.max(0, Math.floor(scroll_top / size.row) - 6);
  const end                               = Math.min(count, Math.ceil((scroll_top + size.height) / size.row) + 6);
  const indices                           = Array.from({ length: Math.max(0, end - start) }, (_, index) => start + index);

  // keep keyboard focus alive when its row scrolls outside the viewport.
  if (focused !== null && focused < count && !indices.includes(focused)) indices.push(focused);
  indices.sort((left, right) => left - right);

  useLayoutEffect(() => {

    if (viewport.current) viewport.current.scrollTop = 0;
    set_scroll_top(0);
    set_focused(null);
    pending_focus.current = null;

  }, [scripts]);

  useLayoutEffect(() => {

    const element = viewport.current;
    if (!element) return;
    const row = element.querySelector("button");
    const measure = () => {

      const height = element.clientHeight || 320;
      const measured = row ? Number.parseFloat(getComputedStyle(row).height) : 0;
      const row_height = measured > 0 ? measured + 4 : 54;
      set_size((current) => current.height === height && current.row === row_height ? current : { height, row: row_height });

    };
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    if (row) observer.observe(row);
    return () => observer.disconnect();

  }, [scripts]);

  useLayoutEffect(() => {

    const index = pending_focus.current;
    if (index === null) return;
    const button = viewport.current?.querySelector<HTMLButtonElement>(`[data-script-index="${index}"] button`);
    if (!button) return;
    pending_focus.current = null;
    button.focus({ preventScroll: true });

  }, [scroll_top, start, end]);

  return (

    <div
      aria-label="Live script results"
      className="max-h-[320px] overflow-y-auto border-r border-settings-separator p-2 [scrollbar-color:var(--color-settings-border-hover)_transparent] [scrollbar-width:thin] max-[760px]:max-h-40 max-[760px]:border-r-0 max-[760px]:border-b"
      onBlur={(event) => { if (!event.currentTarget.contains(event.relatedTarget as Node | null)) set_focused(null); }}
      onKeyDown={(event) => {

        if (event.key !== "Tab" || focused === null) return;
        const next = focused + (event.shiftKey ? -1 : 1);
        if (next < 0 || next >= count || indices.includes(next)) return;
        event.preventDefault();
        pending_focus.current = next;
        const top = event.shiftKey ? next * size.row : (next + 1) * size.row - size.height;
        event.currentTarget.scrollTop = Math.max(0, top);
        set_scroll_top(event.currentTarget.scrollTop);

      }}
      onScroll={(event) => set_scroll_top(event.currentTarget.scrollTop)}
      ref={viewport}
      role="region"
    >
      {!scripts ? <__Empty>Scan the attached client to list live LocalScript and ModuleScript instances</__Empty> : count === 0 ? <__Empty>No matching scripts</__Empty> : <div className="relative" role="list" style={{ height: Math.max(0, count * size.row - 4) }}>
        {indices.map((index) => {

          const script = scripts[index]!;
          const active = script.address === selected;

          return (

            <div aria-posinset={index + 1} aria-setsize={count} data-script-index={index} key={script.address} role="listitem" style={{ position: "absolute", top: index * size.row, left: 0, right: 0 }}>
              <motion.button
                aria-pressed={active}
                className={`mb-1 block w-full cursor-pointer rounded-[10px] border px-2.5 py-2 text-left outline-none last:mb-0 focus-visible:ring-2 focus-visible:ring-[#478af7] ${active ? "border-settings-border bg-settings-primary" : "border-transparent bg-transparent"}`}
                onClick={() => on_select(script)}
                onFocus={() => set_focused(index)}
                type="button"
                whileHover={{ backgroundColor: active ? "var(--color-settings-tertiary-hover)" : "var(--color-settings-primary-hover)" }}
                whileTap={{ scale: 0.99 }}
              >
                <span className="block truncate text-[12px] font-medium text-settings-text-primary">{script.name}</span>
                <span className="block truncate text-[10px] text-settings-text-secondary">{script.className}</span>
              </motion.button>
            </div>

          );

        })}
      </div>}
    </div>

  );

}

/**begin universal luavm */
export function __UniversalLuaVm({ store, workspace = false, on_close = () => undefined, on_minimize = on_close }: props) {

  const __mode                              = get_runtime_mode();
  const __app                               = use_settings(store, select_luavm, shallow_equal);
  const [__draft]                           = useState(() => load_draft(workspace));
  const __latest_state_ms                   = useRef(0);
  const __generation                        = useRef(__app?.target_generation ?? null);
  const __selected_script                   = useRef<live_script | null>(null);
  const [tab, set_tab]                      = useState<luavm_tab>("editor");
  const [name, set_name]                    = useState(__draft.name);
  const [source, set_source]                = useState(__draft.source);
  const [timeout, set_timeout]              = useState(__draft.timeout);
  const [workspace_write, set_workspace_write] = useState(false);
  const [workspace_delete, set_workspace_delete] = useState(false);
  const [unsafe_mode, set_unsafe_mode]      = useState(false);
  const [runtime, set_runtime]              = useState<luavm_state | null>(null);
  const [capabilities, set_capabilities]    = useState<luavm_capabilities | null>(null);
  const [selected_run_id, set_selected_run] = useState<string | null>(null);
  const [action_error, set_action_error]    = useState<string | null>(null);
  const [connection_error, set_connection_error] = useState<string | null>(null);
  const [pending, set_pending]              = useState<"clear" | "run" | string | null>(null);
  const [scan, set_scan]                    = useState<script_scan | null>(null);
  const [scan_error, set_scan_error]        = useState<string | null>(null);
  const [scan_pending, set_scan_pending]    = useState(false);
  const [script_query, set_script_query]    = useState("");
  const [selected_script, set_selected_script] = useState<live_script | null>(null);
  const [inspection, set_inspection]        = useState<script_inspection>(__empty_inspection);
  const [inspect_pending, set_inspect_pending] = useState<"bytecode" | "decompile" | "hash" | null>(null);
  const [inspect_error, set_inspect_error]  = useState<string | null>(null);
  const [copy_label, set_copy_label]        = useState<string | null>(null);
  const __target_generation                 = __app?.target_generation ?? null;
  const __source_stats                      = useMemo(() => ({

    bytes: new TextEncoder().encode(source).byteLength,
    lines: source.split("\n").length,

  }), [source]);
  const __source_bytes                      = __source_stats.bytes;
  const __source_limit                      = capabilities?.limits.sourceBytes ?? 1_024 * 1_024;
  const __editor_globals                    = useMemo(() => capabilities ? [...new Set([...capabilities.globals, ...capabilities.classes, ...capabilities.dataTypes])] : [], [capabilities]);
  const __target_ready                      = __mode !== "template"
    && __app?.connection === "attached"
    && __app.profile_status === "active"
    && (__app.selected_game === "universal" || __app.selected_game === "hypershot")
    && Boolean(__target_generation);
  const __runs                              = runtime?.runs ?? __empty_state.runs;
  const __selected_run                      = __runs.find((run) => run.id === selected_run_id) ?? __runs.at(-1) ?? null;
  const __run_active                        = __selected_run?.status === "queued" || __selected_run?.status === "running";
  const __run_full                          = (runtime?.running ?? 0) + (runtime?.queued ?? 0) >= (capabilities?.limits.concurrentRuns ?? 4);
  const __filtered_scripts                  = useMemo(() => {

    const query = script_query.trim().toLocaleLowerCase();

    return (scan?.scripts ?? []).filter((script) => !query || `${script.name} ${script.className} ${script.path}`.toLocaleLowerCase().includes(query));

  }, [scan?.scripts, script_query]);

  __generation.current      = __target_generation;
  __selected_script.current = selected_script;

  useEffect(() => {

    try {

      window.localStorage.setItem(__draft_key, JSON.stringify({ name, source, timeout } satisfies draft));

    } catch {

      // local storage can be blocked by the webview policy

    }

  }, [name, source, timeout]);

  useEffect(() => {

    if (selected_run_id && __runs.some((run) => run.id === selected_run_id)) return;
    set_selected_run(__runs.at(-1)?.id ?? null);

  }, [__runs, selected_run_id]);

  useEffect(() => {

    set_workspace_write(false);
    set_workspace_delete(false);
    set_unsafe_mode(false);
    set_scan(null);
    set_selected_script(null);
    set_inspection(__empty_inspection);
    set_scan_error(null);
    set_inspect_error(null);

  }, [__target_generation]);

  useEffect(() => {

    if (__mode === "template") return;
    let active                      = true;
    let loading                     = false;
    let poll: number | null         = null;
    const unlisteners: UnlistenFn[] = [];

    function receive_state(value: luavm_state) {

      if (!active || value.updatedAtMs < __latest_state_ms.current) return;
      __latest_state_ms.current = value.updatedAtMs;
      set_runtime(value);
      set_connection_error(null);

    }

    function receive_output(value: luavm_output) {

      if (!active) return;
      __latest_state_ms.current = Math.max(__latest_state_ms.current, value.timestampMs);
      set_runtime((current) => append_output(current, value));

    }

    async function load_state() {

      if (!active || loading) return;
      loading = true;
      try {

        receive_state(await invoke_backend<luavm_state>("get_external_luavm_state"));

      } catch (error) {

        if (active) set_connection_error(error instanceof Error ? error.message : String(error));

      } finally {

        loading = false;

      }

    }

    async function load_capabilities() {

      try {

        const value = await invoke_backend<luavm_capabilities>("get_external_luavm_capabilities");

        if (active) set_capabilities(value);

      } catch (error) {

        if (active) set_connection_error(error instanceof Error ? error.message : String(error));

      }

    }

    async function start_events() {

      const state_listener = await listen<luavm_state>("app://external-luavm-state", (event) => receive_state(event.payload));

      if (!active) {

        state_listener();
        return;

      }
      unlisteners.push(state_listener);
      const output_listener = await listen<luavm_output>("app://external-luavm-output", (event) => receive_output(event.payload));

      if (!active) {

        output_listener();
        return;

      }
      unlisteners.push(output_listener);

    }

    void load_state();
    void load_capabilities();
    if (__mode === "native") void start_events().catch((error) => {

      if (active) set_connection_error(error instanceof Error ? error.message : String(error));

    });
    poll = window.setInterval(() => void load_state(), __mode === "app" ? 750 : 10_000);

    return () => {

      active = false;
      if (poll !== null) window.clearInterval(poll);
      for (const unlisten of unlisteners) unlisten();

    };

  }, [__mode]);

  async function submit_run(builtin = false) {

    const target_generation = __target_generation;

    const script = builtin ? __input_monitor_source : source;
    const bytes = builtin ? new TextEncoder().encode(script).byteLength : __source_bytes;
    if (!__target_ready || !target_generation || pending || !script.trim() || bytes > __source_limit || __run_full) return;
    set_pending("run");
    set_action_error(null);
    try {

      const run = await invoke_backend<luavm_run>("submit_external_luavm_script", request_args(__mode, {

        name: builtin ? "Keystrokes + CPS" : name.trim() || "main",
        source: script,
        targetGeneration: target_generation,
        timeoutMs: builtin ? null : timeout_value(timeout),
        workspaceWrite: builtin || workspace ? false : workspace_write,
        workspaceDelete: builtin || workspace ? false : workspace_delete,
        unsafeMode: builtin || workspace ? false : unsafe_mode,

      }));

      if (__generation.current !== target_generation) return;
      set_runtime((current) => merge_run(current, run));
      set_selected_run(run.id);
      if (builtin) set_tab("controls");

    } catch (error) {

      set_action_error(error instanceof Error ? error.message : String(error));

    } finally {

      set_workspace_write(false);
      set_workspace_delete(false);
      set_unsafe_mode(false);
      set_pending(null);

    }

  }

  async function cancel_run(run_id: string) {

    if (pending) return;
    set_pending(run_id);
    set_action_error(null);
    try {

      const run = await invoke_backend<luavm_run>("cancel_external_luavm_script", { runId: run_id });

      set_runtime((current) => merge_run(current, run));

    } catch (error) {

      set_action_error(error instanceof Error ? error.message : String(error));

    } finally {

      set_pending(null);

    }

  }

  async function clear_history() {

    if (pending) return;
    set_pending("clear");
    set_action_error(null);
    try {

      const value = await invoke_backend<luavm_state>("clear_external_luavm_history");

      __latest_state_ms.current = Math.max(__latest_state_ms.current, value.updatedAtMs);
      set_runtime(value);

    } catch (error) {

      set_action_error(error instanceof Error ? error.message : String(error));

    } finally {

      set_pending(null);

    }

  }

  async function scan_scripts() {

    const target_generation = __target_generation;

    if (!__target_ready || !target_generation || scan_pending) return;
    set_scan_pending(true);
    set_scan_error(null);
    try {

      const value = await invoke_backend<script_scan>("list_external_luavm_scripts", request_args(__mode, { targetGeneration: target_generation }));

      if (__generation.current !== target_generation) return;
      set_scan(value);
      set_selected_script((current) => value.scripts.find((script) => script.address === current?.address) ?? value.scripts[0] ?? null);

    } catch (error) {

      set_scan_error(error instanceof Error ? error.message : String(error));

    } finally {

      set_scan_pending(false);

    }

  }

  async function inspect_script(kind: "bytecode" | "decompile" | "hash") {

    const target_generation = __target_generation;
    const script            = selected_script;

    if (!__target_ready || !target_generation || !script || inspect_pending) return;
    set_inspect_pending(kind);
    set_inspect_error(null);
    try {

      const args = request_args(__mode, { scriptAddress: script.address, targetGeneration: target_generation });

      if (kind === "decompile") {

        const value = await invoke_backend<script_decompile>("decompile_external_luavm_script", args);

        if (__generation.current === target_generation && __selected_script.current?.address === script.address) set_inspection((current) => ({ ...current, decompile: value, hash: { bytecodeBytes: value.bytecodeBytes, hash: value.hash, script: value.script } }));

      } else if (kind === "bytecode") {

        const value = await invoke_backend<script_bytecode>("get_external_luavm_script_bytecode", args);

        if (__generation.current === target_generation && __selected_script.current?.address === script.address) set_inspection((current) => ({ ...current, bytecode: value, hash: { bytecodeBytes: value.bytecodeBytes, hash: value.hash, script: value.script } }));

      } else {

        const value = await invoke_backend<script_hash>("get_external_luavm_script_hash", args);

        if (__generation.current === target_generation && __selected_script.current?.address === script.address) set_inspection((current) => ({ ...current, hash: value }));

      }

    } catch (error) {

      set_inspect_error(error instanceof Error ? error.message : String(error));

    } finally {

      set_inspect_pending(null);

    }

  }

  async function copy_text(value: string, label: string) {

    try {

      await navigator.clipboard.writeText(value);
      set_copy_label(label);
      window.setTimeout(() => set_copy_label((current) => current === label ? null : current), 1_200);

    } catch (error) {

      set_inspect_error(error instanceof Error ? error.message : String(error));

    }

  }

  function load_decompile() {

    const value = inspection.decompile;

    if (!value) return;
    set_name(value.script.name.slice(0, 64) || "decompiled");
    set_source(value.source);
    set_tab("editor");

  }

  const __target_label = __mode === "template"
    ? "Preview mode"
    : __app?.connection !== "attached"
      ? "Attach Roblox to begin"
      : __app.profile_status !== "active"
        ? "Run the current profile"
        : __target_ready
          ? `Attached · PID ${__app.target_pid ?? "—"}`
          : "Select Universal or Hypershot";
  const __connection_notice = connection_error ?? action_error;

  if (workspace) return <__LuaWorkspace
    can_execute = {__target_ready && !pending && Boolean(source.trim()) && __source_bytes <= __source_limit && !__run_full}
    error       = {__connection_notice}
    globals     = {__editor_globals}
    name        = {name}
    on_change   = {(next_name, next_source) => { set_name(next_name); set_source(next_source); }}
    on_close    = {on_close}
    on_minimize = {on_minimize}
    on_execute  = {() => void submit_run()}
    on_stop     = {__run_active && __selected_run ? () => void cancel_run(__selected_run.id) : undefined}
    on_timeout  = {set_timeout}
    output      = {__selected_run?.output ?? []}
    pending     = {Boolean(pending)}
    preview     = {__mode === "template"}
    run_error   = {__selected_run?.error ?? null}
    run_status  = {__selected_run ? `${__selected_run.name}: ${__status_labels[__selected_run.status]}` : null}
    source      = {source}
    status      = {__target_label}
    timeout     = {timeout}
  />;

  return (

    <div className="flex min-w-0 flex-col gap-5" data-luavm-page="true">
      {__connection_notice ? <__Notice description={__connection_notice} key={__connection_notice} on_close={() => { set_connection_error(null); set_action_error(null); }} title="LuaVM could not complete the request" tone="warning" /> : null}
      {workspace_write ? <__Notice description={workspace_delete ? "This run may create, write, append, and delete only inside Documents/A7OMIC/workspace. System paths remain blocked." : "This run may create, write, and append files only inside Documents/A7OMIC/workspace. File and folder deletion stays blocked."} on_close={() => { set_workspace_write(false); set_workspace_delete(false); }} title="Workspace write armed" tone="warning" /> : null}
      {workspace_delete ? <__Notice description="This run may delete regular files and empty folders only inside Documents/A7OMIC/workspace. Links, reparse points, hardlinks, the workspace root, recursive deletion, and system paths remain blocked." on_close={() => set_workspace_delete(false)} title="Workspace delete armed" tone="warning" /> : null}
      {unsafe_mode ? <__Notice description="Network, clipboard, input injection, instance writes, FastFlags, GC, and raw memory will be enabled for the next run only. Workspace mutation still requires Workspace write." on_close={() => set_unsafe_mode(false)} title="Unsafe host access armed" tone="warning" /> : null}
      <section className="overflow-hidden rounded-2xl border border-settings-border bg-settings-secondary shadow-[0_16px_44px_rgba(0,0,0,0.16)]">
        <div className="flex items-start justify-between gap-4 border-b border-settings-separator px-4 py-3.5">
          <div className="flex min-w-0 items-start gap-3">
            <div className="grid size-9 shrink-0 place-items-center rounded-[11px] border border-v2-info/20 bg-v2-info/10 text-v2-info">
              <RiCodeSSlashLine aria-hidden="true" className="size-[18px]" />
            </div>
            <div className="min-w-0">
              <p className="m-0 text-[14px] leading-5 font-medium text-settings-text-primary">External LuaVM</p>
              <p className="m-0 truncate text-[12px] leading-[18px] text-settings-text-secondary">{capabilities?.engine ?? "Sandboxed Luau runtime"}</p>
            </div>
          </div>
          <div className={`mt-0.5 flex h-6 items-center rounded-full border px-2 text-[11px] font-medium ${__target_ready ? "border-v2-success/25 bg-v2-success/10 text-v2-success" : "border-settings-border bg-settings-primary text-settings-text-secondary"}`}>{__target_label}</div>
        </div>
        <div className="p-3">
          <__Tabs active={tab} on_change={set_tab} />
        </div>
      </section>

      <AnimatePresence initial={false} mode="wait">
        {tab === "editor" ? <motion.div
          animate={{ filter: "blur(0px)", opacity: 1, y: 0 }}
          aria-labelledby="luavm-editor-tab"
          className="flex min-w-0 flex-col gap-5"
          exit={{ filter: "blur(2px)", opacity: 0, y: -4 }}
          id="luavm-editor-panel"
          initial={{ filter: "blur(2px)", opacity: 0, y: 4 }}
          key="editor"
          role="tabpanel"
          transition={{ duration: 0.16, ease: "easeOut" }}
        >
          <__SettingsGroup label="Run">
            <__Card>
              <__Row description="Saved locally in this app." label="Script name">
                <input aria-label="LuaVM script name" className="h-8 w-40 rounded-lg border border-settings-border bg-settings-primary px-2.5 text-[13px] text-settings-text-primary outline-none placeholder:text-settings-text-tertiary focus-visible:ring-2 focus-visible:ring-[#478af7]" maxLength={64} onChange={(event) => set_name(event.target.value)} placeholder="main" value={name} />
              </__Row>
              <__Row description="Persistent runs stop on cancel, detach, or target change." label="Runtime">
                <__Select label="LuaVM runtime" on_change={set_timeout} options={__timeout_options} value={timeout} />
              </__Row>
              <__Row description="One-run permission to create, write, and append files only under Documents/A7OMIC/workspace. Deletion stays blocked." label="Workspace write">
                <__Toggle checked={workspace_write} disabled={!capabilities?.workspaceWriteAvailable} label="Workspace write" on_change={(value) => { set_workspace_write(value); if (!value) set_workspace_delete(false); }} />
              </__Row>
              <__Row description="Separate one-run permission to delete regular files and empty folders inside the workspace. Requires Workspace write and never unlocks recursive or system deletion." label="Workspace delete">
                <__Toggle checked={workspace_delete} disabled={!workspace_write || !capabilities?.workspaceDeleteAvailable} label="Workspace delete" on_change={set_workspace_delete} />
              </__Row>
              <__Row description="One-run permission for network, clipboard, input, instance writes, FastFlags, GC, and raw Roblox memory. Workspace mutation remains separately gated." label="Unsafe host access">
                <__Toggle checked={unsafe_mode} disabled={!capabilities?.unsafeModeAvailable} label="Unsafe host access" on_change={set_unsafe_mode} />
              </__Row>
              <__Row description="Show physical keys, mouse buttons, and clicks per second in the game overlay." label="Input monitor">
                <__Button disabled={!__target_ready || Boolean(pending) || __run_full} label="Open keystrokes + CPS" on_click={() => void submit_run(true)} />
              </__Row>
              <__Row description={`${__source_bytes.toLocaleString()} / ${__source_limit.toLocaleString()} bytes · ${__source_stats.lines.toLocaleString()} lines`} label="Source">
                <span className={__source_bytes > __source_limit ? "text-[12px] text-[#d44f5b]" : "text-[12px] text-settings-text-secondary"}>{__source_bytes > __source_limit ? "Too large" : "Luau"}</span>
              </__Row>
            </__Card>
          </__SettingsGroup>
          <section className="overflow-hidden rounded-2xl border border-settings-border bg-v2-code">
            <div className="flex items-center justify-between gap-3 border-b border-settings-border px-3 py-2">
              <div className="flex min-w-0 items-center gap-2 text-[11px] text-settings-text-secondary">
                <span className="size-1.5 rounded-full bg-[#e25c5c]" />
                <span className="size-1.5 rounded-full bg-[#d9aa62]" />
                <span className="size-1.5 rounded-full bg-[#57c786]" />
                <span className="ml-1 truncate font-['Cascadia_Code','SFMono-Regular',Consolas,monospace]">{name.trim() || "main"}.luau</span>
              </div>
              <span className="text-[10px] font-medium tracking-[0.08em] text-settings-text-tertiary uppercase">external</span>
            </div>
            <textarea
              aria-label="LuaVM source"
              className="min-h-[252px] w-full resize-y border-0 bg-transparent px-4 py-3 font-['Cascadia_Code','SFMono-Regular',Consolas,monospace] text-[12px] leading-[19px] text-settings-text-primary outline-none placeholder:text-settings-text-tertiary selection:bg-[#478af7]/35"
              onChange={(event) => set_source(event.target.value)}
              spellCheck={false}
              value={source}
            />
            <div className="flex flex-wrap items-center justify-between gap-2 border-t border-settings-border px-3 py-2.5">
              <span aria-live="polite" className="min-w-0 truncate text-[11px] text-settings-text-secondary">{__run_full ? `${capabilities?.limits.concurrentRuns ?? 4} runs active` : __target_label}</span>
              <div className="flex items-center gap-2">
                {__run_active && __selected_run ? <__Button disabled={Boolean(pending)} icon={RiStopFill} label={pending === __selected_run.id ? "Stopping…" : "Stop"} on_click={() => void cancel_run(__selected_run.id)} tone="danger" /> : null}
                <__Button disabled={!__target_ready || Boolean(pending) || !source.trim() || __source_bytes > __source_limit || __run_full} icon={RiPlayFill} label={pending === "run" ? "Starting…" : "Run"} on_click={() => void submit_run()} tone="primary" />
              </div>
            </div>
          </section>

          <__SettingsGroup action={<__Button disabled={Boolean(pending) || __runs.every((run) => run.status === "queued" || run.status === "running")} icon={RiDeleteBinLine} label={pending === "clear" ? "Clearing…" : "Clear finished"} on_click={() => void clear_history()} />} label="Runs">
            <div className="grid min-h-40 grid-cols-[minmax(132px,0.42fr)_minmax(0,1fr)] overflow-hidden rounded-2xl border border-settings-border bg-settings-secondary max-[760px]:grid-cols-1">
              <div className="max-h-[286px] overflow-y-auto border-r border-settings-separator p-2 [scrollbar-color:var(--color-settings-border-hover)_transparent] [scrollbar-width:thin] max-[760px]:max-h-36 max-[760px]:border-r-0 max-[760px]:border-b">
                {__runs.length === 0 ? <__Empty>No runs yet</__Empty> : [...__runs].reverse().map((run) => {

                  const selected = run.id === __selected_run?.id;

                  return <motion.button
                    aria-pressed={selected}
                    className={`mb-1 flex w-full cursor-pointer items-center justify-between gap-2 rounded-[10px] border px-2.5 py-2 text-left outline-none last:mb-0 focus-visible:ring-2 focus-visible:ring-[#478af7] ${selected ? "border-settings-border bg-settings-primary" : "border-transparent bg-transparent"}`}
                    key={run.id}
                    onClick={() => set_selected_run(run.id)}
                    type="button"
                    whileHover={{ backgroundColor: selected ? "var(--color-settings-tertiary-hover)" : "var(--color-settings-primary-hover)" }}
                    whileTap={{ scale: 0.99 }}
                  >
                    <span className="min-w-0">
                      <span className="block truncate text-[12px] font-medium text-settings-text-primary">{run.name}</span>
                      <span className="block text-[10px] text-settings-text-tertiary">{format_time(run.submittedAtMs)}</span>
                    </span>
                    <span className={`size-1.5 shrink-0 rounded-full ${run.status === "running" ? "bg-[#478af7]" : run.status === "succeeded" ? "bg-[#57c786]" : run.status === "failed" || run.status === "timed_out" ? "bg-[#e77777]" : "bg-settings-text-tertiary"}`} />
                  </motion.button>;

                })}
              </div>
              <div className="min-w-0 bg-v2-code">
                {__selected_run ? <>
                  <div className="flex flex-wrap items-center justify-between gap-2 border-b border-settings-border px-3 py-2.5">
                    <div className="min-w-0">
                      <p className="m-0 truncate text-[12px] font-medium text-settings-text-primary">{__selected_run.name}</p>
                      <p className="m-0 text-[10px] text-settings-text-secondary">{format_bytes(__selected_run.usedMemoryBytes)} memory · {__selected_run.output.length} lines{__selected_run.workspaceDelete && __selected_run.unsafeMode ? " · unsafe + workspace delete" : __selected_run.workspaceDelete ? " · workspace delete" : __selected_run.unsafeMode ? " · unsafe access" : __selected_run.workspaceWrite ? " · workspace write" : " · safe mode"}{__selected_run.outputDropped ? ` · ${__selected_run.outputDropped} dropped` : ""}</p>
                    </div>
                    <__Status status={__selected_run.status} />
                  </div>
                  <div aria-label="LuaVM output" aria-live="polite" className="min-h-32 max-h-[228px] overflow-auto px-3 py-2.5 font-['Cascadia_Code','SFMono-Regular',Consolas,monospace] text-[11px] leading-[18px] [scrollbar-color:var(--color-settings-border-hover)_transparent] [scrollbar-width:thin]" role="log">
                    {__selected_run.output.length === 0 && !__selected_run.error ? <span className="text-settings-text-tertiary">Waiting for output…</span> : null}
                    {__selected_run.output.map((line) => <div className={line.level === "error" ? "text-[#d44f5b]" : line.level === "warning" ? "text-[#a56c08]" : "text-settings-text-primary"} key={line.sequence}><span className="mr-2 select-none text-settings-text-tertiary">{String(line.sequence).padStart(2, "0")}</span>{line.message}</div>)}
                    {__selected_run.error ? <div className="mt-2 whitespace-pre-wrap text-[#ef8585]">{__selected_run.error}</div> : null}
                  </div>
                </> : <__Empty>Select a run to inspect its output</__Empty>}
              </div>
            </div>
          </__SettingsGroup>
        </motion.div> : null}

        {tab === "scripts" ? <motion.div
          animate={{ filter: "blur(0px)", opacity: 1, y: 0 }}
          aria-labelledby="luavm-scripts-tab"
          className="flex min-w-0 flex-col gap-5"
          exit={{ filter: "blur(2px)", opacity: 0, y: -4 }}
          id="luavm-scripts-panel"
          initial={{ filter: "blur(2px)", opacity: 0, y: 4 }}
          key="scripts"
          role="tabpanel"
          transition={{ duration: 0.16, ease: "easeOut" }}
        >
          {scan_error || inspect_error ? <__Notice description={scan_error ?? inspect_error ?? "Script inspection failed."} on_close={() => { set_scan_error(null); set_inspect_error(null); }} title="Live script inspection failed" tone="warning" /> : null}
          <__SettingsGroup action={<__Button disabled={!__target_ready || scan_pending} icon={RiRefreshLine} label={scan_pending ? "Scanning…" : scan ? "Rescan" : "Scan"} on_click={() => void scan_scripts()} />} label="Live scripts">
            <div className="overflow-hidden rounded-2xl border border-settings-border bg-settings-secondary">
              <div className="flex items-center gap-2 border-b border-settings-separator px-3 py-2.5">
                <RiFileCodeLine aria-hidden="true" className="size-4 shrink-0 text-settings-text-tertiary" />
                <input aria-label="Filter live scripts" className="h-8 min-w-0 flex-1 border-0 bg-transparent px-1 text-[12px] text-settings-text-primary outline-none placeholder:text-settings-text-tertiary" onChange={(event) => set_script_query(event.target.value)} placeholder="Filter by name, class, or path" value={script_query} />
                {scan ? <span className="text-[10px] text-settings-text-tertiary">{scan.scripts.length} found</span> : null}
              </div>
              <div className="grid min-h-52 grid-cols-[minmax(148px,0.46fr)_minmax(0,1fr)] max-[760px]:grid-cols-1">
                <__ScriptList
                  key={`${__target_generation}:${script_query}`}
                  on_select={(script) => { set_selected_script(script); set_inspection(__empty_inspection); set_inspect_error(null); }}
                  scripts={scan ? __filtered_scripts : null}
                  selected={selected_script?.address}
                />
                <div className="min-w-0 p-3">
                  {selected_script ? <div className="flex h-full min-h-44 flex-col gap-3">
                    <div className="min-w-0">
                      <p className="m-0 truncate text-[13px] font-medium text-settings-text-primary">{selected_script.name}</p>
                      <p className="m-0 mt-0.5 break-all text-[10px] leading-4 text-settings-text-secondary">{selected_script.path}</p>
                    </div>
                    <div className="grid grid-cols-2 gap-2 text-[10px]">
                      <div className="rounded-[9px] border border-settings-border bg-settings-primary px-2.5 py-2"><span className="block text-settings-text-tertiary">Address</span><span className="font-['Cascadia_Code','SFMono-Regular',Consolas,monospace] text-settings-text-primary">{selected_script.address}</span></div>
                      <div className="rounded-[9px] border border-settings-border bg-settings-primary px-2.5 py-2"><span className="block text-settings-text-tertiary">Bytecode</span><span className="text-settings-text-primary">{format_bytes(inspection.hash?.bytecodeBytes)}</span></div>
                    </div>
                    {inspection.hash ? <div className="rounded-[9px] border border-settings-border bg-settings-primary px-2.5 py-2 font-['Cascadia_Code','SFMono-Regular',Consolas,monospace] text-[10px] leading-4 break-all text-settings-text-secondary">{inspection.hash.hash}</div> : null}
                    <div className="mt-auto flex flex-wrap gap-2">
                      <__Button disabled={Boolean(inspect_pending)} label={inspect_pending === "decompile" ? "Decompiling…" : "Decompile"} on_click={() => void inspect_script("decompile")} tone="primary" />
                      <__Button disabled={Boolean(inspect_pending)} label={inspect_pending === "hash" ? "Hashing…" : "Hash"} on_click={() => void inspect_script("hash")} />
                      <__Button disabled={Boolean(inspect_pending)} label={inspect_pending === "bytecode" ? "Reading…" : "Bytecode"} on_click={() => void inspect_script("bytecode")} />
                    </div>
                  </div> : <__Empty>Select a live script</__Empty>}
                </div>
              </div>
              {scan ? <div className="border-t border-settings-separator px-3 py-2 text-[10px] text-settings-text-tertiary">{scan.scannedNodes.toLocaleString()} nodes scanned · {scan.skippedNodes.toLocaleString()} skipped{scan.truncated ? " · bounded result" : " · complete scan"}</div> : null}
            </div>
          </__SettingsGroup>
          {inspection.decompile ? <__SettingsGroup action={<div className="flex gap-2"><__Button label={copy_label === "source" ? "Copied" : "Copy"} on_click={() => void copy_text(inspection.decompile!.source, "source")} /><__Button label="Open in editor" on_click={load_decompile} tone="primary" /></div>} label="Decompiled source">
            <pre aria-label="Decompiled Luau source" className="m-0 max-h-[310px] overflow-auto whitespace-pre rounded-2xl border border-settings-border bg-v2-code p-4 font-['Cascadia_Code','SFMono-Regular',Consolas,monospace] text-[11px] leading-[18px] text-settings-text-primary [scrollbar-color:var(--color-settings-border-hover)_transparent] [scrollbar-width:thin]">{inspection.decompile.source}</pre>
          </__SettingsGroup> : null}
          {inspection.bytecode ? <__SettingsGroup label="Bytecode">
            <__Card>
              <__Row description={`${format_bytes(inspection.bytecode.compressedBytes)} compressed · ${inspection.bytecode.encoding}`} label="Payload"><__Button label="Download .luac" on_click={() => download_bytecode(inspection.bytecode!)} /></__Row>
            </__Card>
          </__SettingsGroup> : null}
        </motion.div> : null}

        {tab === "controls" ? <motion.div aria-labelledby="luavm-controls-tab" id="luavm-controls-panel" key="controls" role="tabpanel">
          <__LuaVmControls generation={__target_ready ? __app?.target_generation ?? null : null} />
        </motion.div> : null}

        {tab === "capabilities" ? <motion.div
          animate={{ filter: "blur(0px)", opacity: 1, y: 0 }}
          aria-labelledby="luavm-capabilities-tab"
          className="flex min-w-0 flex-col gap-5"
          exit={{ filter: "blur(2px)", opacity: 0, y: -4 }}
          id="luavm-capabilities-panel"
          initial={{ filter: "blur(2px)", opacity: 0, y: 4 }}
          key="capabilities"
          role="tabpanel"
          transition={{ duration: 0.16, ease: "easeOut" }}
        >
          {capabilities ? <>
            <__SettingsGroup label="Runtime contract">
              <__Card>
                <__Row description="Each run owns an isolated Luau state and external target guard." label="Execution"><span className="text-[12px] text-settings-text-primary">{capabilities.safeByDefault ? "Safe by default" : capabilities.sandboxed ? "Sandboxed" : "Direct"}</span></__Row>
                <__Row description="Omit a timeout to run until cancellation, detach, or target change." label="Default runtime"><span className="text-[12px] text-settings-text-primary">{capabilities.limits.defaultRuntimeMs === null ? "Persistent" : `${capabilities.limits.defaultRuntimeMs} ms`}</span></__Row>
                <__Row label="Concurrent runs"><span className="text-[12px] text-settings-text-primary">{capabilities.limits.concurrentRuns}</span></__Row>
                <__Row description="A run is stopped when it consumes this many uninterrupted 1 ms VM slices." label="Runaway CPU cutoff"><span className="text-[12px] text-settings-text-primary">{capabilities.limits.continuousVmSlices} slices</span></__Row>
                <__Row label="Per-run memory"><span className="text-[12px] text-settings-text-primary">{format_bytes(capabilities.limits.memoryBytes)}</span></__Row>
                <__Row label="Workspace quota"><span className="text-[12px] text-settings-text-primary">{format_bytes(capabilities.limits.workspaceBytes)}</span></__Row>
                <__Row label="HTTP response limit"><span className="text-[12px] text-settings-text-primary">{format_bytes(capabilities.limits.httpResponseBytes)}</span></__Row>
              </__Card>
            </__SettingsGroup>
            <__SettingsGroup label={`Globals · ${capabilities.globals.length}`}>
              <div className="flex flex-wrap gap-1.5 rounded-2xl bg-settings-secondary p-3">{capabilities.globals.map((item) => <span className="rounded-md border border-settings-border bg-settings-primary px-2 py-1 font-['Cascadia_Code','SFMono-Regular',Consolas,monospace] text-[10px] text-settings-text-primary" key={item}>{item}</span>)}</div>
            </__SettingsGroup>
            <__SettingsGroup label={`Libraries, classes, and datatypes · ${capabilities.libraries.length + capabilities.classes.length + capabilities.dataTypes.length}`}>
              <div className="flex flex-wrap gap-1.5 rounded-2xl bg-settings-secondary p-3">{[...capabilities.libraries, ...capabilities.classes, ...capabilities.dataTypes].map((item) => <span className="rounded-md border border-settings-border bg-settings-primary px-2 py-1 font-['Cascadia_Code','SFMono-Regular',Consolas,monospace] text-[10px] text-settings-text-primary" key={item}>{item}</span>)}</div>
            </__SettingsGroup>
            <__SettingsGroup label="External boundaries">
              <div className="rounded-2xl bg-settings-secondary px-3 py-1">{capabilities.unavailable.map((item) => <div className="flex min-h-11 items-start gap-2.5 border-b border-settings-separator py-2.5 last:border-b-0" key={item}><span className="mt-[7px] size-1.5 shrink-0 rounded-full bg-settings-text-tertiary" /><span className="text-[12px] leading-[18px] text-settings-text-secondary">{item}</span></div>)}</div>
            </__SettingsGroup>
          </> : <__Empty>Connect the local app to read the exact runtime contract</__Empty>}
        </motion.div> : null}
      </AnimatePresence>
    </div>

  );

}
