import { AnimatePresence } from "motion/react";

import {
  __SettingsColorPicker as __ColorPicker,
  __SettingsNotice as __Notice,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __Row,
} from "../components/__settings_frame";
import {
  __ball_stats_defaults,
  use_bladeball,
  type bladeball_ball_stats_settings,
} from "../lib/__bladeball";
import type { settings_store } from "../lib/__settings_state";

type ball_stat_key = "curve_check" | "distance" | "dot" | "peak_speed" | "speed" | "targeting";

const __items: readonly { key: ball_stat_key; label: string }[] = [

  { key: "targeting", label: "Ball Targeting" },
  { key: "speed", label: "Ball Speed" },
  { key: "peak_speed", label: "Ball Peak Speed" },
  { key: "distance", label: "Ball Distance" },
  { key: "dot", label: "Ball Dot" },
  { key: "curve_check", label: "Ball Curve Check" },

] as const;

function stat_color(settings: bladeball_ball_stats_settings, key: ball_stat_key) {

  return settings[(key + "_color") as keyof bladeball_ball_stats_settings] as string;

}

/**begin blade ball ball stats */
export function __BladeBallBallStats({ store }: { store?: settings_store | undefined }) {

  const { settings, snapshot, notice, hide_notice } = use_bladeball(store);
  const values   = settings?.ball_stats ?? __ball_stats_defaults;
  const disabled = snapshot.loading || !store || !settings?.ball_stats;

  function set_enabled(key: ball_stat_key | "debug_target" | "parry_visualizer", enabled: boolean) {

    if (disabled || !store) return;
    void store.update({ ball_stats: { [key]: enabled } });

  }

  function set_color(key: ball_stat_key, color: string) {

    if (disabled || !store) return;
    store.queue_slider({ ball_stats: { [key + "_color"]: color } });

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="ball-stats" data-layout="grouped-rows">
      <AnimatePresence>
        {notice && <__Notice description={notice} on_close={hide_notice} title="Ball Stats settings unavailable" tone="warning" />}
      </AnimatePresence>
      <__SettingsGroup label="Ball Stats">
        <__Card>
          {__items.map(({ key, label }) => (

            <__Row key={key} label={label}>
              <div className="flex items-center gap-2">
                <__ColorPicker disabled={disabled} label={label + " color"} on_change={(color) => set_color(key, color)} swatch_only value={stat_color(values, key)} />
                <__Toggle checked={values[key]} disabled={disabled} label={label + " enabled"} on_change={(enabled) => set_enabled(key, enabled)} />
              </div>
            </__Row>

          ))}
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Diagnostics">
        <__Card>
          <__Row label="Parry Visualizer">
            <__Toggle checked={values.parry_visualizer ?? false} disabled={disabled} label="Parry Visualizer enabled" on_change={(enabled) => set_enabled("parry_visualizer", enabled)} />
          </__Row>
          <__Row label="Debug Target">
            <__Toggle checked={values.debug_target ?? false} disabled={disabled} label="Debug Target enabled" on_change={(enabled) => set_enabled("debug_target", enabled)} />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
