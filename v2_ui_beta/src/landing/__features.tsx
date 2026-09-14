import {
  RiCloseLine,
  RiCrosshair2Line,
  RiEyeLine,
  RiFocus3Line,
  RiGhost2Line,
  RiRadarLine,
  RiRobot2Line,
  RiSettings3Line,
  RiToolsLine,
  RiUser3Line,
} from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion, type Variants } from "motion/react";
import { lazy, Suspense, useEffect, useLayoutEffect, useRef, useState } from "react";

import {
  __SettingsFrame,
  type settings_frame_group,
} from "../components/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../lib/__bridge";
import type { hotkey_batch_request } from "../lib/__hotkeys";
import type { app_state, settings_snapshot, settings_store } from "../lib/__settings_state";
import { shallow_equal, use_settings } from "../lib/__use_settings";
import type { bladeball_combat_page } from "./__bladeball_combat";
import type { bladeball_profile_page } from "./__bladeball_profile";
import { __GamePreviewSwitcher, type preview_game_id } from "./__game_preview_switcher";
import type { universal_combat_page } from "./__universal_combat";
import type { universal_configs_page } from "./__universal_configs";
import type { universal_misc_page } from "./__universal_utilities";
import type { universal_player_page } from "./__universal_player";
import type { universal_settings_page } from "./__universal_settings";
import type { universal_visual_page } from "./__universal_visuals";
import type { universal_world_page } from "./__universal_world";
import type { violence_district_page } from "./__violence_district";

const __BladeBallCombat = lazy(() => import("./__bladeball_combat").then((module) => ({ default: module.__BladeBallCombat })));
const __BladeBallProfile = lazy(() => import("./__bladeball_profile").then((module) => ({ default: module.__BladeBallProfile })));
const __BladeBallVisuals = lazy(() => import("./__bladeball_visuals").then((module) => ({ default: module.__BladeBallVisuals })));
const __UniversalCombat = lazy(() => import("./__universal_combat").then((module) => ({ default: module.__UniversalCombat })));
const __UniversalConfigs = lazy(() => import("./__universal_configs").then((module) => ({ default: module.__UniversalConfigs })));
const __UniversalNpcs = lazy(() => import("./__universal_npcs").then((module) => ({ default: module.__UniversalNpcs })));
const __UniversalPlayer = lazy(() => import("./__universal_player").then((module) => ({ default: module.__UniversalPlayer })));
const __UniversalSettings = lazy(() => import("./__universal_settings").then((module) => ({ default: module.__UniversalSettings })));
const __UniversalUtilities = lazy(() => import("./__universal_utilities").then((module) => ({ default: module.__UniversalUtilities })));
const __UniversalVisuals = lazy(() => import("./__universal_visuals").then((module) => ({ default: module.__UniversalVisuals })));
const __UniversalWorld = lazy(() => import("./__universal_world").then((module) => ({ default: module.__UniversalWorld })));
const __ViolenceDistrict = lazy(() => import("./__violence_district").then((module) => ({ default: module.__ViolenceDistrict })));

type features_props = {

  on_close: () => void;
  on_hotkey_batch_change?: ((request: hotkey_batch_request) => void) | undefined;
  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  on_prompt_exit_complete?: (() => void) | undefined;
  preview_active?: boolean;
  prompt_active?: boolean;
  store?: settings_store | undefined;

};

type game_id = preview_game_id;
type supported_game_id = game_id;
type universal_feature_configs_page = Exclude<universal_configs_page, "universal_keybinds">;
type universal_feature_player_page = Exclude<universal_player_page, "universal_player_list">;
type universal_feature_settings_page = Exclude<universal_settings_page, "universal_settings_diagnostics">;
type feature_section =
  | "blade_application"
  | "blade_ability_detection"
  | "blade_ability_esp"
  | "blade_ability_triggerbot"
  | "blade_auto_curve"
  | "blade_auto_parry"
  | "blade_auto_spam"
  | "blade_ball_stats"
  | "blade_configs"
  | "blade_fastflags"
  | "blade_interface"
  | "blade_manual_spam"
  | "blade_player_camera"
  | "blade_player_movement"
  | "blade_ranked_tracker"
  | "blade_triggerbot"
  | universal_combat_page
  | universal_feature_configs_page
  | "universal_npcs"
  | universal_misc_page
  | universal_feature_player_page
  | universal_feature_settings_page
  | universal_visual_page
  | universal_world_page
  | violence_district_page;

