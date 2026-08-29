import {
  RiCloseLine,
  RiCrosshair2Line,
  RiEyeLine,
  RiFocus3Line,
  RiGhost2Line,
  RiRadarLine,
  RiSettings3Line,
  RiToolsLine,
  RiUser3Line,
} from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useState } from "react";

import {
  __SettingsFrame,
  type settings_frame_group,
} from "../components/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../lib/__bridge";
import type { settings_store } from "../lib/__settings_state";
import { __BladeBallVisuals } from "./__bladeball_visuals";
import { __UniversalCombat, type universal_combat_page } from "./__universal_combat";
import { __UniversalVisuals } from "./__universal_visuals";
import { __ViolenceDistrict, type violence_district_page } from "./__violence_district";

type features_props = {

  on_close: () => void;
  store?: settings_store | undefined;

};

type game_id = "blade_ball" | "universal" | "violence_district";
type supported_game_id = Exclude<game_id, "universal">;
type feature_section =
  | "blade_ability_esp"
  | "universal_aimbot"
  | "universal_silent_aim"
  | "universal_trigger_bot"
  | "universal_visuals"
  | violence_district_page;

type feature_home_state = {

  game_name: string | null;
  thumbnail_url: string | null;

};

type detected_game = {

  game: supported_game_id | null;
  thumbnail_url: string;

};

