import { RiAddLine, RiArrowLeftLine, RiArrowRightSLine, RiFileCopyLine } from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState } from "react";

import {
  __SettingsButton as __Button,
  __SettingsColorPicker as __Color,
  __SettingsSelect as __Select,
  __SettingsSlider as __Slider,
  __SettingsTextInput as __TextInput,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import { __SettingsModal } from "../components/__settings_modal";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __Row,
} from "../components/__settings_frame";
import type { settings_snapshot, settings_store } from "../lib/__settings_state";
import {
  __universal_defaults,
  type universal_npc_settings,
} from "../lib/__universal";
import { use_settings } from "../lib/__use_settings";

type props = {

  store?: settings_store | undefined;

};

type source_modal_props = {

  disabled: boolean;
  open: boolean;
  on_close: () => void;
  on_select: (draft: source_draft) => void;

};

type source_draft = {

  match_mode: universal_npc_settings["match_mode"];
  name: string;
  path: string;
  source: universal_npc_settings["source"];

};

function select_snapshot(snapshot: settings_snapshot) {

  return snapshot;

}

function same_npcs(left: settings_snapshot, right: settings_snapshot) {

  return left.loading === right.loading
    && left.error === right.error
    && left.state?.settings.universal.npcs === right.state?.settings.universal.npcs;

}

function create_npc(source: universal_npc_settings["source"]): universal_npc_settings {

  return {

    id: globalThis.crypto.randomUUID(),
    name: source === "model" ? "New NPC" : "New NPC Directory",
    path: source === "model" ? "Workspace/Enemies/Boss" : "Workspace/Enemies",
    enabled: true,
    source,
    match_mode: "exact_path",
    allow_multiple: source === "directory",
    ignore_players: true,
    hostile: true,
    visuals: {

      enabled: false,
      box_enabled: true,
      name: true,
      distance: true,
      health_bar: true,
      tracers: false,
      skeleton: false,
      chams: false,
      color: "#FF4D5A",
      max_distance: 1000,

    },

  };

}

function copy_name(name: string, npcs: readonly universal_npc_settings[]) {

  const __base = `${name} Copy`.slice(0, 48);
  if (!npcs.some((npc) => npc.name.toLowerCase() === __base.toLowerCase())) return __base;
  for (let suffix = 2; suffix <= 99; suffix += 1) {

    const __name = `${name.slice(0, Math.max(1, 47 - String(suffix).length))} ${suffix}`;
    if (!npcs.some((npc) => npc.name.toLowerCase() === __name.toLowerCase())) return __name;

  }

  return `${name.slice(0, 39)} ${Date.now().toString().slice(-8)}`;

}

