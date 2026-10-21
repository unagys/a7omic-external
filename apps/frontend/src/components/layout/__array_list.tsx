import { AnimatePresence, motion, useReducedMotion } from "motion/react";

import type { universal_settings } from "../../lib/__universal";

type props = {
  right_offset?: boolean;
  settings: universal_settings | null;
  visible: boolean;
};

function active_features(settings: universal_settings | null) {

  if (!settings) return [];

  return [
    ["Aimbot", settings.combat_v2?.aimbot?.binding?.enabled],
    ["Silent Aim", settings.combat_v2?.silent?.binding?.enabled],
    ["Trigger Bot", settings.combat_v2?.trigger?.binding?.enabled],
    ["Player ESP", settings.esp?.enabled],
    ["Chams", settings.esp?.chams_enabled],
    ["Radar", settings.radar?.enabled],
    ["Crosshair", settings.utilities?.crosshair?.enabled],
    ["Damage Reticles", settings.utilities?.damage_reticles_enabled],
    ["Speed", settings.player_mods?.walkspeed?.binding?.enabled],
    ["Jump Power", settings.player_mods?.jump_power?.binding?.enabled],
    ["Infinite Jump", settings.player_mods?.infinite_jump?.enabled],
    ["Click TP", settings.player_mods?.click_tp?.enabled],
    ["Hitbox Extender", settings.player_mods?.hitbox_extender?.enabled],
    ["Backtrack", settings.player_mods?.backtrack?.binding?.enabled],
    ["Target Hovering", settings.player_mods?.target_hovering?.binding?.enabled],
    ["Desync", settings.player_mods?.desync?.binding?.enabled],
    ["Timer", settings.player_mods?.timer?.binding?.enabled],
    ["Anti-Fling", settings.player_mods?.anti_fling?.enabled],
    ["Noclip", settings.player_mods?.noclip?.enabled],
    ["Fly", settings.player_mods?.fly?.binding?.enabled],
    ["Float", settings.player_mods?.float?.binding?.enabled],
    ["Camera FOV", settings.player_mods?.camera_fov?.binding?.enabled],
    ["Freecam", settings.utilities?.freecam?.binding?.enabled],
    ["Anti-AFK", settings.utilities?.anti_afk?.binding?.enabled],
    ["Auto Clicker", settings.utilities?.auto_clicker?.binding?.enabled],
    ["Target HUD", settings.utilities?.target_hud_enabled],
    ["Time Changer", settings.world?.time?.enabled],
    ["Brightness", settings.world?.brightness?.enabled],
    ["Ambient", settings.world?.ambient?.enabled],
    ["Fog", settings.world?.fog?.enabled],
    ["Exposure", settings.world?.exposure?.enabled],
    ["Custom Sky", settings.world?.sky?.enabled],
    ["Custom NPCs", Array.isArray(settings.npcs) && settings.npcs.some((npc) => npc?.enabled === true)],
    ["Lag Notifier", settings.utilities?.lag_notifier_enabled],
    ["Music Player", settings.utilities?.music_player_enabled],
    ["Array List", settings.utilities?.array_list_enabled]
  ].flatMap(([label, enabled]) => (enabled === true ? [String(label)] : []));

}

/**begin array list */
export function __array_list({ right_offset = false, settings, visible }: props) {

  const __features       = active_features(settings);
  const __reduced_motion = useReducedMotion();

  return (

    <AnimatePresence initial={false}>
      {visible && __features.length > 0 ? (
        <motion.aside
          animate    = {{ filter: "blur(0px)", opacity: 1, x: 0 }}
          aria-label = "Active feature array list"
          className  = "pointer-events-none absolute top-6 z-40 flex min-w-40 flex-col items-end gap-1.5"
          exit       = {{ filter: __reduced_motion ? "blur(0px)" : "blur(3px)", opacity: 0, x: __reduced_motion ? 0 : 10 }}
          initial    = {{ filter: __reduced_motion ? "blur(0px)" : "blur(3px)", opacity: 0, x: __reduced_motion ? 0 : 10 }}
          style      = {{ right: right_offset ? 330 : 24 }}
          transition = {{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }}
        >
          {__features.map((feature, index) => (
            <motion.div
              animate    = {{ opacity: 1, x: 0 }}
              className  = "rounded-full border border-white/[0.06] bg-black/65 px-3 py-1.5 text-[12px] leading-none font-medium text-white/88 shadow-[0_6px_18px_rgba(0,0,0,0.32)] backdrop-blur-md"
              initial    = {{ opacity: 0, x: __reduced_motion ? 0 : 8 }}
              key        = {feature}
              transition = {{ delay: __reduced_motion ? 0 : index * 0.018, duration: __reduced_motion ? 0 : 0.16 }}
            >
              {feature}
            </motion.div>
          ))}
        </motion.aside>
      ) : null}
    </AnimatePresence>

  );

}
