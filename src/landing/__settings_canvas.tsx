import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";

import __account_avatar from "../assets/__account_avatar.jpeg";
import { __ConfirmDialog } from "../components/__confirm_dialog";
import { __Icon } from "../components/__icon";
import { __Keybind } from "../components/__keybind";
import { __SettingsRow, __SettingsToggle } from "../components/__settings_row";

interface __settings_canvas_props {
  on_sign_out: () => void;
}

const __styles = {

  __account: "flex min-h-[56px] items-center gap-2.5 rounded-[14px] border border-white/[0.055] bg-[#262728] px-3 shadow-[0_10px_26px_rgba(0,0,0,0.16),inset_0_1px_rgba(255,255,255,0.025)]",
  __account_avatar: "size-[34px] shrink-0 rounded-[10px] border border-white/[0.1] object-cover object-center",
  __account_copy: "grid min-w-0 flex-1 gap-1 leading-none",
  __button: "inline-flex h-7 shrink-0 cursor-pointer items-center justify-center rounded-[8px] border border-white/[0.075] bg-white/[0.035] px-2 text-[12px] font-medium text-[#e3e3e4] shadow-[inset_0_1px_rgba(255,255,255,0.025)]",
  __canvas: "relative size-full overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
  __content: "mx-auto flex min-h-full w-[82%] max-w-[760px] flex-col pb-7 pt-10 max-[850px]:w-[90%]",
  __danger_button: "inline-flex h-7 shrink-0 cursor-pointer items-center justify-center gap-1.5 border-0 bg-transparent px-1 text-[12px] font-medium text-[#f1a7a7]",
  __footer: "mt-3.5 pb-1 text-[9px] leading-[13px] text-[#64666a] [&_a]:text-[#3f91a7] [&_a]:underline-offset-2 hover:[&_a]:underline",
  __group: "overflow-hidden rounded-[15px] border border-white/[0.055] bg-[#242526] shadow-[0_9px_24px_rgba(0,0,0,0.14),inset_0_1px_rgba(255,255,255,0.022)] [&>*+*]:border-t [&>*+*]:border-[#191a1b]",
  __heading: "text-[28px] font-medium leading-[34px] tracking-[-0.035em] text-[#f0f0f1]",
  __primary_button: "inline-flex h-8 shrink-0 cursor-pointer items-center justify-center rounded-[9px] border-0 bg-[#e8e8e8] px-3 text-[11px] font-medium text-[#252628] shadow-[0_2px_8px_rgba(0,0,0,0.18)]",
  __section: "mt-8",
  __section_title: "mb-2 px-3 text-[12px] font-semibold leading-4 text-[#898b8f]",
  __text_button: "inline-flex h-7 shrink-0 cursor-pointer items-center justify-center gap-1.5 border-0 bg-transparent px-1 text-[12px] font-medium text-[#d8d9da]",

} as const;

