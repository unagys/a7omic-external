import { useEffect, useState, useSyncExternalStore } from "react";

import type { settings_snapshot, settings_store } from "./__settings_state";
import type { bound_feature_settings } from "./__universal";

export type bladeball_parry_type = "keyboard" | "mouse";

export type bladeball_auto_spam_settings = {

  binding: bound_feature_settings;
  parry_type: bladeball_parry_type;
  spam_threshold: number;
  min_spam_distance_speed_divisor: number;
  min_spam_distance: number;
  max_speed_divisor: number;
  max_spam_distance: number;
  singularity_check: boolean;

};

export type bladeball_manual_spam_settings = {

  binding: bound_feature_settings;
  parry_type: bladeball_parry_type;
  target_cps: number;

};

export type bladeball_trigger_settings = {

  binding: bound_feature_settings;
  parry_type: bladeball_parry_type;
  reaction_ms: number;
  randomized_reaction: boolean;
  min_reaction_ms: number;
  max_reaction_ms: number;
  no_click_on_spawn: boolean;
  minimum_speed: number;
  auto_turn_off_autoparry: boolean;

};

export type bladeball_combat_settings = {

  auto_spam: bladeball_auto_spam_settings;
  manual_spam: bladeball_manual_spam_settings;
  triggerbot: bladeball_trigger_settings;
  ability_triggerbot: bladeball_trigger_settings;
  trigger_singularity_check: boolean;

};

export type bladeball_feature_patch<settings extends { binding: bound_feature_settings }> = Partial<Omit<settings, "binding">> & { binding?: Partial<bound_feature_settings> };

const __binding: bound_feature_settings = { enabled: false, keybind: 0, mode: "hold", notify: false };

export const __auto_spam_defaults: bladeball_auto_spam_settings = {

  binding: { ...__binding },
  parry_type: "keyboard",
  spam_threshold: 2.5,
  min_spam_distance_speed_divisor: 6,
  min_spam_distance: 95,
  max_speed_divisor: 5,
  max_spam_distance: 30,
  singularity_check: true,

};

export const __manual_spam_defaults: bladeball_manual_spam_settings = {

  binding: { ...__binding },
  parry_type: "keyboard",
  target_cps: 150,

};

export const __trigger_defaults: bladeball_trigger_settings = {

  binding: { ...__binding },
  parry_type: "keyboard",
  reaction_ms: 0,
  randomized_reaction: false,
  min_reaction_ms: 0,
  max_reaction_ms: 100,
  no_click_on_spawn: false,
  minimum_speed: 10,
  auto_turn_off_autoparry: false,

};

const __empty: settings_snapshot = { error: null, loading: false, pending_fields: [], revision: 0, save_state: "idle", state: null };

function __subscribe() {

  return () => undefined;

}

function __snapshot() {

  return __empty;

}

/**begin blade ball settings */
export function use_bladeball(store?: settings_store) {

  const snapshot = useSyncExternalStore(store?.subscribe ?? __subscribe, store?.get_snapshot ?? __snapshot, store?.get_snapshot ?? __snapshot);
  const settings = snapshot.state?.settings.blade_ball as Partial<bladeball_combat_settings> | undefined;
  const [hidden, set_hidden] = useState(false);

  useEffect(() => {

    set_hidden(false);

  }, [snapshot.error]);

  return { settings, snapshot, notice: hidden ? null : snapshot.error, hide_notice: () => set_hidden(true) };

}