const __feature_groups: Record<game_id, readonly settings_frame_group<feature_section>[]> = {

  blade_ball: [

    {

      label: "Blade Ball",
      items: [

        { icon: RiEyeLine, id: "blade_ability_esp", label: "Ability ESP" },

      ],

    },

  ],
  universal: [

    {

      label: "Universal",
      items: [

        { icon: RiFocus3Line, id: "universal_aimbot", label: "Aimbot" },
        { icon: RiGhost2Line, id: "universal_silent_aim", label: "Silent Aim" },
        { icon: RiRadarLine, id: "universal_trigger_bot", label: "Trigger Bot" },
        { icon: RiEyeLine, id: "universal_visuals", label: "Visuals" },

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

const __game_labels: Record<game_id, string> = {

  blade_ball: "Blade Ball",
  universal: "Universal",
  violence_district: "Violence District",

};

const __universal_preview_frame = "universal-visuals-preview";

const __game_thumbnails: Record<supported_game_id, string> = {

  blade_ball: "https://tr.rbxcdn.com/180DAY-be150ba07c74cd57deb31791c2675323/768/432/Image/Webp/noFilter",
  violence_district: "https://tr.rbxcdn.com/180DAY-2864a58c935a65e12f5c662fa877c21a/768/432/Image/Webp/noFilter",

};

const __game_meta: Record<supported_game_id, { description: string }> = {

  blade_ball: {

    description: "Supported game detected: Blade Ball. Run its profile to continue.",

  },
  violence_district: {

    description: "Supported game detected: Violence District. Run its profile to continue.",

  },

};

const __profile_first: Record<game_id, feature_section> = {

  blade_ball: "blade_ability_esp",
  universal: "universal_aimbot",
  violence_district: "vd_combat",

};

const __section_labels: Record<feature_section, string> = {

  blade_ability_esp: "Ability ESP",
  universal_aimbot: "Aimbot",
  universal_silent_aim: "Silent Aim",
  universal_trigger_bot: "Trigger Bot",
  universal_visuals: "Visuals",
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
  if (__name.includes("violence district")) return "violence_district";

  return "universal";

}

/**begin features */
export function __Features({ on_close, store }: features_props) {

  const __mode                         = get_runtime_mode();
  const __backend                      = __mode !== "template";
  const [profile, set_profile]         = useState<game_id | null>(null);
  const [section, set_section]         = useState<feature_section | null>(null);
  const [show_prompt, set_show_prompt] = useState(true);
  const [detected, set_detected]       = useState<detected_game>({

    game: __backend ? null : "blade_ball",
    thumbnail_url: __backend ? "" : __game_thumbnails.blade_ball,

  });

  useEffect(() => {

    if (!__backend) return;
    let __active = true;

    void invoke_backend<feature_home_state>("get_v2_home_state")
      .then((state) => {

        if (!__active) return;

        const __game      = resolve_game(state.game_name);
        const __supported = __game === "universal" ? null : __game;

        set_detected({

          game: __supported,
          thumbnail_url: __supported === null ? "" : state.thumbnail_url ?? __game_thumbnails[__supported],

        });
        set_show_prompt(__supported !== null);

      })
      .catch(() => undefined);

    return () => {

      __active = false;

    };

  }, [__backend]);

  function run_game() {

    if (detected.game === null) return;

    set_profile(detected.game);
    set_section(__profile_first[detected.game]);
    set_show_prompt(false);

    if (__backend) {

      const __runtime_profile = detected.game === "violence_district" ? "violence_district" : "universal";

      void invoke_backend("select_game_profile", { profile: __runtime_profile }).catch(() => undefined);

    }

  }

  return (

    <>
      {profile !== null && section !== null ? (

        <__SettingsFrame
          active_id={section}
          close_label="Close features"
          dialog_label={`${__game_labels[profile]} features`}
          groups={__feature_groups[profile]}
          layout_id="feature-sections"
          nav_label={`${__game_labels[profile]} feature sections`}
          on_close={on_close}
          on_navigate={set_section}
          overlay_label="Features overlay"
          title={__section_labels[section]}
          {...(section === "universal_visuals" ? { side_frame: { id: __universal_preview_frame, label: "Universal visuals preview" } } : {})}
        >
          <__FeaturePage section={section} store={store} />
        </__SettingsFrame>

      ) : null}
      <AnimatePresence>
        {show_prompt && detected.game !== null ? (

          <__GameNotice
            detected={detected as detected_game & { game: supported_game_id }}
            key={detected.game}
            on_close={() => set_show_prompt(false)}
            on_run={run_game}
          />

        ) : null}
      </AnimatePresence>
    </>

  );

}

function __GameNotice({ detected, on_close, on_run }: { detected: detected_game & { game: supported_game_id }; on_close: () => void; on_run: () => void }) {

  const __reduced_motion = useReducedMotion();
  const __meta           = __game_meta[detected.game];
  const __label          = __game_labels[detected.game];

  return (

    <motion.aside
      animate={{ opacity: 1, scale: 1, y: 0 }}
      aria-label={`${__label} supported game`}
      className="absolute top-4 left-1/2 z-40 h-[150px] w-[480px] max-w-[calc(100vw-36px)] -translate-x-1/2 overflow-hidden rounded-2xl bg-[#090a0c] shadow-[0_18px_48px_rgba(0,0,0,0.48)]"
      data-v2-frame="game-notice"
      exit={{ opacity: 0, scale: __reduced_motion ? 1 : 0.985, y: __reduced_motion ? 0 : -22 }}
      initial={{ opacity: 0, scale: __reduced_motion ? 1 : 0.985, y: __reduced_motion ? 0 : -22 }}
      transition={{ damping: 28, mass: 0.82, stiffness: 270, type: "spring" }}
    >
      <img
        alt=""
        aria-hidden="true"
        className="absolute inset-[-3px] size-[calc(100%+6px)] scale-[1.018] object-cover brightness-[0.54] blur-[1.5px]"
        src={detected.thumbnail_url}
      />
      <div aria-hidden="true" className="absolute inset-0 rounded-2xl ring-1 ring-inset ring-white/10" />

      <div className="relative z-10 flex h-full flex-col px-6 py-5 pr-20 [text-shadow:0_2px_12px_rgba(0,0,0,0.8)]">
        <h2 className="m-0 text-[22px] leading-7 font-medium tracking-[-0.03em] text-white">{__label}</h2>
        <p className="mt-1 mb-0 max-w-[400px] text-[14px] leading-5 font-medium tracking-[-0.01em] text-white/78">{__meta.description}</p>
      </div>
      <motion.button
        aria-label={`Dismiss ${__label} prompt`}
        className="absolute top-4 right-5 z-20 grid size-8 cursor-pointer place-items-center border-0 bg-transparent p-0 text-white/72 outline-none focus-visible:ring-2 focus-visible:ring-white/80"
        onClick={on_close}
        type="button"
        whileHover={{ color: "rgba(255,255,255,1)" }}
        whileTap={{ scale: __reduced_motion ? 1 : 0.9 }}
      >
        <RiCloseLine aria-hidden="true" className="size-7" />
      </motion.button>
      <motion.button
        className="absolute right-5 bottom-4 z-20 h-10 min-w-[96px] cursor-pointer rounded-full border border-white/24 bg-black/24 px-6 text-[15px] font-semibold text-white outline-none backdrop-blur-[18px] focus-visible:ring-2 focus-visible:ring-white/80"
        onClick={on_run}
        type="button"
        whileHover={__reduced_motion ? {} : { scale: 1.025 }}
        whileTap={__reduced_motion ? {} : { scale: 0.97 }}
      >
        Run
      </motion.button>
    </motion.aside>

  );

}

function __FeaturePage({ section, store }: { section: feature_section; store?: settings_store | undefined }) {

  if (section === "blade_ability_esp") return <__BladeBallVisuals />;
  if (section.startsWith("vd_")) return <__ViolenceDistrict page={section as violence_district_page} store={store} />;
  if (["universal_aimbot", "universal_silent_aim", "universal_trigger_bot"].includes(section)) {
    return <__UniversalCombat page={section as universal_combat_page} />;
  }
  if (section === "universal_visuals") return <__UniversalVisuals preview_host_id={__universal_preview_frame} />;

  return null;

}
