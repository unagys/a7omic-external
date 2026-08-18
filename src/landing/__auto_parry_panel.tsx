import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";

import { __FeatureControl, type feature_mode } from "../components/__feature_control";
import { __RangeSlider } from "../components/__range_slider";
import { __Select, type select_option } from "../components/__select";
import { __Slider } from "../components/__slider";
import { __Toggle } from "../components/__toggle";

interface __notice {
  enabled: boolean;
  id: number;
  label: string;
}

const __parry_types: readonly select_option[] = [

  { label: "Keyboard", value: 0 },
  { label: "Mouse", value: 1 },

] as const;

const __curve_modes: readonly select_option[] = [

  { label: "Random", value: 0 },
  { label: "Accelerated", value: 1 },
  { label: "Backwards", value: 2 },
  { label: "High", value: 3 },

] as const;

const __styles = {

  __canvas: "relative size-full overflow-hidden",
  __content: "size-full overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
  __group: "overflow-hidden rounded-[15px] border border-white/[0.055] bg-[#242526] shadow-[0_9px_24px_rgba(0,0,0,0.14),inset_0_1px_rgba(255,255,255,0.022)] [&>*+*]:border-t [&>*+*]:border-[#191a1b]",
  __heading: "text-[28px] font-medium leading-[34px] tracking-[-0.035em] text-[#f0f0f1]",
  __inner: "mx-auto flex min-h-full w-[82%] max-w-[760px] flex-col pb-10 pt-10 max-[850px]:w-[90%]",
  __notice: "pointer-events-auto flex min-w-[238px] items-center gap-3 rounded-[14px] border border-white/[0.09] bg-[#2a2b2c]/95 px-3.5 py-3 shadow-[0_18px_44px_rgba(0,0,0,0.42),inset_0_1px_rgba(255,255,255,0.045)] backdrop-blur-xl",
  __section: "relative mt-8",
  __section_title: "mb-2 px-3 text-[12px] font-semibold leading-4 text-[#898b8f]",
  __toast_stack: "pointer-events-none absolute right-5 top-5 z-[120]",

} as const;

