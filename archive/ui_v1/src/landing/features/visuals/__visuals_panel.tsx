import { motion } from "motion/react";

import { __ColorPicker } from "../../../components/controls/__color_picker";
import { __FeatureControl } from "../../../components/settings/__feature_control";
import { __Select, type select_option } from "../../../components/controls/__select";
import { __Toggle } from "../../../components/controls/__toggle";
import type { app_settings, settings_patch } from "../../../lib/__types";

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
  settings: app_settings;
}

const __layouts: readonly select_option[] = [

  { label: "Combined", value: 0 },
  { label: "External 2", value: 1 },

] as const;

/**begin __visuals_panel */
export function __VisualsPanel({ patch, settings }: __panel_props) {

  const esp = settings.esp;

  return (

    <div className={__styles.__canvas}>
      <div className={__styles.__content}>
        <motion.div animate={{ opacity: 1, y: 0 }} className={__styles.__inner} initial={{ opacity: 0, y: 5 }} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
          <h1 className={__styles.__heading}>ESP</h1>

          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Players</h2>
            <div className={`${__styles.__group} !overflow-visible`}>
              <__Toggle checked={esp.enabled} label="Enable ESP" on_change={(enabled) => patch({ esp: { enabled } })} />
              <__Select label="Label Layout" note="External 2 stacks 15 px outlined labels and falls back to equipped Tool or [DEAD]." on_change={(value) => patch({ esp: { layout: value === 0 ? "combined" : "external_2" } })} options={__layouts} value={esp.layout === "combined" ? 0 : 1} />
              <__Toggle accessory={<__ColorPicker compact label="Names color" on_change={(names_color) => patch({ esp: { names_color } })} value={esp.names_color} />} checked={esp.names} label="Names" on_change={(names) => patch({ esp: { names } })} />
              <__FeatureControl
                accessory={<__ColorPicker compact label="Ability ESP color" on_change={(ability_esp_color) => patch({ esp: { ability_esp_color } })} value={esp.ability_esp_color} />}
                checked={esp.ability_esp}
                description="Show the equipped ability above each character."
                keybind={esp.ability_esp_keybind}
                label="Ability ESP"
                mode={esp.ability_esp_mode}
                notify={esp.ability_esp_notify}
                on_change={(ability_esp) => patch({ esp: { ability_esp } })}
                on_keybind_change={(ability_esp_keybind) => patch({ esp: { ability_esp_keybind } })}
                on_mode_change={(ability_esp_mode) => patch({ esp: { ability_esp_mode } })}
                on_notify_change={(ability_esp_notify) => patch({ esp: { ability_esp_notify } })}
              />
              <__Toggle accessory={<__ColorPicker compact label="Distance color" on_change={(distance_color) => patch({ esp: { distance_color } })} value={esp.distance_color} />} checked={esp.distance} label="Distance" on_change={(distance) => patch({ esp: { distance } })} />
            </div>
          </section>
        </motion.div>
      </div>
    </div>

  );

}
