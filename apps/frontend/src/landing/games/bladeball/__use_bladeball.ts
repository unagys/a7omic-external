import { useEffect, useState } from "react";

import { __assist_defaults, type bladeball_settings } from "../../../lib/__bladeball";
import type { settings_snapshot, settings_store } from "../../../lib/settings/__store";
import { shallow_equal, use_settings } from "../../../lib/settings/__use_settings";

function is_object(value: unknown): value is Record<string, unknown> {

  return typeof value === "object" && value !== null && !Array.isArray(value);

}

function read_bladeball_settings(snapshot: settings_snapshot) {

  const settings = snapshot.state?.settings;

  return settings && is_object(settings.auto_parry) ? (settings as unknown as bladeball_settings) : null;

}

function select_bladeball(snapshot: settings_snapshot) {

  const settings = read_bladeball_settings(snapshot);

  return {
    assist: settings?.assist ?? __assist_defaults,
    ability_triggerbot: settings?.ability_triggerbot,
    application: snapshot.state?.settings.application,
    auto_parry: settings?.auto_parry,
    auto_spam: settings?.auto_spam,
    ball_stats: settings?.ball_stats,
    error: snapshot.error,
    esp: settings?.esp,
    fastflags: settings?.fastflags,
    loading: snapshot.loading,
    manual_spam: settings?.manual_spam,
    player_bindings: settings?.player_bindings,
    player_mods: settings?.player_mods,
    ranked_tracker: settings?.ranked_tracker,
    triggerbot: settings?.triggerbot
  };

}

/**begin blade ball settings */
export function use_bladeball(store?: settings_store) {

  const snapshot = use_settings(store, select_bladeball, shallow_equal);
  const settings = snapshot.auto_parry
    ? ({
        assist: snapshot.assist,
        ability_triggerbot: snapshot.ability_triggerbot!,
        auto_parry: snapshot.auto_parry,
        auto_spam: snapshot.auto_spam!,
        ball_stats: snapshot.ball_stats!,
        esp: snapshot.esp!,
        fastflags: snapshot.fastflags!,
        manual_spam: snapshot.manual_spam!,
        player_bindings: snapshot.player_bindings!,
        player_mods: snapshot.player_mods!,
        ranked_tracker: snapshot.ranked_tracker!,
        triggerbot: snapshot.triggerbot!
      } satisfies bladeball_settings)
    : null;

  const [hidden, set_hidden] = useState(false);

  useEffect(() => {

    set_hidden(false);

  }, [snapshot.error]);

  useEffect(
    () => () => {

      void store?.flush_slider?.();

    },
    [store]
  );

  return {
    application: snapshot.application,
    settings,
    snapshot,
    notice: hidden ? null : snapshot.error,
    hide_notice: () => set_hidden(true)
  };

}
