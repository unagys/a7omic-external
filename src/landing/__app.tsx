import { getCurrentWindow } from "@tauri-apps/api/window";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState, type MouseEvent as react_mouse_event } from "react";

import __logo from "../assets/__logo.svg";
import { __BoardSidebar, type board_sidebar_item } from "../components/__board_sidebar";
import { __Icon } from "../components/__icon";
import { get_app_state, listen_state, set_menu_open, update_settings } from "../lib/__api";
import { __navigation, type panel_key } from "../lib/__navigation";
import type { app_settings, settings_patch, streamproof_status } from "../lib/__types";
import { __AutoParryPanel } from "./__auto_parry_panel";
import { __AbilityTriggerbotPanel } from "./__ability_triggerbot_panel";
import { __AutoSpamPanel } from "./__auto_spam_panel";
import { __BallStatsPanel } from "./__ball_stats_panel";
import { __ConfigsPanel } from "./__configs_panel";
import { __ManualSpamPanel } from "./__manual_spam_panel";
import { __FastFlagsPanel } from "./__fastflags_panel";
import { __PlayerModsPanel } from "./__player_mods_panel";
import { __RankedTrackerPanel } from "./__ranked_tracker_panel";
import { __SourceParityPanel } from "./__source_parity_panel";
import { __TriggerbotPanel } from "./__triggerbot_panel";
import { __LoginPage } from "./features/login/__login_page";
import { __VisualsPanel } from "./features/visuals/__visuals_panel";
import { __DesignPlayground } from "./__design_playground";
import { __SettingsCanvas } from "./__settings_canvas";
import { __WorkspaceDebugPanel } from "./__workspace_debug_panel";