/**begin __auto_parry_panel */
export function __AutoParryPanel() {

  const [accuracy, set_accuracy]                     = useState(86);
  const [accelerated_y, set_accelerated_y]           = useState(35);
  const [auto_curve, set_auto_curve]                 = useState(false);
  const [auto_curve_keybind, set_auto_curve_key]     = useState(67);
  const [auto_curve_mode, set_auto_curve_mode]       = useState<feature_mode>("hold");
  const [auto_curve_notify, set_auto_curve_notify]   = useState(true);
  const [auto_parry, set_auto_parry]                 = useState(true);
  const [auto_parry_keybind, set_auto_parry_key]     = useState(81);
  const [auto_parry_mode, set_auto_parry_mode]       = useState<feature_mode>("toggle");
  const [auto_parry_notify, set_auto_parry_notify]   = useState(true);
  const [backwards_y, set_backwards_y]               = useState(-25);
  const [camera_sensitivity, set_camera_sensitivity] = useState(1);
  const [curve_angle, set_curve_angle]               = useState(45);
  const [curve_mode, set_curve_mode]                 = useState(0);
  const [dot_protection, set_dot_protection]         = useState(true);
  const [hotkey_mode, set_hotkey_mode]               = useState(false);
  const [humanizer, set_humanizer]                   = useState(false);
  const [humanizer_keybind, set_humanizer_key]       = useState(82);
  const [humanizer_mode, set_humanizer_mode]         = useState<feature_mode>("toggle");
  const [humanizer_notify, set_humanizer_notify]     = useState(true);
  const [notice, set_notice]                         = useState<__notice | null>(null);
  const [parry_range, set_parry_range]               = useState<readonly [number, number]>([78, 94]);
  const [parry_type, set_parry_type]                 = useState(0);
  const notice_id                                    = useRef(0);

  useEffect(() => {

    if (!notice) return;

    const timeout = window.setTimeout(() => set_notice(null), 2600);

    return () => window.clearTimeout(timeout);

  }, [notice]);

  function show_notice(label: string, enabled: boolean) {

    notice_id.current += 1;
    set_notice({ enabled, id: notice_id.current, label });

  }

  function update_auto_parry(enabled: boolean) {

    set_auto_parry(enabled);
    if (auto_parry_notify) show_notice("Auto Parry", enabled);

  }

  function update_humanizer(enabled: boolean) {

    set_humanizer(enabled);
    if (humanizer_notify) show_notice("Randomized Parry Accuracy", enabled);

  }

  function update_auto_curve(enabled: boolean) {

    set_auto_curve(enabled);
    if (auto_curve_notify) show_notice("Auto Curve", enabled);

  }

  return (

    <div className={__styles.__canvas}>
      <div className={__styles.__content}>
        <motion.div animate={{ opacity: 1, y: 0 }} className={__styles.__inner} initial={{ opacity: 0, y: 5 }} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
          <h1 className={__styles.__heading}>Auto Parry</h1>

          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>General</h2>
            <div className={`${__styles.__group} !overflow-visible`}>
              <__FeatureControl
                checked={auto_parry}
                description="Automatically parries incoming ball attacks."
                keybind={auto_parry_keybind}
                label="Auto Parry"
                mode={auto_parry_mode}
                notify={auto_parry_notify}
                on_change={update_auto_parry}
                on_keybind_change={set_auto_parry_key}
                on_mode_change={set_auto_parry_mode}
                on_notify_change={set_auto_parry_notify}
              />
              <__Select label="Parry Type" note="Choose the input method used to send a parry." on_change={set_parry_type} options={__parry_types} value={parry_type} />
            </div>
          </section>

          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Configuration</h2>
            <div className={__styles.__group}>
              <__Slider label="Parry Accuracy" max={100} min={0} on_change={set_accuracy} suffix="%" value={accuracy} />
              <__Toggle checked={dot_protection} label="Dot Protection" note="Detects curved ball paths before committing to a parry." on_change={set_dot_protection} />
            </div>
          </section>

          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Humanizer</h2>
            <div className={`${__styles.__group} !overflow-visible`}>
              <__FeatureControl
                checked={humanizer}
                description="Randomizes each parry within the configured accuracy range."
                keybind={humanizer_keybind}
                label="Randomized Parry Accuracy"
                mode={humanizer_mode}
                notify={humanizer_notify}
                on_change={update_humanizer}
                on_keybind_change={set_humanizer_key}
                on_mode_change={set_humanizer_mode}
                on_notify_change={set_humanizer_notify}
              />
              <__RangeSlider label="Parry Accuracy Range" max={100} min={0} on_change={set_parry_range} suffix="%" value={parry_range} />
            </div>
          </section>

          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Auto Curve</h2>
            <div className={`${__styles.__group} !overflow-visible`}>
              <__FeatureControl
                checked={auto_curve}
                keybind={auto_curve_keybind}
                label="Auto Curve"
                mode={auto_curve_mode}
                notify={auto_curve_notify}
                on_change={update_auto_curve}
                on_keybind_change={set_auto_curve_key}
                on_mode_change={set_auto_curve_mode}
                on_notify_change={set_auto_curve_notify}
              />
              <__Slider label="Roblox Camera Sensitivity" max={10} min={0.1} on_change={set_camera_sensitivity} step={0.1} suffix="x" value={camera_sensitivity} />
              <__Select label="Mode" on_change={set_curve_mode} options={__curve_modes} value={curve_mode} />
              <__Toggle checked={hotkey_mode} label="Hotkey Mode" note="Only curve while the configured hotkey is active." on_change={set_hotkey_mode} />
              <__Slider label="Customize Curve Angle" max={180} min={-180} on_change={set_curve_angle} suffix="°" value={curve_angle} />
              <__Slider label="Backwards Curve Y Level" max={100} min={-100} on_change={set_backwards_y} suffix="%" value={backwards_y} />
              <__Slider label="Accelerated Curve Y Level" max={100} min={-100} on_change={set_accelerated_y} suffix="%" value={accelerated_y} />
            </div>
          </section>
        </motion.div>
      </div>

      <div aria-live="polite" className={__styles.__toast_stack}>
        <AnimatePresence mode="wait">
          {notice ? (
            <motion.div
              animate={{ filter: "blur(0px)", opacity: 1, scale: 1, x: 0 }}
              aria-label={`${notice.label} ${notice.enabled ? "enabled" : "disabled"}`}
              className={__styles.__notice}
              exit={{ filter: "blur(3px)", opacity: 0, scale: 0.97, x: 12 }}
              initial={{ filter: "blur(3px)", opacity: 0, scale: 0.97, x: 12 }}
              key={notice.id}
              role="status"
              transition={{ duration: 0.18, ease: [0.4, 0, 0.2, 1] }}
            >
              <motion.span
                animate={{ backgroundColor: notice.enabled ? "#20c99b" : "#696b6e" }}
                className="size-2.5 rounded-full shadow-[0_0_10px_rgba(32,201,155,0.35)]"
                transition={{ duration: 0.16 }}
              />
              <span className="grid gap-0.5">
                <strong className="text-[12px] font-semibold text-[#f0f0f1]">{notice.label}</strong>
                <span className="text-[11px] text-[#989a9d]">{notice.enabled ? "Enabled" : "Disabled"}</span>
              </span>
            </motion.div>
          ) : null}
        </AnimatePresence>
      </div>
    </div>

  );

}
