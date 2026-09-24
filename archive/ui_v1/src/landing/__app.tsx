import { getCurrentWindow } from "@tauri-apps/api/window";
import { motion } from "motion/react";
import { useEffect, useRef, useState, type MouseEvent as react_mouse_event } from "react";

import __logo from "../assets/branding/__logo.svg";
import { __BoardSidebar, type board_sidebar_item } from "../components/navigation/__board_sidebar";
import { __Icon } from "../components/icons/__icon";
import { get_app_state, get_auth_state, list_game_profiles, listen_auth_state, listen_state, login_with_license, restore_saved_login, select_game_profile, set_menu_open, sign_out, update_settings } from "../lib/__api";
import { get_navigation, type panel_key } from "../lib/__navigation";
import type { app_settings, game_profile, game_profile_descriptor_dto, profile_status, settings_patch, streamproof_status, violence_district_settings } from "../lib/__types";
import { __AutoParryPanel } from "./profiles/bladeball/__auto_parry_panel";
import { __AbilityTriggerbotPanel } from "./profiles/bladeball/__ability_triggerbot_panel";
import { __AutoSpamPanel } from "./profiles/bladeball/__auto_spam_panel";
import { __BallStatsPanel } from "./profiles/bladeball/__ball_stats_panel";
import { __ConfigsPanel } from "./features/configs/__configs_panel";
import { __ManualSpamPanel } from "./profiles/bladeball/__manual_spam_panel";
import { __FastFlagsPanel } from "./features/fastflags/__fastflags_panel";
import { __PlayerModsPanel } from "./features/player_mods/__player_mods_panel";
import { __RankedTrackerPanel } from "./profiles/bladeball/__ranked_tracker_panel";
import { __SourceParityPanel } from "./profiles/bladeball/__source_parity_panel";
import { __TriggerbotPanel } from "./profiles/bladeball/__triggerbot_panel";
import { __LoginPage } from "./features/login/__login_page";
import { __VisualsPanel } from "./features/visuals/__visuals_panel";
import { __DesignPlayground } from "./debug/__design_playground";
import { __SettingsCanvas } from "./features/settings/__settings_canvas";
import { __WorkspaceDebugPanel } from "./debug/__workspace_debug_panel";
import { __GameSelectorPanel } from "./features/game_selector/__game_selector_panel";
import { __UniversalAimbotPanel, __UniversalEspPanel, __UniversalFastFlagsPanel, __UniversalPlayerModsPanel, __UniversalSilentAimPanel, __UniversalTriggerbotPanel } from "./profiles/universal/__universal_panels";
import { __VdOverviewPanel } from "./profiles/violence_district/__vd_overview_panel";
import { __VdSurvivorPanel } from "./profiles/violence_district/__vd_survivor_panel";
import { __VdKillerPanel } from "./profiles/violence_district/__vd_killer_panel";
import { __VdAimPanel } from "./profiles/violence_district/__vd_aim_panel";
import { __VdVisualsPanel } from "./profiles/violence_district/__vd_visuals_panel";
import { __VdPlayerPanel } from "./profiles/violence_district/__vd_player_panel";
import { __VdLabPanel } from "./profiles/violence_district/__vd_lab_panel";

