import {
  RiCodeSSlashLine,
  RiDeleteBinLine,
  RiFileCodeLine,
  RiPlayFill,
  RiRefreshLine,
  RiStopFill
} from "@remixicon/react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useMemo, useRef, useState } from "react";

import {
  __settings_button as __Button,
  __settings_notice as __Notice,
  __settings_select as __Select,
  __settings_toggle as __Toggle
} from "../../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../../../components/layout/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../../../../lib/bridge/__bridge";
import { __lua_vm_controls as __LuaVmControls } from "../../../scripting/__luavm_controls";
import { shallow_equal, use_settings } from "../../../../lib/settings/__use_settings";
import __input_monitor_source from "../../../../lib/input/__input_monitor.luau?raw";
import { __lua_workspace as __LuaWorkspace } from "../../../scripting/__lua_workspace";
import { create_source_stats } from "../../../scripting/__source_stats";
import { create_source_json } from "../../../scripting/__source_json";
import { create_source_compact } from "../../../scripting/__source_compact";
import { __empty as __Empty, __script_list as __ScriptList } from "./__luavm_script_list";
import { __empty_state, append_output, merge_run, merge_state, select_luavm } from "./__luavm_state";
import { __timeout_options, open_draft, timeout_value } from "./__luavm_draft";
import {
  __status as __Status,
  __status_labels,
  __tabs_panel as __Tabs,
  format_bytes,
  format_time
} from "./__luavm_display";
import type {
  live_script,
  luavm_capabilities,
  luavm_output,
  luavm_run,
  luavm_state,
  luavm_tab,
  props,
  script_bytecode,
  script_decompile,
  script_hash,
  script_inspection,
  script_scan
} from "./__luavm_types";

const __empty_inspection: script_inspection = {

  bytecode: null,
  decompile: null,
  hash: null

};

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

