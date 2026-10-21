import { useEffect, useMemo, useRef, useState } from "react";

import {
  __settings_button as __Button,
  __settings_select as __Select,
  __settings_toggle as __Toggle
} from "../../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../../../components/layout/__settings_frame";
import { invoke_backend } from "../../../../lib/bridge/__bridge";

type server_sort = "FPS: High" | "Ping: Low" | "Players: High" | "Players: Low";

type public_server = {
  current: boolean;
  fps: number | null;
  id: string;
  joinable: boolean;
  max_players: number;
  ping_ms: number | null;
  playing: number;
};

type server_list = {
  current_job_id: string | null;
  next_page_cursor: string | null;
  place_id: string;
  previous_page_cursor: string | null;
  servers: public_server[];
  target_generation: string;
};

type server_launch = {
  launch_requested: boolean;
  place_id: string;
  rejoin: boolean;
  server_id: string;
  target_generation: string;
};

type props = {
  actions_ready: boolean;
  current_job_id: string | null;
  target_generation: string | null;
};

const __sort_options: readonly server_sort[] = ["Players: Low", "Players: High", "Ping: Low", "FPS: High"];

function short_id(value: string) {

  return `${value.slice(0, 8)}…${value.slice(-4)}`;

}

function sort_servers(servers: public_server[], sort: server_sort) {

  return [...servers].sort((left, right) => {

    if (left.current !== right.current) return left.current ? -1 : 1;
    if (sort === "Players: High")
      return (

        right.playing - left.playing ||
        (left.ping_ms ?? Number.POSITIVE_INFINITY) - (right.ping_ms ?? Number.POSITIVE_INFINITY)

      );
    if (sort === "Ping: Low")
      return (

        (left.ping_ms ?? Number.POSITIVE_INFINITY) - (right.ping_ms ?? Number.POSITIVE_INFINITY) ||
        right.playing - left.playing

      );
    if (sort === "FPS: High")
      return (

        (right.fps ?? Number.NEGATIVE_INFINITY) - (left.fps ?? Number.NEGATIVE_INFINITY) ||
        (left.ping_ms ?? Number.POSITIVE_INFINITY) - (right.ping_ms ?? Number.POSITIVE_INFINITY)

      );

    return (

      left.playing - right.playing ||
      (left.ping_ms ?? Number.POSITIVE_INFINITY) - (right.ping_ms ?? Number.POSITIVE_INFINITY)

    );

  });

}

function metric(value: number | null, suffix: string, digits = 0) {

  return value === null ? "—" : `${value.toFixed(digits)}${suffix}`;

}

