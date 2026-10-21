import { useCallback, useEffect, useMemo, useState } from "react";
import { __settings_button as __Button } from "../../components/controls/settings/__controls";
import type { a7omic_notification } from "../../components/feedback/__notifications";
import { __settings_group as __SettingsGroup } from "../../components/layout/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../../lib/bridge/__bridge";
import type { app_state } from "../../lib/settings/__store";
import { error_text, __unavailable as __Unavailable, __value as __Value } from "./__settings_common";

type config_scope = "bundle" | "settings" | "universal" | "violence_district";

type config_entry = {
  auto_load: boolean;
  id?: string;
  modified_at_ms: number;
  name: string;
  profile: "universal" | "violence_district" | null;
  scope: config_scope;
  size: number;
  version?: number;
};

function format_bytes(value: number) {

  if (value < 1_024) return `${value} B`;
  if (value < 1_048_576) return `${(value / 1_024).toFixed(1)} KB`;
  return `${(value / 1_048_576).toFixed(1)} MB`;

}

function scope_label(entry: Pick<config_entry, "profile" | "scope">): string {

  const scope = entry.scope ?? entry.profile;

  return (
    {
      bundle: "Full Bundle",
      settings: "Settings",
      universal: "Universal External",
      violence_district: "Violence District"
    } as const
  )[scope];

}

function config_args(entry: config_entry) {

  return entry.version === 3 ? { name: entry.name, scope: entry.scope } : { name: entry.name };

}

/**begin configuration page */
export function __configuration_page({
  locked,
  on_loaded,
  on_notify
}: {
  locked: boolean;
  on_loaded?: ((state: app_state) => void) | undefined;
  on_notify: (notification?: a7omic_notification) => void;
}) {

  const [entries, set_entries] = useState<config_entry[]>([]);
  const [error, set_error]     = useState<string | null>(null);
  const [loading, set_loading] = useState(false);

  const load = useCallback(async () => {

    try {
      set_entries(await invoke_backend<config_entry[]>("list_configs"));
      set_error(null);
    } catch (error) {
      set_entries([]);
      set_error(error_text(error));
    }

  }, []);

  useEffect(() => {

    if (get_runtime_mode() !== "template") void load();

  }, [load]);

  useEffect(() => {

    if (!error) return;
    on_notify({ description: error, kind: "warning", title: "Configs could not be loaded" });

  }, [error, on_notify]);

  const visible = useMemo(
    () => [...entries].sort((left, right) => right.modified_at_ms - left.modified_at_ms),
    [entries]
  );

  async function load_config(entry: config_entry) {

    if (locked || loading) return;
    set_loading(true);
    try {
      let affected = scope_label(entry);
      if (entry.version === 3) {
        const preview = await invoke_backend<{ affected_scopes: config_scope[] }>("preview_config", config_args(entry));

        affected = preview.affected_scopes.map((item) => scope_label({ profile: null, scope: item })).join(", ");
      }
      if (!window.confirm(`Load ${entry.name}? Affected scopes: ${affected}.`)) return;
      const next = await invoke_backend<app_state>("load_config", config_args(entry));

      on_loaded?.(next);
      await load();
    } catch (error) {
      set_error(error_text(error));
    } finally {
      set_loading(false);
    }

  }

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup
        description={
          locked
            ? "Save or undo your pending changes before loading a configuration."
            : "Load a saved configuration into this session."
        }
        label="Saved configurations"
      >
        <div className="overflow-hidden rounded-2xl bg-settings-secondary pl-3">
          <table aria-label="Saved configurations" className="w-full table-fixed border-collapse text-left">
            <thead className="sr-only">
              <tr>
                <th scope="col">Name</th>
                <th scope="col">Scope</th>
                <th scope="col">Modified</th>
                <th scope="col">Size</th>
                <th scope="col">Action</th>
              </tr>
            </thead>
            <tbody>
              {visible.length ? (
                visible.map((entry) => (
                  <tr
                    className = "h-[62px] border-b border-settings-separator last:border-b-0"
                    key       = {entry.id ?? `${entry.profile}/${entry.name}`}
                  >
                    <th className="w-[48%] min-w-0 py-2.5 pr-3 font-normal" scope="row">
                      <span className="block truncate text-[14px] leading-5 text-settings-text-primary">
                        {entry.name}
                      </span>
                      <span className="block truncate text-[13px] leading-[18px] text-settings-text-secondary">
                        {entry.auto_load ? "Auto-load · " : ""}
                        {scope_label(entry)}
                      </span>
                    </th>
                    <td className="sr-only">{scope_label(entry)}</td>
                    <td className="w-[22%] truncate py-2.5 pr-3 text-[13px] leading-[18px] text-settings-text-secondary">
                      {new Date(entry.modified_at_ms).toLocaleDateString()}
                    </td>
                    <td className="w-[14%] truncate py-2.5 pr-3 text-[13px] leading-[18px] text-settings-text-secondary">
                      {format_bytes(entry.size)}
                    </td>
                    <td className="w-[16%] py-2.5 pr-2.5 text-right">
                      <__Button disabled={locked || loading} label="Load" on_click={() => void load_config(entry)} />
                    </td>
                  </tr>
                ))
              ) : (
                <tr>
                  <td className="py-7 pr-3 text-center text-[13px] text-settings-text-secondary" colSpan={5}>
                    No saved configs yet.</td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </__SettingsGroup>
    </div>

  );

}
