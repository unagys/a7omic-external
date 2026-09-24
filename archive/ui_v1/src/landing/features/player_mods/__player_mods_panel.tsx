import { motion } from "motion/react";
import { useEffect, useState } from "react";

import { __Slider } from "../../../components/controls/__slider";
import { __Toggle } from "../../../components/controls/__toggle";
import { listen_player_mods_state } from "../../../lib/__api";
import type { player_mods_settings, player_mods_state_dto, settings_patch } from "../../../lib/__types";

interface __player_mods_panel_props {
  patch: (patch: settings_patch) => void;
  settings: player_mods_settings;
}

const __styles = {

  __canvas: "relative size-full overflow-hidden",
  __content: "size-full overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
  __group: "overflow-hidden rounded-[15px] border border-white/[0.055] bg-[#242526] shadow-[0_9px_24px_rgba(0,0,0,0.14),inset_0_1px_rgba(255,255,255,0.022)]",
  __heading: "text-[28px] font-medium leading-[34px] tracking-[-0.035em] text-[#f0f0f1]",
  __inner: "mx-auto flex min-h-full w-[82%] max-w-[760px] flex-col pb-10 pt-10 max-[850px]:w-[90%]",
  __section: "relative mt-8",
  __section_title: "mb-2 px-3 text-[12px] font-semibold leading-4 text-[#898b8f]",

} as const;

/**begin __player_mods_panel */
export function __PlayerModsPanel({ patch, settings }: __player_mods_panel_props) {

  const [runtime, set_runtime] = useState<player_mods_state_dto | null>(null);
  const failed                 = runtime?.status.endsWith("error") === true;

  useEffect(() => {

    let active = true;
    let stop: (() => void) | undefined;

    void listen_player_mods_state((state) => {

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

  return (

    <div className={__styles.__canvas}>
      <div className={__styles.__content}>
        <motion.div animate={{ opacity: 1, y: 0 }} className={__styles.__inner} initial={{ opacity: 0, y: 5 }} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
          <div className="flex items-end justify-between gap-4">
            <h1 className={__styles.__heading}>Player Mods</h1>
            <span className={`rounded-full border px-2.5 py-1 text-[10px] font-semibold ${failed ? "border-red-400/20 bg-red-400/[0.08] text-red-300" : "border-white/[0.07] bg-white/[0.035] text-[#999b9e]"}`}>{runtime?.status || "idle"}</span>
          </div>

          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Movement</h2>
            <div className={__styles.__group}>
              <__Toggle checked={settings.walkspeed_enabled} label="Walkspeed" note="Restores 32 when disabled." on_change={(walkspeed_enabled) => patch({ player_mods: { walkspeed_enabled } })} />
              <__Slider label="Walkspeed Value" max={500} min={0} on_change={(walkspeed) => patch({ player_mods: { walkspeed } })} value={settings.walkspeed} />
              <__Toggle checked={settings.jump_power_enabled} label="Jump Power" note="Restores 50 when disabled." on_change={(jump_power_enabled) => patch({ player_mods: { jump_power_enabled } })} />
              <__Slider label="Jump Power Value" max={500} min={0} on_change={(jump_power) => patch({ player_mods: { jump_power } })} value={settings.jump_power} />
              <__Toggle checked={settings.fly_enabled} label="Fly" note="WASD, Space to rise, Shift to descend." on_change={(fly_enabled) => patch({ player_mods: { fly_enabled } })} />
              <__Slider label="Fly Speed" max={500} min={1} on_change={(fly_speed) => patch({ player_mods: { fly_speed } })} value={settings.fly_speed} />
            </div>
          </section>

          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Character</h2>
            <div className={__styles.__group}>
              <__Toggle checked={settings.noclip_enabled} label="Noclip" note="Captures and restores each part's original collision flags." on_change={(noclip_enabled) => patch({ player_mods: { noclip_enabled } })} />
              <__Toggle checked={settings.spinbot_enabled} label="Spinbot" note="Rotates from the cached initial basis while preserving position." on_change={(spinbot_enabled) => patch({ player_mods: { spinbot_enabled } })} />
              <__Slider label="Spin Speed" max={50} min={-50} on_change={(spinbot_speed) => patch({ player_mods: { spinbot_speed } })} step={0.1} suffix=" rad/s" value={settings.spinbot_speed} />
            </div>
          </section>

          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Camera</h2>
            <div className={__styles.__group}>
              <__Toggle checked={settings.camera_fov_enabled} label="Camera FOV" note="Writes radians and restores 70 degrees." on_change={(camera_fov_enabled) => patch({ player_mods: { camera_fov_enabled } })} />
              <__Slider label="FOV" max={120} min={1} on_change={(camera_fov_degrees) => patch({ player_mods: { camera_fov_degrees } })} suffix="°" value={settings.camera_fov_degrees} />
            </div>
          </section>

          {runtime?.last_error ? <p className="mt-4 rounded-[12px] border border-red-400/15 bg-red-400/[0.055] px-3 py-2 text-[11px] text-red-300">{runtime.last_error}</p> : null}
        </motion.div>
      </div>
    </div>

  );

}
