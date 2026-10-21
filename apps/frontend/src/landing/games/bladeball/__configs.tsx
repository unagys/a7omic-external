import { useEffect, useRef, useState, type ChangeEvent } from "react";

import {
  __settings_button as __Button,
  __settings_select as __Select,
  __settings_toggle as __Toggle
} from "../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../../components/layout/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../../../lib/bridge/__bridge";
import type { app_state, settings_store } from "../../../lib/settings/__store";
import { use_bladeball } from "./__use_bladeball";

type config_entry = {
  auto_load: boolean;
  modified_at_ms: number;
  name: string;
  profile: "blade_ball" | null;
  scope: string;
  size: number;
  version?: number;
};

type result_state = {
  error: boolean;
  text: string;
};

const __scope = "blade_ball";

function error_text(error: unknown) {

  return error instanceof Error ? error.message : String(error);

}

function is_object(value: unknown): value is Record<string, unknown> {

  return typeof value === "object" && value !== null && !Array.isArray(value);

}

function validate_import(content: string) {

  let value: unknown;

  try {
    value = JSON.parse(content);
  } catch (error) {
    throw new Error("Invalid config JSON: " + error_text(error));
  }
  if (!is_object(value)) throw new Error("Only Blade Ball config exports can be imported here.");
  if (value.format === "a7omic_config") {
    const profiles = value.profiles;

    if (
      value.version !== 3 ||
      value.scope !== __scope ||
      value.application !== null ||
      !is_object(profiles) ||
      !is_object(profiles.blade_ball) ||
      profiles.universal !== null ||
      profiles.violence_district !== null
    ) {
      throw new Error("Only version 3 Blade Ball config exports can be imported here.");
    }
    return;
  }
  if (
    (value.version === 1 || value.version === 2) &&
    value.profile === __scope &&
    is_object(value.payload) &&
    value.payload.kind === __scope &&
    is_object(value.payload.settings)
  )
    return;

  throw new Error("Only Blade Ball config exports can be imported here.");

}

function download_config(name: string, content: string) {

  const url  = URL.createObjectURL(new Blob([content], { type: "application/json" }));
  const link = document.createElement("a");

  link.download = name + ".json";
  link.href = url;
  link.click();
  URL.revokeObjectURL(url);

}

function __status({ result }: { result: result_state }) {

  return (

    <span
      className={
        "max-w-[360px] text-right text-[13px] leading-[18px] " + (result.error ? "text-v2-warning" : "text-v2-success")
      }
    >
      {result.text}
    </span>

  );

}

