import { AnimatePresence } from "motion/react";
import { lazy, Suspense, useEffect, useLayoutEffect, useRef, useState } from "react";

import { __settings_frame as __SettingsFrame } from "../components/layout/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../lib/bridge/__bridge";
import type { hotkey_batch_request } from "../lib/input/__hotkeys";
import type { app_state, settings_snapshot, settings_store } from "../lib/settings/__store";
import { shallow_equal, use_settings } from "../lib/settings/__use_settings";
import {
  __current_game_thumbnail,
  __feature_groups,
  __game_labels,
  __game_thumbnails,
  __profile_first,
  __section_labels,
  type feature_section,
  type game_id
} from "./__feature_catalog";
import { __game_notice as __GameNotice } from "./__game_notice";
import type { bladeball_combat_page } from "./games/bladeball/combat/__combat";
import type { bladeball_profile_page } from "./games/bladeball/__profile";
import type { universal_combat_page } from "./games/universal/__combat";
import type { universal_configs_page } from "./games/universal/__configs";
import type { universal_misc_page } from "./games/universal/__utilities";
import type { universal_player_page } from "./games/universal/player/__player";
import type { universal_visual_page } from "./games/universal/visuals/__visuals";
import type { universal_world_page } from "./games/universal/world/__world";
import type { violence_district_page } from "./games/violence_district/__profile";
import {
  __game_preview_switcher as __GamePreviewSwitcher,
  type preview_game_id
} from "./previews/__game_preview_switcher";

const __BladeBallCombat  = lazy(() =>
  import("./games/bladeball/combat/__combat").then((module) => ({ default: module.__blade_ball_combat }))
);
const __BladeBallAssist  = lazy(() =>
  import("./games/bladeball/combat/__assist").then((module) => ({ default: module.__blade_ball_assist }))
);
const __BladeBallProfile = lazy(() =>
  import("./games/bladeball/__profile").then((module) => ({ default: module.__blade_ball_profile }))
);
/* keep the skin changer ui hidden until the model swap works.
const __BladeBallSwords = lazy(() => import("./games/bladeball/__swords").then((module) => ({ default: module.__blade_ball_swords })));
*/
const __BladeBallVisuals   = lazy(() =>
  import("./games/bladeball/__visuals").then((module) => ({ default: module.__blade_ball_visuals }))
);
const __UniversalCombat    = lazy(() =>
  import("./games/universal/__combat").then((module) => ({ default: module.__universal_combat }))
);
const __UniversalConfigs   = lazy(() =>
  import("./games/universal/__configs").then((module) => ({ default: module.__universal_configs }))
);
const __UniversalNpcs      = lazy(() =>
  import("./games/universal/__npcs").then((module) => ({ default: module.__universal_npcs }))
);
const __UniversalPlayer    = lazy(() =>
  import("./games/universal/player/__player").then((module) => ({ default: module.__universal_player }))
);
const __UniversalUtilities = lazy(() =>
  import("./games/universal/__utilities").then((module) => ({ default: module.__universal_utilities }))
);
const __UniversalVisuals   = lazy(() =>
  import("./games/universal/visuals/__visuals").then((module) => ({ default: module.__universal_visuals }))
);
const __UniversalWorld     = lazy(() =>
  import("./games/universal/world/__world").then((module) => ({ default: module.__universal_world }))
);
const __ViolenceDistrict   = lazy(() =>
  import("./games/violence_district/__profile").then((module) => ({ default: module.__violence_district }))
);

type features_props = {
  on_close: () => void;
  on_hotkey_batch_change?: ((request: hotkey_batch_request) => void) | undefined;
  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  on_prompt_exit_complete?: (() => void) | undefined;
  preview_active?: boolean;
  prompt_active?: boolean;
  store?: settings_store | undefined;
};

type feature_home_state = {
  game_name: string | null;
  thumbnail_url: string | null;
};

type detected_game = {
  game: game_id | null;
  thumbnail_url: string;
};

const __universal_preview_frame = "universal-visuals-preview";
const __vd_preview_frame        = "vd-visuals-preview";
const __universal_preview_pages = new Set<feature_section>([
  "universal_player_esp",
  "universal_chams",
  "universal_crosshair",
  "universal_indicators",
  "universal_radar"
]);