type feature_home_state = {

  game_name: string | null;
  thumbnail_url: string | null;

};

type detected_game = {

  game: supported_game_id | null;
  thumbnail_url: string;

};

const __feature_groups_base: Record<Exclude<game_id, "hypershot">, readonly settings_frame_group<feature_section>[]> = {

  blade_ball: [

    {

      label: "Combat",
      items: [

        {

          children: [

            { icon: RiCrosshair2Line, id: "blade_auto_parry", label: "Auto Parry" },
            { icon: RiRadarLine, id: "blade_ability_detection", label: "Ability Detection" },
            { icon: RiToolsLine, id: "blade_auto_curve", label: "Curve" },

          ],
          icon: RiCrosshair2Line,
          label: "Auto Parry",

        },
        {

          children: [

            { icon: RiFocus3Line, id: "blade_triggerbot", label: "Triggerbot" },
            { icon: RiRadarLine, id: "blade_ability_triggerbot", label: "Ability Triggerbot" },

          ],
          icon: RiFocus3Line,
          label: "Triggerbot",

        },
        {

          children: [

            { icon: RiToolsLine, id: "blade_auto_spam", label: "Auto Spam" },
            { icon: RiToolsLine, id: "blade_manual_spam", label: "Manual Spam" },

          ],
          icon: RiToolsLine,
          label: "Spam",

        },

      ],

    },
    {

      label: "Visuals",
      items: [

        { icon: RiRadarLine, id: "blade_ball_stats", label: "Ball Stats" },
        { icon: RiEyeLine, id: "blade_ability_esp", label: "Ability ESP" },

      ],

    },
    {

      label: "Player",
      items: [

        { icon: RiUser3Line, id: "blade_player_movement", label: "Movement" },
        { icon: RiSettings3Line, id: "blade_player_camera", label: "Camera" },

      ],

    },
    {

      label: "Utilities",
      items: [

        { icon: RiToolsLine, id: "blade_fastflags", label: "FastFlags" },
        { icon: RiRadarLine, id: "blade_ranked_tracker", label: "Ranked Tracker" },

      ],

    },
    {

      label: "Settings",
      items: [

        { icon: RiSettings3Line, id: "blade_interface", label: "Interface" },
        { icon: RiSettings3Line, id: "blade_configs", label: "Configs" },
        { icon: RiSettings3Line, id: "blade_application", label: "Application" },

      ],

    },

  ],
  universal: [

    {

      label: "Universal",
      items: [

        {

          children: [

            { icon: RiFocus3Line, id: "universal_aimbot", label: "Aimbot" },
            { icon: RiGhost2Line, id: "universal_silent_aim", label: "Silent Aim" },
            { icon: RiCrosshair2Line, id: "universal_trigger_bot", label: "Triggerbot" },

          ],
          icon: RiFocus3Line,
          label: "Aiming",

        },
        {

          children: [

            { icon: RiEyeLine, id: "universal_player_esp", label: "Player ESP" },
            { icon: RiRobot2Line, id: "universal_npcs", label: "NPC" },
            { icon: RiEyeLine, id: "universal_chams", label: "Chams" },
            { icon: RiFocus3Line, id: "universal_indicators", label: "Indicators" },
            { icon: RiRadarLine, id: "universal_radar", label: "Radar" },
            { icon: RiCrosshair2Line, id: "universal_crosshair", label: "Crosshair" },

          ],
          icon: RiEyeLine,
          label: "Visuals",

        },
        {

          children: [

            { icon: RiEyeLine, id: "universal_lighting", label: "Lighting" },
            { icon: RiFocus3Line, id: "universal_camera", label: "Camera" },

          ],
          icon: RiRadarLine,
          label: "World",

        },
        {

          children: [

            { icon: RiUser3Line, id: "universal_movement", label: "Movement" },
            { icon: RiUser3Line, id: "universal_character", label: "Character" },

          ],
          icon: RiUser3Line,
          label: "Player",

        },
        {

          children: [

            { icon: RiToolsLine, id: "universal_automation", label: "Automation" },
            { icon: RiRadarLine, id: "universal_server", label: "Server" },

          ],
          icon: RiToolsLine,
          label: "Misc",

        },
        {

          children: [

            { icon: RiSettings3Line, id: "universal_configs", label: "Configs" },
            { icon: RiFocus3Line, id: "universal_presets", label: "Presets" },

          ],
          icon: RiCrosshair2Line,
          label: "Configs",

        },
        {

          children: [

            { icon: RiSettings3Line, id: "universal_settings_general", label: "General" },
            { icon: RiEyeLine, id: "universal_settings_appearance", label: "Appearance" },
            { icon: RiEyeLine, id: "universal_settings_overlay", label: "Overlay" },

          ],
          icon: RiSettings3Line,
          label: "Settings",

        },

      ],

    },

  ],
  violence_district: [

    {

      label: "Violence District",
      items: [

        { aria_label: "Violence District Combat", icon: RiCrosshair2Line, id: "vd_combat", label: "Combat" },
        { aria_label: "Violence District Visuals", icon: RiEyeLine, id: "vd_visuals", label: "Visuals" },
        { aria_label: "Violence District World", icon: RiRadarLine, id: "vd_world", label: "World" },
        { aria_label: "Violence District Player", icon: RiUser3Line, id: "vd_player", label: "Player" },
        { aria_label: "Violence District Misc", icon: RiToolsLine, id: "vd_misc", label: "Misc" },
        { aria_label: "Violence District Settings", icon: RiSettings3Line, id: "vd_settings", label: "Settings" },

      ],

    },

  ],

};

