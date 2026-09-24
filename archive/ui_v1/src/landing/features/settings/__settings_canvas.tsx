import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";

import __account_avatar from "../../../assets/images/__account_avatar.jpeg";
import { __ConfirmDialog } from "../../../components/feedback/__confirm_dialog";
import { __FeatureControl } from "../../../components/settings/__feature_control";
import { __Icon } from "../../../components/icons/__icon";
import { __SettingsRow, __SettingsToggle } from "../../../components/settings/__settings_row";
import { eject_game, rescan_game, select_game_profile } from "../../../lib/__api";
import type { deep_partial, game_profile, misc_settings, profile_status, streamproof_status } from "../../../lib/__types";

type __settings_tab = "menu" | "game" | "miscellaneous";

interface __settings_canvas_props {
  on_change: (patch: deep_partial<misc_settings>) => void;
  on_return_to_selector: () => void;
  on_sign_out: () => void;
  profile: game_profile | null;
  profile_error: string | null;
  profile_status: profile_status;
  settings: misc_settings;
  streamproof_status: streamproof_status;
  target_version: string | null;
}

const __tabs: readonly { id: __settings_tab; label: string }[] = [

  { id: "menu", label: "Menu" },
  { id: "game", label: "Game" },
  { id: "miscellaneous", label: "Miscellaneous" },

] as const;

const __styles = {

  __account: "flex min-h-[56px] items-center gap-2.5 rounded-[14px] border border-white/[0.055] bg-[#262728] px-3 shadow-[0_10px_26px_rgba(0,0,0,0.16),inset_0_1px_rgba(255,255,255,0.025)]",
  __account_avatar: "size-[34px] shrink-0 rounded-[10px] border border-white/[0.1] object-cover object-center",
  __account_copy: "grid min-w-0 flex-1 gap-1 leading-none",
  __button: "inline-flex h-7 shrink-0 cursor-pointer items-center justify-center rounded-[8px] border border-white/[0.075] bg-white/[0.035] px-2 text-[12px] font-medium text-[#e3e3e4] shadow-[inset_0_1px_rgba(255,255,255,0.025)]",
  __canvas: "relative size-full overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
  __content: "mx-auto flex min-h-full w-[82%] max-w-[760px] flex-col pb-7 pt-10 max-[850px]:w-[90%]",
  __danger_button: "inline-flex h-7 shrink-0 cursor-pointer items-center justify-center gap-1.5 border-0 bg-transparent px-1 text-[12px] font-medium text-[#f1a7a7] disabled:cursor-wait disabled:opacity-50",
  __footer: "mt-3.5 pb-1 text-[9px] leading-[13px] text-[#64666a]",
  __group: "overflow-hidden rounded-[15px] border border-white/[0.055] bg-[#242526] shadow-[0_9px_24px_rgba(0,0,0,0.14),inset_0_1px_rgba(255,255,255,0.022)] [&>*+*]:border-t [&>*+*]:border-[#191a1b]",
  __heading: "text-[28px] font-medium leading-[34px] tracking-[-0.035em] text-[#f0f0f1]",
  __section: "mt-8",
  __section_title: "mb-2 px-3 text-[12px] font-semibold leading-4 text-[#898b8f]",
  __tab: "relative h-8 cursor-pointer rounded-[9px] border-0 bg-transparent px-3 text-[11px] font-medium",
  __tabs: "relative mt-5 flex w-fit items-center gap-1 rounded-[11px] border border-white/[0.065] bg-[#222324] p-1",
  __text_button: "inline-flex h-7 shrink-0 cursor-pointer items-center justify-center gap-1.5 border-0 bg-transparent px-1 text-[12px] font-medium text-[#d8d9da] disabled:cursor-wait disabled:opacity-50",

} as const;

