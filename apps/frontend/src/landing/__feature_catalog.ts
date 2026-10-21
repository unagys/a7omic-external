import {
  RiCrosshair2Line,
  RiEyeLine,
  RiFocus3Line,
  RiGhost2Line,
  RiRadarLine,
  RiRobot2Line,
  RiSettings3Line,
  RiToolsLine,
  RiUser3Line
} from "@remixicon/react";
import type { settings_frame_group } from "../components/layout/__settings_frame";
import type { bladeball_combat_page } from "./games/bladeball/combat/__combat";
import type { bladeball_profile_page } from "./games/bladeball/__profile";
import type { universal_combat_page } from "./games/universal/__combat";
import type { universal_configs_page } from "./games/universal/__configs";
import type { universal_misc_page } from "./games/universal/__utilities";
import type { universal_player_page } from "./games/universal/player/__player";
import type { universal_visual_page } from "./games/universal/visuals/__visuals";
import type { universal_world_page } from "./games/universal/world/__world";
import type { violence_district_page } from "./games/violence_district/__profile";
import type { preview_game_id } from "./previews/__game_preview_switcher";

export type game_id                 = preview_game_id;
type supported_game_id              = game_id;
type universal_feature_configs_page = Exclude<universal_configs_page, "universal_keybinds">;
type universal_feature_player_page  = Exclude<universal_player_page, "universal_player_list">;
export type feature_section =
  | "blade_assist"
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
  /* | "blade_swords" */
  | "blade_triggerbot"
  | universal_combat_page
  | universal_feature_configs_page
  | "universal_npcs"
  | universal_misc_page
  | universal_feature_player_page
  | universal_visual_page
  | universal_world_page
  | violence_district_page;

const __feature_groups_base: Record<Exclude<game_id, "hypershot">, readonly settings_frame_group<feature_section>[]> = {

  blade_ball: [
    {
      label: "Combat",
      items: [
        { icon: RiToolsLine, id: "blade_assist", label: "Assist" },

        {
          children: [
            { icon: RiCrosshair2Line, id: "blade_auto_parry", label: "Auto Parry" },
            { icon: RiRadarLine, id: "blade_ability_detection", label: "Ability Detection" },
            { icon: RiToolsLine, id: "blade_auto_curve", label: "Curve" }
          ],
          icon: RiCrosshair2Line,
          label: "Auto Parry"
        },
        {
          children: [
            { icon: RiFocus3Line, id: "blade_triggerbot", label: "Triggerbot" },
            { icon: RiRadarLine, id: "blade_ability_triggerbot", label: "Ability Triggerbot" }
          ],
          icon: RiFocus3Line,
          label: "Triggerbot"
        },
        {
          children: [
            { icon: RiToolsLine, id: "blade_auto_spam", label: "Auto Spam" },
            { icon: RiToolsLine, id: "blade_manual_spam", label: "Manual Spam" }
          ],
          icon: RiToolsLine,
          label: "Spam"
        }
      ]
    },
    {
      label: "Visuals",
      items: [
        { icon: RiRadarLine, id: "blade_ball_stats", label: "Ball Stats" },
        { icon: RiEyeLine, id: "blade_ability_esp", label: "Ability ESP" }
        /* { icon: RiToolsLine, id: "blade_swords", label: "Swords" }, */
      ]
    },
    {
      label: "Player",
      items: [
        { icon: RiUser3Line, id: "blade_player_movement", label: "Movement" },
        { icon: RiSettings3Line, id: "blade_player_camera", label: "Camera" }
      ]
    },
    {
      label: "Utilities",
      items: [
        { icon: RiToolsLine, id: "blade_fastflags", label: "FastFlags" },
        { icon: RiRadarLine, id: "blade_ranked_tracker", label: "Ranked Tracker" }
      ]
    },
    {
      label: "Settings",
      items: [
        { icon: RiSettings3Line, id: "blade_interface", label: "Interface" },
        { icon: RiSettings3Line, id: "blade_configs", label: "Configs" },
        { icon: RiSettings3Line, id: "blade_application", label: "Application" }
      ]
    }
  ],
  universal: [
    {
      label: "Universal",
      items: [
        {
          children: [
            { icon: RiFocus3Line, id: "universal_aimbot", label: "Aimbot" },
            { icon: RiGhost2Line, id: "universal_silent_aim", label: "Silent Aim" },
            { icon: RiCrosshair2Line, id: "universal_trigger_bot", label: "Triggerbot" }
          ],
          icon: RiFocus3Line,
          label: "Aiming"
        },
        {
          children: [
            { icon: RiEyeLine, id: "universal_player_esp", label: "Player ESP" },
            { icon: RiRobot2Line, id: "universal_npcs", label: "NPC" },
            { icon: RiEyeLine, id: "universal_chams", label: "Chams" },
            { icon: RiUser3Line, id: "universal_avatar", label: "Avatar" },
            { icon: RiFocus3Line, id: "universal_indicators", label: "Indicators" },
            { icon: RiRadarLine, id: "universal_radar", label: "Radar" },
            { icon: RiCrosshair2Line, id: "universal_crosshair", label: "Crosshair" }
          ],
          icon: RiEyeLine,
          label: "Visuals"
        },
        {
          children: [
            { icon: RiEyeLine, id: "universal_lighting", label: "Lighting" },
            { icon: RiFocus3Line, id: "universal_camera", label: "Camera" }
          ],
          icon: RiRadarLine,
          label: "World"
        },
        {
          children: [
            { icon: RiUser3Line, id: "universal_movement", label: "Movement" },
            { icon: RiUser3Line, id: "universal_character", label: "Character" }
          ],
          icon: RiUser3Line,
          label: "Player"
        },
        {
          children: [
            { icon: RiToolsLine, id: "universal_automation", label: "Automation" },
            { icon: RiRadarLine, id: "universal_server", label: "Server" }
          ],
          icon: RiToolsLine,
          label: "Misc"
        },
        {
          children: [
            { icon: RiSettings3Line, id: "universal_configs", label: "Configs" },
            { icon: RiFocus3Line, id: "universal_presets", label: "Presets" }
          ],
          icon: RiCrosshair2Line,
          label: "Configs"
        }
      ]
    }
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
        { aria_label: "Violence District Settings", icon: RiSettings3Line, id: "vd_settings", label: "Settings" }
      ]
    }
  ]

};