const __feature_groups: Record<game_id, readonly settings_frame_group<feature_section>[]> = {

  ...__feature_groups_base,
  hypershot: __feature_groups_base.universal.map((group) => ({ ...group, label: group.label === "Universal" ? "Hypershot" : group.label })),

};

const __game_labels: Record<game_id, string> = {

  blade_ball: "Blade Ball",
  hypershot: "Hypershot",
  universal: "Universal",
  violence_district: "Violence District",

};

const __universal_preview_frame = "universal-visuals-preview";
const __vd_preview_frame        = "vd-visuals-preview";
const __universal_preview_pages = new Set<feature_section>([

  "universal_player_esp",
  "universal_chams",
  "universal_crosshair",
  "universal_indicators",
  "universal_radar",

]);

function select_features(snapshot: settings_snapshot) {

  return {

    profile_error: snapshot.state?.profile_error,
    selected_game: snapshot.state?.selected_game,
    state_epoch: snapshot.state?.state_epoch,
    target_generation: snapshot.state?.target_generation,

  };

}

const __game_thumbnails: Record<supported_game_id, string> = {

  blade_ball: "https://tr.rbxcdn.com/180DAY-be150ba07c74cd57deb31791c2675323/768/432/Image/Webp/noFilter",
  hypershot: "",
  universal: "",
  violence_district: "https://tr.rbxcdn.com/180DAY-2864a58c935a65e12f5c662fa877c21a/768/432/Image/Webp/noFilter",

};

const __current_game_thumbnail = "/__current-game-thumbnail";

const __game_meta: Record<supported_game_id, { description: string }> = {

  blade_ball: {

    description: "Supported game detected: Blade Ball. Run its profile to continue.",

  },
  hypershot: {

    description: "Supported game detected: Hypershot. Run its Universal-based profile to continue.",

  },
  universal: {

    description: "Run the Universal profile to continue.",

  },
  violence_district: {

    description: "Supported game detected: Violence District. Run its profile to continue.",

  },

};

type game_notice_motion = {

  index: number;
  last: number;
  reduced: boolean;

};

type game_notice_frame_motion = {

  item_count: number;
  reduced: boolean;

};

const __game_notice_frame: Variants = {

  exit: ({ item_count, reduced }: game_notice_frame_motion) => ({

    opacity: 0,
    scale: reduced ? 1 : 0.975,
    transition: reduced
      ? { duration: 0.1, ease: [0.22, 1, 0.36, 1] }
      : { delay: Math.max(0, item_count - 1) * 0.04 + 0.08, duration: 0.17, ease: [0.22, 1, 0.36, 1] },
    y: reduced ? 0 : -18,

  }),
  hidden: ({ reduced }: game_notice_frame_motion) => ({

    opacity: 0,
    scale: reduced ? 1 : 0.985,
    y: reduced ? 0 : -22,

  }),
  visible: ({ reduced }: game_notice_frame_motion) => ({

    opacity: 1,
    scale: 1,
    transition: reduced
      ? { duration: 0.12, ease: [0.22, 1, 0.36, 1] }
      : { duration: 0.2, ease: [0.22, 1, 0.36, 1] },
    y: 0,

  }),

};

