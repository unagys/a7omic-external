import { motion } from "motion/react";
import { useEffect, useState, type FormEvent } from "react";

import { __Icon } from "../../components/icons/__icon";
import { export_workspace_dump, get_gameplay_recorder_state, get_workspace_nodes, listen_recorder_state, scan_workspace, start_gameplay_recording, stop_gameplay_recording } from "../../lib/__api";
import type { recorder_state_dto, workspace_node_dto, workspace_page_dto, workspace_scan_dto } from "../../lib/__types";

const __styles = {

  __action: "flex h-8 cursor-pointer items-center gap-2 rounded-[9px] border border-white/[0.075] bg-[#2c2c2e] px-3 text-[11px] font-medium text-[#e6e6e7] disabled:cursor-default disabled:opacity-45 [&>img]:size-3.5",
  __canvas: "size-full overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
  __content: "mx-auto flex min-h-full w-[82%] max-w-[760px] flex-col pb-10 pt-10 max-[850px]:w-[90%]",
  __error: "mt-3 rounded-[10px] bg-[#3a2325] px-3 py-2 text-[11px] text-[#ffb7bc]",
  __group: "overflow-hidden rounded-[15px] border border-white/[0.055] bg-[#242526] shadow-[0_9px_24px_rgba(0,0,0,0.14),inset_0_1px_rgba(255,255,255,0.022)]",
  __heading: "text-[28px] font-medium leading-[34px] tracking-[-0.035em] text-[#f0f0f1]",
  __node: "grid w-full grid-cols-[16px_minmax(0,1fr)_auto] items-center gap-2.5 border-0 border-b border-[#191a1b] bg-transparent px-4 py-2.5 text-left last:border-b-0 enabled:cursor-pointer enabled:hover:bg-white/[0.025] disabled:cursor-default [&>img]:size-3.5",
  __record_button: "h-8 shrink-0 rounded-[9px] border border-white/[0.08] bg-[#303133] px-3 text-[11px] font-semibold text-[#eeeeef] outline-none hover:bg-[#37383a] disabled:cursor-wait disabled:opacity-50",
  __record_row: "flex min-h-[74px] items-center justify-between gap-5 px-4 py-3",
  __search: "h-8 min-w-[180px] flex-1 rounded-[9px] border border-white/[0.075] bg-[#1f2021] px-3 text-[11px] text-[#e6e6e7] outline-none placeholder:text-[#6f7174] focus:border-[#3f7167]",
  __section: "relative mt-8",
  __section_title: "mb-2 px-3 text-[12px] font-semibold leading-4 text-[#898b8f]",
  __summary: "flex flex-wrap items-center gap-x-4 gap-y-1 border-b border-[#191a1b] px-4 py-3 text-[10px] text-[#838589]",
  __toolbar: "flex flex-wrap items-center gap-2 border-b border-[#191a1b] px-4 py-3",

} as const;

const __default_recorder: recorder_state_dto = {

  status: "idle",
  session_id: null,
  directory: null,
  started_at_ms: null,
  elapsed_ms: 0,
  sample_count: 0,
  event_count: 0,
  death_count: 0,
  bytes_written: 0,
  dropped_samples: 0,
  video_running: false,
  error: null,

};

function node_note(node: workspace_node_dto) {

  if (node.real_ball) return "real ball";
  if (node.child_count > 0) return `${node.child_count} children`;
  return node.attributes.length > 0 ? node.attributes.join(", ") : "leaf";

}