/**begin universal luavm */
export function __universal_lua_vm({
  store,
  workspace = false,
  on_close = () => undefined,
  on_minimize = on_close
}: props) {

  const __mode                                   = get_runtime_mode();
  const __app                                    = use_settings(store, select_luavm, shallow_equal);
  const [__compact]                              = useState(create_source_compact);
  const [__draft_store]                          = useState(() => open_draft(workspace, __compact));
  const __draft                                  = __draft_store.draft;
  const __draft_stamp                            = __draft_store.stamp();
  const __range_source                           = useRef<string | null>(null);
  const [__source_count]                         = useState(create_source_stats);
  const [__source_json]                          = useState(create_source_json);
  const __latest_state_ms                        = useRef(0);
  const __generation                             = useRef(__app?.target_generation ?? null);
  const __selected_script                        = useRef<live_script | null>(null);
  const [tab, set_tab]                           = useState<luavm_tab>("editor");
  const [name, set_name]                         = useState(__draft.name);
  const [source, set_source]                     = useState(__draft.source);
  const [timeout, set_timeout]                   = useState(__draft.timeout);
  const [workspace_write, set_workspace_write]   = useState(false);
  const [workspace_delete, set_workspace_delete] = useState(false);
  const [unsafe_mode, set_unsafe_mode]           = useState(false);
  const [runtime, set_runtime]                   = useState<luavm_state | null>(null);
  const [capabilities, set_capabilities]         = useState<luavm_capabilities | null>(null);
  const [selected_run_id, set_selected_run]      = useState<string | null>(null);
  const [action_error, set_action_error]         = useState<string | null>(null);
  const [connection_error, set_connection_error] = useState<string | null>(null);
  const [pending, set_pending]                   = useState<"clear" | "run" | string | null>(null);
  const [scan, set_scan]                         = useState<script_scan | null>(null);
  const [scan_error, set_scan_error]             = useState<string | null>(null);
  const [scan_pending, set_scan_pending]         = useState(false);
  const [script_query, set_script_query]         = useState("");
  const [selected_script, set_selected_script]   = useState<live_script | null>(null);
  const [inspection, set_inspection]             = useState<script_inspection>(__empty_inspection);
  const [inspect_pending, set_inspect_pending]   = useState<"bytecode" | "decompile" | "hash" | null>(null);
  const [inspect_error, set_inspect_error]       = useState<string | null>(null);
  const [copy_label, set_copy_label]             = useState<string | null>(null);
  const __target_generation                      = __app?.target_generation ?? null;
  const __source_stats                           = useMemo(() => __source_count.read(source), [__source_count, source]);
  const __encoded_source                         = useMemo(
    () => (__range_source.current === source ? undefined : __source_json.read(source)),
    [__source_json, source]
  );
  const __source_bytes                           = __source_stats.bytes;
  const __source_limit                           = capabilities?.limits.sourceBytes ?? 1_024 * 1_024;
  const __editor_globals                         = useMemo(
    () =>
      capabilities ? [...new Set([...capabilities.globals, ...capabilities.classes, ...capabilities.dataTypes])] : [],
    [capabilities]
  );
  const __target_ready                           =
    __mode !== "template" &&
    __app?.connection === "attached" &&
    __app.profile_status === "active" &&
    (workspace
      ? Boolean(__app.selected_game)
      : __app.selected_game === "universal" || __app.selected_game === "hypershot") &&
    Boolean(__target_generation);
  const __runs                                   = runtime?.runs ?? __empty_state.runs;
  const __selected_run                           = __runs.find((run) => run.id === selected_run_id) ?? __runs.at(-1) ?? null;
  const __run_active                             = __selected_run?.status === "queued" || __selected_run?.status === "running";
  const __run_full                               = (runtime?.running ?? 0) + (runtime?.queued ?? 0) >= (capabilities?.limits.concurrentRuns ?? 4);
  const __filtered_scripts = useMemo(() => {

    const query = script_query.trim().toLocaleLowerCase();

    return (scan?.scripts ?? []).filter(
      (script) => !query || `${script.name} ${script.className} ${script.path}`.toLocaleLowerCase().includes(query)
    );

  }, [scan?.scripts, script_query]);

  __generation.current = __target_generation;
  __selected_script.current = selected_script;

  useEffect(() => {

    __compact.start();

    return () => __compact.stop();

  }, [__compact]);

  useEffect(() => {

    try {
      __draft_store.save_effect({ name, source, timeout }, __encoded_source, __draft_stamp);
    } catch {
      // local storage can be blocked by the webview policy
      if (__draft_store.error)
        set_action_error("Could not preserve your draft. Copy your script before closing this app.");
    }

  }, [name, source, timeout, __encoded_source, __draft_store, __draft_stamp]);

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
    let active  = true;
    let loading = false;
    let output_limit: number | undefined;
    let poll: number | null         = null;
    const unlisteners: UnlistenFn[] = [];

    function receive_state(value: luavm_state) {

      if (!active || value.updatedAtMs < __latest_state_ms.current) return;
      __latest_state_ms.current = value.updatedAtMs;
      set_runtime((current) => merge_state(current, value, output_limit));
      set_connection_error(null);

    }

    function receive_output(value: luavm_output) {

      if (!active) return;
      __latest_state_ms.current = Math.max(__latest_state_ms.current, value.timestampMs);
      set_runtime((current) => append_output(current, value, output_limit));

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

        if (active) {
          output_limit = value.limits.outputLines;
          set_capabilities(value);
        }
      } catch (error) {
        if (active) set_connection_error(error instanceof Error ? error.message : String(error));
      }

    }

    async function start_events() {

      const state_listener = await listen<luavm_state>("app://external-luavm-state", (event) =>
        receive_state(event.payload)
      );

      if (!active) {
        state_listener();
        return;
      }
      unlisteners.push(state_listener);
      const output_listener = await listen<luavm_output>("app://external-luavm-output", (event) =>
        receive_output(event.payload)
      );

      if (!active) {
        output_listener();
        return;
      }
      unlisteners.push(output_listener);

    }

    void load_capabilities();
    if (__mode === "native") {
      void start_events()
        .then(load_state)
        .catch((error) => {

          if (active) set_connection_error(error instanceof Error ? error.message : String(error));
          void load_state();

        });
    } else void load_state();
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
    const bytes  = builtin ? new TextEncoder().encode(script).byteLength : __source_bytes;
    if (!__target_ready || !target_generation || pending || !script.trim() || bytes > __source_limit || __run_full)
      return;
    set_pending("run");
    set_action_error(null);
    try {
      const run = await invoke_backend<luavm_run>(
        "submit_external_luavm_script",
        request_args(__mode, {
          name: builtin ? "Keystrokes + CPS" : name.trim() || "main",
          source: script,
          targetGeneration: target_generation,
          timeoutMs: builtin ? null : timeout_value(timeout),
          workspaceWrite: builtin || workspace ? false : workspace_write,
          workspaceDelete: builtin || workspace ? false : workspace_delete,
          unsafeMode: builtin || workspace ? false : unsafe_mode
        })
      );

      if (__generation.current !== target_generation) return;
      set_runtime((current) => merge_run(current, run, capabilities?.limits.outputLines));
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

      set_runtime((current) => merge_run(current, run, capabilities?.limits.outputLines));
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
      const value = await invoke_backend<script_scan>(
        "list_external_luavm_scripts",
        request_args(__mode, { targetGeneration: target_generation })
      );

      if (__generation.current !== target_generation) return;
      set_scan(value);
      set_selected_script(
        (current) => value.scripts.find((script) => script.address === current?.address) ?? value.scripts[0] ?? null
      );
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

        if (__generation.current === target_generation && __selected_script.current?.address === script.address)
          set_inspection((current) => ({
            ...current,
            decompile: value,
            hash: { bytecodeBytes: value.bytecodeBytes, hash: value.hash, script: value.script }
          }));
      } else if (kind === "bytecode") {
        const value = await invoke_backend<script_bytecode>("get_external_luavm_script_bytecode", args);

        if (__generation.current === target_generation && __selected_script.current?.address === script.address)
          set_inspection((current) => ({
            ...current,
            bytecode: value,
            hash: { bytecodeBytes: value.bytecodeBytes, hash: value.hash, script: value.script }
          }));
      } else {
        const value = await invoke_backend<script_hash>("get_external_luavm_script_hash", args);

        if (__generation.current === target_generation && __selected_script.current?.address === script.address)
          set_inspection((current) => ({ ...current, hash: value }));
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
      window.setTimeout(() => set_copy_label((current) => (current === label ? null : current)), 1_200);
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

  const __target_label      =
    __mode === "template"
      ? "Preview mode"
      : __app?.connection !== "attached"
        ? "Attach Roblox to begin"
        : !__app.selected_game
          ? "Run a game profile in Features"
          : __app.profile_status !== "active"
            ? "Run the current profile"
            : __target_ready
              ? `Attached · PID ${__app.target_pid ?? "—"}`
              : "Select Universal or Hypershot";
  const __connection_notice = connection_error ?? action_error;

  if (workspace)
    return (

      <__LuaWorkspace
        compact={__compact}
        can_execute={
          __target_ready && !pending && Boolean(source.trim()) && __source_bytes <= __source_limit && !__run_full
        }
        error   = {__connection_notice}
        globals = {__editor_globals}
        name    = {name}
        on_change={(next_name, next_source) => {

          set_name(next_name);
          set_source(next_source);

        }}
        on_close={on_close}
        on_edit={(before, source, changes, info) => {

          __source_count.edit(before, source, changes);
          let saved = false;

          if (info) {
            try {
              saved = __draft_store.edit(name, timeout, before, source, changes, info);
              if (saved) __range_source.current = source;
            } catch {
              set_action_error("Could not preserve your draft. Copy your script before closing this app.");
            }
          } else __range_source.current = null;
          if (!saved) __source_json.edit(before, source, changes);

        }}
        on_minimize = {on_minimize}
        on_execute  = {() => void submit_run()}
        on_timeout  = {set_timeout}
        output      = {__selected_run?.output ?? []}
        pending     = {Boolean(pending)}
        preview     = {__mode === "template"}
        run_error   = {__selected_run?.error ?? null}
        run_status  = {__selected_run ? `${__selected_run.name}: ${__status_labels[__selected_run.status]}` : null}
        source      = {source}
        source_json = {__encoded_source}
        status      = {__target_label}
        timeout     = {timeout}
      />

    );

  return (

    <div className="flex min-w-0 flex-col gap-5" data-luavm-page="true">
      {__connection_notice ? (
        <__Notice
          description = {__connection_notice}
          key         = {__connection_notice}
          on_close={() => {

            set_connection_error(null);
            set_action_error(null);

          }}
          title = "LuaVM could not complete the request"
          tone  = "warning"
        />
      ) : null}
      {workspace_write ? (
        <__Notice
          description={
            workspace_delete
              ? "This run may create, write, append, and delete only inside Documents/A7OMIC/workspace. System paths remain blocked."
              : "This run may create, write, and append files only inside Documents/A7OMIC/workspace. File and folder deletion stays blocked."
          }
          on_close={() => {

            set_workspace_write(false);
            set_workspace_delete(false);

          }}
          title = "Workspace write armed"
          tone  = "warning"
        />
      ) : null}
      {workspace_delete ? (
        <__Notice
          description = "This run may delete regular files and empty folders only inside Documents/A7OMIC/workspace. Links, reparse points, hardlinks, the workspace root, recursive deletion, and system paths remain blocked."
          on_close    = {() => set_workspace_delete(false)}
          title       = "Workspace delete armed"
          tone        = "warning"
        />
      ) : null}
      {unsafe_mode ? (
        <__Notice
          description = "Network, clipboard, input injection, instance writes, FastFlags, GC, and raw memory will be enabled for the next run only. Workspace mutation still requires Workspace write."
          on_close    = {() => set_unsafe_mode(false)}
          title       = "Unsafe host access armed"
          tone        = "warning"
        />
      ) : null}
      <section className="overflow-hidden rounded-2xl border border-settings-border bg-settings-secondary shadow-[0_16px_44px_rgba(0,0,0,0.16)]">
        <div className="flex items-start justify-between gap-4 border-b border-settings-separator px-4 py-3.5">
          <div className="flex min-w-0 items-start gap-3">
            <div className="grid size-9 shrink-0 place-items-center rounded-[11px] border border-v2-info/20 bg-v2-info/10 text-v2-info">
              <RiCodeSSlashLine aria-hidden="true" className="size-[18px]" />
            </div>
            <div className="min-w-0">
              <p className="m-0 text-[14px] leading-5 font-medium text-settings-text-primary">External LuaVM</p>
              <p className="m-0 truncate text-[12px] leading-[18px] text-settings-text-secondary">
                {capabilities?.engine ?? "Sandboxed Luau runtime"}
              </p>
            </div>
          </div>
          <div
            className={`mt-0.5 flex h-6 items-center rounded-full border px-2 text-[11px] font-medium ${__target_ready ? "border-v2-success/25 bg-v2-success/10 text-v2-success" : "border-settings-border bg-settings-primary text-settings-text-secondary"}`}
          >
            {__target_label}
          </div>
        </div>
        <div className="p-3">
          <__Tabs active={tab} on_change={set_tab} />
        </div>
      </section>

      <AnimatePresence initial={false} mode="wait">
        {tab === "editor" ? (
          <motion.div
            animate         = {{ filter: "blur(0px)", opacity: 1, y: 0 }}
            aria-labelledby = "luavm-editor-tab"
            className       = "flex min-w-0 flex-col gap-5"
            exit            = {{ filter: "blur(2px)", opacity: 0, y: -4 }}
            id              = "luavm-editor-panel"
            initial         = {{ filter: "blur(2px)", opacity: 0, y: 4 }}
            key             = "editor"
            role            = "tabpanel"
            transition      = {{ duration: 0.16, ease: "easeOut" }}
          >
            <__SettingsGroup label="Run">
              <__Card>
                <__Row description="Saved locally in this app." label="Script name">
                  <input
                    aria-label  = "LuaVM script name"
                    className   = "h-8 w-40 rounded-lg border border-settings-border bg-settings-primary px-2.5 text-[13px] text-settings-text-primary outline-none placeholder:text-settings-text-tertiary focus-visible:ring-2 focus-visible:ring-[#478af7]"
                    maxLength   = {64}
                    onChange    = {(event) => set_name(event.target.value)}
                    placeholder = "main"
                    value       = {name}
                  />
                </__Row>
                <__Row description="Persistent runs stop on cancel, detach, or target change." label="Runtime">
                  <__Select label="LuaVM runtime" on_change={set_timeout} options={__timeout_options} value={timeout} />
                </__Row>
                <__Row
                  description = "One-run permission to create, write, and append files only under Documents/A7OMIC/workspace. Deletion stays blocked."
                  label       = "Workspace write"
                >
                  <__Toggle
                    checked  = {workspace_write}
                    disabled = {!capabilities?.workspaceWriteAvailable}
                    label    = "Workspace write"
                    on_change={(value) => {

                      set_workspace_write(value);
                      if (!value) set_workspace_delete(false);

                    }}
                  />
                </__Row>
                <__Row
                  description = "Separate one-run permission to delete regular files and empty folders inside the workspace. Requires Workspace write and never unlocks recursive or system deletion."
                  label       = "Workspace delete"
                >
                  <__Toggle
                    checked   = {workspace_delete}
                    disabled  = {!workspace_write || !capabilities?.workspaceDeleteAvailable}
                    label     = "Workspace delete"
                    on_change = {set_workspace_delete}
                  />
                </__Row>
                <__Row
                  description = "One-run permission for network, clipboard, input, instance writes, FastFlags, GC, and raw Roblox memory. Workspace mutation remains separately gated."
                  label       = "Unsafe host access"
                >
                  <__Toggle
                    checked   = {unsafe_mode}
                    disabled  = {!capabilities?.unsafeModeAvailable}
                    label     = "Unsafe host access"
                    on_change = {set_unsafe_mode}
                  />
                </__Row>
                <__Row
                  description = "Show physical keys, mouse buttons, and clicks per second in the game overlay."
                  label       = "Input monitor"
                >
                  <__Button
                    disabled = {!__target_ready || Boolean(pending) || __run_full}
                    label    = "Open keystrokes + CPS"
                    on_click = {() => void submit_run(true)}
                  />
                </__Row>
                <__Row
                  description = {`${__source_bytes.toLocaleString()} / ${__source_limit.toLocaleString()} bytes · ${__source_stats.lines.toLocaleString()} lines`}
                  label       = "Source"
                >
                  <span
                    className={
                      __source_bytes > __source_limit
                        ? "text-[12px] text-[#d44f5b]"
                        : "text-[12px] text-settings-text-secondary"
                    }
                  >
                    {__source_bytes > __source_limit ? "Too large" : "Luau"}
                  </span>
                </__Row>
              </__Card>
            </__SettingsGroup>
            <section className="overflow-hidden rounded-2xl border border-settings-border bg-v2-code">
              <div className="flex items-center justify-between gap-3 border-b border-settings-border px-3 py-2">
                <div className="flex min-w-0 items-center gap-2 text-[11px] text-settings-text-secondary">
                  <span className="size-1.5 rounded-full bg-[#e25c5c]" />
                  <span className="size-1.5 rounded-full bg-[#d9aa62]" />
                  <span className="size-1.5 rounded-full bg-[#57c786]" />
                  <span className="ml-1 truncate font-['Cascadia_Code','SFMono-Regular',Consolas,monospace]">
                    {name.trim() || "main"}.luau</span>
                </div>
                <span className="text-[10px] font-medium tracking-[0.08em] text-settings-text-tertiary uppercase">
                  external</span>
              </div>
              <textarea
                aria-label = "LuaVM source"
                className  = "min-h-[252px] w-full resize-y border-0 bg-transparent px-4 py-3 font-['Cascadia_Code','SFMono-Regular',Consolas,monospace] text-[12px] leading-[19px] text-settings-text-primary outline-none placeholder:text-settings-text-tertiary selection:bg-[#478af7]/35"
                onChange   = {(event) => set_source(event.target.value)}
                spellCheck = {false}
                value      = {source}
              />
              <div className="flex flex-wrap items-center justify-between gap-2 border-t border-settings-border px-3 py-2.5">
                <span aria-live="polite" className="min-w-0 truncate text-[11px] text-settings-text-secondary">
                  {__run_full ? `${capabilities?.limits.concurrentRuns ?? 4} runs active` : __target_label}
                </span>
                <div className="flex items-center gap-2">
                  {__run_active && __selected_run ? (
                    <__Button
                      disabled = {Boolean(pending)}
                      icon     = {RiStopFill}
                      label    = {pending === __selected_run.id ? "Stopping…" : "Stop"}
                      on_click = {() => void cancel_run(__selected_run.id)}
                      tone     = "danger"
                    />
                  ) : null}
                  <__Button
                    disabled={
                      !__target_ready ||
                      Boolean(pending) ||
                      !source.trim() ||
                      __source_bytes > __source_limit ||
                      __run_full
                    }
                    icon     = {RiPlayFill}
                    label    = {pending === "run" ? "Starting…" : "Run"}
                    on_click = {() => void submit_run()}
                    tone     = "primary"
                  />
                </div>
              </div>
            </section>

            <__SettingsGroup
              action={
                <__Button
                  disabled={
                    Boolean(pending) || __runs.every((run) => run.status === "queued" || run.status === "running")
                  }
                  icon     = {RiDeleteBinLine}
                  label    = {pending === "clear" ? "Clearing…" : "Clear finished"}
                  on_click = {() => void clear_history()}
                />
              }
              label="Runs"
            >
              <div className="grid min-h-40 grid-cols-[minmax(132px,0.42fr)_minmax(0,1fr)] overflow-hidden rounded-2xl border border-settings-border bg-settings-secondary max-[760px]:grid-cols-1">
                <div className="max-h-[286px] overflow-y-auto border-r border-settings-separator p-2 [scrollbar-color:var(--color-settings-border-hover)_transparent] [scrollbar-width:thin] max-[760px]:max-h-36 max-[760px]:border-r-0 max-[760px]:border-b">
                  {__runs.length === 0 ? (
                    <__Empty>No runs yet</__Empty>
                  ) : (
                    [...__runs].reverse().map((run) => {

                      const selected = run.id === __selected_run?.id;

                      return (

                        <motion.button
                          aria-pressed = {selected}
                          className    = {`mb-1 flex w-full cursor-pointer items-center justify-between gap-2 rounded-[10px] border px-2.5 py-2 text-left outline-none last:mb-0 focus-visible:ring-2 focus-visible:ring-[#478af7] ${selected ? "border-settings-border bg-settings-primary" : "border-transparent bg-transparent"}`}
                          key          = {run.id}
                          onClick      = {() => set_selected_run(run.id)}
                          type         = "button"
                          whileHover={{
                            backgroundColor: selected
                              ? "var(--color-settings-tertiary-hover)"
                              : "var(--color-settings-primary-hover)"
                          }}
                          whileTap={{ scale: 0.99 }}
                        >
                          <span className="min-w-0">
                            <span className="block truncate text-[12px] font-medium text-settings-text-primary">
                              {run.name}
                            </span>
                            <span className="block text-[10px] text-settings-text-tertiary">
                              {format_time(run.submittedAtMs)}
                            </span>
                          </span>
                          <span
                            className={`size-1.5 shrink-0 rounded-full ${run.status === "running" ? "bg-[#478af7]" : run.status === "succeeded" ? "bg-[#57c786]" : run.status === "failed" || run.status === "timed_out" ? "bg-[#e77777]" : "bg-settings-text-tertiary"}`}
                          />
                        </motion.button>

                      );

                    })
                  )}
                </div>
                <div className="min-w-0 bg-v2-code">
                  {__selected_run ? (
                    <>
                      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-settings-border px-3 py-2.5">
                        <div className="min-w-0">
                          <p className="m-0 truncate text-[12px] font-medium text-settings-text-primary">
                            {__selected_run.name}
                          </p>
                          <p className="m-0 text-[10px] text-settings-text-secondary">
                            {format_bytes(__selected_run.usedMemoryBytes)} memory · {__selected_run.output.length} lines{__selected_run.workspaceDelete && __selected_run.unsafeMode
                              ? " · unsafe + workspace delete"
                              : __selected_run.workspaceDelete
                                ? " · workspace delete"
                                : __selected_run.unsafeMode
                                  ? " · unsafe access"
                                  : __selected_run.workspaceWrite
                                    ? " · workspace write"
                                    : " · safe mode"}
                            {__selected_run.outputDropped ? ` · ${__selected_run.outputDropped} dropped` : ""}
                          </p>
                        </div>
                        <__Status status={__selected_run.status} />
                      </div>
                      <div
                        aria-label = "LuaVM output"
                        aria-live  = "polite"
                        className  = "min-h-32 max-h-[228px] overflow-auto px-3 py-2.5 font-['Cascadia_Code','SFMono-Regular',Consolas,monospace] text-[11px] leading-[18px] [scrollbar-color:var(--color-settings-border-hover)_transparent] [scrollbar-width:thin]"
                        role       = "log"
                      >
                        {__selected_run.output.length === 0 && !__selected_run.error ? (
                          <span className="text-settings-text-tertiary">Waiting for output…</span>
                        ) : null}
                        {__selected_run.output.map((line) => (
                          <div
                            className={
                              line.level === "error"
                                ? "text-[#d44f5b]"
                                : line.level === "warning"
                                  ? "text-[#a56c08]"
                                  : "text-settings-text-primary"
                            }
                            key={line.sequence}
                          >
                            <span className="mr-2 select-none text-settings-text-tertiary">
                              {String(line.sequence).padStart(2, "0")}
                            </span>
                            {line.message}
                          </div>
                        ))}
                        {__selected_run.error ? (
                          <div className="mt-2 whitespace-pre-wrap text-[#ef8585]">{__selected_run.error}</div>
                        ) : null}
                      </div>
                    </>
                  ) : (
                    <__Empty>Select a run to inspect its output</__Empty>
                  )}
                </div>
              </div>
            </__SettingsGroup>
          </motion.div>
        ) : null}

        {tab === "scripts" ? (
          <motion.div
            animate         = {{ filter: "blur(0px)", opacity: 1, y: 0 }}
            aria-labelledby = "luavm-scripts-tab"
            className       = "flex min-w-0 flex-col gap-5"
            exit            = {{ filter: "blur(2px)", opacity: 0, y: -4 }}
            id              = "luavm-scripts-panel"
            initial         = {{ filter: "blur(2px)", opacity: 0, y: 4 }}
            key             = "scripts"
            role            = "tabpanel"
            transition      = {{ duration: 0.16, ease: "easeOut" }}
          >
            {scan_error || inspect_error ? (
              <__Notice
                description={scan_error ?? inspect_error ?? "Script inspection failed."}
                on_close={() => {

                  set_scan_error(null);
                  set_inspect_error(null);

                }}
                title = "Live script inspection failed"
                tone  = "warning"
              />
            ) : null}
            <__SettingsGroup
              action={
                <__Button
                  disabled = {!__target_ready || scan_pending}
                  icon     = {RiRefreshLine}
                  label    = {scan_pending ? "Scanning…" : scan ? "Rescan" : "Scan"}
                  on_click = {() => void scan_scripts()}
                />
              }
              label="Live scripts"
            >
              <div className="overflow-hidden rounded-2xl border border-settings-border bg-settings-secondary">
                <div className="flex items-center gap-2 border-b border-settings-separator px-3 py-2.5">
                  <RiFileCodeLine aria-hidden="true" className="size-4 shrink-0 text-settings-text-tertiary" />
                  <input
                    aria-label  = "Filter live scripts"
                    className   = "h-8 min-w-0 flex-1 border-0 bg-transparent px-1 text-[12px] text-settings-text-primary outline-none placeholder:text-settings-text-tertiary"
                    onChange    = {(event) => set_script_query(event.target.value)}
                    placeholder = "Filter by name, class, or path"
                    value       = {script_query}
                  />
                  {scan ? (
                    <span className="text-[10px] text-settings-text-tertiary">{scan.scripts.length} found</span>
                  ) : null}
                </div>
                <div className="grid min-h-52 grid-cols-[minmax(148px,0.46fr)_minmax(0,1fr)] max-[760px]:grid-cols-1">
                  <__ScriptList
                    key={`${__target_generation}:${script_query}`}
                    on_select={(script) => {

                      set_selected_script(script);
                      set_inspection(__empty_inspection);
                      set_inspect_error(null);

                    }}
                    scripts  = {scan ? __filtered_scripts : null}
                    selected = {selected_script?.address}
                  />
                  <div className="min-w-0 p-3">
                    {selected_script ? (
                      <div className="flex h-full min-h-44 flex-col gap-3">
                        <div className="min-w-0">
                          <p className="m-0 truncate text-[13px] font-medium text-settings-text-primary">
                            {selected_script.name}
                          </p>
                          <p className="m-0 mt-0.5 break-all text-[10px] leading-4 text-settings-text-secondary">
                            {selected_script.path}
                          </p>
                        </div>
                        <div className="grid grid-cols-2 gap-2 text-[10px]">
                          <div className="rounded-[9px] border border-settings-border bg-settings-primary px-2.5 py-2">
                            <span className="block text-settings-text-tertiary">Address</span>
                            <span className="font-['Cascadia_Code','SFMono-Regular',Consolas,monospace] text-settings-text-primary">
                              {selected_script.address}
                            </span>
                          </div>
                          <div className="rounded-[9px] border border-settings-border bg-settings-primary px-2.5 py-2">
                            <span className="block text-settings-text-tertiary">Bytecode</span>
                            <span className="text-settings-text-primary">
                              {format_bytes(inspection.hash?.bytecodeBytes)}
                            </span>
                          </div>
                        </div>
                        {inspection.hash ? (
                          <div className="rounded-[9px] border border-settings-border bg-settings-primary px-2.5 py-2 font-['Cascadia_Code','SFMono-Regular',Consolas,monospace] text-[10px] leading-4 break-all text-settings-text-secondary">
                            {inspection.hash.hash}
                          </div>
                        ) : null}
                        <div className="mt-auto flex flex-wrap gap-2">
                          <__Button
                            disabled = {Boolean(inspect_pending)}
                            label    = {inspect_pending === "decompile" ? "Decompiling…" : "Decompile"}
                            on_click = {() => void inspect_script("decompile")}
                            tone     = "primary"
                          />
                          <__Button
                            disabled = {Boolean(inspect_pending)}
                            label    = {inspect_pending === "hash" ? "Hashing…" : "Hash"}
                            on_click = {() => void inspect_script("hash")}
                          />
                          <__Button
                            disabled = {Boolean(inspect_pending)}
                            label    = {inspect_pending === "bytecode" ? "Reading…" : "Bytecode"}
                            on_click = {() => void inspect_script("bytecode")}
                          />
                        </div>
                      </div>
                    ) : (
                      <__Empty>Select a live script</__Empty>
                    )}
                  </div>
                </div>
                {scan ? (
                  <div className="border-t border-settings-separator px-3 py-2 text-[10px] text-settings-text-tertiary">
                    {scan.scannedNodes.toLocaleString()} nodes scanned · {scan.skippedNodes.toLocaleString()} skipped{scan.truncated ? " · bounded result" : " · complete scan"}
                  </div>
                ) : null}
              </div>
            </__SettingsGroup>
            {inspection.decompile ? (
              <__SettingsGroup
                action={
                  <div className="flex gap-2">
                    <__Button
                      label    = {copy_label === "source" ? "Copied" : "Copy"}
                      on_click = {() => void copy_text(inspection.decompile!.source, "source")}
                    />
                    <__Button label="Open in editor" on_click={load_decompile} tone="primary" />
                  </div>
                }
                label="Decompiled source"
              >
                <pre
                  aria-label = "Decompiled Luau source"
                  className  = "m-0 max-h-[310px] overflow-auto whitespace-pre rounded-2xl border border-settings-border bg-v2-code p-4 font-['Cascadia_Code','SFMono-Regular',Consolas,monospace] text-[11px] leading-[18px] text-settings-text-primary [scrollbar-color:var(--color-settings-border-hover)_transparent] [scrollbar-width:thin]"
                >
                  {inspection.decompile.source}
                </pre>
              </__SettingsGroup>
            ) : null}
            {inspection.bytecode ? (
              <__SettingsGroup label="Bytecode">
                <__Card>
                  <__Row
                    description = {`${format_bytes(inspection.bytecode.compressedBytes)} compressed · ${inspection.bytecode.encoding}`}
                    label       = "Payload"
                  >
                    <__Button label="Download .luac" on_click={() => download_bytecode(inspection.bytecode!)} />
                  </__Row>
                </__Card>
              </__SettingsGroup>
            ) : null}
          </motion.div>
        ) : null}

        {tab === "controls" ? (
          <motion.div aria-labelledby="luavm-controls-tab" id="luavm-controls-panel" key="controls" role="tabpanel">
            <__LuaVmControls generation={__target_ready ? (__app?.target_generation ?? null) : null} />
          </motion.div>
        ) : null}

        {tab === "capabilities" ? (
          <motion.div
            animate         = {{ filter: "blur(0px)", opacity: 1, y: 0 }}
            aria-labelledby = "luavm-capabilities-tab"
            className       = "flex min-w-0 flex-col gap-5"
            exit            = {{ filter: "blur(2px)", opacity: 0, y: -4 }}
            id              = "luavm-capabilities-panel"
            initial         = {{ filter: "blur(2px)", opacity: 0, y: 4 }}
            key             = "capabilities"
            role            = "tabpanel"
            transition      = {{ duration: 0.16, ease: "easeOut" }}
          >
            {capabilities ? (
              <>
                <__SettingsGroup label="Runtime contract">
                  <__Card>
                    <__Row
                      description = "Each run owns an isolated Luau state and external target guard."
                      label       = "Execution"
                    >
                      <span className="text-[12px] text-settings-text-primary">
                        {capabilities.safeByDefault
                          ? "Safe by default"
                          : capabilities.sandboxed
                            ? "Sandboxed"
                            : "Direct"}
                      </span>
                    </__Row>
                    <__Row
                      description = "Omit a timeout to run until cancellation, detach, or target change."
                      label       = "Default runtime"
                    >
                      <span className="text-[12px] text-settings-text-primary">
                        {capabilities.limits.defaultRuntimeMs === null
                          ? "Persistent"
                          : `${capabilities.limits.defaultRuntimeMs} ms`}
                      </span>
                    </__Row>
                    <__Row label="Concurrent runs">
                      <span className="text-[12px] text-settings-text-primary">
                        {capabilities.limits.concurrentRuns}
                      </span>
                    </__Row>
                    <__Row
                      description = "A run is stopped when it consumes this many uninterrupted 1 ms VM slices."
                      label       = "Runaway CPU cutoff"
                    >
                      <span className="text-[12px] text-settings-text-primary">
                        {capabilities.limits.continuousVmSlices} slices</span>
                    </__Row>
                    <__Row label="Per-run memory">
                      <span className="text-[12px] text-settings-text-primary">
                        {format_bytes(capabilities.limits.memoryBytes)}
                      </span>
                    </__Row>
                    <__Row label="Workspace quota">
                      <span className="text-[12px] text-settings-text-primary">
                        {format_bytes(capabilities.limits.workspaceBytes)}
                      </span>
                    </__Row>
                    <__Row label="HTTP response limit">
                      <span className="text-[12px] text-settings-text-primary">
                        {format_bytes(capabilities.limits.httpResponseBytes)}
                      </span>
                    </__Row>
                  </__Card>
                </__SettingsGroup>
                <__SettingsGroup label={`Globals · ${capabilities.globals.length}`}>
                  <div className="flex flex-wrap gap-1.5 rounded-2xl bg-settings-secondary p-3">
                    {capabilities.globals.map((item) => (
                      <span
                        className = "rounded-md border border-settings-border bg-settings-primary px-2 py-1 font-['Cascadia_Code','SFMono-Regular',Consolas,monospace] text-[10px] text-settings-text-primary"
                        key       = {item}
                      >
                        {item}
                      </span>
                    ))}
                  </div>
                </__SettingsGroup>
                <__SettingsGroup
                  label={`Libraries, classes, and datatypes · ${capabilities.libraries.length + capabilities.classes.length + capabilities.dataTypes.length}`}
                >
                  <div className="flex flex-wrap gap-1.5 rounded-2xl bg-settings-secondary p-3">
                    {[...capabilities.libraries, ...capabilities.classes, ...capabilities.dataTypes].map((item) => (
                      <span
                        className = "rounded-md border border-settings-border bg-settings-primary px-2 py-1 font-['Cascadia_Code','SFMono-Regular',Consolas,monospace] text-[10px] text-settings-text-primary"
                        key       = {item}
                      >
                        {item}
                      </span>
                    ))}
                  </div>
                </__SettingsGroup>
                <__SettingsGroup label="External boundaries">
                  <div className="rounded-2xl bg-settings-secondary px-3 py-1">
                    {capabilities.unavailable.map((item) => (
                      <div
                        className = "flex min-h-11 items-start gap-2.5 border-b border-settings-separator py-2.5 last:border-b-0"
                        key       = {item}
                      >
                        <span className="mt-[7px] size-1.5 shrink-0 rounded-full bg-settings-text-tertiary" />
                        <span className="text-[12px] leading-[18px] text-settings-text-secondary">{item}</span>
                      </div>
                    ))}
                  </div>
                </__SettingsGroup>
              </>
            ) : (
              <__Empty>Connect the local app to read the exact runtime contract</__Empty>
            )}
          </motion.div>
        ) : null}
      </AnimatePresence>
    </div>

  );

}