const __game_notice_item: Variants = {

  exit: ({ index, last, reduced }: game_notice_motion) => ({

    opacity: 0,
    transition: reduced
      ? { duration: 0.08, ease: [0.22, 1, 0.36, 1] }
      : { delay: Math.max(0, last - index) * 0.04, duration: 0.13, ease: [0.22, 1, 0.36, 1] },
    y: reduced ? 0 : -6,

  }),
  hidden: ({ reduced }: game_notice_motion) => ({

    opacity: 0,
    scale: reduced ? 1 : 0.98,
    y: reduced ? 0 : -8,

  }),
  visible: ({ index, reduced }: game_notice_motion) => ({

    opacity: 1,
    scale: 1,
    transition: reduced
      ? { duration: 0.08, ease: [0.22, 1, 0.36, 1] }
      : { delay: 0.12 + index * 0.075, duration: 0.18, ease: [0.22, 1, 0.36, 1] },
    y: 0,

  }),

};

const __profile_first: Record<game_id, feature_section> = {

  blade_ball: "blade_auto_parry",
  hypershot: "universal_aimbot",
  universal: "universal_aimbot",
  violence_district: "vd_combat",

};

const __section_labels: Record<feature_section, string> = {

  blade_application: "Application",
  blade_ability_detection: "Ability Detection",
  blade_ability_esp: "Ability ESP",
  blade_ability_triggerbot: "Ability Triggerbot",
  blade_auto_curve: "Auto Curve",
  blade_auto_parry: "Auto Parry",
  blade_auto_spam: "Auto Spam",
  blade_ball_stats: "Ball Stats",
  blade_configs: "Configs",
  blade_fastflags: "FastFlags",
  blade_interface: "Interface",
  blade_manual_spam: "Manual Spam",
  blade_player_camera: "Camera",
  blade_player_movement: "Movement",
  blade_ranked_tracker: "Ranked Tracker",
  blade_triggerbot: "Triggerbot",
  universal_aimbot: "Aimbot",
  universal_automation: "Automation",
  universal_camera: "Camera",
  universal_chams: "Chams",
  universal_character: "Character",
  universal_configs: "Configs",
  universal_crosshair: "Crosshair",
  universal_indicators: "Indicators",
  universal_lighting: "Lighting",
  universal_movement: "Movement",
  universal_npcs: "NPC",
  universal_player_esp: "Player ESP",
  universal_presets: "Presets",
  universal_radar: "Radar",
  universal_server: "Server",
  universal_settings_appearance: "Appearance",
  universal_settings_general: "General",
  universal_settings_overlay: "Overlay",
  universal_silent_aim: "Silent Aim",
  universal_trigger_bot: "Triggerbot",
  vd_combat: "Combat",
  vd_misc: "Misc",
  vd_player: "Player",
  vd_settings: "Settings",
  vd_visuals: "Visuals",
  vd_world: "World",

};

function resolve_game(game_name: string | null): game_id {

  const __name = game_name?.trim().toLowerCase() ?? "";

  if (__name.includes("blade ball")) return "blade_ball";
  if (__name.includes("hypershot")) return "hypershot";
  if (__name.includes("violence district")) return "violence_district";

  return "universal";

}

function error_text(error: unknown) {

  return error instanceof Error ? error.message : String(error);

}

function runtime_profile(game: game_id) {

  if (game === "hypershot") return "hypershot";
  if (game === "violence_district") return "violence_district";

  return "universal";

}

function resolve_preview_game(value: string | null): preview_game_id {

  if (value === "vd" || value === "violence_district") return "violence_district";
  if (value === "hypershot") return "hypershot";
  if (value === "universal") return "universal";

  return "blade_ball";

}

function preview_game_thumbnail(game: preview_game_id) {

  return game === "universal" ? __current_game_thumbnail : __game_thumbnails[game];

}

function game_thumbnail(game: game_id, current: string | null) {

  return current?.trim() || __game_thumbnails[game];

}

