import { useEffect, useRef, useState } from "react";

import {
  __settings_button as __SettingsButton,
  __settings_select as __SettingsSelect,
  __settings_toggle as __SettingsToggle
} from "../../../components/controls/settings/__controls";
import { __settings_row as __SettingsRow } from "../../../components/layout/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../../../lib/bridge/__bridge";
import type { app_state, settings_store } from "../../../lib/settings/__store";

const __scope = "violence_district";

type config_entry = {
  name: string;
  scope: string;
  version: number;
  auto_load: boolean;
};

type props = {
  store?: settings_store | undefined;
  pending?: boolean;
  lock?: { current: boolean };
  on_busy?: (value: boolean) => void;
};

/**begin vd configs */
export function __vd_configs({ store, pending = false, lock, on_busy }: props) {

  const [entries, set_entries]   = useState<config_entry[]>([]);
  const [selected, set_selected] = useState("");
  const [name, set_name]         = useState("");
  const [busy, set_busy]         = useState(false);
  const [result, set_result]     = useState<{ text: string; error: boolean } | null>(null);
  const [confirm, set_confirm]   = useState<{ action: "load" | "delete"; name: string } | null>(null);
  const running                  = useRef(false);
  const mounted                  = useRef(false);
  const generation               = useRef(0);
  const __entry                  = entries.find((entry) => entry.name === selected);
  const __disabled               = !store || get_runtime_mode() === "template" || busy || pending;

  useEffect(() => {

    let current = true;
    generation.current += 1;
    mounted.current = true;
    set_confirm(null);
    set_result(null);
    set_entries([]);
    set_selected("");
    if (store && get_runtime_mode() !== "template") {
      set_busy(true);
      void invoke_backend<config_entry[]>("list_configs")
        .then((items) => {

          if (!current) return;
          const configs = items.filter((entry) => entry.scope === __scope && entry.version === 3);
          set_entries(configs);
          set_selected((value) => (configs.some((entry) => entry.name === value) ? value : (configs[0]?.name ?? "")));

        })
        .catch((error: unknown) => {

          if (current) set_result({ text: String(error), error: true });

        })
        .finally(() => {

          if (current) set_busy(false);

        });
    }
    return () => {

      current = false;
      mounted.current = false;
      generation.current += 1;

    };

  }, [store]);

  async function run(action: "save" | "load" | "delete" | "auto", target: string) {

    if (__disabled || running.current || lock?.current || !store || !target.trim()) return;
    target = target.trim();
    const entry = entries.find((entry) => entry.name === target);
    if (action !== "save" && !entry) return;
    if ((action === "load" || action === "delete") && (confirm?.action !== action || confirm.name !== target)) return;
    const request = generation.current;
    running.current = true;
    if (lock) lock.current = true;
    on_busy?.(true);
    set_busy(true);
    set_confirm(null);
    set_result(null);
    try {
      await store.flush_slider();
      if (!mounted.current || generation.current !== request) return;
      const state = store.get_snapshot();
      if (state.loading || !state.state || state.save_state === "saving" || state.save_state === "failed") {
        throw new Error(state.error ?? "Wait for settings to finish saving before changing configs.");
      }
      const epoch = state.state.state_epoch;
      const args  = { name: target, scope: __scope };
      if (action === "load") {
        const preview = await invoke_backend<{ affected_scopes: string[] }>("preview_config", args);
        if (!mounted.current || generation.current !== request) return;
        if (preview.affected_scopes.length !== 1 || preview.affected_scopes[0] !== __scope) {
          throw new Error("This config does not contain only Violence District settings.");
        }
        await store.flush_slider();
        if (!mounted.current || generation.current !== request) return;
        const current = store.get_snapshot();
        if (
          current.state?.state_epoch !== epoch ||
          current.revision !== state.revision ||
          current.save_state === "saving" ||
          current.save_state === "failed"
        ) {
          throw new Error("Settings changed while previewing this config. Review them before loading.");
        }
      }
      if (action === "auto") {
        await invoke_backend("set_config_auto_load", { ...args, name: entry?.auto_load ? null : target });
      } else if (action === "load") {
        const loaded = await invoke_backend<app_state>("load_config", args);
        if (!mounted.current || generation.current !== request) return;
        if (loaded.state_epoch !== epoch || !loaded.settings?.violence_district) {
          throw new Error("The config load receipt belongs to another session or has no Violence District settings.");
        }
      } else {
        await invoke_backend(`${action}_config`, args);
      }
      if (!mounted.current || generation.current !== request) return;
      if (store.get_snapshot().state?.state_epoch !== epoch) {
        throw new Error("The application session changed; the previous config result is unconfirmed.");
      }
      const configs = (await invoke_backend<config_entry[]>("list_configs")).filter(
        (entry) => entry.scope === __scope && entry.version === 3
      );
      if (!mounted.current || generation.current !== request) return;
      if (store.get_snapshot().state?.state_epoch !== epoch) {
        throw new Error("The application session changed; the previous config result is unconfirmed.");
      }
      set_entries(configs);
      set_selected(configs.some((entry) => entry.name === target) ? target : (configs[0]?.name ?? ""));
      if (action === "save") set_name("");
      set_result({
        error: false,
        text:
          action === "save"
            ? "Violence District config saved"
            : action === "load"
              ? "Violence District config loaded"
              : action === "delete"
                ? "Selected config deleted; current settings were kept"
                : "Startup config selection saved"
      });
    } catch (error) {
      if (mounted.current && generation.current === request) {
        set_result({ error: true, text: error instanceof Error ? error.message : String(error) });
      }
    } finally {
      running.current = false;
      if (lock) lock.current = false;
      on_busy?.(false);
      if (mounted.current && generation.current === request) set_busy(false);
    }

  }

  return (

    <>
      <__SettingsRow description="Only Violence District settings and action bindings are included" label="Config">
        <__SettingsSelect
          disabled  = {__disabled || entries.length === 0 || confirm !== null}
          label     = "Violence District Config"
          on_change = {set_selected}
          options   = {entries.map((entry) => entry.name)}
          value     = {selected || "No saved configs"}
        />
      </__SettingsRow>
      <__SettingsRow
        description = "Save as a new name; existing configs are never silently overwritten"
        label       = "Save Config"
      >
        <div className="flex items-center gap-2">
          <input
            aria-label  = "Violence District Config Name"
            className   = "h-8 w-36 rounded-md border border-settings-border bg-settings-full px-2 text-[13px] text-settings-text-primary outline-none focus-visible:ring-1 focus-visible:ring-settings-text-tertiary"
            disabled    = {__disabled || confirm !== null}
            maxLength   = {64}
            onChange    = {(event) => set_name(event.target.value)}
            placeholder = "Config name"
            value       = {name}
          />
          <__SettingsButton
            disabled = {__disabled || confirm !== null || !name.trim()}
            label    = "Save Config"
            on_click = {() => void run("save", name.trim())}
          />
        </div>
      </__SettingsRow>
      <__SettingsRow description="Other profiles and application settings stay unchanged" label="Load Config">
        <__SettingsButton
          disabled = {__disabled || !__entry || confirm !== null}
          label    = "Load Config"
          on_click = {() => set_confirm({ action: "load", name: selected })}
        />
      </__SettingsRow>
      <__SettingsRow label="Delete Config">
        <__SettingsButton
          disabled = {__disabled || !__entry || confirm !== null}
          label    = "Delete Config"
          on_click = {() => set_confirm({ action: "delete", name: selected })}
          tone     = "danger"
        />
      </__SettingsRow>
      <__SettingsRow description="Apply this VD config on the next application startup" label="Auto Load Config">
        <__SettingsToggle
          checked   = {__entry?.auto_load ?? false}
          disabled  = {__disabled || !__entry || confirm !== null}
          label     = "Violence District Auto Load Config"
          on_change = {() => void run("auto", selected)}
        />
      </__SettingsRow>
      {confirm ? (
        <__SettingsRow
          description={
            confirm.action === "delete"
              ? "The saved file will be removed. Current settings are kept."
              : "Current Violence District settings will be replaced."
          }
          label={`${confirm.action === "load" ? "Load" : "Delete"} ${confirm.name}?`}
        >
          <div className="flex gap-2" role="group" aria-label="Confirm Violence District config action">
            <__SettingsButton disabled={busy} label="Cancel" on_click={() => set_confirm(null)} />
            <__SettingsButton
              disabled = {__disabled}
              label    = {confirm.action === "load" ? "Confirm Load" : "Confirm Delete"}
              on_click = {() => void run(confirm.action, confirm.name)}
              tone     = {confirm.action === "delete" ? "danger" : "default"}
            />
          </div>
        </__SettingsRow>
      ) : null}
      {result ? (
        <__SettingsRow label="Config Status">
          <span
            className = "max-w-[340px] text-right text-[13px] text-settings-text-secondary"
            role      = {result.error ? "alert" : "status"}
          >
            {result.text}
          </span>
        </__SettingsRow>
      ) : null}
    </>

  );

}