/**begin __settings_canvas */
export function __SettingsCanvas({ on_sign_out }: __settings_canvas_props) {

  const [display_fps, set_display_fps]         = useState(false);
  const [display_ping, set_display_ping]       = useState(false);
  const [menu_key, set_menu_key]               = useState(45);
  const [staff_detector, set_staff_detector]   = useState(false);
  const [streamproof, set_streamproof]         = useState(true);
  const [warning_open, set_warning_open]       = useState(false);

  const handle_streamproof = (checked: boolean) => {

    if (!checked) {
      set_warning_open(true);
      return;
    }

    set_streamproof(true);

  };

  const disable_streamproof = () => {

    set_streamproof(false);
    set_warning_open(false);

  };

  return (

    <div className={__styles.__canvas}>
      <motion.div animate={{ opacity: 1, y: 0 }} className={__styles.__content} initial={{ opacity: 0, y: 5 }} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
        <h1 className={__styles.__heading}>Settings</h1>

        <div className="mt-3.5">
          <div className={__styles.__account}>
            <img alt="Profile avatar" className={__styles.__account_avatar} draggable={false} src={__account_avatar} />
            <span className={__styles.__account_copy}>
              <strong className="truncate text-[13px] font-semibold text-[#e9e9ea]">{"{Display_Name}"}</strong>
              <span className="truncate text-[11px] text-[#888a8e]">Expire until...</span>
            </span>
            <motion.button className={__styles.__button} onClick={on_sign_out} type="button" whileHover={{ backgroundColor: "rgba(255,255,255,0.065)" }} whileTap={{ scale: 0.97 }}>Sign out</motion.button>
          </div>
        </div>

        <section className={__styles.__section}>
          <h2 className={__styles.__section_title}>General</h2>
          <div className={__styles.__group}>
            <__SettingsRow description="Hide Atomic from supported capture methods" label="Streamproof">
              <__SettingsToggle checked={streamproof} label="Streamproof" on_change={handle_streamproof} />
            </__SettingsRow>
            <__Keybind label="Menu Key" on_change={set_menu_key} value={menu_key} />
            <__SettingsRow description="Scan for a compatible game process" label="Rescan Game">
              <motion.button className={__styles.__text_button} type="button" whileHover={{ color: "#ffffff" }} whileTap={{ scale: 0.97 }}>
                Rescan
                <__Icon class_name="size-3.5 opacity-70" name="mouse_click" />
              </motion.button>
            </__SettingsRow>
            <__SettingsRow description="Detach Atomic from the current game" label="Exit (Eject)">
              <motion.button className={__styles.__danger_button} type="button" whileHover={{ color: "#ffc1c1" }} whileTap={{ scale: 0.97 }}>Eject</motion.button>
            </__SettingsRow>
          </div>
        </section>

        <section className={__styles.__section}>
          <h2 className={__styles.__section_title}>Menu</h2>
          <div className={__styles.__group}>
            <__SettingsRow description="Show the current frame rate" label="Display FPS">
              <__SettingsToggle checked={display_fps} label="Display FPS" on_change={set_display_fps} />
            </__SettingsRow>
            <__SettingsRow description="Show current network latency" label="Display Ping">
              <__SettingsToggle checked={display_ping} label="Display Ping" on_change={set_display_ping} />
            </__SettingsRow>
            <__SettingsRow description="Warn when a staff member is detected" label="Staff Detector">
              <__SettingsToggle checked={staff_detector} label="Staff Detector" on_change={set_staff_detector} />
            </__SettingsRow>
          </div>
        </section>

        <section className={__styles.__section}>
          <h2 className={__styles.__section_title}>About Atomic</h2>
          <div className={__styles.__group}>
            <__SettingsRow description="Current version is v1.4.2. Atomic is up to date." label="Current Version">
              <motion.button className={__styles.__primary_button} type="button" whileHover={{ backgroundColor: "#f2f2f2" }} whileTap={{ scale: 0.98 }}>
                Check for updates
              </motion.button>
            </__SettingsRow>
            <__SettingsRow description="Detected version appears while Roblox is running." label="Current Roblox Version">
              <span className="sr-only">Waiting for Roblox</span>
            </__SettingsRow>
            <__SettingsRow description="Current version is v1.4.2.130. Running normally." label="Background service">
              <span className="sr-only">Running normally</span>
            </__SettingsRow>
          </div>
        </section>

        <footer className={__styles.__footer}>
          <p>Copyright © 2026 Atomic LancarJaya</p>
          <p>Made with love by 7Kim</p>
        </footer>
      </motion.div>
      <AnimatePresence>
        {warning_open ? (
          <__ConfirmDialog
            confirm_label="Turn off"
            description="Atomic may appear in screenshots and screen recordings while Streamproof is disabled."
            on_cancel={() => set_warning_open(false)}
            on_confirm={disable_streamproof}
            title="Turn off Streamproof?"
          />
        ) : null}
      </AnimatePresence>
    </div>

  );

}
