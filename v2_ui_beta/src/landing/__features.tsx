import {
  RiCloseLine,
  RiCrosshair2Line,
  RiEyeLine,
  RiFocus3Line,
  RiGhost2Line,
  RiKnifeBloodLine,
  RiRadarLine,
  RiRefreshLine,
  RiRobot2Line,
  RiSwordLine,
  RiToolsLine,
  RiUser3Line,
} from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useState } from "react";

import {
  __SettingsButton as __ActionButton,
  __SettingsKeybind as __Keybind,
  __SettingsSelect as __Select,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsFrame,
  __SettingsGroup,
  __SettingsRow as __SettingRow,
  type settings_frame_group,
} from "../components/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../lib/__bridge";
import { __BladeBallVisuals } from "./__bladeball_visuals";
import { __UniversalCombat, type universal_combat_page } from "./__universal_combat";
import { __UniversalVisuals } from "./__universal_visuals";

type features_props = {

  on_close: () => void;

};

type game_id = "blade_ball" | "universal" | "violence_district";
type supported_game_id = Exclude<game_id, "universal">;
type feature_section =
  | "blade_automation"
  | "blade_combat"
  | "blade_visuals"
  | "universal_aimbot"
  | "universal_player"
  | "universal_silent_aim"
  | "universal_trigger_bot"
  | "universal_utility"
  | "universal_visuals"
  | "violence_targeting"
  | "violence_visuals"
  | "violence_weapon";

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

        { icon: RiSwordLine, id: "blade_combat", label: "Combat" },
        { icon: RiRobot2Line, id: "blade_automation", label: "Automation" },
        { icon: RiEyeLine, id: "blade_visuals", label: "Visuals" },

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
            { icon: RiRadarLine, id: "universal_trigger_bot", label: "Trigger Bot" },

          ],
          icon: RiCrosshair2Line,
          label: "Combat",

        },
        { icon: RiEyeLine, id: "universal_visuals", label: "Visuals" },
        { icon: RiUser3Line, id: "universal_player", label: "Player" },
        { icon: RiToolsLine, id: "universal_utility", label: "Utility" },

      ],

    },

  ],
  violence_district: [

    {

      label: "Violence District",
      items: [

        { icon: RiCrosshair2Line, id: "violence_targeting", label: "Targeting" },
        { icon: RiKnifeBloodLine, id: "violence_weapon", label: "Weapon" },
        { icon: RiEyeLine, id: "violence_visuals", label: "Visuals" },

      ],

    },

  ],

};

const __game_labels: Record<game_id, string> = {

  blade_ball: "Blade Ball",
  universal: "Universal",
  violence_district: "Violence District",

};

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

  blade_ball: "blade_combat",
  universal: "universal_aimbot",
  violence_district: "violence_targeting",

};

const __section_labels: Record<feature_section, string> = {

  blade_automation: "Automation",
  blade_combat: "Combat",
  blade_visuals: "Visuals",
  universal_aimbot: "Aimbot",
  universal_player: "Player",
  universal_silent_aim: "Silent Aim",
  universal_trigger_bot: "Trigger Bot",
  universal_utility: "Utility",
  universal_visuals: "Visuals",
  violence_targeting: "Targeting",
  violence_visuals: "Visuals",
  violence_weapon: "Weapon",

};

function resolve_game(game_name: string | null): game_id {

  const __name = game_name?.trim().toLowerCase() ?? "";

  if (__name.includes("blade ball")) return "blade_ball";
  if (__name.includes("violence district")) return "violence_district";

  return "universal";

}

