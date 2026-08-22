import { motion } from "motion/react";
import type { ReactNode } from "react";
import { useState } from "react";

import { __FeatureControl, type feature_mode } from "./__feature_control";

interface __combat_feature_panel_props {
  ability_detections?: ReactNode;
  common_configuration?: ReactNode;
  configuration?: ReactNode;
  configuration_title?: string;
  description: string;
  enabled: boolean;
  heading: string;
  keybind: number;
  label: string;
  mode: feature_mode;
  notify: boolean;
  on_enabled_change: (enabled: boolean) => void;
  on_keybind_change: (keybind: number) => void;
  on_mode_change: (mode: feature_mode) => void;
  on_notify_change: (notify: boolean) => void;
}

const __styles = {

  __canvas: "size-full overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
  __group: "overflow-hidden rounded-[15px] border border-white/[0.055] bg-[#242526] shadow-[0_9px_24px_rgba(0,0,0,0.14),inset_0_1px_rgba(255,255,255,0.022)] [&>*+*]:border-t [&>*+*]:border-[#191a1b]",
  __heading: "text-[28px] font-medium leading-[34px] tracking-[-0.035em] text-[#f0f0f1]",
  __inner: "mx-auto flex min-h-full w-[82%] max-w-[760px] flex-col pb-10 pt-10 max-[850px]:w-[90%]",
  __section: "relative mt-8",
  __section_title: "mb-2 px-3 text-[12px] font-semibold leading-4 text-[#898b8f]",
  __tab: "relative rounded-[8px] px-3 py-1.5 text-[11px] font-semibold outline-none",
  __tabs: "mt-5 flex w-fit gap-1 rounded-[11px] border border-white/[0.055] bg-[#202122] p-1",
  __subtitle: "mt-1 text-[12px] leading-5 text-[#87898c]",

} as const;

/**begin __combat_feature_panel */
export function __CombatFeaturePanel({ ability_detections, common_configuration, configuration, configuration_title = "Settings", description, enabled, heading, keybind, label, mode, notify, on_enabled_change, on_keybind_change, on_mode_change, on_notify_change }: __combat_feature_panel_props) {

  const [tab, set_tab] = useState<"common" | "settings" | "abilities">("common");
  const tabs = [

    { label: "Common", value: "common" as const },
    ...(ability_detections ? [{ label: "Ability Detections", value: "abilities" as const }] : []),
    ...(configuration ? [{ label: "Settings", value: "settings" as const }] : []),

  ];

  return (

    <div className={__styles.__canvas}>
      <motion.div animate={{ opacity: 1, y: 0 }} className={__styles.__inner} initial={{ opacity: 0, y: 5 }} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
        <div>
          <h1 className={__styles.__heading}>{heading}</h1>
          <p className={__styles.__subtitle}>{description}</p>
        </div>

        <div className={__styles.__tabs}>
          {tabs.map((item) => (
            <motion.button
              animate={{ backgroundColor: tab === item.value ? "#343638" : "rgba(0,0,0,0)", color: tab === item.value ? "#f0f0f1" : "#8d8f93" }}
              aria-label={`${item.label} feature tab`}
              className={__styles.__tab}
              key={item.value}
              onClick={() => set_tab(item.value)}
              transition={{ duration: 0.14, ease: [0.4, 0, 0.2, 1] }}
              type="button"
            >
              {item.label}
            </motion.button>
          ))}
        </div>

        {tab === "common" ? <section className={__styles.__section}>
          <h2 className={__styles.__section_title}>General</h2>
          <div className={`${__styles.__group} !overflow-visible`}>
            <__FeatureControl
              checked={enabled}
              description={description}
              keybind={keybind}
              label={label}
              mode={mode}
              notify={notify}
              on_change={on_enabled_change}
              on_keybind_change={on_keybind_change}
              on_mode_change={on_mode_change}
              on_notify_change={on_notify_change}
            />
            {common_configuration}
          </div>
        </section> : null}

        {tab === "settings" && configuration ? (
          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>{configuration_title}</h2>
            <div className={`${__styles.__group} !overflow-visible`}>{configuration}</div>
          </section>
        ) : null}

        {tab === "abilities" && ability_detections ? (
          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Ability Detections</h2>
            <div className={`${__styles.__group} !overflow-visible`}>{ability_detections}</div>
          </section>
        ) : null}

      </motion.div>
    </div>

  );

}