const __default_navigation = __navigation[0]!;
export const __default_settings: app_settings = {

  team_check: false,
  combat_logic_mode: "modern",
  auto_parry: {
    enabled: false,
    keybind: 117,
    mode: "toggle",
    notify: true,
    parry_type: "keyboard",
    game_parry_key: 70,
    accuracy: 80,
    dot_protection: true,
    singularity_check: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    curve_multiplier: 1,
    cooldown_protection: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    humanizer_enabled: false,
    humanizer_keybind: 118,
    humanizer_mode: "toggle",
    humanizer_notify: true,
    humanizer_distance_min: -2,
    humanizer_distance_max: 2,
    auto_curve_enabled: false,
    auto_curve_keybind: 67,
    auto_curve_mode: "hold",
    auto_curve_notify: true,
    camera_sensitivity: 1,
    curve_mode: "random",
    hotkey_mode: false,
    curve_angle: 45,
    backwards_y: -25,
    accelerated_y: 35,
    randomized_curve_multiplier: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    min_curve_multiplier: 0.61,
    max_curve_multiplier: 1.46,
    dribble_detection: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    bounty_detection: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    aerodynamic_slash_detection: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    telekinesis_detection: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    freeze_detection: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    martyrdom_detection: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    anti_phantom: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    anti_phantom_mode: "delay",
    tuning: {
      minimum_lead_ms: 70,
      maximum_lead_ms: 170,
      lag_minimum_lead_ms: 105,
      lag_maximum_lead_ms: 180,
      fast_lead_start_speed: 150,
      fast_lead_base_ms: 90,
      fast_lead_per_speed_ms: 0.3,
      lag_lead_bonus_ms: 20,
      close_clash_distance: 24,
      close_clash_full_distance: 12,
      close_clash_base_bonus_ms: 38,
      close_clash_speed_bonus_ms: 12,
      contact_override_speed: 180,
      clash_minimum_radius: 14,
      clash_maximum_radius: 38,
      target_reentry_distance: 0.75,
      pass_radial_minimum: 8,
      recovery_enabled: false,
      recovery_delay_ms: 50,
      recovery_normal_delay_ms: 350,
      recovery_deadline_ms: 35,
      recovery_distance: 9,
    },
  },
  triggerbot: {
    enabled: false,
    keybind: 86,
    mode: "hold",
    notify: false,
    parry_type: "keyboard",
    reaction_time_ms: 0,
    no_click_on_spawn: false,
    minimum_speed: 10,
    auto_turn_off_auto_parry: true,
    singularity_detection: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    dribble_detection: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    randomized_reaction_time: false,
    min_reaction_time_ms: 0,
    max_reaction_time_ms: 100,
  },
  ability_triggerbot: {
    enabled: false,
    keybind: 66,
    mode: "hold",
    notify: false,
    reaction_time_ms: 0,
    no_click_on_spawn: false,
    minimum_speed: 10,
    singularity_detection: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    randomized_reaction_time: false,
    min_reaction_time_ms: 0,
    max_reaction_time_ms: 100,
  },
  auto_spam: {
    enabled: false,
    keybind: 121,
    mode: "toggle",
    notify: true,
    rps: 300,
    parry_type: "keyboard",
    spam_threshold: 1.5,
    min_spam_distance_speed_divisor: 5,
    min_spam_distance: 26,
    max_speed_divisor: 5,
    max_spam_distance: 70,
    singularity_check: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    dribble_detection: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    pulse_detection: { enabled: false, keybind: 0, mode: "toggle", notify: false },
    tuning: {
      post_parry_grace_ms: 18,
      contact_rescue_grace_ms: 18,
      contact_rescue_delay_ms: 14,
      contact_rescue_window_ms: 48,
      contact_rescue_distance: 8,
      clash_player_distance: 15,
      clash_minimum_speed: 250,
      clash_maximum_tti_ms: 70,
      clash_confirm_speed: 160,
      clash_latch_ms: 120,
      source_parry_window_ms: 500,
    },
  },
  manual_spam: {
    enabled: false,
    keybind: 122,
    mode: "hold",
    notify: true,
    target_cps: 300,
    parry_type: "keyboard",
  },
  ball_stats: {
    targeting: false,
    targeting_color: "#FFFFFF",
    speed: false,
    speed_color: "#00F1FF",
    peak_speed: false,
    peak_speed_color: "#00FFFF",
    distance: false,
    distance_color: "#FFFFFF",
    dot: false,
    dot_color: "#FFFFFF",
    curve_check: false,
    curve_check_color: "#FFFFFF",
  },
  esp: {
    enabled: false,
    names: false,
    names_color: "#4E8CFF",
    ability_esp: false,
    ability_esp_keybind: 0,
    ability_esp_mode: "toggle",
    ability_esp_notify: false,
    ability_esp_color: "#FFFFFF",
    distance: false,
    distance_color: "#2FD4B1",
    layout: "combined",
  },
  player_mods: {
    walkspeed_enabled: false,
    walkspeed: 32,
    jump_power_enabled: false,
    jump_power: 50,
    camera_fov_enabled: false,
    camera_fov_degrees: 70,
    noclip_enabled: false,
    fly_enabled: false,
    fly_speed: 50,
    spinbot_enabled: false,
    spinbot_speed: 1,
  },
  fastflags: {
    fps_boost: false,
    gray_sky: false,
    force_region: false,
    lag_ball: false,
    disable_shadows: false,
    hide_gui: false,
    ping_boost: false,
    low_quality: false,
    display_roblox_fps: false,
    fps_ping_boost_streamable: false,
  },
  ranked_tracker: {
    enabled: false,
    webhook_url: "",
  },
  misc: {
    display_fps: false,
    display_ping: false,
    stream_proof: true,
    stealth_mode: false,
    fast_loading: true,
    auto_select_game: false,
    menu_key_enabled: true,
    menu_keybind: 45,
    menu_key_mode: "toggle",
    menu_key_notify: false,
    staff_detection: false,
  },

};
export const __default_streamproof: streamproof_status = {

  menu: {
    requested: true,
    applied: false,
    affinity: 0,
    error: null,
  },
  overlay: {
    requested: true,
    applied: false,
    affinity: 0,
    error: null,
  },

};
const __sidebar_items: readonly board_sidebar_item[] = __navigation.map((item) => ({

  group: item.group,
  icon: item.icon,
  id: item.id,
  label: item.label,

}));