function select_features(snapshot: settings_snapshot) {

  return {
    profile_error: snapshot.state?.profile_error,
    selected_game: snapshot.state?.selected_game,
    state_epoch: snapshot.state?.state_epoch,
    target_generation: snapshot.state?.target_generation
  };

}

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

  if (game === "blade_ball") return "blade_ball";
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
    violence_district: "vd"

  };

  __url.searchParams.set("game", __game_param[game]);
  window.history.replaceState(window.history.state, "", `${__url.pathname}${__url.search}${__url.hash}`);

}

/**begin features */
export function __features({
  on_close,
  on_hotkey_batch_change,
  on_hotkey_change,
  on_prompt_exit_complete,
  preview_active = true,
  prompt_active = true,
  store
}: features_props) {

  const __FeaturePage = __feature_page;

  const __mode                                 = get_runtime_mode();
  const __backend                              = __mode !== "template";
  const __snapshot                             = use_settings(store, select_features, shallow_equal);
  const __template_param                       = new URLSearchParams(window.location.search).get("game");
  const __template_game                        = resolve_preview_game(__template_param);
  const __profile_request                      = useRef(0);
  const __detected_identity                    = useRef<string | null>(__backend ? null : `preview:${__template_game}`);
  const [profile, set_profile]                 = useState<game_id | null>(null);
  const [section, set_section]                 = useState<feature_section | null>(null);
  const [show_prompt, set_show_prompt]         = useState(true);
  const [run_error, set_run_error]             = useState<string | null>(null);
  const [running, set_running]                 = useState(false);
  const [vd_preview_open, set_vd_preview_open] = useState(false);
  const [detected, set_detected]               = useState<detected_game>({
    game: __backend ? null : __template_game,
    thumbnail_url: __backend ? "" : preview_game_thumbnail(__template_game)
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
          thumbnail_url: game_thumbnail(__supported, state.thumbnail_url)
        });
        if (__changed && __snapshot.selected_game !== runtime_profile(__supported)) set_show_prompt(true);

      })
      .catch(() => undefined);

    return () => {

      __active = false;

    };

  }, [__backend, __snapshot.target_generation]);

  useLayoutEffect(() => {

    if (!__backend || !store || profile !== null) return;
    const __selected = __snapshot.selected_game;
    if (__selected === null || __selected === undefined || __selected !== detected.game) return;

    set_profile(__selected);
    set_section(__profile_first[__selected]);
    set_show_prompt(false);
    set_run_error(null);

  }, [__backend, __snapshot.selected_game, detected.game, profile, store]);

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

  useEffect(
    () => () => {

      __profile_request.current += 1;

    },
    []
  );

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

        if (__current?.selected_game !== null)
          throw new Error("The backend did not confirm that the game profile was unselected.");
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
      {!__backend ? (
        <__GamePreviewSwitcher
          active_game = {profile ?? detected.game ?? __template_game}
          on_select   = {select_preview_game}
        />
      ) : null}
      {profile !== null && section !== null ? (
        <__SettingsFrame
          active_id    = {section}
          close_label  = "Close features"
          dialog_label = {`${__game_labels[profile]} features`}
          groups       = {__feature_groups[profile]}
          layout_id    = "feature-sections"
          nav_label    = {`${__game_labels[profile]} feature sections`}
          on_close     = {on_close}
          on_navigate={(next) => {

            set_vd_preview_open(false);
            set_section(next);

          }}
          overlay_label = "Features overlay"
          title         = {__section_labels[section]}
          {...(__universal_preview_pages.has(section)
            ? { side_frame: { id: __universal_preview_frame, label: `${__game_labels[profile]} visuals preview` } }
            : section === "vd_visuals" && vd_preview_open && preview_active
              ? { side_frame: { id: __vd_preview_frame, label: "Violence District visuals preview" } }
              : {})}
        >
          <Suspense fallback={null}>
            <__FeaturePage
              key                    = {`feature-page-${section}`}
              on_hotkey_batch_change = {on_hotkey_batch_change}
              on_hotkey_change       = {on_hotkey_change}
              on_unselect_game       = {() => void unselect_game()}
              preview_active         = {preview_active}
              on_vd_preview_change   = {set_vd_preview_open}
              unselect_error         = {run_error}
              unselecting            = {running}
              vd_preview_open        = {vd_preview_open}
              section                = {section}
              store                  = {store}
            />
          </Suspense>
        </__SettingsFrame>
      ) : null}
      <AnimatePresence
        onExitComplete={() => {

          if (!prompt_active) on_prompt_exit_complete?.();

        }}
      >
        {prompt_active && show_prompt && detected.game !== null ? (
          <__GameNotice
            detected = {detected as detected_game & { game: game_id }}
            error    = {run_error}
            key      = {detected.game}
            on_close = {() => set_show_prompt(false)}
            on_run   = {() => void run_game(detected.game)}
            running  = {running}
          />
        ) : null}
      </AnimatePresence>
    </>

  );

}

