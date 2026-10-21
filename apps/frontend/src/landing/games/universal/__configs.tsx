import { useEffect, useRef, useState, type ChangeEvent } from "react";
import { shallow_equal, use_settings } from "../../../lib/settings/__use_settings";

import {
  __settings_button as __Button,
  __settings_collapsible_controls as __BindingControls,
  __settings_keybind as __Keybind,
  __settings_select as __Select,
  __settings_toggle as __Toggle
} from "../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../../components/layout/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../../../lib/bridge/__bridge";
import { hotkey_patch, type hotkey_batch_request } from "../../../lib/input/__hotkeys";
import type { app_state, settings_patch, settings_snapshot, settings_store } from "../../../lib/settings/__store";
import {
  __universal_defaults,
  type bound_feature_settings,
  type feature_mode,
  type universal_click_tp_settings,
  type universal_settings
} from "../../../lib/__universal";
import { active_universal_preset, __universal_presets, type universal_preset_group } from "./__presets";

export type universal_configs_page = "universal_configs" | "universal_keybinds" | "universal_presets";

export type universal_config_actions = {
  auto_save_name: string | null;
  duplicate_config: (name: string, new_name: string) => Promise<void>;
  rename_config: (name: string, new_name: string) => Promise<void>;
  replace_config: (name: string) => Promise<void>;
  reset_all: () => Promise<void>;
  reset_current_tab: () => Promise<void>;
  set_auto_save: (name: string | null) => Promise<void>;
};

type props = {
  actions?: Partial<universal_config_actions> | undefined;
  on_hotkey_batch_change?: ((request: hotkey_batch_request) => void) | undefined;
  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  page?: universal_configs_page;
  store?: settings_store | undefined;
};

type config_entry = {
  auto_load: boolean;
  modified_at_ms: number;
  name: string;
  profile: "universal" | null;
  scope: string;
  size: number;
  version?: number;
};

type bindable_id =
  | "aimbot"
  | "anti_fling"
  | "auto_clicker"
  | "backtrack"
  | "click_tp"
  | "fly"
  | "float"
  | "freecam"
  | "infinite_jump"
  | "noclip"
  | "silent"
  | "target_hovering"
  | "trigger"
  | "walkspeed";

type binding_row = {
  id: bindable_id;
  label: string;
};

const __scope = "universal";

const __binding_rows: readonly binding_row[] = [

  { id: "aimbot", label: "Aimbot" },
  { id: "silent", label: "Silent Aim" },
  { id: "trigger", label: "Triggerbot" },
  { id: "walkspeed", label: "Speed" },
  { id: "fly", label: "Fly" },
  { id: "float", label: "Float" },
  { id: "noclip", label: "Noclip" },
  { id: "infinite_jump", label: "Infinite Jump" },
  { id: "click_tp", label: "Click TP" },
  { id: "backtrack", label: "Backtrack" },
  { id: "target_hovering", label: "Target Hovering" },
  { id: "anti_fling", label: "Anti-Fling" },
  { id: "freecam", label: "Freecam" },
  { id: "auto_clicker", label: "Auto Clicker" }

];

const __binding_ids = __binding_rows.map((row) => row.id);

const __mode_labels: Record<feature_mode, string> = { hold: "Hold", toggle: "Toggle" };
const __mode_options                              = ["Hold", "Toggle"];

function select_actions(snapshot: settings_snapshot) {

  return { ready: Boolean(snapshot.state) && !snapshot.loading && snapshot.save_state !== "saving" };

}

function select_controls(snapshot: settings_snapshot) {

  return { ready: Boolean(snapshot.state) && !snapshot.loading, settings: snapshot.state?.settings.universal };

}

function error_text(error: unknown) {

  return error instanceof Error ? error.message : String(error);

}

function is_object(value: unknown): value is Record<string, unknown> {

  return typeof value === "object" && value !== null && !Array.isArray(value);

}