function set_preview_game_url(game: preview_game_id) {

  const __url = new URL(window.location.href);
  const __game_param: Record<preview_game_id, string> = {

    blade_ball: "bb",
    hypershot: "hypershot",
    universal: "universal",
    violence_district: "vd",

  };

  __url.searchParams.set("game", __game_param[game]);
  window.history.replaceState(window.history.state, "", `${__url.pathname}${__url.search}${__url.hash}`);

}

/**begin features */
export function __Features({ on_close, on_hotkey_batch_change, on_hotkey_change, on_prompt_exit_complete, preview_active = true, prompt_active = true, store }: features_props) {

  const __mode                         = get_runtime_mode();
  const __backend                      = __mode !== "template";
  const __snapshot                     = use_settings(store, select_features, shallow_equal);
  const __template_param               = new URLSearchParams(window.location.search).get("game");
  const __template_game                = resolve_preview_game(__template_param);
  const __profile_request              = useRef(0);
  const __detected_identity            = useRef<string | null>(__backend ? null : `preview:${__template_game}`);
  const [profile, set_profile]         = useState<game_id | null>(null);
  const [section, set_section]         = useState<feature_section | null>(null);
  const [show_prompt, set_show_prompt] = useState(true);
  const [run_error, set_run_error]     = useState<string | null>(null);
  const [running, set_running]         = useState(false);
  const [vd_preview_open, set_vd_preview_open] = useState(false);
  const [detected, set_detected]       = useState<detected_game>({

    game: __backend ? null : __template_game,
    thumbnail_url: __backend ? "" : preview_game_thumbnail(__template_game),

  });
  const __prompt_available = show_prompt && detected.game !== null;

  useEffect(() => {

    if (prompt_active || __prompt_available) return;
    on_prompt_exit_complete?.();

  }, [__prompt_available, on_prompt_exit_complete, prompt_active]);

  useEffect(() => {

    if (!__backend) return;
    let __active = true;

    void invoke_backend<feature_home_state>("get_v2_home_state")
      .then((state) => {

        if (!__active) return;

        const __supported = resolve_game(state.game_name);
        const __identity  = __snapshot.target_generation ?? state.game_name?.trim().toLowerCase() ?? "universal";
        const __changed   = __detected_identity.current !== __identity;

        __detected_identity.current = __identity;

        set_detected({

          game: __supported,
          thumbnail_url: game_thumbnail(__supported, state.thumbnail_url),

        });
        if (__changed) set_show_prompt(true);

      })
      .catch(() => undefined);

    return () => {

      __active = false;

    };

  }, [__backend, __snapshot.target_generation]);

  useLayoutEffect(() => {

    if (!__backend || !store || profile === null) return;
    if (__snapshot.selected_game === runtime_profile(profile)) return;

    __profile_request.current += 1;
    set_vd_preview_open(false);
    set_profile(null);
    set_section(null);
    set_show_prompt(true);
    set_run_error(__snapshot.profile_error ?? null);
    set_running(false);

  }, [__backend, __snapshot.profile_error, __snapshot.selected_game, __snapshot.state_epoch, profile, store]);

  useEffect(() => () => {

    __profile_request.current += 1;

  }, []);

  async function run_game(game: game_id | null) {

    if (game === null) return;
    const __request = ++__profile_request.current;

    set_run_error(null);
    set_running(true);

    if (__backend) {

      const __runtime_profile = runtime_profile(game);

      try {

        const __state = await invoke_backend<app_state>("select_game_profile", { profile: __runtime_profile });

        if (__request !== __profile_request.current) return;
        store?.install?.(__state);
        const __current = store?.get_snapshot().state ?? __state;

        if (__current?.selected_game !== __runtime_profile) {

          throw new Error("The backend did not confirm the selected game profile.");

        }

      } catch (error) {

        if (__request !== __profile_request.current) return;
        set_run_error(error_text(error));
        set_running(false);
        return;

      }

    }

    if (__request !== __profile_request.current) return;
    set_profile(game);
    set_section(__profile_first[game]);
    set_show_prompt(false);
    set_running(false);

  }

  async function unselect_game() {

    const __request = ++__profile_request.current;

    set_run_error(null);
    set_running(true);
    if (__backend) {

      try {

        const __state = await invoke_backend<app_state>("select_game_profile", { profile: null });

        if (__request !== __profile_request.current) return;
        store?.install?.(__state);
        const __current = store?.get_snapshot().state ?? __state;

        if (__current?.selected_game !== null) throw new Error("The backend did not confirm that the game profile was unselected.");

      } catch (error) {

        if (__request !== __profile_request.current) return;
        set_run_error(error_text(error));
        set_running(false);
        return;

      }

    }
    if (__request !== __profile_request.current) return;
    set_vd_preview_open(false);
    set_profile(null);
    set_section(null);
    set_show_prompt(true);
    set_running(false);

  }

  function select_preview_game(game: preview_game_id) {

    set_preview_game_url(game);
    __detected_identity.current = `preview:${game}`;
    set_detected({ game, thumbnail_url: preview_game_thumbnail(game) });
    void run_game(game);

  }

  return (

    <>
      {!__backend ? <__GamePreviewSwitcher
        active_game={profile ?? detected.game ?? __template_game}
        on_select={select_preview_game}
      /> : null}
      {profile !== null && section !== null ? (

        <__SettingsFrame
          active_id={section}
          close_label="Close features"
          dialog_label={`${__game_labels[profile]} features`}
          groups={__feature_groups[profile]}
          layout_id="feature-sections"
          nav_label={`${__game_labels[profile]} feature sections`}
          on_close={on_close}
          on_navigate={(next) => { set_vd_preview_open(false); set_section(next); }}
          overlay_label="Features overlay"
          title={__section_labels[section]}
          {...(__universal_preview_pages.has(section) ? { side_frame: { id: __universal_preview_frame, label: `${__game_labels[profile]} visuals preview` } } : section === "vd_visuals" && vd_preview_open && preview_active ? { side_frame: { id: __vd_preview_frame, label: "Violence District visuals preview" } } : {})}
        >
          <Suspense fallback={null}>
            <__FeaturePage
              key={`feature-page-${section}`}
              on_hotkey_batch_change={on_hotkey_batch_change}
              on_hotkey_change={on_hotkey_change}
              on_unselect_game={() => void unselect_game()}
              preview_active={preview_active}
              on_vd_preview_change={set_vd_preview_open}
              unselect_error={run_error}
              unselecting={running}
              vd_preview_open={vd_preview_open}
              section={section}
              store={store}
            />
          </Suspense>
        </__SettingsFrame>

      ) : null}
      <AnimatePresence onExitComplete={() => {

        if (!prompt_active) on_prompt_exit_complete?.();

      }}>
        {prompt_active && show_prompt && detected.game !== null ? (

          <__GameNotice
            detected={detected as detected_game & { game: supported_game_id }}
            error={run_error}
            key={detected.game}
            on_close={() => set_show_prompt(false)}
            on_run={() => void run_game(detected.game)}
            on_universal={() => void run_game("universal")}
            running={running}
          />

        ) : null}
      </AnimatePresence>
    </>

  );

}

