import { motion } from "motion/react";
import { useEffect, useState } from "react";

import { __Slider } from "../../../components/controls/__slider";
import { __Toggle } from "../../../components/controls/__toggle";
import { listen_fastflags_state } from "../../../lib/__api";
import type { fastflag_settings, fastflag_state_dto, settings_patch } from "../../../lib/__types";

interface __fastflags_panel_props {
  patch: (patch: settings_patch) => void;
  settings: fastflag_settings;
}

type __preset_key = "fps_boost" | "gray_sky" | "force_region" | "lag_ball" | "disable_shadows" | "hide_gui" | "ping_boost" | "low_quality" | "display_roblox_fps" | "fps_ping_boost_streamable";

const __presets: readonly { key: __preset_key; label: string }[] = [

  { key: "fps_boost", label: "FPS Boost" },
  { key: "gray_sky", label: "Gray Sky" },
  { key: "force_region", label: "Force Region" },
  { key: "lag_ball", label: "Lag Ball" },
  { key: "disable_shadows", label: "Disable Shadows" },
  { key: "hide_gui", label: "Hide GUI" },
  { key: "ping_boost", label: "Ping Boost" },
  { key: "low_quality", label: "Low Quality" },
  { key: "display_roblox_fps", label: "Display Roblox FPS" },
  { key: "fps_ping_boost_streamable", label: "FPS + Ping Boost Streamable" },

] as const;

const __styles = {

  __canvas: "relative size-full overflow-hidden",
  __content: "size-full overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
  __group: "overflow-hidden rounded-[15px] border border-white/[0.055] bg-[#242526] shadow-[0_9px_24px_rgba(0,0,0,0.14),inset_0_1px_rgba(255,255,255,0.022)]",
  __heading: "text-[28px] font-medium leading-[34px] tracking-[-0.035em] text-[#f0f0f1]",
  __inner: "mx-auto flex min-h-full w-[82%] max-w-[760px] flex-col pb-10 pt-10 max-[850px]:w-[90%]",
  __section: "relative mt-8",
  __section_title: "mb-2 px-3 text-[12px] font-semibold leading-4 text-[#898b8f]",

} as const;

/**begin __fastflags_panel */
export function __FastFlagsPanel({ patch, settings }: __fastflags_panel_props) {

  const [runtime, set_runtime] = useState<fastflag_state_dto | null>(null);

  useEffect(() => {

    let active = true;
    let stop: (() => void) | undefined;

    void listen_fastflags_state((state) => {

      if (active) set_runtime(state);

    }).then((unlisten) => {

      if (active) stop = unlisten;
      else unlisten();

    });

    return () => {

      active = false;
      stop?.();

    };

  }, []);

  const supported = runtime?.live_supported === true;

  return (

    <div className={__styles.__canvas}>
      <div className={__styles.__content}>
        <motion.div animate={{ opacity: 1, y: 0 }} className={__styles.__inner} initial={{ opacity: 0, y: 5 }} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
          <div className="flex items-end justify-between gap-4">
            <h1 className={__styles.__heading}>FastFlags</h1>
            <span className="rounded-full border border-white/[0.07] bg-white/[0.035] px-2.5 py-1 text-[10px] font-semibold text-[#999b9e]">{runtime?.status || "waiting"}</span>
          </div>

          <div className={`mt-5 rounded-[13px] border px-3.5 py-3 text-[11px] leading-[1.5] ${supported ? "border-emerald-400/15 bg-emerald-400/[0.055] text-emerald-200" : "border-amber-400/15 bg-amber-400/[0.055] text-amber-200"}`}>
            {supported ? "The current build has a verified live locator and rollback path." : `Live presets are locked because the locator is not verified for ${runtime?.target_version || "the current target"}. Assets and edge logic are loaded; applied state is never faked.`}
          </div>

          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Blade Ball Presets</h2>
            <div className={__styles.__group}>
              <__Toggle checked={settings.continuously_set_fastflags} label="Continuously Set FastFlags" note="Reapply enabled presets every five seconds after verified read-back writes." on_change={(continuously_set_fastflags) => patch({ fastflags: { continuously_set_fastflags } })} />
              <__Slider label="Disable Shadows Value" max={21} min={0} on_change={(disable_shadows_value) => patch({ fastflags: { disable_shadows_value } })} value={settings.disable_shadows_value} />
              <__Slider label="Low Quality Value" max={255} min={0} on_change={(low_quality_value) => patch({ fastflags: { low_quality_value } })} value={settings.low_quality_value} />
              {__presets.map((preset) => (

                <__Toggle
                  checked={settings[preset.key]}
                  disabled={!supported}
                  key={preset.key}
                  label={preset.label}
                  note="Apply on enable; restore and reapply remaining presets on disable."
                  on_change={(enabled) => patch({ fastflags: { [preset.key]: enabled } })}
                />

              ))}
            </div>
          </section>

          {runtime?.last_error ? <p className="mt-4 rounded-[12px] border border-amber-400/15 bg-amber-400/[0.055] px-3 py-2 text-[11px] text-amber-200">{runtime.last_error}</p> : null}
        </motion.div>
      </div>
    </div>

  );

}
