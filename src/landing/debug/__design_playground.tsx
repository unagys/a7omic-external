import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";

import { __ConfirmDialog } from "../../components/feedback/__confirm_dialog";
import { __ColorPicker } from "../../components/controls/__color_picker";
import { __Icon } from "../../components/icons/__icon";
import { __Keybind } from "../../components/controls/__keybind";
import { __RangeSlider } from "../../components/controls/__range_slider";
import { __Select, type select_option } from "../../components/controls/__select";
import { __SettingsRow, __SettingsToggle } from "../../components/settings/__settings_row";
import { __Slider } from "../../components/controls/__slider";
import { __Toggle } from "../../components/controls/__toggle";

const __styles = {

  __action: "inline-flex h-8 cursor-pointer items-center justify-center rounded-[9px] border border-white/[0.075] bg-white/[0.04] px-3 text-[11px] font-medium text-[#e5e5e6] shadow-[inset_0_1px_rgba(255,255,255,0.025)]",
  __canvas: "relative size-full overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
  __content: "mx-auto flex min-h-full w-[82%] max-w-[760px] flex-col pb-7 pt-10 max-[850px]:w-[90%]",
  __danger: "inline-flex h-8 cursor-pointer items-center justify-center rounded-[9px] border border-red-300/[0.13] bg-red-500/[0.09] px-3 text-[11px] font-medium text-[#f0aaaa]",
  __footer: "mt-3.5 pb-1 text-[9px] leading-[13px] text-[#64666a]",
  __group: "overflow-hidden rounded-[15px] border border-white/[0.055] bg-[#242526] shadow-[0_9px_24px_rgba(0,0,0,0.14),inset_0_1px_rgba(255,255,255,0.022)] [&>*+*]:border-t [&>*+*]:border-[#191a1b]",
  __heading: "text-[28px] font-medium leading-[34px] tracking-[-0.035em] text-[#f0f0f1]",
  __primary: "inline-flex h-8 cursor-pointer items-center justify-center rounded-[9px] border-0 bg-[#e8e8e8] px-3 text-[11px] font-medium text-[#252628] shadow-[0_2px_8px_rgba(0,0,0,0.18)]",
  __section: "mt-8",
  __section_title: "mb-2 px-3 text-[12px] font-semibold leading-4 text-[#898b8f]",

} as const;

const __select_options: readonly select_option[] = [

  { label: "Balanced", value: 0 },
  { label: "Performance", value: 1 },
  { label: "Quality", value: 2 },

] as const;

/**begin __design_playground */
export function __DesignPlayground() {

  const [dialog_open, set_dialog_open] = useState(false);
  const [color_value, set_color]       = useState("#2FD4B1");
  const [keybind, set_keybind]         = useState(45);
  const [range_value, set_range]       = useState<readonly [number, number]>([24, 76]);
  const [select_value, set_select]     = useState(0);
  const [slider_value, set_slider]     = useState(64);
  const [toggle, set_toggle]           = useState(true);

  return (

    <div className={__styles.__canvas}>
      <motion.div animate={{ opacity: 1, y: 0 }} className={__styles.__content} initial={{ opacity: 0, y: 5 }} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
        <h1 className={__styles.__heading}>Design Playground</h1>

        <section className={__styles.__section}>
          <h2 className={__styles.__section_title}>Settings rows</h2>
          <div className={__styles.__group}>
            <__SettingsRow description="Reusable row with an active state" label="Settings Toggle">
              <__SettingsToggle checked={toggle} label="Playground settings toggle" on_change={set_toggle} />
            </__SettingsRow>
            <__SettingsRow description="A quiet inline action" label="Text Action">
              <motion.button className="inline-flex h-7 cursor-pointer items-center gap-1.5 border-0 bg-transparent px-1 text-[12px] font-medium text-[#d8d9da]" type="button" whileHover={{ color: "#ffffff" }} whileTap={{ scale: 0.97 }}>
                Rescan
                <__Icon class_name="size-3.5" name="mouse_click" />
              </motion.button>
            </__SettingsRow>
          </div>
        </section>

        <section className={__styles.__section}>
          <h2 className={__styles.__section_title}>Action hierarchy</h2>
          <div className={__styles.__group}>
            <__SettingsRow description="Primary, neutral, destructive, and modal actions" label="Actions">
              <span className="flex flex-wrap justify-end gap-2">
                <motion.button className={__styles.__primary} type="button" whileHover={{ backgroundColor: "#f2f2f2" }} whileTap={{ scale: 0.98 }}>Primary</motion.button>
                <motion.button className={__styles.__action} type="button" whileHover={{ backgroundColor: "rgba(255,255,255,0.07)" }} whileTap={{ scale: 0.97 }}>Neutral</motion.button>
                <motion.button className={__styles.__danger} type="button" whileHover={{ color: "#ffc1c1" }} whileTap={{ scale: 0.97 }}>Destructive</motion.button>
                <motion.button className={__styles.__action} onClick={() => set_dialog_open(true)} type="button" whileHover={{ backgroundColor: "rgba(255,255,255,0.07)" }} whileTap={{ scale: 0.97 }}>Open dialog</motion.button>
              </span>
            </__SettingsRow>
          </div>
        </section>

        <section className="relative z-20 mt-8">
          <h2 className={__styles.__section_title}>Form controls</h2>
          <div className={`${__styles.__group} !overflow-visible`}>
            <__Toggle checked={toggle} label="Standard Toggle" note="Compact preference control with supporting copy" on_change={set_toggle} />
            <__Select label="Select" on_change={set_select} options={__select_options} value={select_value} />
            <__ColorPicker label="Color Picker" on_change={set_color} value={color_value} />
            <__Slider label="Slider" max={100} min={0} on_change={set_slider} suffix="%" value={slider_value} />
            <__RangeSlider label="Range Slider" max={100} min={0} on_change={set_range} suffix="%" value={range_value} />
            <__Keybind label="Keybind" on_change={set_keybind} value={keybind} />
          </div>
        </section>

        <footer className={__styles.__footer}>Shared Atomic controls stay live on this page.</footer>
      </motion.div>

      <AnimatePresence>
        {dialog_open ? (
          <__ConfirmDialog
            confirm_label="Confirm"
            description="This preview verifies the reusable dialog, backdrop, focus, and app-window containment."
            on_cancel={() => set_dialog_open(false)}
            on_confirm={() => set_dialog_open(false)}
            title="Dialog preview"
          />
        ) : null}
      </AnimatePresence>
    </div>

  );

}
