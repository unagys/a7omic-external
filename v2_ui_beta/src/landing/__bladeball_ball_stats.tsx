import { useEffect, useState, useSyncExternalStore } from "react";

import {
  __SettingsColorPicker as __ColorPicker,
  __SettingsNotice as __Notice,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __SettingRow,
} from "../components/__settings_frame";
import type { settings_snapshot, settings_store } from "../lib/__settings_state";

type ball_stat_key = "distance" | "peak_speed" | "speed" | "targeting" | "dot" | "curve_check";

type ball_stat_settings = {

  color: string;
  enabled: boolean;

};

type ball_stats_settings = Record<ball_stat_key, ball_stat_settings>;

const __defaults: ball_stats_settings = {

  curve_check: { color: "#FFFFFF", enabled: false },
  distance: { color: "#FFFFFF", enabled: false },
  dot: { color: "#FFFFFF", enabled: false },
  peak_speed: { color: "#00FFFF", enabled: false },
  speed: { color: "#FFFFFF", enabled: false },
  targeting: { color: "#FFFFFF", enabled: false },

};

const __items: readonly { key: ball_stat_key; label: string }[] = [

  { key: "targeting", label: "Ball Targeting" },
  { key: "speed", label: "Ball Speed" },
  { key: "peak_speed", label: "Ball Peak Speed" },
  { key: "distance", label: "Ball Distance" },
  { key: "dot", label: "Ball Dot" },
  { key: "curve_check", label: "Ball Curve Check" },

] as const;

const __empty_snapshot: settings_snapshot = {

  error: null,
  loading: false,
  pending_fields: [],
  revision: 0,
  save_state: "idle",
  state: null,

};

function __subscribe() {

  return () => undefined;

}

function __snapshot() {

  return __empty_snapshot;

}

function read_settings(snapshot: settings_snapshot) {

  const __blade = snapshot.state?.settings.blade_ball as { ball_stats?: ball_stats_settings } | undefined;

  return __blade?.ball_stats ?? null;

}

/**begin blade ball ball stats */
export function __BladeBallBallStats({ store }: { store?: settings_store | undefined }) {

  const __state    = useSyncExternalStore(store?.subscribe ?? __subscribe, store?.get_snapshot ?? __snapshot, store?.get_snapshot ?? __snapshot);
  const __settings = read_settings(__state);
  const __disabled = __settings === null || __state.loading;
  const __values   = __settings ?? __defaults;
  const [notice_hidden, set_notice_hidden] = useState(false);

  useEffect(() => {

    set_notice_hidden(false);

  }, [__state.error]);

  function update(key: ball_stat_key, values: Partial<ball_stat_settings>) {

    if (!store || __disabled) return;
    void store.update({ blade_ball: { ball_stats: { [key]: values } } });

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="ball-stats" data-layout="grouped-rows">
      {__state.error && !notice_hidden ? <__Notice description={__state.error} on_close={() => set_notice_hidden(true)} title="Ball Stats settings unavailable" tone="warning" /> : null}
      <__SettingsGroup label="Ball Stats">
        <__Card>
          {__items.map(({ key, label }) => (

            <__SettingRow key={key} label={label}>
              <div className="flex items-center gap-2">
                <__ColorPicker disabled={__disabled} label={`${label} color`} on_change={(color) => update(key, { color })} swatch_only value={__values[key].color} />
                <__Toggle checked={__values[key].enabled} disabled={__disabled} label={`${label} enabled`} on_change={(enabled) => update(key, { enabled })} />
              </div>
            </__SettingRow>

          ))}
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