export const __feature_groups: Record<game_id, readonly settings_frame_group<feature_section>[]> = {

  ...__feature_groups_base,
  hypershot: __feature_groups_base.universal.map((group) => ({
    ...group,
    label: group.label === "Universal" ? "Hypershot" : group.label
  }))

};

export const __game_labels: Record<game_id, string> = {

  blade_ball: "Blade Ball",
  hypershot: "Hypershot",
  universal: "Universal",
  violence_district: "Violence District"

};

export const __game_thumbnails: Record<supported_game_id, string> = {

  blade_ball: "https://tr.rbxcdn.com/180DAY-be150ba07c74cd57deb31791c2675323/768/432/Image/Webp/noFilter",
  hypershot: "",
  universal: "",
  violence_district: "https://tr.rbxcdn.com/180DAY-2864a58c935a65e12f5c662fa877c21a/768/432/Image/Webp/noFilter"

};

export const __current_game_thumbnail = "/__current-game-thumbnail";

export const __game_meta: Record<supported_game_id, { description: string }> = {

  blade_ball: {
    description: "Supported game detected: Blade Ball. Run its profile to continue."
  },
  hypershot: {
    description: "Supported game detected: Hypershot. Run its Universal-based profile to continue."
  },
  universal: {
    description: "Run the Universal profile to continue."
  },
  violence_district: {
    description: "Supported game detected: Violence District. Run its profile to continue."
  }

};

export const __profile_first: Record<game_id, feature_section> = {

  blade_ball: "blade_auto_parry",
  hypershot: "universal_aimbot",
  universal: "universal_aimbot",
  violence_district: "vd_combat"

};

export const __section_labels: Record<feature_section, string> = {

  blade_application: "Application",
  blade_ability_detection: "Ability Detection",
  blade_ability_esp: "Ability ESP",
  blade_ability_triggerbot: "Ability Triggerbot",
  blade_auto_curve: "Auto Curve",
  blade_auto_parry: "Auto Parry",
  blade_assist: "Assist",
  blade_auto_spam: "Auto Spam",
  blade_ball_stats: "Ball Stats",
  blade_configs: "Configs",
  blade_fastflags: "FastFlags",
  blade_interface: "Interface",
  blade_manual_spam: "Manual Spam",
  blade_player_camera: "Camera",
  blade_player_movement: "Movement",
  blade_ranked_tracker: "Ranked Tracker",
  /* blade_swords: "Swords", */
  blade_triggerbot: "Triggerbot",
  universal_aimbot: "Aimbot",
  universal_avatar: "Avatar",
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
  universal_silent_aim: "Silent Aim",
  universal_trigger_bot: "Triggerbot",
  vd_combat: "Combat",
  vd_misc: "Misc",
  vd_player: "Player",
  vd_settings: "Settings",
  vd_visuals: "Visuals",
  vd_world: "World"

};
