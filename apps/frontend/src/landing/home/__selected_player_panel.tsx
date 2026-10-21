import { motion } from "motion/react";
import { useState } from "react";

import __player_fallback from "../../assets/images/__player_fallback.jpg";
import { __settings_toggle as __SettingsToggle } from "../../components/controls/settings/__controls";
import { __icon as __Icon } from "../../components/icons/__icon";
import { has_backend } from "../../lib/bridge/__bridge";
import type { player_action, server_player_state } from "../../lib/players/__roster";
import {
  __back_icon,
  __chevron_icon,
  __control_motion,
  __distance_icon,
  __fling_icon,
  __frame_stagger,
  __health_icon,
  __heart_icon,
  __player_id_icon,
  __spectate_icon,
  __team_icon,
  __teleport_icon,
  __track_icon
} from "./__motion";
import { format_player_stat, get_stack_shape, has_player_stat } from "./__model";

type selected_player_panel_props = {
  active_actions: readonly player_action[];
  action_failed: boolean;
  action_message: string;
  on_action: (action: player_action) => void;
  on_close: () => void;
  page_active: boolean;
  player: server_player_state;
  reduced_motion: boolean;
};

/**begin selected player panel */
export function __selected_player_panel({
  active_actions,
  action_failed,
  action_message,
  on_action,
  on_close,
  page_active,
  player,
  reduced_motion
}: selected_player_panel_props) {

  const [avatar_failed, set_avatar_failed] = useState(false);
  const __team                             = player.team_name?.trim() ?? "";
  const __life_state                       = player.life_state?.trim() ?? "";
  const __relation                         =
    player.teammate === true
      ? "Teammate"
      : player.friend === true
        ? "Friend"
        : player.teammate === false || player.friend === false
          ? "Other Player"
          : "";
  const __actions_visible                  = Boolean(player.player_generation || !has_backend());
  const __fling_visible                    = !has_backend() && !player.bot;
  const __details = [

    ...(has_player_stat(player.user_id)
      ? [{ icon: __player_id_icon, label: "User ID", value: String(player.user_id) }]
      : []),
    ...(has_player_stat(player.health) && has_player_stat(player.max_health)
      ? [
          {
            icon: __health_icon,
            label: "Health",
            value: `${format_player_stat(player.health)} / ${format_player_stat(player.max_health)}`
          }
        ]
      : []),
    ...(__life_state
      ? [{ icon: __heart_icon, label: "State", value: __life_state.charAt(0).toUpperCase() + __life_state.slice(1) }]
      : []),
    ...(has_player_stat(player.distance)
      ? [{ icon: __distance_icon, label: "Distance", value: `${format_player_stat(player.distance)} studs` }]
      : []),
    ...(__team ? [{ icon: __team_icon, label: "Team", value: __team }] : []),
    ...(__relation ? [{ icon: __team_icon, label: "Relation", value: __relation }] : [])

  ] as const;
  const __spectating = active_actions.includes("spectate");
  const __tracking   = active_actions.includes("track");
  const __exit       = page_active
    ? {
        filter: reduced_motion ? "blur(0px)" : "blur(5px)",
        height: reduced_motion ? 622 : 574,
        opacity: 0,
        scale: reduced_motion ? 1 : 0.94,
        width: reduced_motion ? 340 : 280,
        x: reduced_motion ? 0 : -260,
        y: 0
      }
    : {
        filter: reduced_motion ? "blur(0px)" : "blur(3px)",
        height: 622,
        opacity: 0,
        scale: 1,
        width: 340,
        x: reduced_motion ? 0 : -44,
        y: 0
      };
  const __transition = reduced_motion
    ? { duration: 0 }
    : page_active
      ? {
          filter: { duration: 0.22, ease: "easeOut" },
          height: { damping: 31, mass: 0.86, stiffness: 280, type: "spring" as const },
          opacity: { duration: 0.16, ease: "easeOut" },
          scale: { damping: 30, mass: 0.82, stiffness: 300, type: "spring" as const },
          width: { damping: 31, mass: 0.86, stiffness: 280, type: "spring" as const },
          x: { damping: 31, mass: 0.86, stiffness: 280, type: "spring" as const },
          y: { damping: 31, mass: 0.86, stiffness: 280, type: "spring" as const }
        }
      : {
          delay: 3 * __frame_stagger,
          duration: 0.3,
          ease: [0.22, 1, 0.36, 1] as const
        };

  return (

    <motion.aside
      animate    = {{ filter: "blur(0px)", height: 622, opacity: 1, scale: 1, width: 340, x: 0, y: 0 }}
      aria-label = "Selected player details"
      className  = "absolute top-0 left-[696px] z-10 flex h-[622px] origin-left flex-col overflow-hidden rounded-[28px] bg-v2-panel px-[18px] py-[18px] text-settings-text-primary shadow-[0_24px_56px_rgba(0,0,0,0.34)] [corner-shape:squircle]"
      data-v2-theme-panel
      exit={__exit}
      initial={{
        filter: reduced_motion ? "blur(0px)" : "blur(5px)",
        height: reduced_motion ? 622 : 574,
        opacity: 0,
        scale: reduced_motion ? 1 : 0.94,
        width: reduced_motion ? 340 : 280,
        x: reduced_motion ? 0 : -260,
        y: 0
      }}
      transition={__transition}
    >
      <div className="relative flex h-10 shrink-0 items-center justify-center">
        <motion.button
          aria-label = "Close selected player"
          className  = "absolute left-0 grid size-10 cursor-pointer place-items-center rounded-full border-0 bg-v2-panel-inset p-0 text-settings-text-primary outline-none focus-visible:ring-2 focus-visible:ring-[#4e8cff]"
          onClick    = {on_close}
          transition = {__control_motion}
          type       = "button"
          whileHover = {{ backgroundColor: "var(--color-v2-panel-inset-hover)" }}
          whileTap   = {{ scale: reduced_motion ? 1 : 0.9 }}
        >
          <__Icon class_name="size-[18px]" src={__back_icon} />
        </motion.button>
        <p className="m-0 text-[17px] leading-none font-medium tracking-[-0.02em] text-settings-text-primary">
          Selected Player</p>
      </div>

      <div
        className="mt-[10px] min-h-0 flex-1 overflow-y-auto overscroll-contain pt-3 pb-7 [mask-image:linear-gradient(to_bottom,transparent_0%,#000_12px,#000_calc(100%-32px),transparent_100%)] [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
        data-player-scroll
      >
        <div className="flex flex-col items-center">
          <div className="size-[92px] overflow-hidden rounded-full border border-settings-border bg-v2-panel-muted p-[3px] shadow-[0_14px_32px_rgba(0,0,0,0.18)]">
            <div className="size-full overflow-hidden rounded-full bg-[#202225]">
              {player.avatar_url && !avatar_failed ? (
                <img
                  alt       = {`${player.display_name} avatar`}
                  className = "size-full object-cover"
                  onError   = {() => set_avatar_failed(true)}
                  src       = {player.avatar_url}
                />
              ) : (
                <img
                  alt       = {`${player.display_name} fallback avatar`}
                  className = "size-full object-cover object-[center_34%]"
                  src       = {__player_fallback}
                />
              )}
            </div>
          </div>
          <p className="mt-[10px] mb-0 max-w-full truncate text-[24px] leading-[30px] font-medium tracking-[-0.035em] text-settings-text-primary">
            {player.display_name}
          </p>
          <p
            className         = "mt-0.5 mb-0 max-w-full truncate text-[13px] leading-[17px] font-normal text-settings-text-secondary"
            data-player-field = "Username"
          >
            @{player.name}
          </p>
        </div>

        {__details.length > 0 ? (
          <div className="mt-[12px] grid gap-[2px]" data-player-fields>
            {__details.map((detail, index) => {

              const __shape = get_stack_shape(index, __details.length);

              return (

                <div
                  className         = {`flex h-[48px] items-center gap-2.5 bg-v2-panel-inset px-3.5 text-[12px] leading-none ${__shape}`}
                  data-player-field = {detail.label}
                  key               = {detail.label}
                >
                  <span
                    className        = "grid shrink-0 place-items-center text-settings-text-secondary"
                    data-player-icon = {detail.label}
                  >
                    <__Icon class_name="size-[18px]" src={detail.icon} />
                  </span>
                  <span className="shrink-0 font-normal text-settings-text-secondary">{detail.label}</span>
                  <span
                    className = "ml-auto min-w-0 truncate text-right font-medium text-settings-text-primary"
                    title     = {detail.value}
                  >
                    {detail.value}
                  </span>
                </div>

              );

            })}
          </div>
        ) : null}

        {__actions_visible ? (
          <div className="mt-[12px]">
            <p className="mb-[7px] text-[11px] leading-none font-normal text-settings-text-secondary">Actions</p>
            {action_message ? (
              <p
                className = {`mt-0 mb-[7px] rounded-[8px] bg-v2-panel-inset px-3 py-2 text-[11px] leading-[15px] ${action_failed ? "text-[#ff8f9a]" : "text-settings-text-secondary"}`}
                role      = {action_failed ? "alert" : "status"}
              >
                {action_message}
              </p>
            ) : null}
            <div className="grid gap-[2px]" data-player-actions>
              <motion.button
                aria-label         = {`Teleport selected ${player.display_name}`}
                className          = {`flex h-[50px] w-full cursor-pointer items-center gap-2.5 border-0 bg-v2-panel-inset px-3.5 text-left outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#4e8cff] ${player.bot ? "rounded-[18px]" : "rounded-t-[18px] rounded-b-[8px]"}`}
                data-player-action = "Teleport"
                onClick            = {() => on_action("teleport")}
                transition         = {__control_motion}
                type               = "button"
                whileHover         = {{ backgroundColor: "var(--color-v2-panel-inset-hover)" }}
                whileTap           = {{ scale: reduced_motion ? 1 : 0.99 }}
              >
                <__Icon class_name="size-[17px] text-settings-text-secondary" src={__teleport_icon} />
                <span className="text-[12px] font-normal text-settings-text-primary">Teleport</span>
                <span className="ml-auto text-[12px] font-normal text-settings-text-secondary">Go</span>
                <__Icon class_name="size-[15px] text-settings-text-tertiary" src={__chevron_icon} />
              </motion.button>
              {!player.bot ? (
                <div
                  className          = "flex h-[50px] items-center gap-2.5 rounded-[8px] bg-v2-panel-inset px-3.5"
                  data-player-action = "Spectate"
                >
                  <__Icon class_name="size-[17px] text-settings-text-secondary" src={__spectate_icon} />
                  <span className="text-[12px] font-normal text-settings-text-primary">Spectate</span>
                  <span className="ml-auto">
                    <__SettingsToggle
                      checked   = {__spectating}
                      label     = {`Spectate selected ${player.display_name}`}
                      on_change = {() => on_action("spectate")}
                    />
                  </span>
                </div>
              ) : null}
              {!player.bot ? (
                <div
                  className          = {`flex h-[50px] items-center gap-2.5 bg-v2-panel-inset px-3.5 ${__fling_visible ? "rounded-[8px]" : "rounded-t-[8px] rounded-b-[18px]"}`}
                  data-player-action = "Track"
                >
                  <__Icon class_name="size-[17px] text-settings-text-secondary" src={__track_icon} />
                  <span className="text-[12px] font-normal text-settings-text-primary">Track</span>
                  <span className="ml-auto">
                    <__SettingsToggle
                      checked   = {__tracking}
                      label     = {`Track selected ${player.display_name}`}
                      on_change = {() => on_action("track")}
                    />
                  </span>
                </div>
              ) : null}
              {__fling_visible ? (
                <motion.button
                  aria-label         = {`Fling selected ${player.display_name}`}
                  className          = "flex h-[50px] w-full cursor-pointer items-center gap-2.5 rounded-t-[8px] rounded-b-[18px] border-0 bg-v2-panel-inset px-3.5 text-left outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#4e8cff]"
                  data-player-action = "Fling Player"
                  onClick            = {() => on_action("fling")}
                  transition         = {__control_motion}
                  type               = "button"
                  whileHover         = {{ backgroundColor: "var(--color-v2-panel-inset-hover)" }}
                  whileTap           = {{ scale: reduced_motion ? 1 : 0.99 }}
                >
                  <__Icon class_name="size-[17px] text-settings-text-secondary" src={__fling_icon} />
                  <span className="text-[12px] font-normal text-settings-text-primary">Fling Player</span>
                  <__Icon class_name="ml-auto size-[15px] text-settings-text-tertiary" src={__chevron_icon} />
                </motion.button>
              ) : null}
            </div>
          </div>
        ) : null}
      </div>
    </motion.aside>

  );

}
