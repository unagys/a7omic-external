import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState } from "react";

import {
  __settings_button as __Button,
  __settings_select as __Select
} from "../../../components/controls/settings/__controls";
import { __settings_modal as SettingsModal } from "../../../components/layout/__settings_modal";
import type { universal_npc_settings } from "../../../lib/__universal";

type source_modal_props = {
  disabled: boolean;
  open: boolean;
  on_close: () => void;
  on_select: (draft: source_draft) => void;
};

export type source_draft = {
  match_mode: universal_npc_settings["match_mode"];
  name: string;
  path: string;
  source: universal_npc_settings["source"];
};

/**begin npc source modal */
export function __npc_source_modal({ disabled, on_close, on_select, open }: source_modal_props) {

  const [match_mode, set_match_mode] = useState<universal_npc_settings["match_mode"]>("exact_path");
  const [name, set_name]             = useState("New NPC");
  const [path, set_path]             = useState("Workspace/Enemies/Boss");
  const [source, set_source]         = useState<universal_npc_settings["source"]>("model");
  const __first_ref                  = useRef<HTMLButtonElement>(null);
  const __reduced_motion             = useReducedMotion();
  const __valid                      = name.trim().length > 0 && path.trim().length > 0;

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

    <SettingsModal
      close_label = "Close NPC source picker"
      description = "Choose how A7OMIC should discover this NPC."
      footer={
        <>
          <__Button label="Cancel" on_click={on_close} pill />
          <__Button
            disabled = {disabled || !__valid}
            label    = "Add Source"
            on_click = {() => on_select({ match_mode, name: name.trim(), path: path.trim(), source })}
            pill
            tone="primary"
          />
        </>
      }
      initial_focus_ref = {__first_ref}
      on_close          = {on_close}
      open              = {open}
      root_selector     = '[data-v2-frame="feature-sections"]'
      title             = "Add NPC Source"
    >
      <div aria-label="NPC source type" className="flex h-9 rounded-[10px] bg-settings-primary p-1" role="tablist">
        {__choices.map((item, index) => {

          const __active = source === item;
          const __label  = item === "model" ? "Model" : "Directory";

          return (

            <motion.button
              aria-controls = {`npc-source-${item}`}
              aria-selected = {__active}
              className     = {`relative flex-1 cursor-pointer rounded-[7px] border-0 bg-transparent text-[12px] leading-4 font-medium outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500 disabled:cursor-not-allowed disabled:opacity-45 ${__active ? "text-white" : "text-settings-text-secondary"}`}
              disabled      = {disabled}
              id            = {`npc-source-${item}-tab`}
              key           = {item}
              onClick       = {() => select_source(item)}
              ref           = {index === 0 ? __first_ref : undefined}
              role          = "tab"
              type          = "button"
              whileTap      = {{ scale: __reduced_motion ? 1 : 0.98 }}
            >
              {__active ? (
                <motion.span
                  className  = "absolute inset-0 rounded-[7px] bg-[#2a2a2a] shadow-[inset_0_1px_rgba(255,255,255,0.04)]"
                  layoutId   = "npc-source-active-tab"
                  transition = {{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}
                />
              ) : null}
              <span className="relative z-10">{__label}</span>
            </motion.button>

          );

        })}
      </div>
      <AnimatePresence initial={false} mode="wait">
        <motion.div
          animate         = {{ opacity: 1, y: 0 }}
          aria-labelledby = {`npc-source-${source}-tab`}
          className       = "grid min-h-[148px] grid-cols-[78px_minmax(0,1fr)] items-center gap-x-3 gap-y-3 py-4"
          exit            = {{ opacity: 0, y: __reduced_motion ? 0 : -4 }}
          id              = {`npc-source-${source}`}
          initial         = {{ opacity: 0, y: __reduced_motion ? 0 : 4 }}
          key             = {source}
          role            = "tabpanel"
          transition      = {{ duration: __reduced_motion ? 0 : 0.16, ease: "easeOut" }}
        >
          <label className="text-[13px] leading-5 text-settings-text-primary" htmlFor="npc-source-name">
            Name</label>
          <input
            autoComplete = "off"
            className    = "h-9 min-w-0 rounded-[9px] border border-settings-border bg-settings-primary px-3 text-[13px] leading-5 text-settings-text-primary outline-none placeholder:text-settings-text-tertiary focus:border-settings-border-hover focus:ring-2 focus:ring-settings-accent-500/20"
            id           = "npc-source-name"
            maxLength    = {48}
            onChange     = {(event) => set_name(event.currentTarget.value)}
            placeholder  = {source === "model" ? "Boss" : "Enemies"}
            value        = {name}
          />
          <label className="text-[13px] leading-5 text-settings-text-primary" htmlFor="npc-source-path">
            Path</label>
          <input
            autoComplete = "off"
            className    = "h-9 min-w-0 rounded-[9px] border border-settings-border bg-settings-primary px-3 text-[13px] leading-5 text-settings-text-primary outline-none placeholder:text-settings-text-tertiary focus:border-settings-border-hover focus:ring-2 focus:ring-settings-accent-500/20"
            id           = "npc-source-path"
            maxLength    = {256}
            onChange     = {(event) => set_path(event.currentTarget.value)}
            placeholder  = {source === "model" ? "Workspace/Enemies/Boss" : "Workspace/Enemies"}
            value        = {path}
          />
          <span className="text-[13px] leading-5 text-settings-text-primary">Match Mode</span>
          <__Select
            full_width
            label     = "NPC source match mode"
            on_change = {(value) => set_match_mode(value === "Name" ? "name" : "exact_path")}
            options   = {["Exact Path", "Name"]}
            value     = {match_mode === "exact_path" ? "Exact Path" : "Name"}
          />
        </motion.div>
      </AnimatePresence>
    </SettingsModal>

  );

}
