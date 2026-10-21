import { useEffect, useRef, useState } from "react";

import { __settings_button as __Button } from "../../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../../../components/layout/__settings_frame";
import type { app_state } from "../../../../lib/settings/__store";
import { __universal_server_browser as __UniversalServerBrowser } from "./__server_browser";

export type universal_server_state = {
  job_id?: string | null;
  player_count: number | null;
  server_region?: string | null;
  server_capacity: number | null;
  target_generation: string | null;
};

type props = {
  actions_ready: boolean;
  home: universal_server_state | null;
  home_error: string | null;
  home_loading: boolean;
  state: app_state | null;
};

function __value({
  children,
  live,
  warning = false
}: {
  children: string;
  live?: "alert" | "status";
  warning?: boolean;
}) {

  return (

    <span
      className = {`max-w-80 truncate text-right text-[13px] ${warning ? "text-v2-warning" : "text-settings-text-secondary"}`}
      role      = {live}
    >
      {children}
    </span>

  );

}

function format_count(home: universal_server_state | null) {

  if (home?.player_count === null || home?.player_count === undefined) return "Waiting for roster";
  return home.server_capacity === null ? String(home.player_count) : `${home.player_count} / ${home.server_capacity}`;

}

/**begin universal server */
export function __universal_server({ actions_ready, home, home_error, home_loading, state }: props) {

  const __Value = __value;

  const [copy_status, set_copy_status]   = useState<string | null>(null);
  const [copy_failed, set_copy_failed]   = useState(false);
  const [copy_pending, set_copy_pending] = useState(false);
  const place_id                         = state?.target_place_id ?? null;
  const target_generation                = state?.target_generation ?? null;
  const __generation                     = useRef(target_generation);
  const __copy_version                   = useRef(0);

  __generation.current = target_generation;

  useEffect(() => {

    __copy_version.current += 1;
    set_copy_pending(false);
    set_copy_status(null);
    set_copy_failed(false);

  }, [target_generation]);

  useEffect(
    () => () => {

      __copy_version.current += 1;

    },
    []
  );

  async function copy_place_id() {

    if (place_id === null || !target_generation || !actions_ready || copy_pending) return;
    const __version = ++__copy_version.current;
    set_copy_status(null);
    set_copy_failed(false);
    set_copy_pending(true);
    try {
      await navigator.clipboard.writeText(String(place_id));
      if (__generation.current === target_generation && __version === __copy_version.current)
        set_copy_status("Place ID copied");
    } catch (error) {
      if (__generation.current === target_generation && __version === __copy_version.current) {
        set_copy_status(error instanceof Error ? error.message : String(error));
        set_copy_failed(true);
      }
    } finally {
      if (__generation.current === target_generation && __version === __copy_version.current) set_copy_pending(false);
    }

  }

  return (

    <div className="flex min-w-0 flex-col gap-6" data-misc-page="server">
      <__SettingsGroup label="Session">
        <__Card>
          <__Row label="Place ID">
            <div className="flex items-center gap-2">
              <__Value warning={place_id === null}>
                {place_id === null ? "Waiting for target" : String(place_id)}
              </__Value>
              <__Button
                aria_label = {copy_pending ? "Copying Place ID…" : "Copy Place ID"}
                disabled   = {!actions_ready || place_id === null || copy_pending}
                label      = {copy_pending ? "Copying…" : "Copy"}
                on_click   = {() => void copy_place_id()}
              />
            </div>
          </__Row>
          <__Row label="Player Count">
            <__Value
              live    = {home_error ? "alert" : "status"}
              warning = {Boolean(home_error) || home?.player_count === null || home?.player_count === undefined}
            >
              {home_error ?? (home_loading && !home ? "Refreshing player count" : format_count(home))}
            </__Value>
          </__Row>
          {home?.server_region ? (
            <__Row label="Current Region">
              <__Value>{home.server_region}</__Value>
            </__Row>
          ) : null}
          {copy_status && (
            <__Row label="Clipboard Status">
              <__Value live={copy_failed ? "alert" : "status"} warning={copy_failed}>
                {copy_status}
              </__Value>
            </__Row>
          )}
        </__Card>
      </__SettingsGroup>
      <__UniversalServerBrowser
        actions_ready     = {actions_ready}
        current_job_id    = {home?.job_id ?? null}
        target_generation = {target_generation}
      />
    </div>

  );

}