function __NpcSourceModal({ disabled, on_close, on_select, open }: source_modal_props) {

  const [match_mode, set_match_mode] = useState<universal_npc_settings["match_mode"]>("exact_path");
  const [name, set_name]             = useState("New NPC");
  const [path, set_path]             = useState("Workspace/Enemies/Boss");
  const [source, set_source]         = useState<universal_npc_settings["source"]>("model");
  const __first_ref      = useRef<HTMLButtonElement>(null);
  const __reduced_motion = useReducedMotion();
  const __valid          = name.trim().length > 0 && path.trim().length > 0;

  useEffect(() => {

    if (!open) return;

    set_match_mode("exact_path");
    set_name("New NPC");
    set_path("Workspace/Enemies/Boss");
    set_source("model");

  }, [open]);

  const __choices = ["model", "directory"] as const;

  function select_source(next: universal_npc_settings["source"]) {

    set_match_mode("exact_path");
    set_name(next === "model" ? "New NPC" : "New NPC Directory");
    set_path(next === "model" ? "Workspace/Enemies/Boss" : "Workspace/Enemies");
    set_source(next);

  }

  return (

    <__SettingsModal
      close_label="Close NPC source picker"
      description="Choose how A7OMIC should discover this NPC."
      footer={(

        <>
          <__Button label="Cancel" on_click={on_close} pill />
          <__Button disabled={disabled || !__valid} label="Add Source" on_click={() => on_select({ match_mode, name: name.trim(), path: path.trim(), source })} pill tone="primary" />
        </>

      )}
      initial_focus_ref={__first_ref}
      on_close={on_close}
      open={open}
      root_selector='[data-v2-frame="feature-sections"]'
      title="Add NPC Source"
    >
      <div aria-label="NPC source type" className="flex h-9 rounded-[10px] bg-settings-primary p-1" role="tablist">
        {__choices.map((item, index) => {

          const __active = source === item;
          const __label  = item === "model" ? "Model" : "Directory";

          return (

            <motion.button
              aria-controls={`npc-source-${item}`}
              aria-selected={__active}
              className={`relative flex-1 cursor-pointer rounded-[7px] border-0 bg-transparent text-[12px] leading-4 font-medium outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500 disabled:cursor-not-allowed disabled:opacity-45 ${__active ? "text-white" : "text-settings-text-secondary"}`}
              disabled={disabled}
              id={`npc-source-${item}-tab`}
              key={item}
              onClick={() => select_source(item)}
              ref={index === 0 ? __first_ref : undefined}
              role="tab"
              type="button"
              whileTap={{ scale: __reduced_motion ? 1 : 0.98 }}
            >
              {__active ? <motion.span className="absolute inset-0 rounded-[7px] bg-[#2a2a2a] shadow-[inset_0_1px_rgba(255,255,255,0.04)]" layoutId="npc-source-active-tab" transition={{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }} /> : null}
              <span className="relative z-10">{__label}</span>
            </motion.button>

          );

        })}
      </div>
      <AnimatePresence initial={false} mode="wait">
        <motion.div animate={{ opacity: 1, y: 0 }} aria-labelledby={`npc-source-${source}-tab`} className="grid min-h-[148px] grid-cols-[78px_minmax(0,1fr)] items-center gap-x-3 gap-y-3 py-4" exit={{ opacity: 0, y: __reduced_motion ? 0 : -4 }} id={`npc-source-${source}`} initial={{ opacity: 0, y: __reduced_motion ? 0 : 4 }} key={source} role="tabpanel" transition={{ duration: __reduced_motion ? 0 : 0.16, ease: "easeOut" }}>
          <label className="text-[13px] leading-5 text-settings-text-primary" htmlFor="npc-source-name">Name</label>
          <input autoComplete="off" className="h-9 min-w-0 rounded-[9px] border border-settings-border bg-settings-primary px-3 text-[13px] leading-5 text-settings-text-primary outline-none placeholder:text-settings-text-tertiary focus:border-settings-border-hover focus:ring-2 focus:ring-settings-accent-500/20" id="npc-source-name" maxLength={48} onChange={(event) => set_name(event.currentTarget.value)} placeholder={source === "model" ? "Boss" : "Enemies"} value={name} />
          <label className="text-[13px] leading-5 text-settings-text-primary" htmlFor="npc-source-path">Path</label>
          <input autoComplete="off" className="h-9 min-w-0 rounded-[9px] border border-settings-border bg-settings-primary px-3 text-[13px] leading-5 text-settings-text-primary outline-none placeholder:text-settings-text-tertiary focus:border-settings-border-hover focus:ring-2 focus:ring-settings-accent-500/20" id="npc-source-path" maxLength={256} onChange={(event) => set_path(event.currentTarget.value)} placeholder={source === "model" ? "Workspace/Enemies/Boss" : "Workspace/Enemies"} value={path} />
          <span className="text-[13px] leading-5 text-settings-text-primary">Match Mode</span>
          <__Select full_width label="NPC source match mode" on_change={(value) => set_match_mode(value === "Name" ? "name" : "exact_path")} options={["Exact Path", "Name"]} value={match_mode === "exact_path" ? "Exact Path" : "Name"} />
        </motion.div>
      </AnimatePresence>
    </__SettingsModal>

  );

}