/**begin __settings_canvas */
export function __SettingsCanvas({ on_change, on_return_to_selector, on_sign_out, profile, profile_error, profile_status, settings, streamproof_status, target_version }: __settings_canvas_props) {

  const [tab, set_tab]                   = useState<__settings_tab>("menu");
  const [warning_open, set_warning_open] = useState(false);
  const [action, set_action]             = useState<"idle" | "rescan" | "return" | "eject">("idle");
  const [action_error, set_action_error] = useState<string | null>(null);
  const streamproof_applied              = settings.stream_proof
    && streamproof_status.menu.requested
    && streamproof_status.menu.applied
    && streamproof_status.overlay.requested
    && streamproof_status.overlay.applied;

  function handle_streamproof(checked: boolean) {

    if (!checked) {
      set_warning_open(true);
      return;
    }
    on_change({ stream_proof: true });

  }

  function disable_streamproof() {

    on_change({ stream_proof: false });
    set_warning_open(false);

  }

  async function run_action(next_action: "rescan" | "return" | "eject") {

    set_action(next_action);
    set_action_error(null);
    try {
      if (next_action === "rescan") await rescan_game();
      else if (next_action === "return") {
        await select_game_profile(null);
        on_return_to_selector();
      } else await eject_game();
    } catch (error) {
      set_action_error(error instanceof Error ? error.message : String(error));
    } finally {
      set_action("idle");
    }

  }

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

        <div aria-label="Settings sections" className={__styles.__tabs} role="tablist">
          {__tabs.map((item) => (
            <motion.button
              animate={{ color: tab === item.id ? "#f1f1f2" : "#8b8d90" }}
              aria-selected={tab === item.id}
              className={__styles.__tab}
              key={item.id}
              onClick={() => set_tab(item.id)}
              role="tab"
              type="button"
              whileTap={{ scale: 0.97 }}
            >
              {tab === item.id ? <motion.span className="absolute inset-0 -z-10 rounded-[8px] bg-white/[0.075]" layoutId="settings_tab" transition={{ duration: 0.18, ease: [0.4, 0, 0.2, 1] }} /> : null}
              {item.label}
            </motion.button>
          ))}
        </div>

        {tab === "menu" ? (
          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Menu</h2>
            <div className={`${__styles.__group} !overflow-visible`}>
              <__SettingsRow description={settings.stream_proof ? streamproof_applied ? "Menu and overlay are excluded from supported capture methods" : "Applying capture exclusion to menu and overlay" : "A7OMIC is visible to capture methods"} label="Streamproof">
                <__SettingsToggle checked={settings.stream_proof} label="Streamproof" on_change={handle_streamproof} />
              </__SettingsRow>
              <__SettingsRow description="Hide the debug console when one exists" label="Stealth Mode">
                <__SettingsToggle checked={settings.stealth_mode} label="Stealth Mode" on_change={(stealth_mode) => on_change({ stealth_mode })} />
              </__SettingsRow>
              <__FeatureControl
                checked={settings.menu_key_enabled}
                description="Open or hold the A7OMIC menu with this key."
                keybind={settings.menu_keybind}
                label="Menu Key"
                mode={settings.menu_key_mode}
                notify={settings.menu_key_notify}
                on_change={(menu_key_enabled) => on_change({ menu_key_enabled })}
                on_keybind_change={(menu_keybind) => on_change({ menu_keybind })}
                on_mode_change={(menu_key_mode) => on_change({ menu_key_mode })}
                on_notify_change={(menu_key_notify) => on_change({ menu_key_notify })}
              />
              <__SettingsRow description="Show the current frame rate" label="Display FPS">
                <__SettingsToggle checked={settings.display_fps} label="Display FPS" on_change={(display_fps) => on_change({ display_fps })} />
              </__SettingsRow>
              <__SettingsRow description="Show current network latency" label="Display Ping">
                <__SettingsToggle checked={settings.display_ping} label="Display Ping" on_change={(display_ping) => on_change({ display_ping })} />
              </__SettingsRow>
            </div>
          </section>
        ) : null}

        {tab === "game" ? (
          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Game</h2>
            <div className={__styles.__group}>
              <__SettingsRow description={profile_error ?? (profile ? `${profile === "blade_ball" ? "Blade Ball" : "Universal"} runtime profile` : "No gameplay profile selected")} label="Active Profile">
                <span className="text-[11px] capitalize text-[#8c8e91]">{profile_status}</span>
              </__SettingsRow>
              <__SettingsRow description="Use the fast attach and recovery polling interval" label="Fast Loading">
                <__SettingsToggle checked={settings.fast_loading} label="Fast Loading" on_change={(fast_loading) => on_change({ fast_loading })} />
              </__SettingsRow>
              <__SettingsRow description="Resume target selection automatically after the current game closes" label="Auto Select Game">
                <__SettingsToggle checked={settings.auto_select_game} label="Auto Select Game" on_change={(auto_select_game) => on_change({ auto_select_game })} />
              </__SettingsRow>
              <__SettingsRow description="Discard the current session and scan for a verified target again" label="Force Rescan">
                <motion.button className={__styles.__text_button} disabled={action !== "idle"} onClick={() => void run_action("rescan")} type="button" whileHover={{ color: "#ffffff" }} whileTap={{ scale: 0.97 }}>
                  {action === "rescan" ? "Scanning..." : "Rescan"}
                  <__Icon class_name="size-3.5 opacity-70" name="mouse_click" />
                </motion.button>
              </__SettingsRow>
              <__SettingsRow description="Detach and wait on the game selection state" label="Return To Game Select">
                <motion.button className={__styles.__danger_button} disabled={action !== "idle"} onClick={() => void run_action("return")} type="button" whileHover={{ color: "#ffc1c1" }} whileTap={{ scale: 0.97 }}>
                  {action === "return" ? "Returning..." : "Return"}
                </motion.button>
              </__SettingsRow>
              <__SettingsRow description={target_version ?? "No verified Roblox target attached"} label="Current Roblox Version">
                <span className="text-[11px] text-[#8c8e91]">{target_version ?? "Waiting"}</span>
              </__SettingsRow>
            </div>
          </section>
        ) : null}

        {tab === "miscellaneous" ? (
          <section className={__styles.__section}>
            <h2 className={__styles.__section_title}>Miscellaneous</h2>
            <div className={__styles.__group}>
              <__SettingsRow description="Enable read-only staff signals when the game exposes them" label="Staff Detector">
                <__SettingsToggle checked={settings.staff_detection} label="Staff Detector" on_change={(staff_detection) => on_change({ staff_detection })} />
              </__SettingsRow>
              <__SettingsRow description="Detach A7OMIC from the current game" label="Exit (Eject)">
                <motion.button className={__styles.__danger_button} disabled={action !== "idle"} onClick={() => void run_action("eject")} type="button" whileHover={{ color: "#ffc1c1" }} whileTap={{ scale: 0.97 }}>Eject</motion.button>
              </__SettingsRow>
            </div>
          </section>
        ) : null}

        {action_error ? <p className="mt-3 px-3 text-[11px] text-[#f2a5a5]" role="alert">{action_error}</p> : null}

        <footer className={__styles.__footer}>
          <p>Copyright © 2026 A7OMIC LancarJaya</p>
          <p>Made with love by 7Kim</p>
        </footer>
      </motion.div>

      <AnimatePresence>
        {warning_open ? (
          <__ConfirmDialog
            confirm_label="Turn off"
            description="A7OMIC may appear in screenshots and screen recordings while Streamproof is disabled."
            on_cancel={() => set_warning_open(false)}
            on_confirm={disable_streamproof}
            title="Turn off Streamproof?"
          />
        ) : null}
      </AnimatePresence>
    </div>

  );

}