/**begin universal server browser */
export function __universal_server_browser({ actions_ready, current_job_id, target_generation }: props) {

  const [auto_refresh, set_auto_refresh]     = useState(false);
  const [cursor, set_cursor]                 = useState<string | null>(null);
  const [exclude_full, set_exclude_full]     = useState(true);
  const [list, set_list]                     = useState<server_list | null>(null);
  const [list_error, set_list_error]         = useState<string | null>(null);
  const [list_loading, set_list_loading]     = useState(false);
  const [sort, set_sort]                     = useState<server_sort>("Ping: Low");
  const [status, set_status]                 = useState<string | null>(null);
  const [status_failed, set_status_failed]   = useState(false);
  const [launch_pending, set_launch_pending] = useState(false);
  const __generation                         = useRef(target_generation);
  const __list_version                       = useRef(0);
  const __launch_version                     = useRef(0);

  __generation.current = target_generation;

  const __servers = useMemo(() => sort_servers(list?.servers ?? [], sort), [list, sort]);
  const __hop     = __servers.find((server) => server.joinable && !server.current) ?? null;

  useEffect(() => {

    set_cursor(null);
    set_list(null);
    set_list_error(null);
    set_status(null);
    set_status_failed(false);
    __list_version.current += 1;
    __launch_version.current += 1;
    if (actions_ready && target_generation) void load_servers(null);

  }, [actions_ready, exclude_full, sort, target_generation]);

  useEffect(() => {

    if (!auto_refresh || !actions_ready || !target_generation) return;
    const timer = window.setInterval(() => void load_servers(cursor), 10_000);

    return () => window.clearInterval(timer);

  }, [actions_ready, auto_refresh, cursor, exclude_full, sort, target_generation]);

  useEffect(
    () => () => {

      __list_version.current += 1;
      __launch_version.current += 1;

    },
    []
  );

  async function load_servers(next_cursor: string | null) {

    if (!actions_ready || !target_generation) return;
    const __version = ++__list_version.current;
    set_list_loading(true);
    set_list_error(null);

    try {
      const value = await invoke_backend<server_list>("get_v2_server_list", {
        cursor: next_cursor,
        excludeFullGames: exclude_full,
        sortOrder: sort === "Players: High" ? "desc" : "asc",
        targetGeneration: target_generation
      });

      if (__generation.current !== target_generation || __version !== __list_version.current) return;
      if (value.target_generation !== target_generation)
        throw new Error("Server list response did not match the current target generation.");
      set_cursor(next_cursor);
      set_list(value);
    } catch (error) {
      if (__generation.current === target_generation && __version === __list_version.current)
        set_list_error(error instanceof Error ? error.message : String(error));
    } finally {
      if (__generation.current === target_generation && __version === __list_version.current) set_list_loading(false);
    }

  }

  async function launch(server_id: string | null, label: string) {

    if (!actions_ready || !target_generation || launch_pending) return;
    const __version = ++__launch_version.current;
    set_launch_pending(true);
    set_status(null);
    set_status_failed(false);

    try {
      const receipt = await invoke_backend<server_launch>("launch_v2_server", {
        serverId: server_id,
        targetGeneration: target_generation
      });

      if (__generation.current !== target_generation || __version !== __launch_version.current) return;
      if (receipt.target_generation !== target_generation || !receipt.launch_requested)
        throw new Error(`${label} launch was not verified.`);
      set_status(`${label} requested for ${short_id(receipt.server_id)}.`);
    } catch (error) {
      if (__generation.current === target_generation && __version === __launch_version.current) {
        set_status(error instanceof Error ? error.message : String(error));
        set_status_failed(true);
      }
    } finally {
      if (__generation.current === target_generation && __version === __launch_version.current)
        set_launch_pending(false);
    }

  }

  async function copy_job_id() {

    if (!current_job_id) return;
    try {
      await navigator.clipboard.writeText(current_job_id);
      set_status("Job ID copied.");
      set_status_failed(false);
    } catch (error) {
      set_status(error instanceof Error ? error.message : String(error));
      set_status_failed(true);
    }

  }

  return (

    <>
      <__SettingsGroup label="Server Browser">
        <__Card>
          <__Row label="Sort">
            <__Select
              label     = "Server sort"
              on_change = {(value) => set_sort(value as server_sort)}
              options   = {[...__sort_options]}
              value     = {sort}
            />
          </__Row>
          <__Row label="Exclude Full">
            <__Toggle checked={exclude_full} label="Exclude full servers" on_change={set_exclude_full} />
          </__Row>
          <__Row label="Auto Refresh">
            <__Toggle checked={auto_refresh} label="Auto refresh servers" on_change={set_auto_refresh} />
          </__Row>
        </__Card>
        <__Card>
          <__Row label="Refresh">
            <__Button
              disabled = {!actions_ready || list_loading}
              label    = {list_loading ? "Refreshing…" : "Refresh servers"}
              on_click = {() => void load_servers(cursor)}
            />
          </__Row>
          <__Row
            description = {current_job_id ? short_id(current_job_id) : "Current Job ID has not been published."}
            label       = "Copy Job ID"
          >
            <__Button disabled={!current_job_id} label="Copy Job ID" on_click={() => void copy_job_id()} />
          </__Row>
          <__Row label="Rejoin">
            <__Button
              disabled = {!actions_ready || !current_job_id || launch_pending}
              label    = "Rejoin server"
              on_click = {() => void launch(null, "Rejoin")}
            />
          </__Row>
          <__Row
            description={
              __hop
                ? `${__hop.playing}/${__hop.max_players} players · ${metric(__hop.ping_ms, " ms")}`
                : "Refresh until a joinable server is listed."
            }
            label="Server Hop"
          >
            <__Button
              disabled = {!__hop || launch_pending}
              label    = "Hop server"
              on_click = {() => __hop && void launch(__hop.id, "Server hop")}
            />
          </__Row>
        </__Card>
        {list_error ? (
          <p className="m-0 px-3 text-[13px] leading-[18px] text-v2-danger" role="alert">
            {list_error}
          </p>
        ) : null}
        {status ? (
          <p
            className = {`m-0 px-3 text-[13px] leading-[18px] ${status_failed ? "text-v2-danger" : "text-settings-text-secondary"}`}
            role      = {status_failed ? "alert" : "status"}
          >
            {status}
          </p>
        ) : null}
      </__SettingsGroup>

      <__SettingsGroup label={`Servers (${__servers.length})`}>
        <__Card>
          {__servers.length > 0 ? (
            __servers.map((server) => (
              <div
                className = "flex min-h-14 items-center gap-3 border-b border-settings-separator py-2.5 pr-3 last:border-b-0"
                key       = {server.id}
              >
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2 text-[13px] text-settings-text-primary">
                    <span className="font-medium">{server.current ? "Current server" : short_id(server.id)}</span>
                  </div>
                  <div className="mt-1 flex flex-wrap gap-x-3 text-[11px] text-settings-text-secondary">
                    <span>
                      {server.playing} / {server.max_players} players</span>
                    <span>{metric(server.ping_ms, " ms")}</span>
                    <span>{metric(server.fps, " FPS", 1)}</span>
                  </div>
                </div>
                <__Button
                  disabled = {server.current || !server.joinable || launch_pending}
                  label    = {server.current ? "Current" : "Join"}
                  on_click = {() => void launch(server.id, "Server join")}
                />
              </div>
            ))
          ) : (
            <div
              className = "grid min-h-20 place-items-center pr-3 text-center text-[13px] text-settings-text-secondary"
              role      = "status"
            >
              {list_loading
                ? "Loading public servers"
                : list_error
                  ? "Server list failed"
                  : "No servers match this page"}
            </div>
          )}
        </__Card>
        <__Card>
          <__Row label="Pages">
            <div className="flex items-center gap-2">
              <__Button
                disabled = {!list?.previous_page_cursor || list_loading}
                label    = "Previous"
                on_click = {() => void load_servers(list?.previous_page_cursor ?? null)}
              />
              <__Button
                disabled = {!list?.next_page_cursor || list_loading}
                label    = "Next"
                on_click = {() => void load_servers(list?.next_page_cursor ?? null)}
              />
            </div>
          </__Row>
        </__Card>
      </__SettingsGroup>
    </>

  );

}
