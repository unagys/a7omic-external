import { motion } from "motion/react";

import { __ColorPicker } from "../../../components/controls/__color_picker";
import { __Toggle } from "../../../components/controls/__toggle";
import type { ball_stats_settings, settings_patch } from "../../../lib/__types";

const __styles = {

  __canvas: "relative size-full overflow-hidden",
  __content: "size-full overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
  __group: "overflow-hidden rounded-[15px] border border-white/[0.055] bg-[#242526] shadow-[0_9px_24px_rgba(0,0,0,0.14),inset_0_1px_rgba(255,255,255,0.022)] [&>*+*]:border-t [&>*+*]:border-[#191a1b]",
  __heading: "text-[28px] font-medium leading-[34px] tracking-[-0.035em] text-[#f0f0f1]",
  __inner: "mx-auto flex min-h-full w-[82%] max-w-[760px] flex-col pb-10 pt-10 max-[850px]:w-[90%]",
  __section: "relative mt-8",
  __section_title: "mb-2 px-3 text-[12px] font-semibold leading-4 text-[#898b8f]",

} as const;

interface __panel_props {
  patch: (patch: settings_patch) => void;
  settings: ball_stats_settings;
}

/**begin __ball_stats_panel */
export function __BallStatsPanel({ patch, settings }: __panel_props) {

  return (

    <div className={__styles.__canvas}>
      <div className={__styles.__content}>
        <motion.div animate={{ opacity: 1, y: 0 }} className={__styles.__inner} initial={{ opacity: 0, y: 5 }} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
          <h1 className={__styles.__heading}>Ball Stats</h1>

          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Overlay</h2>
            <div className={__styles.__group}>
              <__Toggle accessory={<__ColorPicker compact label="Targeting color" on_change={(targeting_color) => patch({ ball_stats: { targeting_color } })} value={settings.targeting_color} />} checked={settings.targeting} label="Ball Targeting" on_change={(targeting) => patch({ ball_stats: { targeting } })} />
              <__Toggle accessory={<__ColorPicker compact label="Speed color" on_change={(speed_color) => patch({ ball_stats: { speed_color } })} value={settings.speed_color} />} checked={settings.speed} label="Ball Speed" on_change={(speed) => patch({ ball_stats: { speed } })} />
              <__Toggle accessory={<__ColorPicker compact label="Peak speed color" on_change={(peak_speed_color) => patch({ ball_stats: { peak_speed_color } })} value={settings.peak_speed_color} />} checked={settings.peak_speed} label="Ball Peak Speed" on_change={(peak_speed) => patch({ ball_stats: { peak_speed } })} />
              <__Toggle accessory={<__ColorPicker compact label="Distance color" on_change={(distance_color) => patch({ ball_stats: { distance_color } })} value={settings.distance_color} />} checked={settings.distance} label="Ball Distance" on_change={(distance) => patch({ ball_stats: { distance } })} />
              <__Toggle accessory={<__ColorPicker compact label="Dot color" on_change={(dot_color) => patch({ ball_stats: { dot_color } })} value={settings.dot_color} />} checked={settings.dot} label="Ball Dot" on_change={(dot) => patch({ ball_stats: { dot } })} />
              <__Toggle accessory={<__ColorPicker compact label="Curve check color" on_change={(curve_check_color) => patch({ ball_stats: { curve_check_color } })} value={settings.curve_check_color} />} checked={settings.curve_check} label="Ball Curve Check" on_change={(curve_check) => patch({ ball_stats: { curve_check } })} />
            </div>
          </section>
        </motion.div>
      </div>
    </div>

  );

}