/**begin __get_test_settings */
export function __get_test_settings(): app_settings {

const settings: app_settings = {

  violence_district: null as unknown as violence_district_settings,
  universal: {
    aimbot: {
      enabled: false,
      keybind: 2,
      mode: "hold",
      notify: false,
      output_mode: "mouse",
      aim_logic: "closest_to_fov",
      sticky_aim: true,
      dont_reacquire: false,
      team_check: true,
      wallcheck: false,
      health_check: true,
      render_bots: true,
      fov: 150,
      range: 1000,
      smoothing_enabled: true,
      smoothness: 0.8,
      smoothness_y: 0.8,
      sensitivity: 1,
      resolver: false,
      target_bone: "head",
      airpart_enabled: true,
      air_target_bone: "upper_torso",
      prediction_enabled: false,
      prediction_keybind: 0,
      prediction_mode: "hold",
      prediction_notify: false,
      prediction_type: "linear",
      prediction_math_mode: "multiply",
      prediction_time_x: 0,
      prediction_time_y: 0,
      prediction_only_fov: true,
      prediction_point: false,
      prediction_point_color: "#FFFFFF",
      dampen_fall: false,
      dampen_fall_multiplier: 0.5,
      fall_multiplier_enabled: false,
      fall_multiplier_value: 1,
      invert_fall: false,
      invert_fall_multiplier: 1,
      shake_enabled: false,
      shake_keybind: 0,
      shake_mode: "hold",
      shake_notify: false,
      shake_speed: 8,
      shake_smoothness: 1,
      shake_x: 0,
      shake_y: 0,
      show_fov_circle: true,
      fov_filled: false,
      fov_color: "#FFFFFF",
      fov_glow: false,
      fov_glow_color: "#4E8CFF",
      fov_glow_thickness: 2,
    },
    silent_aim: {
      enabled: false,
      keybind: 69,
      mode: "hold",
      notify: false,
      team_check: true,
      wallcheck: false,
      health_check: true,
      sticky_aim: true,
      render_bots: true,
      range: 1000,
      target_bone: "head",
      resolver: false,
      prediction_enabled: false,
      prediction_type: "linear",
      prediction_math_mode: "divide",
      prediction_time_x: 0,
      prediction_time_y: 0,
      show_fov_circle: true,
      fov: 150,
      fov_filled: false,
      fov_color: "#FFFFFF",
      fov_glow: false,
      fov_glow_color: "#4E8CFF",
      redirect_hold_ms: 16,
    },
    triggerbot: {
      enabled: false,
      keybind: 0,
      mode: "hold",
      notify: false,
      delay_ms: 0,
      release_ms: 0,
      hitbox_multiplier: 1,
      fov: 120,
      fov_check: true,
      threshold: 12,
      hitchance: 100,
      team_check: true,
      wallcheck: false,
      forcefield_check: true,
      render_bots: true,
      target_bone: "head",
      prediction_enabled: false,
      prediction_keybind: 0,
      prediction_mode: "hold",
      prediction_notify: false,
      prediction_type: "linear",
      prediction_math_mode: "multiply",
      prediction_time_x: 0,
      prediction_time_y: 0,
      prediction_only_fov: true,
      prediction_point: false,
      prediction_point_color: "#FFFFFF",
    },
    esp: {
      enabled: false,
      style: "standard",
      team_check: true,
      wallcheck: false,
      wallcheck_action: "hide",
      render_bots: true,
      max_distance: 1000,
      visible_color: "#FFFFFF",
      not_visible_color: "#FF4D5A",
      box_enabled: true,
      box_type: "full",
      box_fill: false,
      box_fill_color: "#FFFFFF",
      box_glow: false,
      box_glow_color: "#4E8CFF",
      name: true,
      display_name: false,
      name_color: "#FFFFFF",
      name_position: "top",
      health_bar: true,
      health_bar_color: "#38D477",
      health_bar_position: "left",
      health_text: false,
      health_text_color: "#FFFFFF",
      health_text_position: "right",
      distance: true,
      distance_color: "#C9CBD0",
      distance_position: "bottom",
      weapons: false,
      weapon_color: "#FFFFFF",
      weapon_position: "bottom",
      skeleton: false,
      skeleton_color: "#FFFFFF",
      flags: false,
      flags_color: "#F0C75E",
      flags_position: "bottom",
      tracers: false,
      tracer_color: "#FFFFFF",
      tracer_origin: "bottom",
      tracer_bezier: false,
      tracer_tension: 0.5,
      tracer_thickness: 1,
      origin_x: 0.5,
      origin_y: 1,
      china_hat: false,
      china_hat_color: "#FFFFFF",
      indicator: false,
      indicator_color: "#FFFFFF",
      sonar: false,
      sonar_color: "#4E8CFF",
      sonar_base_radius: 18,
      sonar_pulse_multiplier: 1,
      sonar_thickness: 1,
      chams: false,
      chams_color: "#4E8CFF",
      glow: false,
      glow_color: "#4E8CFF",
      glow_value: 6,
      external_2_box_color: "#202020",
      external_2_chams_color: "#FF5A63",
      external_2_glow_color: "#FF5A63",
      external_2_health_bar_color: "#35C56B",
    },
    player_mods: {
      walkspeed: { binding: { enabled: false, keybind: 0, mode: "toggle", notify: false }, value: 32 },
      jump_power: { binding: { enabled: false, keybind: 0, mode: "toggle", notify: false }, value: 50 },
      camera_fov: { binding: { enabled: false, keybind: 0, mode: "toggle", notify: false }, value: 70 },
      noclip: { enabled: false, keybind: 0, mode: "toggle", notify: false },
      fly: { binding: { enabled: false, keybind: 0, mode: "toggle", notify: false }, value: 50 },
      spinbot: { binding: { enabled: false, keybind: 0, mode: "toggle", notify: false }, value: 1 },
    },
    fastflags: {
      continuously_set_fastflags: true,
      fps_boost: false,
      gray_sky: false,
      force_region: false,
      lag_ball: false,
      disable_shadows: false,
      disable_shadows_value: 1,
      ping_boost: false,
      low_quality: false,
      low_quality_value: 44,
      display_roblox_fps: false,
      fps_ping_boost_streamable: false,
    },
  },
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
    names_color: "#FFFFFF",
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
    continuously_set_fastflags: true,
    fps_boost: false,
    gray_sky: false,
    force_region: false,
    lag_ball: false,
    disable_shadows: false,
    disable_shadows_value: 1,
    hide_gui: false,
    ping_boost: false,
    low_quality: false,
    low_quality_value: 44,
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
settings.violence_district = {

  aim: { ...settings.universal.aimbot },
  player_esp: { ...settings.universal.esp, max_distance: 2000, weapons: true },
  player_mods: {
    ...settings.universal.player_mods,
    walkspeed: { ...settings.universal.player_mods.walkspeed, binding: { ...settings.universal.player_mods.walkspeed.binding } },
    jump_power: { ...settings.universal.player_mods.jump_power, binding: { ...settings.universal.player_mods.jump_power.binding } },
    camera_fov: { ...settings.universal.player_mods.camera_fov, binding: { ...settings.universal.player_mods.camera_fov.binding } },
    noclip: { ...settings.universal.player_mods.noclip },
    fly: { ...settings.universal.player_mods.fly, binding: { ...settings.universal.player_mods.fly.binding } },
    spinbot: { ...settings.universal.player_mods.spinbot, binding: { ...settings.universal.player_mods.spinbot.binding } },
  },
  combat: {
    auto_attack: false,
    attack_range: 12,
    auto_parry: false,
    parry_range: 15,
    parry_angle: 30,
    parry_cooldown_ms: 800,
    auto_skill_check: false,
    skill_check_tolerance: 7,
    attack_key: 1,
    parry_key: 2,
    skill_check_key: 32,
  },
  world: {
    object_esp: {
      enabled: false,
      show_distance: true,
      max_distance: 2000,
      generators: true,
      gates: true,
      hooks: true,
      pallets: true,
      windows: true,
      generator_color: "#F0C75E",
      gate_color: "#45B8FF",
      hook_color: "#FF5A63",
      pallet_color: "#C38A55",
      window_color: "#B69CFF",
      closest_hook: false,
      velocity_arrows: false,
      offscreen_arrows: false,
    },
    crosshair: false,
    fullbright: false,
    no_fog: false,
    hide_skill_check_ui: false,
    third_person: false,
    shift_lock: false,
  },
  lab: {
    enabled: false,
    teleport_generator: false,
    teleport_gate: false,
    teleport_hook: false,
    auto_flee: false,
    flee_distance: 40,
    hitbox_enabled: false,
    hitbox_size: 15,
  },

};
return settings;

}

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

  const [selected_panel, set_selected_panel] = useState<panel_key>("game_selector");
  const [selected_game, set_selected_game]   = useState<game_profile | null>(null);
  const [profile_state, set_profile_state]   = useState<profile_status>("idle");
  const [profile_error, set_profile_error]   = useState<string | null>(null);
  const [profile_catalog, set_profile_catalog] = useState<readonly game_profile_descriptor_dto[]>([]);
  const [catalog_error, set_catalog_error]   = useState<string | null>(null);
  const [sidebar_open, set_sidebar_open]     = useState(true);
  const [settings, set_settings]             = useState<app_settings | null>(null);
  const [streamproof, set_streamproof]       = useState<streamproof_status>(__default_streamproof);
  const [target_version, set_target_version] = useState<string | null>(null);
  const patch_queue                         = useRef(Promise.resolve());

  const navigation    = get_navigation(selected_game);
  const active_panel  = navigation.some((item) => item.id === selected_panel) ? selected_panel : "game_selector";
  const active_item   = navigation.find((item) => item.id === active_panel) ?? navigation[0]!;
  const active_index  = navigation.findIndex((item) => item.id === active_panel);
  const sidebar_items: readonly board_sidebar_item[] = navigation.map((item) => ({

    group: item.group,
    icon: item.icon,
    id: item.id,
    label: item.label,

  }));

  useEffect(() => {

    let active = true;
    let unlisten: (() => void) | undefined;

    void get_app_state()
      .then((state) => {

        if (active && state) {
          set_settings(state.settings);
          set_streamproof(state.streamproof);
          set_target_version(state.target_version);
          set_selected_game(state.selected_game);
          set_profile_state(state.profile_status);
          set_profile_error(state.profile_error);
        }

      })
      .catch(() => undefined);

    void list_game_profiles()
      .then((profiles) => {

        if (active && Array.isArray(profiles)) set_profile_catalog(profiles);
        else if (active) set_catalog_error("backend returned an invalid profile catalog");

      })
      .catch((error: unknown) => {

        if (active) set_catalog_error(error instanceof Error ? error.message : String(error));

      });

    void listen_state((state) => {

      if (active) {
        set_settings(state.settings);
        set_streamproof(state.streamproof);
        set_target_version(state.target_version);
        set_selected_game(state.selected_game);
        set_profile_state(state.profile_status);
        set_profile_error(state.profile_error);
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

  useEffect(() => {

    if (!navigation.some((item) => item.id === selected_panel)) set_selected_panel("game_selector");

  }, [navigation, selected_panel]);

  const handle_back = () => {

    const next_index = Math.max(0, active_index - 1);
    set_selected_panel(navigation[next_index]!.id);

  };

  const handle_forward = () => {

    const next_index = Math.min(navigation.length - 1, active_index + 1);
    set_selected_panel(navigation[next_index]!.id);

  };

  const handle_refresh = () => {

    void get_app_state()
      .then((state) => {

        if (state) {
          set_settings(state.settings);
          set_streamproof(state.streamproof);
          set_target_version(state.target_version);
          set_selected_game(state.selected_game);
          set_profile_state(state.profile_status);
          set_profile_error(state.profile_error);
        }

      })
      .catch(() => undefined);

  };

  const handle_select = (id: string) => {

    if (navigation.some((item) => item.id === id)) set_selected_panel(id as panel_key);

  };

  const handle_profile_select = (profile: game_profile | null) => {

    set_profile_state("switching");
    set_profile_error(null);
    void select_game_profile(profile)
      .then((state) => {

        set_settings(state.settings);
        set_streamproof(state.streamproof);
        set_target_version(state.target_version);
        set_selected_game(state.selected_game);
        set_profile_state(state.profile_status);
        set_profile_error(state.profile_error);

      })
      .catch((error: unknown) => {

        set_profile_state("error");
        set_profile_error(error instanceof Error ? error.message : String(error));

      });

  };

  const patch_settings = (patch: settings_patch) => {

    if (!settings) return;
    set_settings((current) => current ? merge_settings(current, patch) : current);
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

  if (!settings) return (

    <main className={`dark ${__styles.__app_shell}`} data-app-shell>
      <div className="grid size-full place-items-center text-[11px] text-[#7f8286]">Loading runtime state…</div>
    </main>

  );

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
          <button aria-label="Next section" className={__styles.__toolbar_button} disabled={active_index === navigation.length - 1} onClick={handle_forward} type="button">
            <__Icon name="arrow_right" />
          </button>
          <button aria-label="Refresh state" className={__styles.__toolbar_button} onClick={handle_refresh} type="button">
            <__Icon name="refresh" />
          </button>
        </div>

        <div className={__styles.__breadcrumb} data-tauri-drag-region>
          <span className={__styles.__brand_mark}><img alt="" aria-hidden="true" draggable={false} src={__logo} /></span>
          <strong>A7OMIC</strong>
          <span className="mx-1 h-[22px] w-px bg-white/[0.09]" />
          <span>{selected_game === "universal" ? "Universal" : selected_game === "blade_ball" ? "Blade Ball" : selected_game === "violence_district" ? "Violence District" : "Profiles"}</span>
          <__Icon class_name="size-3" name="chevron_right" />
          <span>{active_item.label}</span>
        </div>
      </header>

      <div className={__styles.__workspace}>
        <__BoardSidebar
          active_id={active_panel}
          items={sidebar_items}
          on_expand={() => set_sidebar_open(true)}
          on_select={handle_select}
          visible={sidebar_open}
        />

        <section aria-label="Workspace canvas" className={__styles.__content}>
          {active_panel === "game_selector" ? <__GameSelectorPanel catalog_error={catalog_error} error={profile_error} games={profile_catalog} on_select={handle_profile_select} selected={selected_game} status={profile_state} /> : null}
          {active_panel === "universal_aimbot" ? <__UniversalAimbotPanel patch={patch_settings} settings={settings.universal.aimbot} /> : null}
          {active_panel === "universal_silent_aim" ? <__UniversalSilentAimPanel patch={patch_settings} settings={settings.universal.silent_aim} /> : null}
          {active_panel === "universal_triggerbot" ? <__UniversalTriggerbotPanel patch={patch_settings} settings={settings.universal.triggerbot} /> : null}
          {active_panel === "universal_esp" ? <__UniversalEspPanel patch={patch_settings} settings={settings.universal.esp} /> : null}
          {active_panel === "universal_player_mods" ? <__UniversalPlayerModsPanel patch={patch_settings} settings={settings.universal.player_mods} /> : null}
          {active_panel === "universal_fastflags" ? <__UniversalFastFlagsPanel patch={patch_settings} settings={settings.universal.fastflags} /> : null}
          {active_panel === "vd_overview" ? <__VdOverviewPanel on_change={(violence_district) => patch_settings({ violence_district })} settings={settings.violence_district} /> : null}
          {active_panel === "vd_survivor" ? <__VdSurvivorPanel on_change={(violence_district) => patch_settings({ violence_district })} settings={settings.violence_district} /> : null}
          {active_panel === "vd_killer" ? <__VdKillerPanel on_change={(violence_district) => patch_settings({ violence_district })} settings={settings.violence_district} /> : null}
          {active_panel === "vd_aim" ? <__VdAimPanel on_change={(violence_district) => patch_settings({ violence_district })} settings={settings.violence_district} /> : null}
          {active_panel === "vd_visuals" ? <__VdVisualsPanel on_change={(violence_district) => patch_settings({ violence_district })} settings={settings.violence_district} /> : null}
          {active_panel === "vd_player" ? <__VdPlayerPanel on_change={(violence_district) => patch_settings({ violence_district })} settings={settings.violence_district} /> : null}
          {active_panel === "vd_lab" ? <__VdLabPanel on_change={(violence_district) => patch_settings({ violence_district })} settings={settings.violence_district} /> : null}
          {active_panel === "autoparry" ? <__AutoParryPanel patch={patch_settings} settings={settings.auto_parry} /> : null}
          {active_panel === "source_parity" ? <__SourceParityPanel patch={patch_settings} settings={settings} /> : null}
          {active_panel === "triggerbot" ? <__TriggerbotPanel patch={patch_settings} settings={settings.triggerbot} /> : null}
          {active_panel === "ability_triggerbot" ? <__AbilityTriggerbotPanel patch={patch_settings} settings={settings.ability_triggerbot} /> : null}
          {active_panel === "auto_spam" ? <__AutoSpamPanel patch={patch_settings} settings={settings.auto_spam} /> : null}
          {active_panel === "manual_spam" ? <__ManualSpamPanel patch={patch_settings} settings={settings.manual_spam} /> : null}
          {active_panel === "ball_stats" ? <__BallStatsPanel patch={patch_settings} settings={settings.ball_stats} /> : null}
          {active_panel === "esp" ? <__VisualsPanel patch={patch_settings} settings={settings} /> : null}
          {active_panel === "player_mods" ? <__PlayerModsPanel patch={patch_settings} settings={settings.player_mods} /> : null}
          {active_panel === "fastflags" ? <__FastFlagsPanel patch={patch_settings} settings={settings.fastflags} /> : null}
          {active_panel === "ranked_tracker" ? <__RankedTrackerPanel patch={patch_settings} settings={settings.ranked_tracker} /> : null}
          {active_panel === "settings" ? (
            <__SettingsCanvas
              on_change={(misc) => patch_settings({ misc })}
              on_return_to_selector={() => set_selected_panel("game_selector")}
              on_sign_out={on_sign_out}
              profile={selected_game}
              profile_error={profile_error}
              profile_status={profile_state}
              settings={settings.misc}
              streamproof_status={streamproof}
              target_version={target_version}
            />
          ) : null}
          {active_panel === "configs" && selected_game ? <__ConfigsPanel profile={selected_game} /> : null}
          {active_panel === "workspace_debug" ? <__WorkspaceDebugPanel /> : null}
          {active_panel === "design_playground" ? <__DesignPlayground /> : null}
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
    violence_district: patch.violence_district ?? settings.violence_district,
    universal: {
      ...settings.universal,
      ...patch.universal,
      aimbot: {
        ...settings.universal.aimbot,
        ...patch.universal?.aimbot,
      },
      silent_aim: {
        ...settings.universal.silent_aim,
        ...patch.universal?.silent_aim,
      },
      triggerbot: {
        ...settings.universal.triggerbot,
        ...patch.universal?.triggerbot,
      },
      esp: {
        ...settings.universal.esp,
        ...patch.universal?.esp,
      },
      player_mods: {
        ...settings.universal.player_mods,
        ...patch.universal?.player_mods,
        walkspeed: {
          ...settings.universal.player_mods.walkspeed,
          ...patch.universal?.player_mods?.walkspeed,
          binding: { ...settings.universal.player_mods.walkspeed.binding, ...patch.universal?.player_mods?.walkspeed?.binding },
        },
        jump_power: {
          ...settings.universal.player_mods.jump_power,
          ...patch.universal?.player_mods?.jump_power,
          binding: { ...settings.universal.player_mods.jump_power.binding, ...patch.universal?.player_mods?.jump_power?.binding },
        },
        camera_fov: {
          ...settings.universal.player_mods.camera_fov,
          ...patch.universal?.player_mods?.camera_fov,
          binding: { ...settings.universal.player_mods.camera_fov.binding, ...patch.universal?.player_mods?.camera_fov?.binding },
        },
        noclip: { ...settings.universal.player_mods.noclip, ...patch.universal?.player_mods?.noclip },
        fly: {
          ...settings.universal.player_mods.fly,
          ...patch.universal?.player_mods?.fly,
          binding: { ...settings.universal.player_mods.fly.binding, ...patch.universal?.player_mods?.fly?.binding },
        },
        spinbot: {
          ...settings.universal.player_mods.spinbot,
          ...patch.universal?.player_mods?.spinbot,
          binding: { ...settings.universal.player_mods.spinbot.binding, ...patch.universal?.player_mods?.spinbot?.binding },
        },
      },
      fastflags: {
        ...settings.universal.fastflags,
        ...patch.universal?.fastflags,
      },
    },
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

function auth_failure_message(code: string | null) {

  switch (code) {
    case null: return null;
    case "AUTH_DENIED": return "This license is invalid or is not assigned to this client.";
    case "ENTITLEMENT_BANNED": return "This license is banned.";
    case "ENTITLEMENT_EXPIRED": return "This license has expired.";
    case "ENTITLEMENT_FROZEN": return "This license is frozen.";
    case "DEVICE_ALREADY_BOUND":
    case "DEVICE_MISMATCH": return "This license is bound to another device.";
    case "DEVICE_REVOKED": return "This device has been revoked.";
    case "SCRIPT_DISABLED": return "This client is disabled on the authentication server.";
    case "RELEASE_REVOKED": return "This client release has been revoked.";
    case "CLIENT_OUTDATED": return "This client must be updated.";
    case "CLIENT_NOT_CONFIGURED": return "This client release is not configured.";
    case "RATE_LIMITED": return "Too many authentication attempts. Try again shortly.";
    case "AUTH_UNAVAILABLE": return "Authentication service is unavailable.";
    case "SESSION_EXPIRED":
    case "lease_expired": return "Your session expired. Sign in again.";
    default: return `Authentication failed (${code}).`;
  }

}

/**begin __app */
export function __App() {

  const [auth_error, set_auth_error]        = useState<string | null>(null);
  const [authenticated, set_authenticated] = useState(false);
  const restore_request                     = useRef<ReturnType<typeof restore_saved_login> | null>(null);

  useEffect(() => {

    let disposed = false;
    let unlisten: (() => void) | null = null;
    restore_request.current ??= restore_saved_login();
    void restore_request.current
      .then((state) => {

        if (!disposed) {
          set_authenticated(state.status === "active");
          set_auth_error(auth_failure_message(state.failure_code));
        }

      })
      .catch(() => {

        if (!disposed) set_authenticated(false);

      });
    void listen_auth_state((state) => {

        if (!disposed) {
          set_authenticated(state.status === "active");
          set_auth_error(auth_failure_message(state.failure_code));
        }

    }).then((stop) => {

      if (disposed) stop();
      else unlisten = stop;

    });
    return () => {

      disposed = true;
      unlisten?.();

    };

  }, []);

  const handle_login = async (license: string) => {

    set_auth_error(null);
    try {
      const state = await login_with_license(license);
      if (state.status !== "active") throw new Error("Authentication did not activate this client.");
      set_authenticated(true);
    } catch (failure) {
      const state   = await get_auth_state().catch(() => null);
      const message = auth_failure_message(state?.failure_code ?? null);
      set_auth_error(message);
      if (message) throw new Error(message);
      throw failure;
    }

  };

  const handle_sign_out = () => {

    void sign_out().then(() => set_authenticated(false));

  };

  return (

    authenticated ? (
      <motion.div animate={{ opacity: 1 }} className="size-full" initial={{ opacity: 0 }} transition={{ duration: 0.24 }}>
        <__ControlPanel on_sign_out={handle_sign_out} />
      </motion.div>
    ) : (
      <__LoginPage auth_error={auth_error} on_login={handle_login} />
    )

  );

}
