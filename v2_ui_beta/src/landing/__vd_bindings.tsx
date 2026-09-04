import { useState } from "react";

import { __SettingsButton, __SettingsKeybind, __SettingsSelect, __SettingsSlider } from "../components/__settings_controls";
import { __SettingsCard, __SettingsGroup, __SettingsRow } from "../components/__settings_frame";
import { __vd_action_labels, type vd_action, type vd_binding, type vd_bindings } from "../lib/__vd_bindings";

const __modes = {

  prompt: "Automatic",
  press: "Press Once",
  hold: "Hold Through Action",
  timed: "Timed Hold",

} as const;

type props = {

  items: readonly vd_action[];
  value: vd_bindings;
  status?: string | undefined;
  on_change: (action: vd_action, patch: Partial<vd_binding>) => void;

};

/**begin vd action bindings */
export function __VdBindings({ items, value, status, on_change }: props) {

  const [selection, set_selection] = useState<vd_action>(items[0] ?? "repair");
  const __action                  = items.includes(selection) ? selection : items[0] ?? "repair";
  const __binding                 = value[__action];

  return (

    <__SettingsGroup description="Your binding takes priority, then the visible prompt. Automatic falls back to E for hold interactions, Space for pallet, traversal, carry, hook, and wiggle, or left click for self rescue and lunge. These defaults are not verified game bindings." label="Action Bindings">
      <__SettingsCard>
        {status ? <__SettingsRow label="Runtime"><span className="max-w-[340px] text-right text-[13px] text-settings-text-secondary" role="status">{status}</span></__SettingsRow> : null}
        <__SettingsRow label="Action">
          <__SettingsSelect label="Violence District Action Binding" on_change={(label) => {

            const action = items.find((item) => __vd_action_labels[item] === label);
            if (action) set_selection(action);

          }} options={items.map((item) => __vd_action_labels[item])} value={__vd_action_labels[__action]} />
        </__SettingsRow>
        <__SettingsRow description={__binding.key === 0 ? "Uses the visible prompt, then the candidate action key. Set an explicit binding if your game differs." : "Must match the binding in your game settings"} label="Action Key">
          <div className="flex items-center gap-2">
            <__SettingsKeybind label={`Violence District ${__vd_action_labels[__action]} Key`} on_change={(key) => on_change(__action, { key })} value={__binding.key} />
            <__SettingsButton label="Automatic" on_click={() => on_change(__action, { key: 0, mode: "prompt" })} />
          </div>
        </__SettingsRow>
        <__SettingsRow description="Press sends one down/up, without guessing a second press to cancel a game toggle. Hold releases on action end, disable, focus loss, stale data, or a Space skill check." label="Input Mode">
          <__SettingsSelect label="Violence District Action Input Mode" on_change={(label) => {

            const mode = (Object.keys(__modes) as vd_binding["mode"][]).find((item) => __modes[item] === label);
            if (mode) on_change(__action, { mode });

          }} options={Object.values(__modes)} value={__modes[__binding.mode]} />
        </__SettingsRow>
        {__binding.mode === "timed" || __action === "lunge" ? (

          <__SettingsRow description="Your input duration, not a recovered weapon cooldown" label="Hold Duration">
            <__SettingsSlider label="Violence District Action Hold Duration" max={10000} min={15} on_change={(hold_ms) => on_change(__action, { hold_ms })} step={5} suffix=" ms" value={__binding.hold_ms} />
          </__SettingsRow>

        ) : null}
      </__SettingsCard>
    </__SettingsGroup>

  );

}