function __GameNotice({ detected, error, on_close, on_run, on_universal, running }: {

  detected: detected_game & { game: supported_game_id };
  error: string | null;
  on_close: () => void;
  on_run: () => void;
  on_universal: () => void;
  running: boolean;

}) {

  const __reduced_motion  = Boolean(useReducedMotion());
  const __meta            = __game_meta[detected.game];
  const __label           = __game_labels[detected.game];
  const __error_offset    = error ? 1 : 0;
  const __close_index     = 2 + __error_offset;
  const __universal_index = __close_index + 1;
  const __run_index       = detected.game === "universal" ? __universal_index : __universal_index + 1;
  const __item_motion     = (index: number): game_notice_motion => ({ index, last: __run_index, reduced: __reduced_motion });

  return (

    <motion.aside
      animate="visible"
      aria-label={`${__label} supported game`}
      className="absolute top-4 left-1/2 z-40 h-[150px] w-[480px] max-w-[calc(100vw-36px)] origin-top -translate-x-1/2 rounded-[26px] shadow-[0_18px_48px_rgba(0,0,0,0.48)]"
      custom={{ item_count: __run_index + 1, reduced: __reduced_motion } satisfies game_notice_frame_motion}
      data-motion-count={__run_index + 1}
      data-motion-stage="staggered-enter-reverse-exit"
      data-v2-frame="game-notice"
      exit="exit"
      initial="hidden"
      variants={__game_notice_frame}
    >
      <div className="absolute inset-0 overflow-hidden rounded-[26px] bg-[#090a0c]">
        {detected.thumbnail_url ? <>
          <img
            alt=""
            aria-hidden="true"
            className="absolute inset-0 size-full object-cover brightness-[0.54]"
            src={detected.thumbnail_url}
          />
          <img
            alt=""
            aria-hidden="true"
            className="v2-game-notice-edge-blur absolute inset-0 size-full object-cover brightness-[0.54]"
            src={detected.thumbnail_url}
          />
        </> : null}
        <div aria-hidden="true" className="absolute inset-0 rounded-[26px] ring-1 ring-inset ring-white/10" />

        <div className="relative z-10 flex h-full flex-col px-6 py-5 pr-20 [text-shadow:0_2px_12px_rgba(0,0,0,0.8)]">
          <motion.h2 animate="visible" className="m-0 text-[22px] leading-7 font-medium tracking-[-0.03em] text-white" custom={__item_motion(0)} data-motion-exit-order={__run_index} data-motion-item="title" data-motion-order="0" exit="exit" initial="hidden" variants={__game_notice_item}>{__label}</motion.h2>
          <motion.p animate="visible" className="mt-1 mb-0 max-w-[400px] text-[14px] leading-5 font-medium tracking-[-0.01em] text-white/78" custom={__item_motion(1)} data-motion-exit-order={__run_index - 1} data-motion-item="description" data-motion-order="1" exit="exit" initial="hidden" variants={__game_notice_item}>{__meta.description}</motion.p>
          <AnimatePresence initial={false}>
            {error ? <motion.p animate="visible" className="mt-1 mb-0 max-w-[340px] truncate text-[12px] leading-4 text-red-300" custom={__item_motion(2)} data-motion-exit-order={__run_index - 2} data-motion-item="error" data-motion-order="2" exit="exit" initial="hidden" role="alert" variants={__game_notice_item}>{error}</motion.p> : null}
          </AnimatePresence>
        </div>
        <motion.button
          animate="visible"
          aria-label={`Dismiss ${__label} prompt`}
          className="absolute top-4 right-5 z-20 grid size-8 cursor-pointer place-items-center border-0 bg-transparent p-0 text-white/72 outline-none focus-visible:ring-2 focus-visible:ring-white/80"
          custom={__item_motion(__close_index)}
          data-motion-exit-order={__run_index - __close_index}
          data-motion-item="close"
          data-motion-order={__close_index}
          exit="exit"
          initial="hidden"
          onClick={on_close}
          type="button"
          variants={__game_notice_item}
          whileHover={{ color: "rgba(255,255,255,1)" }}
          whileTap={{ scale: __reduced_motion ? 1 : 0.9 }}
        >
          <RiCloseLine aria-hidden="true" className="size-7" />
        </motion.button>
        {detected.game !== "universal" && <motion.button
          animate="visible"
          className="absolute right-[132px] bottom-4 z-20 h-10 cursor-pointer rounded-full border border-white/24 bg-black/24 px-4 text-[14px] font-medium text-white outline-none backdrop-blur-[18px] focus-visible:ring-2 focus-visible:ring-white/80"
          custom={__item_motion(__universal_index)}
          data-motion-exit-order={__run_index - __universal_index}
          data-motion-item="run-universal"
          data-motion-order={__universal_index}
          disabled={running}
          exit="exit"
          initial="hidden"
          onClick={on_universal}
          type="button"
          variants={__game_notice_item}
          whileHover={__reduced_motion ? {} : { scale: 1.025 }}
          whileTap={__reduced_motion ? {} : { scale: 0.97 }}
        >
          Run Universal
        </motion.button>}
        <motion.button
          animate="visible"
          className="absolute right-5 bottom-4 z-20 h-10 min-w-[96px] cursor-pointer rounded-full border border-white/24 bg-black/24 px-6 text-[15px] font-semibold text-white outline-none backdrop-blur-[18px] focus-visible:ring-2 focus-visible:ring-white/80"
          custom={__item_motion(__run_index)}
          data-motion-exit-order="0"
          data-motion-item="run"
          data-motion-order={__run_index}
          disabled={running}
          exit="exit"
          initial="hidden"
          onClick={on_run}
          type="button"
          variants={__game_notice_item}
          whileHover={__reduced_motion ? {} : { scale: 1.025 }}
          whileTap={__reduced_motion ? {} : { scale: 0.97 }}
        >
          <AnimatePresence initial={false} mode="wait">
            <motion.span
              animate={{ filter: "blur(0px)", opacity: 1, y: 0 }}
              className="block"
              exit={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, y: __reduced_motion ? 0 : -4 }}
              initial={{ filter: __reduced_motion ? "blur(0px)" : "blur(2px)", opacity: 0, y: __reduced_motion ? 0 : 4 }}
              key={running ? "running" : "run"}
              transition={{ duration: __reduced_motion ? 0 : 0.16, ease: [0.22, 1, 0.36, 1] }}
            >
              {running ? "Running..." : "Run"}
            </motion.span>
          </AnimatePresence>
        </motion.button>
      </div>
    </motion.aside>

  );

}

