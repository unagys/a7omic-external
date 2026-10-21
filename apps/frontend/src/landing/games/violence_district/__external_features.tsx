import type { ReactNode } from "react";

import {
  __settings_keybind as __SettingsKeybind,
  __settings_toggle as __SettingsToggle
} from "../../../components/controls/settings/__controls";
import {
  __settings_card as __SettingsCard,
  __settings_group as __SettingsGroup,
  __settings_row as __SettingsRow
} from "../../../components/layout/__settings_frame";

export type vd_external_feature_settings = {
  round_status: boolean;
  ability_hazard_esp: boolean;
  scp_esp: boolean;
  chase_assist: boolean;
  cure_predictor: boolean;
  hidden_assist: boolean;
  hidden_key: number;
  stalker_assist: boolean;
  stalker_key: number;
};

export type vd_external_feature_status = Partial<
  Record<
    | "ability_hazard_esp"
    | "chase_assist"
    | "cure_predictor"
    | "hidden_assist"
    | "stalker_assist"
    | "scp_esp"
    | "round_status",
    string
  >
>;

type props = {
  on_change: (patch: Partial<vd_external_feature_settings>) => void;
  ready: boolean;
  section: "combat" | "visuals" | "world";
  status?: vd_external_feature_status;
  value: vd_external_feature_settings;
};

function note(enabled: boolean, ready: boolean, status: string | undefined, description: string) {

  if (!enabled) return description;
  if (!ready) return `${description} Runtime: select Violence District to observe it.`;

  return `${description} Runtime: ${status ?? "waiting for matching live evidence"}.`;

}

function __feature_toggle({
  checked,
  children,
  description,
  label,
  on_change
}: {
  checked: boolean;
  children?: ReactNode;
  description?: string;
  label: string;
  on_change: (value: boolean) => void;
}) {

  return (

    <__SettingsRow {...(description ? { description } : {})} label={label}>
      <div className="flex items-center justify-end gap-2">
        {children}
        <__SettingsToggle checked={checked} label={`Violence District ${label}`} on_change={on_change} />
      </div>
    </__SettingsRow>

  );

}

/**begin verified external feature controls */
export function __vd_external_features({ on_change, ready, section, status, value }: props) {

  const __FeatureToggle = __feature_toggle;

  if (section === "world")
    return (

      <__SettingsGroup description="Route advice only. It never steers or moves your character." label="Chase Assist">
        <__SettingsCard>
          <__FeatureToggle
            checked={value.chase_assist}
            description={note(
              value.chase_assist,
              ready,
              status?.chase_assist,
              "Survivor only. Requires observed IsChased, fresh survivor and Killer motion, exact floor geometry, and a direct route that wins the current interception. It draws nothing when that proof is incomplete."
            )}
            label     = "Chase Route"
            on_change = {(chase_assist) => on_change({ chase_assist })}
          />
        </__SettingsCard>
      </__SettingsGroup>

    );

  if (section === "visuals")
    return (

      <__SettingsGroup description="Round information, abilities, and SCP models." label="World & Ability ESP">
        <__SettingsCard>
          <__FeatureToggle
            checked     = {value.round_status ?? false}
            description = "Shows the current Survivor HUD generator count and round timer. Hidden or unreadable values stay unknown. It does not infer gate power or endgame phase."
            label       = "Round Status"
            on_change   = {(round_status) => on_change({ round_status })}
          />
          <__FeatureToggle
            checked={value.scp_esp ?? false}
            description={note(
              value.scp_esp,
              ready,
              status?.scp_esp,
              "Labels current SCP models with their visible part bounds. Allegiance stays unknown and these markers do not select combat targets."
            )}
            label     = "SCP ESP"
            on_change = {(scp_esp) => on_change({ scp_esp })}
          />
          <__FeatureToggle
            checked={value.ability_hazard_esp}
            description={note(
              value.ability_hazard_esp,
              ready,
              status?.ability_hazard_esp,
              "Shows only schema-verified client-visible objects with stable identity, class, attributes, owner, lifecycle, and exact geometry. Unsupported objects stay hidden."
            )}
            label     = "Ability & Hazard ESP"
            on_change = {(ability_hazard_esp) => on_change({ ability_hazard_esp })}
          />
        </__SettingsCard>
      </__SettingsGroup>

    );

  return (

    <__SettingsGroup label="Killer Abilities">
      <__SettingsCard>
        <__FeatureToggle
          checked   = {value.stalker_assist}
          label     = "Stalker Assist"
          on_change = {(stalker_assist) => on_change({ stalker_assist })}
        >
          <__SettingsKeybind
            label     = "Violence District Stalker request key"
            on_change = {(stalker_key) => on_change({ stalker_key })}
            value     = {value.stalker_key}
          />
        </__FeatureToggle>
        <__FeatureToggle
          checked   = {value.cure_predictor}
          label     = "Cure Potion Predictor"
          on_change = {(cure_predictor) => on_change({ cure_predictor })}
        />
        <__FeatureToggle
          checked   = {value.hidden_assist}
          label     = "Hidden Mark / Leap Assist"
          on_change = {(hidden_assist) => on_change({ hidden_assist })}
        >
          <__SettingsKeybind
            label     = "Violence District Hidden request key"
            on_change = {(hidden_key) => on_change({ hidden_key })}
            value     = {value.hidden_key}
          />
        </__FeatureToggle>
      </__SettingsCard>
    </__SettingsGroup>

  );

}