function validate_universal_import(content: string) {

  let value: unknown;

  try {
    value = JSON.parse(content);
  } catch (error) {
    throw new Error(`Invalid config JSON: ${error_text(error)}`);
  }
  if (!is_object(value)) throw new Error("Only Universal config exports can be imported here.");
  if (value.format === "a7omic_config") {
    const profiles = value.profiles;

    if (
      value.version !== 3 ||
      value.scope !== __scope ||
      value.application !== null ||
      !is_object(profiles) ||
      !is_object(profiles.universal) ||
      profiles.violence_district !== null
    ) {
      throw new Error("Only version 3 Universal config exports can be imported here.");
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

  throw new Error("Only Universal config exports can be imported here.");

}

function normalized_settings(settings?: universal_settings) {

  return settings ?? __universal_defaults;

}

function read_binding(settings: universal_settings, id: bindable_id): bound_feature_settings {

  if (id === "aimbot") return settings.combat_v2.aimbot.binding;
  if (id === "silent") return settings.combat_v2.silent.binding;
  if (id === "trigger") return settings.combat_v2.trigger.binding;
  if (id === "walkspeed") return settings.player_mods.walkspeed.binding;
  if (id === "fly") return settings.player_mods.fly.binding;
  if (id === "float") return (settings.player_mods.float ?? __universal_defaults.player_mods.float).binding;
  if (id === "noclip") return settings.player_mods.noclip;
  if (id === "infinite_jump" || id === "anti_fling") return settings.player_mods[id];
  if (id === "click_tp") return { ...settings.player_mods.click_tp, mode: "hold" };
  if (id === "backtrack") return settings.player_mods.backtrack.binding;
  if (id === "target_hovering") return settings.player_mods.target_hovering.binding;
  if (id === "freecam") return settings.utilities.freecam.binding;

  return settings.utilities.auto_clicker.binding;

}

function binding_patch(id: bindable_id, binding: Partial<bound_feature_settings>): settings_patch {

  if (id === "aimbot") return { universal: { combat_v2: { aimbot: { binding }, runtime_mode: "v2" } } };
  if (id === "silent") return { universal: { combat_v2: { runtime_mode: "v2", silent: { binding } } } };
  if (id === "trigger") return { universal: { combat_v2: { runtime_mode: "v2", trigger: { binding } } } };
  if (id === "walkspeed") return { universal: { player_mods: { walkspeed: { binding } } } };
  if (id === "fly") return { universal: { player_mods: { fly: { binding } } } };
  if (id === "float") return { universal: { player_mods: { float: { binding } } } };
  if (id === "noclip") return { universal: { player_mods: { noclip: binding } } };
  if (id === "infinite_jump" || id === "anti_fling") return { universal: { player_mods: { [id]: binding } } };
  if (id === "click_tp") {
    const click_tp: Partial<universal_click_tp_settings> = {};

    if (binding.enabled !== undefined) click_tp.enabled = binding.enabled;
    if (binding.keybind !== undefined) click_tp.keybind = binding.keybind;
    if (binding.notify !== undefined) click_tp.notify = binding.notify;

    return { universal: { player_mods: { click_tp } } };
  }
  if (id === "backtrack") return { universal: { player_mods: { backtrack: { binding } } } };
  if (id === "target_hovering") return { universal: { player_mods: { target_hovering: { binding } } } };
  if (id === "freecam") return { universal: { utilities: { freecam: { binding } } } };

  return { universal: { utilities: { auto_clicker: { binding } } } };

}

function all_bindings_patch(reset: boolean): settings_patch {

  function binding(id: bindable_id): Partial<bound_feature_settings> {

    if (!reset) return { enabled: false, keybind: 0 };
    const current = read_binding(__universal_defaults, id);

    return current;

  }

  return {
    universal: {
      combat_v2: {
        aimbot: { binding: binding("aimbot") },
        runtime_mode: "v2",
        silent: { binding: binding("silent") },
        trigger: { binding: binding("trigger") }
      },
      player_mods: {
        anti_fling: binding("anti_fling"),
        backtrack: { binding: binding("backtrack") },
        click_tp: reset ? __universal_defaults.player_mods.click_tp : { enabled: false, keybind: 0 },
        fly: { binding: binding("fly") },
        float: { binding: binding("float") },
        noclip: binding("noclip"),
        infinite_jump: binding("infinite_jump"),
        walkspeed: { binding: binding("walkspeed") },
        target_hovering: { binding: binding("target_hovering") }
      },
      utilities: {
        auto_clicker: { binding: binding("auto_clicker") },
        freecam: { binding: binding("freecam") }
      }
    }
  };

}

function download_config(name: string, content: string) {

  const url  = URL.createObjectURL(new Blob([content], { type: "application/json" }));
  const link = document.createElement("a");

  link.download = `${name}.json`;
  link.href = url;
  link.click();
  URL.revokeObjectURL(url);

}

function __status({ children, tone = "muted" }: { children: string; tone?: "good" | "muted" | "warning" }) {

  const color =
    tone === "good" ? "text-v2-success" : tone === "warning" ? "text-v2-warning" : "text-settings-text-secondary";

  return <span className={`max-w-[360px] text-right text-[13px] leading-[18px] ${color}`}>{children}</span>;

}

function __config_actions({ actions = {}, store }: Pick<props, "actions" | "store">) {

  const __Status = __status;

  const snapshot                       = use_settings(store, select_actions, shallow_equal);
  const [entries, set_entries]         = useState<config_entry[]>([]);
  const [selected, set_selected]       = useState("");
  const [name, set_name]               = useState("");
  const [delete_name, set_delete_name] = useState<string | null>(null);
  const [busy, set_busy]               = useState(false);
  const [result, set_result]           = useState<{ error: boolean; text: string } | null>(null);
  const file                           = useRef<HTMLInputElement>(null);
  const entry                          = entries.find((item) => item.name === selected);
  const ready                          = Boolean(
    store?.barrier && store.install && snapshot.ready && get_runtime_mode() !== "template" && !busy
  );
  const target                         = name.trim();

  async function refresh(preferred = selected) {

    const items = (await invoke_backend<config_entry[]>("list_configs")).filter(
      (item) => item.scope === __scope && (item.version ?? 3) === 3
    );

    set_entries(items);
    set_selected(items.some((item) => item.name === preferred) ? preferred : (items[0]?.name ?? ""));

  }

  useEffect(() => {

    let active = true;

    if (!store || get_runtime_mode() === "template") return;
    set_busy(true);
    void invoke_backend<config_entry[]>("list_configs")
      .then((items) => {

        if (!active) return;
        const universal = items.filter((item) => item.scope === __scope && (item.version ?? 3) === 3);

        set_entries(universal);
        set_selected(universal[0]?.name ?? "");

      })
      .catch((error) => {

        if (active) set_result({ error: true, text: error_text(error) });

      })
      .finally(() => {

        if (active) set_busy(false);

      });

    return () => {

      active = false;

    };

  }, [store]);

  async function run(label: string, action: () => Promise<unknown>, preferred = selected) {

    if (!ready || !store?.barrier) return false;
    set_busy(true);
    set_result(null);
    try {
      const receipt = await store.barrier();

      if (receipt.status !== "saved") throw new Error(receipt.error ?? "Settings could not be saved.");
      await action();
      await refresh(preferred);
      set_result({ error: false, text: `${label} completed.` });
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
        throw new Error("The selected config is not Universal-only.");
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
      validate_universal_import(content);
    } catch (error) {
      set_result({ error: true, text: error_text(error) });
      return;
    }
    await run(
      "Import",
      async () => {

        const imported = await invoke_backend<{ entry: config_entry }>("import_config", {
          content,
          replace: false
        });

        if (imported.entry.scope !== __scope || imported.entry.version !== 3)
          throw new Error("Imported config is not a version 3 Universal config.");

      },
      selected_file.name.replace(/\.json$/i, "")
    );

  }

  return (

    <div className="@container flex flex-col gap-6">
      <__SettingsGroup label="Current Config">
        <__Card>
          <__Row label="Config">
            <div className="flex w-44 flex-wrap items-center justify-end gap-2 @min-[460px]:w-auto">
              <div className="min-w-0 max-w-44 [&>button]:max-w-full [&>button>span:first-child]:truncate">
                <__Select
                  disabled = {!ready || entries.length === 0}
                  label    = "Universal config"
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
          <__Row tooltip="Save the current Universal settings under this name." label="Name">
            <div className="flex w-44 flex-wrap items-center justify-end gap-2 @min-[460px]:w-auto">
              <input
                aria-label  = "Universal Config Name"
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
              <__Button
                disabled = {!ready || !target}
                label    = "Save As"
                on_click={() =>
                  void run(
                    "Save As",
                    () => invoke_backend("save_config", { name: target, scope: __scope }),
                    target
                  ).then((saved) => {

                    if (saved) set_name("");

                  })
                }
              />
            </div>
          </__Row>
          {actions.replace_config ? (
            <__Row label="Save">
              <__Button
                disabled = {!ready || !entry}
                label    = "Save"
                on_click = {() => void run("Save", () => actions.replace_config!(entry?.name ?? ""))}
              />
            </__Row>
          ) : null}
          {actions.duplicate_config ? (
            <__Row label="Duplicate">
              <__Button
                disabled = {!ready || !entry || !target}
                label    = "Duplicate"
                on_click={() =>
                  void run("Duplicate", () => actions.duplicate_config!(entry?.name ?? "", target), target)
                }
              />
            </__Row>
          ) : null}
          {actions.rename_config ? (
            <__Row label="Rename">
              <__Button
                disabled = {!ready || !entry || !target}
                label    = "Rename"
                on_click = {() => void run("Rename", () => actions.rename_config!(entry?.name ?? "", target), target)}
              />
            </__Row>
          ) : null}
          <__Row
            description = {delete_name === entry?.name ? `Permanently delete ${entry.name}? This cannot be undone.` : ""}
            label       = "Delete"
          >
            {delete_name === entry?.name ? (
              <div className="flex items-center gap-2">
                <__Button
                  disabled = {!ready}
                  label    = {`Confirm Delete ${entry.name}`}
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
          {actions.set_auto_save ? (
            <__Row tooltip="Save Universal settings to the selected config." label="Auto Save">
              <__Toggle
                checked  = {Boolean(entry && actions.auto_save_name === entry.name)}
                disabled = {!ready || !entry}
                label    = "Auto Save"
                on_change={(enabled) =>
                  void run("Auto Save", () => actions.set_auto_save!(enabled ? (entry?.name ?? null) : null))
                }
              />
            </__Row>
          ) : null}
          <__Row tooltip="Load this Universal config at startup." label="Auto Load">
            <__Toggle
              checked  = {entry?.auto_load ?? false}
              disabled = {!ready || !entry}
              label    = "Auto Load"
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
                aria-label = "Import Universal Config File"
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
                      entry?.name ?? "universal",
                      await invoke_backend<string>("export_config", { name: entry?.name, scope: __scope })
                    )
                  )
                }
              />
            </div>
          </__Row>
        </__Card>
      </__SettingsGroup>
      {actions.reset_current_tab || actions.reset_all ? (
        <__SettingsGroup label="Reset">
          <__Card>
            {actions.reset_current_tab ? (
              <__Row label="Reset Current Tab">
                <__Button
                  disabled = {!ready}
                  label    = "Reset Current Tab"
                  on_click = {() => void run("Reset Current Tab", () => actions.reset_current_tab!())}
                />
              </__Row>
            ) : null}
            {actions.reset_all ? (
              <__Row label="Reset All">
                <__Button
                  disabled = {!ready}
                  label    = "Reset All"
                  on_click = {() => void run("Reset All", () => actions.reset_all!())}
                  tone     = "danger"
                />
              </__Row>
            ) : null}
          </__Card>
        </__SettingsGroup>
      ) : null}
      {result ? (
        <__SettingsGroup label="Status">
          <__Card>
            <__Row label="Config Status">
              <__Status tone={result.error ? "warning" : "good"}>{result.text}</__Status>
            </__Row>
          </__Card>
        </__SettingsGroup>
      ) : null}
    </div>

  );

}

function __presets({ store }: Pick<props, "store">) {

  const snapshot = use_settings(store, select_controls, shallow_equal);
  const settings = normalized_settings(snapshot.settings);
  const ready    = Boolean(store && snapshot.ready);

  function apply(group: universal_preset_group, id: string) {

    const presets = __universal_presets[group] as Record<string, { patch: settings_patch }>;
    const preset  = presets[id];

    if (!ready || !store || !preset) return;
    void store.update(preset.patch);

  }

  return (

    <div className="flex flex-col gap-6">
      {(["aiming", "visuals", "performance"] as const).map((group) => {

        const active       = active_universal_preset(group, settings);
        const presets      = Object.entries(__universal_presets[group]);
        const group_label  = `${group.charAt(0).toUpperCase()}${group.slice(1)}`;
        const options      = [...presets.map(([, preset]) => preset.label), "Custom"];
        const descriptions = Object.fromEntries(presets.map(([, preset]) => [preset.label, preset.description]));
        const value        = active === "custom" ? "Custom" : (presets.find(([id]) => id === active)?.[1].label ?? "Custom");

        return (

          <__SettingsGroup key={group} label={`${group_label} Presets`}>
            <__Card>
              <__Row label={`${group_label} Preset`}>
                <__Select
                  disabled         = {!ready}
                  disabled_options = {["Custom"]}
                  label            = {`${group_label} Preset`}
                  on_change={(selected) => {

                    const preset = presets.find(([, candidate]) => candidate.label === selected);

                    if (preset) apply(group, preset[0]);

                  }}
                  option_descriptions = {{ ...descriptions, Custom: "Current values do not match a named preset." }}
                  option_reasons      = {{ Custom: "Change the related controls or choose a named preset." }}
                  options             = {options}
                  value               = {value}
                />
              </__Row>
            </__Card>
          </__SettingsGroup>

        );

      })}
    </div>

  );

}

function __binding({
  id,
  label,
  on_hotkey_change,
  settings,
  store
}: {
  id: bindable_id;
  label: string;
  on_hotkey_change?: props["on_hotkey_change"];
  settings: universal_settings;
  store?: settings_store | undefined;
}) {

  const binding = read_binding(settings, id);

  function update(values: Partial<bound_feature_settings>) {

    void store?.update(binding_patch(id, values));

  }

  function set_keybind(keybind: number) {

    if (on_hotkey_change) on_hotkey_change(id, keybind);
    else void store?.update(hotkey_patch(id, keybind));

  }

  return (

    <__Row label={label}>
      <__BindingControls
        checked   = {binding.enabled}
        disabled  = {!store}
        label     = {label}
        on_change = {(enabled) => update({ enabled })}
      >
        {id === "click_tp" ? null : (
          <__Select
            disabled  = {!store}
            label     = {`${label} Mode`}
            on_change = {(value) => update({ mode: value.toLowerCase() as feature_mode })}
            options   = {__mode_options}
            value     = {__mode_labels[binding.mode]}
          />
        )}
        <__Keybind disabled={!store} label={`${label} Keybind`} on_change={set_keybind} value={binding.keybind} />
        <__Button disabled={!store || binding.keybind === 0} label="Clear Keybind" on_click={() => set_keybind(0)} />
        <__Button
          disabled = {!store}
          label    = "Reset Keybind"
          on_click = {() => set_keybind(read_binding(__universal_defaults, id).keybind)}
        />
      </__BindingControls>
    </__Row>

  );

}

function __keybinds({
  on_hotkey_batch_change,
  on_hotkey_change,
  store
}: Pick<props, "on_hotkey_batch_change" | "on_hotkey_change" | "store">) {

  const __Binding = __binding;

  const snapshot = use_settings(store, select_controls, shallow_equal);
  const settings = normalized_settings(snapshot.settings);
  const ready    = Boolean(store && snapshot.ready);

  function update_all(reset: boolean) {

    if (!ready || !store) return;
    if (!on_hotkey_batch_change) {
      void store.update(all_bindings_patch(reset));
      return;
    }
    on_hotkey_batch_change({
      changes: __binding_ids.map((id) => ({ id, keybind: reset ? read_binding(__universal_defaults, id).keybind : 0 })),
      patch: all_bindings_patch(reset)
    });

  }

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup label="Keybinds">
        <__Card>
          {__binding_rows.map((row) => (
            <__Binding
              id               = {row.id}
              key              = {row.label}
              label            = {row.label}
              on_hotkey_change = {on_hotkey_change}
              settings         = {settings}
              store            = {ready ? store : undefined}
            />
          ))}
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Actions">
        <__Card>
          <__Row tooltip="Disable these features and clear their keybinds." label="Clear All">
            <__Button disabled={!ready} label="Clear All" on_click={() => update_all(false)} />
          </__Row>
          <__Row tooltip="Restore the default bindings." label="Reset Defaults">
            <__Button disabled={!ready} label="Reset Defaults" on_click={() => update_all(true)} />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

/**begin universal configs */
export function __universal_configs({
  actions,
  on_hotkey_batch_change,
  on_hotkey_change,
  page = "universal_configs",
  store
}: props) {

  const __Presets       = __presets;
  const __Keybinds      = __keybinds;
  const __ConfigActions = __config_actions;

  if (page === "universal_presets") return <__Presets store={store} />;
  if (page === "universal_keybinds")
    return (

      <__Keybinds on_hotkey_batch_change={on_hotkey_batch_change} on_hotkey_change={on_hotkey_change} store={store} />

    );

  return <__ConfigActions actions={actions} store={store} />;

}