function __feature_page({
  on_hotkey_batch_change,
  on_hotkey_change,
  on_unselect_game,
  on_vd_preview_change,
  preview_active,
  section,
  store,
  unselect_error,
  unselecting,
  vd_preview_open
}: {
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

  if (section === "blade_assist") return <__BladeBallAssist store={store} />;
  if (
    [
      "blade_auto_parry",
      "blade_ability_detection",
      "blade_auto_curve",
      "blade_triggerbot",
      "blade_ability_triggerbot"
    ].includes(section)
  ) {
    return <__BladeBallCombat page={section as bladeball_combat_page} store={store} />;
  }
  if (
    [
      "blade_application",
      "blade_ball_stats",
      "blade_configs",
      "blade_fastflags",
      "blade_interface",
      "blade_manual_spam",
      "blade_player_camera",
      "blade_player_movement",
      "blade_ranked_tracker",
      "blade_auto_spam"
    ].includes(section)
  ) {
    return <__BladeBallProfile page={section as bladeball_profile_page} store={store} />;
  }
  if (section === "blade_ability_esp") return <__BladeBallVisuals store={store} />;
  /* if (section === "blade_swords") return <__BladeBallSwords />; */
  if (section.startsWith("vd_"))
    return (

      <__ViolenceDistrict
        on_preview_change = {on_vd_preview_change}
        on_unselect_game  = {on_unselect_game}
        page              = {section as violence_district_page}
        preview_active    = {preview_active}
        preview_host_id   = {__vd_preview_frame}
        preview_open      = {vd_preview_open}
        store             = {store}
        unselect_error    = {unselect_error}
        unselecting       = {unselecting}
      />

    );
  if (["universal_aimbot", "universal_silent_aim", "universal_trigger_bot"].includes(section)) {
    return (

      <__UniversalCombat on_hotkey_change={on_hotkey_change} page={section as universal_combat_page} store={store} />

    );
  }
  if (section === "universal_npcs") return <__UniversalNpcs store={store} />;
  if (
    [
      "universal_avatar",
      "universal_chams",
      "universal_crosshair",
      "universal_indicators",
      "universal_player_esp",
      "universal_radar"
    ].includes(section)
  ) {
    return (

      <__UniversalVisuals
        page            = {section as universal_visual_page}
        preview_active  = {preview_active}
        preview_host_id = {__universal_preview_frame}
        store           = {store}
      />

    );
  }
  if (["universal_camera", "universal_lighting"].includes(section)) {
    return (

      <__UniversalWorld on_hotkey_change={on_hotkey_change} page={section as universal_world_page} store={store} />

    );
  }
  if (["universal_character", "universal_movement"].includes(section)) {
    return (

      <__UniversalPlayer on_hotkey_change={on_hotkey_change} page={section as universal_player_page} store={store} />

    );
  }
  if (["universal_automation", "universal_server"].includes(section)) {
    return (

      <__UniversalUtilities on_hotkey_change={on_hotkey_change} page={section as universal_misc_page} store={store} />

    );
  }
  if (["universal_configs", "universal_presets"].includes(section)) {
    return (

      <__UniversalConfigs
        on_hotkey_batch_change = {on_hotkey_batch_change}
        on_hotkey_change       = {on_hotkey_change}
        page                   = {section as universal_configs_page}
        store                  = {store}
      />

    );
  }
  return null;

}