const __styles = {

  __app_shell: "relative grid size-full grid-rows-[52px_minmax(0,1fr)] overflow-hidden rounded-[24px] border border-white/[0.12] bg-[rgba(31,32,34,0.99)]",
  __brand_mark: "grid size-[24px] place-items-center [&>img]:h-[15px] [&>img]:w-[18px]",
  __breadcrumb: "flex min-w-0 items-center gap-2.5 overflow-hidden pl-5 whitespace-nowrap text-[13px] text-[#85878b] max-[850px]:pl-3 [&>strong]:font-semibold [&>strong]:text-[#bcbec1]",
  __content: "m-[0_4px_4px_0] min-h-0 min-w-0 flex-1 overflow-hidden rounded-[20px] border border-white/[0.1] bg-[rgba(25,26,27,0.99)] shadow-[0_16px_44px_rgba(0,0,0,0.22),inset_0_1px_rgba(255,255,255,0.018)]",
  __history_controls: "flex items-center gap-1",
  __titlebar: "grid min-w-0 grid-cols-[82px_38px_94px_minmax(0,1fr)_70px] items-center bg-transparent px-3 text-[#919397] select-none max-[850px]:grid-cols-[76px_34px_90px_minmax(0,1fr)_66px]",
  __toolbar_button: "grid size-[30px] cursor-pointer place-items-center rounded-lg border-0 bg-transparent text-[#96989b] hover:bg-white/[0.055] hover:text-[#e5e5e6] disabled:cursor-default disabled:opacity-25 [&>img]:size-[18px]",
  __window_control: "group grid size-[13px] cursor-pointer place-items-center overflow-hidden rounded-full border-0 p-0 [&>img]:size-[9px] [&>img]:opacity-0 [&>img]:group-hover:opacity-100",
  __window_controls: "flex items-center gap-2.5 pl-1",
  __workspace: "flex min-h-0",

} as const;

async function minimize_window() {

  await set_menu_open(false);

}

async function maximize_window() {

  await getCurrentWindow().toggleMaximize();

}

async function start_dragging(event: react_mouse_event<HTMLElement>) {

  if (event.button !== 0) return;
  const target = event.target as HTMLElement;
  if (target.closest("button, input, select, a")) return;
  await getCurrentWindow().startDragging();

}

interface __control_panel_props {
  on_sign_out: () => void;
}

