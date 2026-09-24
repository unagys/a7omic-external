import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";

import { __ConfirmDialog } from "../../../components/feedback/__confirm_dialog";
import { __SettingsToggle } from "../../../components/settings/__settings_row";
import { delete_config, list_configs, load_config, save_config, set_config_auto_load } from "../../../lib/__api";
import type { config_entry_dto, game_profile } from "../../../lib/__types";

interface __configs_panel_props {
  profile?: game_profile;
}

const __styles = {

  __action: "h-7 cursor-pointer rounded-[8px] border border-white/[0.07] bg-white/[0.035] px-2.5 text-[11px] font-medium text-[#dfe0e1] disabled:cursor-wait disabled:opacity-45",
  __canvas: "size-full overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
  __danger: "h-7 cursor-pointer border-0 bg-transparent px-1 text-[11px] font-medium text-[#efa4a4] disabled:cursor-wait disabled:opacity-45",
  __empty: "grid min-h-[132px] place-items-center px-5 text-center text-[11px] leading-5 text-[#7e8084]",
  __group: "overflow-hidden rounded-[15px] border border-white/[0.055] bg-[#242526] shadow-[0_9px_24px_rgba(0,0,0,0.14),inset_0_1px_rgba(255,255,255,0.022)] [&>*+*]:border-t [&>*+*]:border-[#191a1b]",
  __heading: "text-[28px] font-medium leading-[34px] tracking-[-0.035em] text-[#f0f0f1]",
  __inner: "mx-auto flex min-h-full w-[82%] max-w-[760px] flex-col pb-10 pt-10 max-[850px]:w-[90%]",
  __input: "h-9 min-w-0 flex-1 rounded-[10px] border border-white/[0.075] bg-[#1d1e1f] px-3 text-[12px] text-[#eeeeef] outline-none placeholder:text-[#67696d] focus:border-[#35d7b3]/45",
  __row: "flex min-h-[64px] items-center justify-between gap-4 px-4 py-2.5",
  __save: "h-9 cursor-pointer rounded-[10px] border-0 bg-[#e7e7e8] px-3.5 text-[11px] font-semibold text-[#252627] disabled:cursor-wait disabled:opacity-45",
  __section: "mt-8",
  __section_title: "mb-2 px-3 text-[12px] font-semibold leading-4 text-[#898b8f]",

} as const;

/**begin __configs_panel */
export function __ConfigsPanel({ profile = "blade_ball" }: __configs_panel_props) {

  const [configs, set_configs]       = useState<config_entry_dto[]>([]);
  const [name, set_name]             = useState("Default");
  const [busy, set_busy]             = useState<string | null>(null);
  const [error, set_error]           = useState<string | null>(null);
  const [delete_name, set_delete_name] = useState<string | null>(null);

  useEffect(() => {

    void refresh_configs();

  }, [profile]);

  async function refresh_configs() {

    try {
      set_configs((await list_configs()).filter((config) => config.profile === profile));
      set_error(null);
    } catch (next_error) {
      set_error(next_error instanceof Error ? next_error.message : String(next_error));
    }

  }

  async function run(label: string, action: () => Promise<void>) {

    set_busy(label);
    set_error(null);
    try {
      await action();
      await refresh_configs();
    } catch (next_error) {
      set_error(next_error instanceof Error ? next_error.message : String(next_error));
    } finally {
      set_busy(null);
    }

  }

  function save_current() {

    void run(`save:${name}`, () => save_config(name));

  }

  function remove_selected() {

    const selected = delete_name;
    if (!selected) return;
    set_delete_name(null);
    void run(`delete:${selected}`, () => delete_config(selected));

  }

  return (

    <div className={__styles.__canvas}>
      <motion.div animate={{ opacity: 1, y: 0 }} className={__styles.__inner} initial={{ opacity: 0, y: 5 }} transition={{ duration: 0.2, ease: [0.4, 0, 0.2, 1] }}>
        <h1 className={__styles.__heading}>{profile === "universal" ? "Universal" : "Blade Ball"} Configs</h1>

        <section className={__styles.__section}>
          <h2 className={__styles.__section_title}>Save Current Settings</h2>
          <div className={__styles.__group}>
            <div className={__styles.__row}>
              <input aria-label="Config name" className={__styles.__input} maxLength={64} onChange={(event) => set_name(event.currentTarget.value)} placeholder="Config name" spellCheck={false} value={name} />
              <motion.button className={__styles.__save} disabled={busy !== null || name.trim().length === 0} onClick={save_current} type="button" whileHover={{ backgroundColor: "#f3f3f4" }} whileTap={{ scale: 0.97 }}>
                {busy === `save:${name}` ? "Saving..." : "Save"}
              </motion.button>
            </div>
          </div>
        </section>

        <section className={__styles.__section}>
          <h2 className={__styles.__section_title}>Local Configs</h2>
          <div className={__styles.__group}>
            {configs.length === 0 ? <div className={__styles.__empty}>No local configs yet. Save the current settings to create one.</div> : configs.map((config) => (
              <div className={__styles.__row} key={config.name}>
                <span className="grid min-w-0 gap-1">
                  <strong className="truncate text-[13px] font-medium text-[#e5e5e6]">{config.name}</strong>
                  <span className="text-[10px] text-[#77797d]">{format_date(config.modified_at_ms)} · {format_size(config.size)}</span>
                </span>
                <span className="flex shrink-0 items-center gap-2">
                  <span className="flex items-center gap-1.5 text-[10px] text-[#85878a]">
                    Auto load
                    <__SettingsToggle checked={config.auto_load} label={`Auto load ${config.name}`} on_change={(checked) => void run(`auto:${config.name}`, () => set_config_auto_load(checked ? config.name : null))} />
                  </span>
                  <motion.button className={__styles.__action} disabled={busy !== null} onClick={() => void run(`load:${config.name}`, async () => { await load_config(config.name); })} type="button" whileHover={{ backgroundColor: "rgba(255,255,255,0.07)" }} whileTap={{ scale: 0.97 }}>
                    {busy === `load:${config.name}` ? "Loading..." : "Load"}
                  </motion.button>
                  <motion.button className={__styles.__danger} disabled={busy !== null} onClick={() => set_delete_name(config.name)} type="button" whileHover={{ color: "#ffc0c0" }} whileTap={{ scale: 0.97 }}>Delete</motion.button>
                </span>
              </div>
            ))}
          </div>
        </section>

        {error ? <p className="mt-3 px-3 text-[11px] text-[#f2a5a5]" role="alert">{error}</p> : null}
      </motion.div>

      <AnimatePresence>
        {delete_name ? (
          <__ConfirmDialog
            confirm_label="Delete"
            description={`Delete the local config “${delete_name}”? This cannot be undone.`}
            on_cancel={() => set_delete_name(null)}
            on_confirm={remove_selected}
            title="Delete config?"
          />
        ) : null}
      </AnimatePresence>
    </div>

  );

}

function format_date(milliseconds: number) {

  if (milliseconds <= 0) return "Unknown date";
  return new Date(milliseconds).toLocaleString();

}

function format_size(bytes: number) {

  return bytes < 1024 ? `${bytes} B` : `${(bytes / 1024).toFixed(1)} KB`;

}