/**begin features */
export function __Features({ on_close }: features_props) {

  const __mode                         = get_runtime_mode();
  const __native                       = __mode === "native";
  const __backend                      = __mode !== "template";
  const [profile, set_profile]         = useState<game_id>("universal");
  const [section, set_section]         = useState<feature_section>(__profile_first.universal);
  const [show_prompt, set_show_prompt] = useState(!__native);
  const [detected, set_detected]       = useState<detected_game>({

    game: __native ? null : "blade_ball",
    thumbnail_url: __game_thumbnails.blade_ball,

  });

  useEffect(() => {

    if (!__native) return;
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

  }, [__native]);

  useEffect(() => {

    if (!__backend) return;

    void invoke_backend("select_game_profile", { profile }).catch(() => undefined);

  }, [__backend, profile]);

  function run_game() {

    if (detected.game === null) return;

    set_profile(detected.game);
    set_section(__profile_first[detected.game]);
    set_show_prompt(false);

  }

  return (

    <>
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
      >
        <__GameFeatures game={profile} section={section} />
      </__SettingsFrame>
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

function __GameFeatures({ game, section }: { game: game_id; section: feature_section }) {

  if (game === "blade_ball") return <__BladeBallPage section={section} />;
  if (game === "violence_district") return <__ViolenceDistrictPage section={section} />;
  if (["universal_aimbot", "universal_silent_aim", "universal_trigger_bot"].includes(section)) return <__UniversalCombat page={section as universal_combat_page} />;
  if (section === "universal_visuals") return <__UniversalVisuals />;

  return <__UniversalPage section={section} />;

}

function __BladeBallPage({ section }: { section: feature_section }) {

  const [auto_parry, set_auto_parry]             = useState(true);
  const [parry_key, set_parry_key]               = useState("F");
  const [reaction_delay, set_reaction_delay]     = useState(8);
  const [auto_spam, set_auto_spam]               = useState(false);
  const [curve_detection, set_curve_detection]   = useState(true);
  const [follow_target, set_follow_target]       = useState(false);

  if (section === "blade_automation") {

    return (

      <__SettingsGroup label="Automation">
        <__Card>
          <__SettingRow description="Repeat parries while the ball stays within close range" label="Auto spam"><__Toggle checked={auto_spam} label="Auto spam" on_change={set_auto_spam} /></__SettingRow>
          <__SettingRow description="Adjust the timing window when the ball changes direction" label="Curve detection"><__Toggle checked={curve_detection} label="Curve detection" on_change={set_curve_detection} /></__SettingRow>
          <__SettingRow description="Keep the camera focused on the current ball target" label="Follow target"><__Toggle checked={follow_target} label="Follow target" on_change={set_follow_target} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

    );

  }

  if (section === "blade_visuals") {

    return <__BladeBallVisuals />;

  }

  return (

    <__SettingsGroup action={<__ActionButton icon={RiRefreshLine} label="Reset" />} label="Combat">
      <__Card>
        <__SettingRow description="Parry when the incoming ball enters the timing window" label="Auto parry"><__Toggle checked={auto_parry} label="Auto parry" on_change={set_auto_parry} /></__SettingRow>
        <__SettingRow description="Press to parry manually while this game profile is active" label="Parry key"><__Keybind label="Parry key" on_change={set_parry_key} value={parry_key} /></__SettingRow>
        <__SettingRow description="Choose how aggressively the timing window is predicted" label="Timing mode"><__Select label="Balanced" options={["Balanced", "Legit", "Aggressive"]} /></__SettingRow>
        <__SettingRow description="Wait after the timing window is confirmed" label="Reaction delay"><__Slider disabled={!auto_parry} label="Reaction delay" max={50} on_change={set_reaction_delay} suffix=" ms" value={reaction_delay} /></__SettingRow>
      </__Card>
    </__SettingsGroup>

  );

}

function __ViolenceDistrictPage({ section }: { section: feature_section }) {

  const [aim_assist, set_aim_assist]             = useState(false);
  const [aim_key, set_aim_key]                   = useState("Mouse2");
  const [field_of_view, set_field_of_view]       = useState(65);
  const [recoil_control, set_recoil_control]     = useState(true);
  const [trigger_delay, set_trigger_delay]       = useState(35);
  const [rapid_fire, set_rapid_fire]             = useState(false);
  const [player_outlines, set_player_outlines]   = useState(true);
  const [maximum_distance, set_maximum_distance] = useState(750);

  if (section === "violence_weapon") {

    return (

      <__SettingsGroup label="Weapon">
        <__Card>
          <__SettingRow description="Reduce camera movement while firing" label="Recoil control"><__Toggle checked={recoil_control} label="Recoil control" on_change={set_recoil_control} /></__SettingRow>
          <__SettingRow description="Wait before the trigger action is sent" label="Trigger delay"><__Slider label="Trigger delay" max={150} on_change={set_trigger_delay} suffix=" ms" value={trigger_delay} /></__SettingRow>
          <__SettingRow description="Repeat the fire input while the trigger is held" label="Rapid fire"><__Toggle checked={rapid_fire} label="Rapid fire" on_change={set_rapid_fire} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

    );

  }

  if (section === "violence_visuals") {

    return (

      <__SettingsGroup label="Visuals">
        <__Card>
          <__SettingRow description="Draw a clean outline around visible players" label="Player outlines"><__Toggle checked={player_outlines} label="Player outlines" on_change={set_player_outlines} /></__SettingRow>
          <__SettingRow description="Hide player visuals beyond this distance" label="Maximum distance"><__Slider disabled={!player_outlines} label="Maximum distance" max={1500} min={100} on_change={set_maximum_distance} step={50} suffix=" m" value={maximum_distance} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

    );

  }

  return (

    <__SettingsGroup action={<__ActionButton icon={RiRefreshLine} label="Reset" />} label="Targeting">
      <__Card>
        <__SettingRow description="Assist aim while the activation key is held" label="Aim assist"><__Toggle checked={aim_assist} label="Aim assist" on_change={set_aim_assist} /></__SettingRow>
        <__SettingRow description="Hold this key to activate target tracking" label="Aim key"><__Keybind label="Aim key" on_change={set_aim_key} value={aim_key} /></__SettingRow>
        <__SettingRow description="Select the point used for target tracking" label="Target point"><__Select label="Upper torso" options={["Upper torso", "Head", "Closest point"]} /></__SettingRow>
        <__SettingRow description="Limit target selection to this field of view" label="Field of view"><__Slider disabled={!aim_assist} label="Field of view" max={180} min={10} on_change={set_field_of_view} suffix="°" value={field_of_view} /></__SettingRow>
      </__Card>
    </__SettingsGroup>

  );

}

function __UniversalPage({ section }: { section: feature_section }) {

  const [player_overlay, set_player_overlay]   = useState(true);
  const [player_names, set_player_names]       = useState(true);
  const [player_distance, set_player_distance] = useState(false);
  const [render_distance, set_render_distance] = useState(600);
  const [anti_idle, set_anti_idle]             = useState(true);
  const [server_key, set_server_key]           = useState("H");
  const [overlay_opacity, set_overlay_opacity] = useState(80);
  const [flight, set_flight]                   = useState(false);
  const [noclip, set_noclip]                   = useState(false);
  const [walk_speed, set_walk_speed]           = useState(32);
  const [jump_power, set_jump_power]           = useState(50);

  if (section === "universal_player") {

    return (

      <__SettingsGroup action={<__ActionButton icon={RiRefreshLine} label="Reset" />} label="Player">
        <__Card>
          <__SettingRow description="Allow free movement while the player profile is active" label="Flight"><__Toggle checked={flight} label="Flight" on_change={set_flight} /></__SettingRow>
          <__SettingRow description="Move through local collision while the profile is active" label="Noclip"><__Toggle checked={noclip} label="Noclip" on_change={set_noclip} /></__SettingRow>
          <__SettingRow description="Set the local movement speed used by this profile" label="Walk speed"><__Slider label="Walk speed" max={150} min={16} on_change={set_walk_speed} suffix=" studs/s" value={walk_speed} /></__SettingRow>
          <__SettingRow description="Set the local jump power used by this profile" label="Jump power"><__Slider label="Jump power" max={200} min={25} on_change={set_jump_power} suffix=" studs" value={jump_power} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

    );

  }

  if (section === "universal_utility") {

    return (

      <__SettingsGroup label="Utility">
        <__Card>
          <__SettingRow description="Keep the Roblox session active while you are away" label="Anti idle"><__Toggle checked={anti_idle} label="Anti idle" on_change={set_anti_idle} /></__SettingRow>
          <__SettingRow description="Open the server switcher for the current game" label="Server switcher key"><__Keybind label="Server switcher key" on_change={set_server_key} value={server_key} /></__SettingRow>
          <__SettingRow description="Choose how shared features are loaded for a new game" label="Load behavior"><__Select label="Automatic" options={["Automatic", "Ask first", "Disabled"]} /></__SettingRow>
        </__Card>
      </__SettingsGroup>

    );

  }

  return (

    <__SettingsGroup action={<__ActionButton icon={RiRefreshLine} label="Reset" />} label="Player overlay">
      <__Card>
        <__SettingRow description="Show the shared player overlay in supported games" label="Player overlay"><__Toggle checked={player_overlay} label="Player overlay" on_change={set_player_overlay} /></__SettingRow>
        <__SettingRow description="Show display names above player markers" label="Player names"><__Toggle checked={player_names} label="Player names" on_change={set_player_names} /></__SettingRow>
        <__SettingRow description="Show the live distance beside each player marker" label="Player distance"><__Toggle checked={player_distance} label="Player distance" on_change={set_player_distance} /></__SettingRow>
        <__SettingRow description="Hide player markers beyond this distance" label="Render distance"><__Slider disabled={!player_overlay} label="Render distance" max={1200} min={100} on_change={set_render_distance} step={50} suffix=" m" value={render_distance} /></__SettingRow>
        <__SettingRow description="Adjust the opacity of all player markers" label="Overlay opacity"><__Slider disabled={!player_overlay} label="Overlay opacity" on_change={set_overlay_opacity} value={overlay_opacity} /></__SettingRow>
      </__Card>
    </__SettingsGroup>

  );

}
