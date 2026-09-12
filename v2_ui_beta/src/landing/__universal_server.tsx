import { useEffect, useRef, useState } from "react";

import {
  __SettingsButton as __Button,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __Row,
} from "../components/__settings_frame";
import type { app_state, settings_store } from "../lib/__settings_state";

export type universal_server_state = {

  player_count: number | null;
  server_capacity: number | null;
  target_generation: string | null;

};

type props = {

  actions_ready: boolean;
  home: universal_server_state | null;
  home_error: string | null;
  home_loading: boolean;
  ready: boolean;
  state: app_state | null;
  store?: settings_store | undefined;

};

function __Value({ children, live, warning = false }: { children: string; live?: "alert" | "status"; warning?: boolean }) {

  return <span className={`max-w-80 truncate text-right text-[13px] ${warning ? "text-amber-300" : "text-settings-text-secondary"}`} role={live}>{children}</span>;

}

function format_count(home: universal_server_state | null) {

  if (home?.player_count === null || home?.player_count === undefined) return "Waiting for roster";
  return home.server_capacity === null ? String(home.player_count) : `${home.player_count} / ${home.server_capacity}`;

}

/**begin universal server */
export function __UniversalServer({ actions_ready, home, home_error, home_loading, ready, state, store }: props) {

  const [copy_status, set_copy_status]           = useState<string | null>(null);
  const [copy_failed, set_copy_failed]           = useState(false);
  const [copy_pending, set_copy_pending]         = useState(false);
  const [reconnect_status, set_reconnect_status] = useState<string | null>(null);
  const [reconnect_failed, set_reconnect_failed] = useState(false);
  const [reconnect_pending, set_reconnect_pending] = useState(false);
  const place_id                                 = state?.target_place_id ?? null;
  const target_generation                        = state?.target_generation ?? null;
  const auto_reconnect                           = state?.settings.application.preferences.behavior.auto_reconnect ?? false;
  const __generation                             = useRef(target_generation);
  const __copy_version                           = useRef(0);
  const __reconnect_version                      = useRef(0);

  __generation.current = target_generation;

  useEffect(() => {

    __copy_version.current += 1;
    set_copy_pending(false);
    set_copy_status(null);
    set_copy_failed(false);

  }, [target_generation]);

  useEffect(() => () => {

    __copy_version.current += 1;
    __reconnect_version.current += 1;

  }, []);

  async function copy_place_id() {

    if (place_id === null || !target_generation || !actions_ready || copy_pending) return;
    const __version = ++__copy_version.current;
    set_copy_status(null);
    set_copy_failed(false);
    set_copy_pending(true);
    try {

      await navigator.clipboard.writeText(String(place_id));
      if (__generation.current === target_generation && __version === __copy_version.current) set_copy_status("Place ID copied");

    } catch (error) {

      if (__generation.current === target_generation && __version === __copy_version.current) {

        set_copy_status(error instanceof Error ? error.message : String(error));
        set_copy_failed(true);

      }

    } finally {

      if (__generation.current === target_generation && __version === __copy_version.current) set_copy_pending(false);

    }

  }

  async function save_reconnect(enabled: boolean) {

    if (!ready || !store || reconnect_pending) return;
    const __version = ++__reconnect_version.current;
    set_reconnect_pending(true);
    set_reconnect_status(null);
    set_reconnect_failed(false);
    try {

      let receipt = await store.update({ application: { preferences: { behavior: { auto_reconnect: enabled } } } });

      if (__version !== __reconnect_version.current) return;
      if (receipt.status === "failed") {

        set_reconnect_status(receipt.error ?? "Auto Reconnect could not be saved.");
        set_reconnect_failed(true);
        return;

      }
      if (!store.barrier) throw new Error("Auto Reconnect save could not be verified.");
      receipt = await store.barrier();
      if (__version !== __reconnect_version.current) return;
      if (receipt.status !== "saved") {

        set_reconnect_status(receipt.error ?? "Auto Reconnect could not be saved.");
        set_reconnect_failed(true);
        return;

      }
      if (receipt.state?.settings.application.preferences.behavior.auto_reconnect !== enabled) {

        set_reconnect_status("Auto Reconnect save could not be verified.");
        set_reconnect_failed(true);
        return;

      }
      set_reconnect_status(`Auto Reconnect ${enabled ? "enabled" : "disabled"}`);

    } catch (error) {

      if (__version === __reconnect_version.current) {

        set_reconnect_status(error instanceof Error ? error.message : String(error));
        set_reconnect_failed(true);

      }

    } finally {

      if (__version === __reconnect_version.current) set_reconnect_pending(false);

    }

  }

  return (

    <div className="flex min-w-0 flex-col gap-6" data-misc-page="server">
      <__SettingsGroup label="Server Status">
        <__Card>
          <__Row description="Published by the attached target state." label="Place ID">
            <__Value warning={place_id === null}>{place_id === null ? "Waiting for target" : String(place_id)}</__Value>
          </__Row>
          <__Row description={home_error ?? "Published by the current Home roster snapshot."} label="Player Count">
            <__Value live={home_error ? "alert" : "status"} warning={Boolean(home_error) || home?.player_count === null || home?.player_count === undefined}>{home_error ?? (home_loading && !home ? "Refreshing player count" : format_count(home))}</__Value>
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Server Actions">
        <__Card>
          <__Row description="Copies the currently published Place ID." label="Copy Place ID">
            <__Button disabled={!actions_ready || place_id === null || copy_pending} label={copy_pending ? "Copying Place ID…" : "Copy Place ID"} on_click={() => void copy_place_id()} />
          </__Row>
          {copy_status && <__Row label="Clipboard Status">
            <__Value live={copy_failed ? "alert" : "status"} warning={copy_failed}>{copy_status}</__Value>
          </__Row>}
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Reconnect">
        <__Card>
          <__Row description="Reconnect when the active target disappears. Auto attach, detection, and process watching must also stay enabled." label="Auto Reconnect">
            <__Toggle checked={auto_reconnect} disabled={!ready || reconnect_pending} label="Auto Reconnect" on_change={(enabled) => void save_reconnect(enabled)} />
          </__Row>
          {reconnect_status && <__Row label="Reconnect Status">
            <__Value live={reconnect_failed ? "alert" : "status"} warning={reconnect_failed}>{reconnect_status}</__Value>
          </__Row>}
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