/**begin universal custom npcs */
export function __UniversalNpcs({ store }: props) {

  const __snapshot                    = use_settings(store, select_snapshot, same_npcs);
  const __npcs                        = __snapshot.state?.settings.universal.npcs ?? __universal_defaults.npcs;
  const __reduced_motion              = useReducedMotion();
  const [add_open, set_add_open]       = useState(false);
  const [selected_id, set_selected_id] = useState<string | null>(null);
  const __selected                    = __npcs.find((npc) => npc.id === selected_id) ?? null;
  const __ready                       = Boolean(store && __snapshot.state && !__snapshot.loading);

  useEffect(() => {

    if (selected_id && !__npcs.some((npc) => npc.id === selected_id)) set_selected_id(null);

  }, [__npcs, selected_id]);

  function commit(npcs: universal_npc_settings[], slider = false) {

    if (!store || !__ready) return;
    const patch = { universal: { npcs } };
    if (slider) store.queue_slider(patch);
    else void store.update(patch);

  }

  function add(draft: source_draft) {

    if (__npcs.length >= 32) return;
    const npc = {

      ...create_npc(draft.source),
      match_mode: draft.match_mode,
      name: draft.name,
      path: draft.path,

    };
    set_add_open(false);
    set_selected_id(npc.id);
    commit([...__npcs, npc]);

  }

  function update(change: (npc: universal_npc_settings) => universal_npc_settings, slider = false) {

    if (!__selected) return;
    commit(__npcs.map((npc) => npc.id === __selected.id ? change(npc) : npc), slider);

  }

  function duplicate() {

    if (!__selected || __npcs.length >= 32) return;
    const copy = {

      ...__selected,
      id: globalThis.crypto.randomUUID(),
      name: copy_name(__selected.name, __npcs),
      visuals: { ...__selected.visuals },

    };
    set_selected_id(copy.id);
    commit([...__npcs, copy]);

  }

  function remove() {

    if (!__selected) return;
    const index = __npcs.findIndex((npc) => npc.id === __selected.id);
    const next  = __npcs.filter((npc) => npc.id !== __selected.id);
    set_selected_id(next[Math.min(index, next.length - 1)]?.id ?? null);
    commit(next);

  }

  return (

    <div className="flex w-full flex-col gap-5">
      <AnimatePresence initial={false} mode="wait">
        {__selected ? (

          <motion.div animate={{ opacity: 1, x: 0 }} className="flex w-full flex-col gap-5" exit={{ opacity: 0, x: __reduced_motion ? 0 : 8 }} initial={{ opacity: 0, x: __reduced_motion ? 0 : 8 }} key="npc-settings" transition={{ duration: __reduced_motion ? 0 : 0.16, ease: "easeOut" }}>
            <div className="flex min-h-8 items-center justify-between gap-3">
              <motion.button className="inline-flex h-8 cursor-pointer items-center gap-1 rounded-full border-0 bg-transparent px-2 text-[12px] font-medium text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500" onClick={() => set_selected_id(null)} transition={{ duration: __reduced_motion ? 0 : 0.14, ease: "easeOut" }} type="button" whileHover={{ backgroundColor: "var(--color-settings-primary-hover)", color: "var(--color-settings-text-primary)" }} whileTap={{ scale: __reduced_motion ? 1 : 0.97 }}>
                <RiArrowLeftLine aria-hidden="true" className="size-4" />
                NPC Sources
              </motion.button>
              <span className="min-w-0 truncate text-[13px] font-medium text-settings-text-primary">{__selected.name}</span>
            </div>

            <__SettingsGroup
              action={<div className="flex items-center gap-2">
                <__Button disabled={!__ready || __npcs.length >= 32} icon={RiFileCopyLine} label="Duplicate" on_click={duplicate} pill />
                <__Button disabled={!__ready} label="Remove" on_click={remove} pill tone="danger" />
              </div>}
              label="General"
            >
              <__Card>
                <__Row label="Enabled"><__Toggle checked={__selected.enabled} disabled={!__ready} label="Custom NPC enabled" on_change={(enabled) => update((npc) => ({ ...npc, enabled }))} /></__Row>
                <__Row label="Name"><__TextInput disabled={!__ready} label="Custom NPC name" max_length={48} on_change={(name) => update((npc) => ({ ...npc, name }))} value={__selected.name} /></__Row>
                <__Row label={__selected.match_mode === "name" ? "Name Match" : "Path"}><__TextInput disabled={!__ready} label="Custom NPC path" max_length={256} on_change={(path) => update((npc) => ({ ...npc, path }))} value={__selected.path} /></__Row>
                <__Row label="Source"><__Select disabled={!__ready} label="NPC source" on_change={(value) => update((npc) => ({ ...npc, source: value === "Directory" ? "directory" : "model" }))} options={["Model", "Directory"]} value={__selected.source === "model" ? "Model" : "Directory"} /></__Row>
                <__Row label="Match Mode"><__Select disabled={!__ready} label="NPC match mode" on_change={(value) => update((npc) => ({ ...npc, match_mode: value === "Name" ? "name" : "exact_path" }))} options={["Exact Path", "Name"]} value={__selected.match_mode === "exact_path" ? "Exact Path" : "Name"} /></__Row>
                <__Row label="Allow Multiple"><__Toggle checked={__selected.allow_multiple} disabled={!__ready} label="Allow multiple NPCs" on_change={(allow_multiple) => update((npc) => ({ ...npc, allow_multiple }))} /></__Row>
                <__Row label="Ignore Players"><__Toggle checked={__selected.ignore_players} disabled={!__ready} label="Ignore player models" on_change={(ignore_players) => update((npc) => ({ ...npc, ignore_players }))} /></__Row>
                <__Row label="Hostile"><__Toggle checked={__selected.hostile} disabled={!__ready} label="NPC is hostile" on_change={(hostile) => update((npc) => ({ ...npc, hostile }))} /></__Row>
              </__Card>
            </__SettingsGroup>

            <__SettingsGroup label="Visuals">
              <__Card>
                <__Row label="ESP"><__Toggle checked={__selected.visuals.enabled} disabled={!__ready} label="Custom NPC ESP" on_change={(enabled) => update((npc) => ({ ...npc, visuals: { ...npc.visuals, enabled } }))} /></__Row>
                <__Row label="Box"><__Toggle checked={__selected.visuals.box_enabled} disabled={!__ready || !__selected.visuals.enabled} label="Custom NPC box" on_change={(box_enabled) => update((npc) => ({ ...npc, visuals: { ...npc.visuals, box_enabled } }))} /></__Row>
                <__Row label="Name"><__Toggle checked={__selected.visuals.name} disabled={!__ready || !__selected.visuals.enabled} label="Custom NPC name label" on_change={(name) => update((npc) => ({ ...npc, visuals: { ...npc.visuals, name } }))} /></__Row>
                <__Row label="Distance"><__Toggle checked={__selected.visuals.distance} disabled={!__ready || !__selected.visuals.enabled} label="Custom NPC distance" on_change={(distance) => update((npc) => ({ ...npc, visuals: { ...npc.visuals, distance } }))} /></__Row>
                <__Row label="Health Bar"><__Toggle checked={__selected.visuals.health_bar} disabled={!__ready || !__selected.visuals.enabled} label="Custom NPC health bar" on_change={(health_bar) => update((npc) => ({ ...npc, visuals: { ...npc.visuals, health_bar } }))} /></__Row>
                <__Row label="Tracers"><__Toggle checked={__selected.visuals.tracers} disabled={!__ready || !__selected.visuals.enabled} label="Custom NPC tracers" on_change={(tracers) => update((npc) => ({ ...npc, visuals: { ...npc.visuals, tracers } }))} /></__Row>
                <__Row label="Skeleton"><__Toggle checked={__selected.visuals.skeleton} disabled={!__ready || !__selected.visuals.enabled} label="Custom NPC skeleton" on_change={(skeleton) => update((npc) => ({ ...npc, visuals: { ...npc.visuals, skeleton } }))} /></__Row>
                <__Row label="Chams"><__Toggle checked={__selected.visuals.chams} disabled={!__ready || !__selected.visuals.enabled} label="Custom NPC chams" on_change={(chams) => update((npc) => ({ ...npc, visuals: { ...npc.visuals, chams } }))} /></__Row>
                <__Row label="Custom Color"><__Color disabled={!__ready || !__selected.visuals.enabled} label="Custom NPC color" on_change={(color) => update((npc) => ({ ...npc, visuals: { ...npc.visuals, color } }))} value={__selected.visuals.color} /></__Row>
                <__Row label="Maximum Distance"><__Slider disabled={!__ready || !__selected.visuals.enabled} label="Custom NPC maximum distance" max={100000} min={10} on_change={(max_distance) => update((npc) => ({ ...npc, visuals: { ...npc.visuals, max_distance } }), true)} step={10} suffix=" studs" value={__selected.visuals.max_distance} /></__Row>
              </__Card>
            </__SettingsGroup>
          </motion.div>

        ) : (

          <motion.div animate={{ opacity: 1, x: 0 }} exit={{ opacity: 0, x: __reduced_motion ? 0 : -8 }} initial={{ opacity: 0, x: __reduced_motion ? 0 : -8 }} key="npc-list" transition={{ duration: __reduced_motion ? 0 : 0.16, ease: "easeOut" }}>
            <__SettingsGroup action={<__Button aria_label="Add NPC source" disabled={!__ready || __npcs.length >= 32} icon={RiAddLine} label="Add Source" on_click={() => set_add_open(true)} pill />} label={`NPC Sources (${__npcs.length}/32)`}>
              <div className="overflow-hidden">
                <table aria-label="NPC sources" className="w-full table-fixed border-collapse text-left">
                  <thead className="text-[12px] leading-4 font-normal text-settings-text-primary">
                    <tr className="h-9">
                      <th className="w-[28%] rounded-l-full bg-settings-primary px-4 font-normal" scope="col">Name</th>
                      <th className="w-[18%] bg-settings-primary px-3 font-normal" scope="col">Source</th>
                      <th className="bg-settings-primary px-3 font-normal" scope="col">Path</th>
                      <th className="w-[86px] bg-settings-primary px-3 text-right font-normal" scope="col">Status</th>
                      <th className="w-10 rounded-r-full bg-settings-primary pr-2 font-normal" scope="col"><span className="sr-only">Settings</span></th>
                    </tr>
                  </thead>
                  <tbody>
                    {__npcs.length ? __npcs.map((npc) => (

                      <tr className="h-[46px] border-b border-settings-separator" key={npc.id}>
                        <th className="min-w-0 px-4 py-2.5 font-normal" scope="row"><span className="block truncate text-[14px] leading-5 text-settings-text-primary" title={npc.name}>{npc.name}</span></th>
                        <td className="truncate px-3 py-2.5 text-[12px] leading-5 text-settings-text-secondary">{npc.source === "model" ? "Model" : "Directory"}</td>
                        <td className="truncate px-3 py-2.5 text-[12px] leading-5 text-settings-text-secondary" title={npc.path}>{npc.path}</td>
                        <td className="px-3 py-2.5 text-right"><span className={`inline-flex rounded-full px-2 py-1 text-[11px] leading-4 ${npc.enabled ? "bg-settings-accent-500/16 text-settings-accent-500" : "bg-settings-primary-hover text-settings-text-secondary"}`}>{npc.enabled ? "Enabled" : "Disabled"}</span></td>
                        <td className="w-10 pr-2">
                          <motion.button aria-label={`Open ${npc.name} settings`} className="grid size-8 cursor-pointer place-items-center rounded-full border-0 bg-transparent text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500" onClick={() => set_selected_id(npc.id)} transition={{ duration: __reduced_motion ? 0 : 0.14, ease: "easeOut" }} type="button" whileHover={{ backgroundColor: "var(--color-settings-primary-hover)", color: "var(--color-settings-text-primary)" }} whileTap={{ scale: __reduced_motion ? 1 : 0.94 }}><RiArrowRightSLine aria-hidden="true" className="size-[18px]" /></motion.button>
                        </td>
                      </tr>

                    )) : <tr><td className="py-7 text-center text-[13px] text-settings-text-secondary" colSpan={5}>No NPC sources configured.</td></tr>}
                  </tbody>
                </table>
              </div>
            </__SettingsGroup>
          </motion.div>

        )}
      </AnimatePresence>

      <__NpcSourceModal disabled={!__ready || __npcs.length >= 32} on_close={() => set_add_open(false)} on_select={add} open={add_open} />
    </div>

  );

}