function __ControlPanel({ on_sign_out }: __control_panel_props) {

  const [selected_panel, set_selected_panel] = useState<panel_key>("autoparry");
  const [sidebar_open, set_sidebar_open]      = useState(true);
  const [settings, set_settings]              = useState<app_settings>(__default_settings);
  const [streamproof, set_streamproof]        = useState<streamproof_status>(__default_streamproof);
  const [target_version, set_target_version]  = useState<string | null>(null);
  const patch_queue                          = useRef(Promise.resolve());

  const active_item  = __navigation.find((item) => item.id === selected_panel) ?? __default_navigation;
  const active_index = __navigation.findIndex((item) => item.id === selected_panel);

  useEffect(() => {

    let active = true;
    let unlisten: (() => void) | undefined;

    void get_app_state()
      .then((state) => {

        if (active && state) {
          set_settings(state.settings);
          set_streamproof(state.streamproof);
          set_target_version(state.target_version);
        }

      })
      .catch(() => undefined);

    void listen_state((state) => {

      if (active) {
        set_settings(state.settings);
        set_streamproof(state.streamproof);
        set_target_version(state.target_version);
      }

    }).then((stop) => {

      if (active) unlisten = stop;
      else stop();

    });

    return () => {

      active = false;
      unlisten?.();

    };

  }, []);

  const handle_back = () => {

    const next_index = Math.max(0, active_index - 1);
    set_selected_panel(__navigation[next_index]!.id);

  };

  const handle_forward = () => {

    const next_index = Math.min(__navigation.length - 1, active_index + 1);
    set_selected_panel(__navigation[next_index]!.id);

  };

  const handle_refresh = () => {

    void get_app_state()
      .then((state) => {

        if (state) {
          set_settings(state.settings);
          set_streamproof(state.streamproof);
          set_target_version(state.target_version);
        }

      })
      .catch(() => undefined);

  };

  const handle_select = (id: string) => {

    if (__navigation.some((item) => item.id === id)) set_selected_panel(id as panel_key);

  };

  const patch_settings = (patch: settings_patch) => {

    set_settings((current) => merge_settings(current, patch));
    patch_queue.current = patch_queue.current
      .then(() => update_settings(patch))
      .then((state) => {

        if (state) {
          set_settings(state.settings);
          set_streamproof(state.streamproof);
        }

      })
      .catch(() => {

        void get_app_state()
          .then((state) => {

            if (state) {
              set_settings(state.settings);
              set_streamproof(state.streamproof);
            }

          })
          .catch(() => undefined);

      });

  };

  return (

    <main className={`dark ${__styles.__app_shell}`} data-app-shell>
      <header aria-label="Window toolbar" className={__styles.__titlebar} data-tauri-drag-region onMouseDown={(event) => void start_dragging(event).catch(() => undefined)}>
        <div className={__styles.__window_controls}>
          <button aria-label="Close" className={`${__styles.__window_control} bg-[#ff5f57]`} onClick={() => void set_menu_open(false).catch(() => undefined)} type="button">
            <__Icon dark name="close" />
          </button>
          <button aria-label="Minimize" className={`${__styles.__window_control} bg-[#febc2e]`} onClick={() => void minimize_window().catch(() => undefined)} type="button">
            <__Icon dark name="minimize" />
          </button>
          <button aria-label="Maximize" className={`${__styles.__window_control} bg-[#28c840]`} onClick={() => void maximize_window().catch(() => undefined)} type="button">
            <__Icon dark name="maximize" />
          </button>
        </div>

        <button aria-label={sidebar_open ? "Collapse sidebar" : "Expand sidebar"} className={`${__styles.__toolbar_button} justify-self-center`} onClick={() => set_sidebar_open((current) => !current)} type="button">
          <__Icon name="sidebar" />
        </button>

        <div className={__styles.__history_controls}>
          <button aria-label="Previous section" className={__styles.__toolbar_button} disabled={active_index === 0} onClick={handle_back} type="button">
            <__Icon name="arrow_left" />
          </button>
          <button aria-label="Next section" className={__styles.__toolbar_button} disabled={active_index === __navigation.length - 1} onClick={handle_forward} type="button">
            <__Icon name="arrow_right" />
          </button>
          <button aria-label="Refresh state" className={__styles.__toolbar_button} onClick={handle_refresh} type="button">
            <__Icon name="refresh" />
          </button>
        </div>

        <div className={__styles.__breadcrumb} data-tauri-drag-region>
          <span className={__styles.__brand_mark}><img alt="" aria-hidden="true" draggable={false} src={__logo} /></span>
          <strong>Atomic</strong>
          <span className="mx-1 h-[22px] w-px bg-white/[0.09]" />
          <span>Settings</span>
          <__Icon class_name="size-3" name="chevron_right" />
          <span>{active_item.label}</span>
        </div>
      </header>

      <div className={__styles.__workspace}>
        <__BoardSidebar
          active_id={selected_panel}
          items={__sidebar_items}
          on_expand={() => set_sidebar_open(true)}
          on_select={handle_select}
          visible={sidebar_open}
        />

        <section aria-label="Workspace canvas" className={__styles.__content}>
          {selected_panel === "autoparry" ? <__AutoParryPanel patch={patch_settings} settings={settings.auto_parry} /> : null}
          {selected_panel === "source_parity" ? <__SourceParityPanel patch={patch_settings} settings={settings} /> : null}
          {selected_panel === "triggerbot" ? <__TriggerbotPanel patch={patch_settings} settings={settings.triggerbot} /> : null}
          {selected_panel === "ability_triggerbot" ? <__AbilityTriggerbotPanel patch={patch_settings} settings={settings.ability_triggerbot} /> : null}
          {selected_panel === "auto_spam" ? <__AutoSpamPanel patch={patch_settings} settings={settings.auto_spam} /> : null}
          {selected_panel === "manual_spam" ? <__ManualSpamPanel patch={patch_settings} settings={settings.manual_spam} /> : null}
          {selected_panel === "ball_stats" ? <__BallStatsPanel patch={patch_settings} settings={settings.ball_stats} /> : null}
          {selected_panel === "esp" ? <__VisualsPanel patch={patch_settings} settings={settings} /> : null}
          {selected_panel === "player_mods" ? <__PlayerModsPanel patch={patch_settings} settings={settings.player_mods} /> : null}
          {selected_panel === "fastflags" ? <__FastFlagsPanel patch={patch_settings} settings={settings.fastflags} /> : null}
          {selected_panel === "ranked_tracker" ? <__RankedTrackerPanel patch={patch_settings} settings={settings.ranked_tracker} /> : null}
          {selected_panel === "settings" ? (
            <__SettingsCanvas
              on_change={(misc) => patch_settings({ misc })}
              on_sign_out={on_sign_out}
              settings={settings.misc}
              streamproof_status={streamproof}
              target_version={target_version}
            />
          ) : null}
          {selected_panel === "configs" ? <__ConfigsPanel /> : null}
          {selected_panel === "workspace_debug" ? <__WorkspaceDebugPanel /> : null}
          {selected_panel === "design_playground" ? <__DesignPlayground /> : null}
        </section>
      </div>
    </main>

  );

}