/**begin blade ball configs */
export function __blade_ball_configs({ store }: { store?: settings_store | undefined }) {

  const __Status = __status;

  const { settings, snapshot }         = use_bladeball(store);
  const [entries, set_entries]         = useState<config_entry[]>([]);
  const [selected, set_selected]       = useState("");
  const [name, set_name]               = useState("");
  const [busy, set_busy]               = useState(false);
  const [delete_name, set_delete_name] = useState<string | null>(null);
  const [result, set_result]           = useState<result_state | null>(null);
  const file                           = useRef<HTMLInputElement>(null);
  const ready                          = Boolean(
    store?.barrier && store.install && settings && !snapshot.loading && get_runtime_mode() !== "template" && !busy
  );
  const entry                          = entries.find((item) => item.name === selected) ?? null;
  const target                         = name.trim();

  async function refresh(preferred?: string) {

    const items = (await invoke_backend<config_entry[]>("list_configs"))
      .filter((item) => item.scope === __scope)
      .sort((left, right) => left.name.localeCompare(right.name));

    set_entries(items);
    set_selected((current) => {

      if (preferred && items.some((item) => item.name === preferred)) return preferred;
      if (items.some((item) => item.name === current)) return current;
      return items[0]?.name ?? "";

    });

  }

  useEffect(() => {

    let active = true;

    void invoke_backend<config_entry[]>("list_configs")
      .then((items) => {

        if (!active) return;
        const next = items
          .filter((item) => item.scope === __scope)
          .sort((left, right) => left.name.localeCompare(right.name));

        set_entries(next);
        set_selected((current) => (next.some((item) => item.name === current) ? current : (next[0]?.name ?? "")));

      })
      .catch((error) => {

        if (active) set_result({ error: true, text: error_text(error) });

      });

    return () => {

      active = false;

    };

  }, []);

  async function run(label: string, action: () => Promise<unknown>, preferred?: string) {

    if (!store?.barrier) return false;
    set_busy(true);
    set_result(null);
    try {
      const receipt = await store.barrier();

      if (receipt.status !== "saved") throw new Error(receipt.error ?? "Settings could not be saved.");
      await action();
      await refresh(preferred);
      set_result({ error: false, text: label + " completed." });
      return true;
    } catch (error) {
      set_result({ error: true, text: error_text(error) });
      return false;
    } finally {
      set_busy(false);
    }

  }

  async function load() {

    if (!entry || !store) return;
    await run("Load", async () => {

      const args    = { name: entry.name, scope: __scope };
      const preview = await invoke_backend<{ affected_scopes: string[] }>("preview_config", args);

      if (preview.affected_scopes.length !== 1 || preview.affected_scopes[0] !== __scope) {
        throw new Error("The selected config is not Blade Ball-only.");
      }
      const state = await invoke_backend<app_state>("load_config", args);

      store.install?.(state);

    });

  }

  async function import_file(event: ChangeEvent<HTMLInputElement>) {

    const selected_file = event.target.files?.[0];

    event.target.value = "";
    if (!selected_file) return;
    let content: string;

    try {
      content = await selected_file.text();
      validate_import(content);
    } catch (error) {
      set_result({ error: true, text: error_text(error) });
      return;
    }
    await run(
      "Import",
      async () => {

        const imported = await invoke_backend<{ entry: config_entry }>("import_config", { content, replace: false });

        if (imported.entry.scope !== __scope || imported.entry.version !== 3) {
          throw new Error("Imported config is not a version 3 Blade Ball config.");
        }

      },
      selected_file.name.replace(/\.json$/i, "")
    );

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="configs" data-layout="grouped-rows">
      <__SettingsGroup label="Current Config">
        <__Card>
          <__Row label="Config">
            <div className="flex w-44 flex-wrap items-center justify-end gap-2 @min-[460px]:w-auto">
              <div className="min-w-0 max-w-44 [&>button]:max-w-full [&>button>span:first-child]:truncate">
                <__Select
                  disabled = {!ready || entries.length === 0}
                  label    = "Blade Ball config"
                  on_change={(value) => {

                    set_selected(value);
                    set_delete_name(null);

                  }}
                  options = {entries.map((item) => item.name)}
                  value   = {selected || "No saved configs"}
                />
              </div>
              <__Button disabled={!ready || !entry} label="Load" on_click={() => void load()} />
            </div>
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Actions">
        <__Card>
          <__Row label="Name">
            <div className="flex w-44 flex-wrap items-center justify-end gap-2 @min-[460px]:w-auto">
              <input
                aria-label  = "Blade Ball Config Name"
                className   = "h-8 w-40 rounded-lg border border-settings-border bg-settings-primary px-2 text-[13px] text-settings-text-primary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]"
                disabled    = {!ready}
                maxLength   = {64}
                onChange    = {(event) => set_name(event.target.value)}
                placeholder = "Config name"
                value       = {name}
              />
              <__Button
                disabled = {!ready || !target}
                label    = "Create"
                on_click={() =>
                  void run(
                    "Create",
                    () => invoke_backend("save_config", { name: target, scope: __scope }),
                    target
                  ).then((saved) => {

                    if (saved) set_name("");

                  })
                }
              />
            </div>
          </__Row>
          <__Row
            description={
              delete_name === entry?.name ? "Permanently delete " + entry.name + "? This cannot be undone." : ""
            }
            label="Delete"
          >
            {delete_name === entry?.name ? (
              <div className="flex items-center gap-2">
                <__Button
                  disabled = {!ready}
                  label    = {"Confirm Delete " + entry.name}
                  on_click={() => {

                    const target_name = entry.name;
                    set_delete_name(null);
                    void run("Delete", () => invoke_backend("delete_config", { name: target_name, scope: __scope }));

                  }}
                  tone="danger"
                />
                <__Button disabled={!ready} label="Cancel Delete" on_click={() => set_delete_name(null)} />
              </div>
            ) : (
              <__Button
                disabled = {!ready || !entry}
                label    = "Delete"
                on_click = {() => set_delete_name(entry?.name ?? null)}
                tone     = "danger"
              />
            )}
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Behavior">
        <__Card>
          <__Row label="Auto Load">
            <__Toggle
              checked  = {entry?.auto_load ?? false}
              disabled = {!ready || !entry}
              label    = "Blade Ball config auto load"
              on_change={() =>
                void run("Auto Load", () =>
                  invoke_backend("set_config_auto_load", {
                    name: entry?.auto_load ? null : entry?.name,
                    scope: __scope
                  })
                )
              }
            />
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Files">
        <__Card>
          <__Row label="Config File">
            <div className="flex items-center gap-2">
              <input
                accept     = "application/json,.json"
                aria-label = "Import Blade Ball Config File"
                className  = "sr-only"
                onChange   = {(event) => void import_file(event)}
                ref        = {file}
                type       = "file"
              />
              <__Button disabled={!ready} label="Import" on_click={() => file.current?.click()} />
              <__Button
                disabled = {!ready || !entry}
                label    = "Export"
                on_click={() =>
                  void run("Export", async () =>
                    download_config(
                      entry?.name ?? "blade_ball",
                      await invoke_backend<string>("export_config", { name: entry?.name, scope: __scope })
                    )
                  )
                }
              />
            </div>
          </__Row>
        </__Card>
      </__SettingsGroup>
      {result && (
        <__SettingsGroup label="Status">
          <__Card>
            <__Row label="Config Status">
              <__Status result={result} />
            </__Row>
          </__Card>
        </__SettingsGroup>
      )}
    </div>

  );

}