/**begin __workspace_debug_panel */
export function __WorkspaceDebugPanel() {

  const [scan, set_scan]          = useState<workspace_scan_dto | null>(null);
  const [page, set_page]          = useState<workspace_page_dto | null>(null);
  const [parents, set_parents]    = useState<workspace_node_dto[]>([]);
  const [query, set_query]        = useState("");
  const [loading, set_loading]    = useState(false);
  const [error, set_error]        = useState<string | null>(null);
  const [export_path, set_export] = useState<string | null>(null);
  const [recorder, set_recorder]  = useState<recorder_state_dto>(__default_recorder);
  const [record_busy, set_record_busy] = useState(false);

  async function load_nodes(next_scan: workspace_scan_dto, parent_id: string | null, next_query: string) {

    set_page(await get_workspace_nodes(next_scan.generation, parent_id, next_query));

  }

  async function refresh_scan() {

    set_loading(true);
    set_error(null);
    set_export(null);
    try {
      const next_scan = await scan_workspace();
      set_scan(next_scan);
      set_parents([]);
      set_query("");
      await load_nodes(next_scan, null, "");
    } catch (next_error) {
      set_error(String(next_error));
    } finally {
      set_loading(false);
    }

  }

  useEffect(() => {

    void refresh_scan();

    let active = true;
    let unlisten: (() => void) | undefined;
    void get_gameplay_recorder_state().then((state) => {

      if (active && state) set_recorder(state);

    }).catch(() => undefined);
    void listen_recorder_state((state) => {

      if (active) set_recorder(state);

    }).then((stop) => {

      if (active) unlisten = stop;
      else stop();

    }).catch(() => undefined);

    return () => {

      active = false;
      unlisten?.();

    };

  }, []);

  async function toggle_recording() {

    set_record_busy(true);
    set_error(null);
    try {
      const next = recorder.status === "recording"
        ? await stop_gameplay_recording()
        : await start_gameplay_recording();

      set_recorder(next);
    } catch (next_error) {
      set_error(String(next_error));
    } finally {
      set_record_busy(false);
    }

  }

  async function open_node(node: workspace_node_dto) {

    if (!scan || node.child_count === 0) return;
    set_loading(true);
    set_error(null);
    try {
      await load_nodes(scan, node.id, "");
      set_parents((current) => [...current, node]);
      set_query("");
    } catch (next_error) {
      set_error(String(next_error));
    } finally {
      set_loading(false);
    }

  }

  async function go_back() {

    if (!scan || parents.length === 0) return;
    const next_parents = parents.slice(0, -1);
    set_loading(true);
    set_error(null);
    try {
      await load_nodes(scan, next_parents.at(-1)?.id ?? null, "");
      set_parents(next_parents);
      set_query("");
    } catch (next_error) {
      set_error(String(next_error));
    } finally {
      set_loading(false);
    }

  }

  async function search(event: FormEvent) {

    event.preventDefault();
    if (!scan) return;
    set_loading(true);
    set_error(null);
    try {
      await load_nodes(scan, null, query.trim());
      set_parents([]);
    } catch (next_error) {
      set_error(String(next_error));
    } finally {
      set_loading(false);
    }

  }

  async function export_dump() {

    if (!scan) return;
    set_loading(true);
    set_error(null);
    try {
      set_export(await export_workspace_dump(scan.generation));
    } catch (next_error) {
      set_error(String(next_error));
    } finally {
      set_loading(false);
    }

  }

  return (

    <div className={__styles.__canvas}>
      <motion.div animate={{ opacity: 1, y: 0 }} className={__styles.__content} initial={{ opacity: 0, y: 5 }} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
        <h1 className={__styles.__heading}>Workspace Debug</h1>

        <section className={__styles.__section}>
          <h2 className={__styles.__section_title}>Gameplay Recorder</h2>
          <div className={__styles.__group}>
            <div className={__styles.__record_row}>
              <span className="grid gap-1">
                <strong className="text-[13px] font-medium text-[#dededf]">{recorder.status === "recording" ? "Recording diagnostics" : recorder.status === "ready" ? "Diagnostics ready" : "Gameplay diagnostics"}</strong>
                <small className="text-[11px] leading-[1.45] text-[#89898b]">Records ball, target, timing, input, and death data with no screen capture.</small>
              </span>
              <button aria-label={recorder.status === "recording" ? "Stop gameplay recording" : "Start gameplay recording"} className={__styles.__record_button} disabled={record_busy} onClick={() => void toggle_recording()} type="button">
                {recorder.status === "recording" ? "Stop" : "Start"}
              </button>
            </div>
          </div>
        </section>

        <section className={__styles.__section}>
          <h2 className={__styles.__section_title}>Inspector</h2>
          <div className={__styles.__group}>
            <form className={__styles.__toolbar} onSubmit={(event) => void search(event)}>
              <button aria-label="Back to parent" className={__styles.__action} disabled={parents.length === 0 || loading} onClick={() => void go_back()} type="button"><__Icon name="arrow_left" /></button>
              <input aria-label="Search Workspace" className={__styles.__search} onChange={(event) => set_query(event.currentTarget.value)} placeholder="Search path, class, or attribute" value={query} />
              <button className={__styles.__action} disabled={!scan || loading} type="submit">Search</button>
              <button className={__styles.__action} disabled={loading} onClick={() => void refresh_scan()} type="button"><__Icon name="refresh" />Refresh</button>
              <button className={__styles.__action} disabled={!scan || loading} onClick={() => void export_dump()} type="button">Export dump</button>
            </form>

            {scan ? (
              <div className={__styles.__summary}>
              <span>{scan.total_nodes.toLocaleString("en-US")} nodes</span>
                <span>{scan.direct_children} direct children</span>
                <span>{scan.real_balls} real ball</span>
                <span>{page?.total ?? 0} shown</span>
                {parents.length > 0 ? <span>{parents.at(-1)?.path}</span> : null}
              </div>
            ) : null}

            <div aria-busy={loading} aria-label="Workspace nodes">
              {page?.nodes.map((node) => (
                <button className={__styles.__node} disabled={node.child_count === 0 || loading} key={node.id} onClick={() => void open_node(node)} type="button">
                  {node.child_count > 0 ? <__Icon name="chevron_right" /> : <span aria-hidden="true" className="mx-auto size-1 rounded-full bg-[#64666a]" />}
                  <span className="grid min-w-0 gap-0.5">
                    <span className="truncate text-[12px] font-medium text-[#d9d9da]">{node.name || "<unnamed>"}</span>
                    <small className="text-[10px] text-[#777a7e]">{node.class_name}</small>
                  </span>
                  <span className="text-right text-[10px] text-[#777a7e]">{node_note(node)}</span>
                </button>
              ))}
              {!loading && page?.nodes.length === 0 ? <p className="px-4 py-5 text-center text-[11px] text-[#777a7e]">No matching Workspace nodes.</p> : null}
              {loading ? <p className="px-4 py-5 text-center text-[11px] text-[#777a7e]">Reading Workspace...</p> : null}
            </div>
          </div>
          {export_path ? <p className="mt-3 break-all px-3 text-[10px] text-[#838589]">Saved to {export_path}</p> : null}
          {error ? <p className={__styles.__error}>{error}</p> : null}
        </section>
      </motion.div>
    </div>

  );

}