function merge_settings(settings: app_settings, patch: settings_patch): app_settings {

  return {
    ...settings,
    ...(patch.team_check === undefined ? {} : { team_check: patch.team_check }),
    ...(patch.combat_logic_mode === undefined ? {} : { combat_logic_mode: patch.combat_logic_mode }),
    auto_parry: {
      ...settings.auto_parry,
      ...patch.auto_parry,
      singularity_check: { ...settings.auto_parry.singularity_check, ...patch.auto_parry?.singularity_check },
      cooldown_protection: { ...settings.auto_parry.cooldown_protection, ...patch.auto_parry?.cooldown_protection },
      randomized_curve_multiplier: { ...settings.auto_parry.randomized_curve_multiplier, ...patch.auto_parry?.randomized_curve_multiplier },
      dribble_detection: { ...settings.auto_parry.dribble_detection, ...patch.auto_parry?.dribble_detection },
      bounty_detection: { ...settings.auto_parry.bounty_detection, ...patch.auto_parry?.bounty_detection },
      aerodynamic_slash_detection: { ...settings.auto_parry.aerodynamic_slash_detection, ...patch.auto_parry?.aerodynamic_slash_detection },
      telekinesis_detection: { ...settings.auto_parry.telekinesis_detection, ...patch.auto_parry?.telekinesis_detection },
      freeze_detection: { ...settings.auto_parry.freeze_detection, ...patch.auto_parry?.freeze_detection },
      martyrdom_detection: { ...settings.auto_parry.martyrdom_detection, ...patch.auto_parry?.martyrdom_detection },
      anti_phantom: { ...settings.auto_parry.anti_phantom, ...patch.auto_parry?.anti_phantom },
      tuning: { ...settings.auto_parry.tuning, ...patch.auto_parry?.tuning },
    },
    triggerbot: {
      ...settings.triggerbot,
      ...patch.triggerbot,
      singularity_detection: { ...settings.triggerbot.singularity_detection, ...patch.triggerbot?.singularity_detection },
      dribble_detection: { ...settings.triggerbot.dribble_detection, ...patch.triggerbot?.dribble_detection },
    },
    ability_triggerbot: {
      ...settings.ability_triggerbot,
      ...patch.ability_triggerbot,
      singularity_detection: { ...settings.ability_triggerbot.singularity_detection, ...patch.ability_triggerbot?.singularity_detection },
    },
    auto_spam: {
      ...settings.auto_spam,
      ...patch.auto_spam,
      singularity_check: { ...settings.auto_spam.singularity_check, ...patch.auto_spam?.singularity_check },
      dribble_detection: { ...settings.auto_spam.dribble_detection, ...patch.auto_spam?.dribble_detection },
      pulse_detection: { ...settings.auto_spam.pulse_detection, ...patch.auto_spam?.pulse_detection },
      tuning: { ...settings.auto_spam.tuning, ...patch.auto_spam?.tuning },
    },
    manual_spam: {
      ...settings.manual_spam,
      ...patch.manual_spam,
    },
    ball_stats: {
      ...settings.ball_stats,
      ...patch.ball_stats,
    },
    esp: {
      ...settings.esp,
      ...patch.esp,
    },
    player_mods: {
      ...settings.player_mods,
      ...patch.player_mods,
    },
    fastflags: {
      ...settings.fastflags,
      ...patch.fastflags,
    },
    ranked_tracker: {
      ...settings.ranked_tracker,
      ...patch.ranked_tracker,
    },
    misc: {
      ...settings.misc,
      ...patch.misc,
    },
  };

}

/**begin __app */
export function __App() {

  const [authenticated, set_authenticated] = useState(false);

  return (

    <AnimatePresence mode="sync">
      {authenticated ? (
        <motion.div animate={{ opacity: 1 }} className="size-full" initial={{ opacity: 0 }} key="control_panel" transition={{ duration: 0.24 }}>
          <__ControlPanel on_sign_out={() => set_authenticated(false)} />
        </motion.div>
      ) : (
        <__LoginPage key="login" on_login={() => set_authenticated(true)} />
      )}
    </AnimatePresence>

  );

}