function __FeaturePage({ on_hotkey_batch_change, on_hotkey_change, on_unselect_game, on_vd_preview_change, preview_active, section, store, unselect_error, unselecting, vd_preview_open }: {

  on_hotkey_batch_change?: ((request: hotkey_batch_request) => void) | undefined;
  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  on_unselect_game: () => void;
  preview_active: boolean;
  on_vd_preview_change: (open: boolean) => void;
  vd_preview_open: boolean;
  section: feature_section;
  store?: settings_store | undefined;
  unselect_error: string | null;
  unselecting: boolean;

}) {

  if (["blade_auto_parry", "blade_ability_detection", "blade_auto_curve", "blade_triggerbot", "blade_ability_triggerbot"].includes(section)) {
    return <__BladeBallCombat page={section as bladeball_combat_page} store={store} />;
  }
  if (["blade_application", "blade_ball_stats", "blade_configs", "blade_fastflags", "blade_interface", "blade_manual_spam", "blade_player_camera", "blade_player_movement", "blade_ranked_tracker", "blade_auto_spam"].includes(section)) {
    return <__BladeBallProfile page={section as bladeball_profile_page} store={store} />;
  }
  if (section === "blade_ability_esp") return <__BladeBallVisuals store={store} />;
  if (section.startsWith("vd_")) return <__ViolenceDistrict on_preview_change={on_vd_preview_change} on_unselect_game={on_unselect_game} page={section as violence_district_page} preview_active={preview_active} preview_host_id={__vd_preview_frame} preview_open={vd_preview_open} store={store} unselect_error={unselect_error} unselecting={unselecting} />;
  if (["universal_aimbot", "universal_silent_aim", "universal_trigger_bot"].includes(section)) {
    return <__UniversalCombat on_hotkey_change={on_hotkey_change} page={section as universal_combat_page} store={store} />;
  }
  if (section === "universal_npcs") return <__UniversalNpcs store={store} />;
  if (["universal_chams", "universal_crosshair", "universal_indicators", "universal_player_esp", "universal_radar"].includes(section)) {
    return <__UniversalVisuals page={section as universal_visual_page} preview_active={preview_active} preview_host_id={__universal_preview_frame} store={store} />;
  }
  if (["universal_camera", "universal_lighting"].includes(section)) {
    return <__UniversalWorld on_hotkey_change={on_hotkey_change} page={section as universal_world_page} store={store} />;
  }
  if (["universal_character", "universal_movement"].includes(section)) {
    return <__UniversalPlayer on_hotkey_change={on_hotkey_change} page={section as universal_player_page} store={store} />;
  }
  if (["universal_automation", "universal_server"].includes(section)) {
    return <__UniversalUtilities on_hotkey_change={on_hotkey_change} page={section as universal_misc_page} store={store} />;
  }
  if (["universal_configs", "universal_presets"].includes(section)) {
    return <__UniversalConfigs on_hotkey_batch_change={on_hotkey_batch_change} on_hotkey_change={on_hotkey_change} page={section as universal_configs_page} store={store} />;
  }
  if (section.startsWith("universal_settings_")) {
    return <__UniversalSettings on_hotkey_change={on_hotkey_change} page={section as universal_settings_page} store={store} />;
  }

  return null;

}
