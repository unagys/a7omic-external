import { AnimatePresence, motion, useReducedMotion, type Transition, type Variants } from "motion/react";
import { useState } from "react";
import __logo from "../../assets/icons/__logo.svg";
import { __icon as __Icon } from "../../components/icons/__icon";
import {
  __camera_icon,
  __control_colors,
  __control_motion,
  __eye_icon,
  __heart_icon,
  __item_variants,
  __reset_icon
} from "./__motion";
import {
  __control_row as __ControlRow,
  __player_identity_skeleton as __PlayerIdentitySkeleton,
  __profile_fact as __ProfileFact
} from "./__home_sections";
import { format_count, format_joined_long } from "./__model";
import type { player_mods, player_state } from "./__model";

type local_player_frame_props = {
  control_error: string;
  detail: boolean;
  frame: Variants;
  mods: player_mods | undefined;
  on_commit: (patch: Partial<player_mods>) => Promise<void>;
  on_reset: () => void;
  on_value: (patch: Partial<player_mods>) => void;
  player: player_state | null | undefined;
  reduced_motion: boolean;
  stage: string;
  transition: Transition;
};

type icon_action_props = {
  active: boolean;
  color?: string;
  fill?: boolean;
  icon: string;
  label: string;
  on_click: () => void;
};

/**begin icon action */
function __icon_action({
  active,
  color = __control_colors.jump,
  fill = false,
  icon,
  label,
  on_click
}: icon_action_props) {

  const [open, set_open] = useState(false);
  const __reduced_motion = useReducedMotion();
  const __tooltip_in     = __reduced_motion ? { duration: 0 } : ({ delay: 0.08, duration: 0.15, ease: "easeOut" } as const);
  const __tooltip_out    = __reduced_motion ? { duration: 0 } : ({ duration: 0.05, ease: "easeOut" } as const);

  return (

    <motion.div
      className    = {fill ? "relative min-w-0 flex-1" : "relative shrink-0"}
      onMouseEnter = {() => set_open(true)}
      onMouseLeave = {() => set_open(false)}
      variants     = {__item_variants}
    >
      <motion.span
        animate     = {{ backgroundColor: color, opacity: active ? 0.56 : 0, scale: active ? 1 : 0.92 }}
        aria-hidden = "true"
        className   = "pointer-events-none absolute inset-[5px] rounded-[11px] blur-[11px]"
        initial     = {false}
        transition  = {__control_motion}
      />
      <motion.button
        aria-label = {label}
        className  = {`relative grid h-[52px] cursor-pointer place-items-center rounded-[9px] border-0 outline-0 ${fill ? "w-full" : "w-[52px]"}`}
        onBlur     = {() => set_open(false)}
        onClick    = {on_click}
        onFocus    = {() => set_open(true)}
        style={{
          backgroundColor: active ? color : "var(--color-v2-panel-muted)",
          color: active ? "#ffffff" : "var(--color-settings-text-secondary)"
        }}
        transition = {__control_motion}
        type       = "button"
        whileTap   = {{ scale: 0.92 }}
      >
        <__Icon class_name="size-5" src={icon} />
      </motion.button>

      <AnimatePresence>
        {open && (
          <div className="pointer-events-none absolute bottom-full left-1/2 z-50 -translate-x-1/2 pb-[10px]">
            <motion.span
              animate    = {{ opacity: 1, scale: 1, y: 0 }}
              className  = "relative block origin-bottom whitespace-nowrap rounded-[10px] bg-v2-tooltip px-[11px] py-[8px] text-[11px] leading-none font-medium text-settings-text-primary shadow-[0_10px_28px_rgba(0,0,0,0.28)] ring-1 ring-settings-border"
              exit       = {{ opacity: 0, scale: 0.98, transition: __tooltip_out, y: 3 }}
              initial    = {{ opacity: 0, scale: 0.98, y: 4 }}
              role       = "tooltip"
              transition = {__tooltip_in}
            >
              <span className="relative">{label}</span>
              <svg
                aria-hidden = "true"
                className   = "absolute top-full left-1/2 size-[9px] -translate-x-1/2 fill-v2-tooltip"
                viewBox     = "0 0 12 12"
              >
                <path d="M0 0C5.48 8 6.5 8 12 0Z" />
              </svg>
            </motion.span>
          </div>
        )}
      </AnimatePresence>
    </motion.div>

  );

}

/**begin local player frame */
export function __local_player_frame(props: local_player_frame_props) {

  const {
    control_error,
    detail,
    frame: __player_frame,
    mods: __mods,
    on_commit,
    on_reset,
    on_value,
    player: __player,
    reduced_motion: __reduced_motion,
    stage: __side_stage,
    transition
  }                  = props;
  const __IconAction = __icon_action;

  return (

    <motion.div
      animate       = {__side_stage}
      aria-hidden   = {detail}
      className     = "absolute top-0 left-0 flex h-[622px] w-[350px] flex-col items-center overflow-hidden rounded-[28px] bg-v2-panel px-[24px] pt-[24px] pb-[22px] text-settings-text-primary shadow-[0_24px_56px_rgba(0,0,0,0.34)] [corner-shape:squircle]"
      data-v2-frame = "player"
      inert         = {detail}
      initial       = "hidden"
      variants      = {__player_frame}
    >
      {__player ? (
        <>
          <motion.div
            className = "relative size-[180px] shrink-0 rounded-full bg-[#4e8cff] p-[4px]"
            variants  = {__item_variants}
          >
            <div className="size-full overflow-hidden rounded-full bg-[#202225] p-[8px]">
              <div className="size-full overflow-hidden rounded-full bg-[#191b1d]">
                {__player.avatar_url ? (
                  <img
                    alt       = {`${__player.display_name} avatar`}
                    className = "size-full object-cover"
                    src       = {__player.avatar_url}
                  />
                ) : (
                  <div className="grid size-full place-items-center opacity-20">
                    <img alt="" className="w-16" src={__logo} />
                  </div>
                )}
              </div>
            </div>
          </motion.div>

          <motion.p
            className = "mt-[22px] mb-0 max-w-full truncate text-[22px] leading-tight font-medium tracking-[-0.025em] text-settings-text-primary"
            variants  = {__item_variants}
          >
            {__player.display_name}
          </motion.p>
          <motion.p
            className = "mt-2 mb-0 max-w-full truncate text-[14px] leading-tight font-medium text-settings-text-secondary"
            variants  = {__item_variants}
          >
            {__player.name}
          </motion.p>

          <div className="mt-[24px] grid h-[48px] w-full grid-cols-3 text-center">
            <__ProfileFact label="Joined" value={format_joined_long(__player.created_at)} />
            <__ProfileFact label={`${format_count(__player.friends_joined)} friends`} value="joined" />
            <__ProfileFact label={`${format_count(__player.friends_online)} friends`} value="online" />
          </div>
        </>
      ) : (
        <__PlayerIdentitySkeleton reduced_motion={__reduced_motion} />
      )}

      <div className={`mt-[28px] flex w-full flex-col gap-[12px] ${control_error ? "mb-[18px]" : ""}`}>
        <div className="grid w-full gap-[10px]">
          <__ControlRow
            active    = {__mods?.fly_enabled ?? false}
            color     = {__control_colors.flight}
            label     = "Flight"
            max       = {500}
            min       = {1}
            on_change = {(value) => on_value({ fly_speed: value })}
            on_commit = {(value) => on_commit({ fly_speed: value })}
            on_toggle = {() => void on_commit({ fly_enabled: !__mods?.fly_enabled })}
            unit      = "studs/s"
            value     = {__mods?.fly_speed ?? 50}
          />
          <__ControlRow
            active    = {__mods?.walkspeed_enabled ?? false}
            color     = {__control_colors.speed}
            label     = "Speed"
            max       = {500}
            min       = {0}
            on_change = {(value) => on_value({ walkspeed: value })}
            on_commit = {(value) => on_commit({ walkspeed: value })}
            on_toggle = {() => void on_commit({ walkspeed_enabled: !__mods?.walkspeed_enabled })}
            unit      = "studs/s"
            value     = {__mods?.walkspeed ?? 32}
          />
          <__ControlRow
            active    = {__mods?.jump_power_enabled ?? false}
            color     = {__control_colors.jump}
            label     = "Jump"
            max       = {500}
            min       = {0}
            on_change = {(value) => on_value({ jump_power: value })}
            on_commit = {(value) => on_commit({ jump_power: value })}
            on_toggle = {() => void on_commit({ jump_power_enabled: !__mods?.jump_power_enabled })}
            unit      = "studs"
            value     = {__mods?.jump_power ?? 50}
          />
        </div>

        <div className="flex w-full gap-[10px]">
          <__IconAction
            active = {false}
            color  = {__control_colors.flight}
            fill
            icon     = {__reset_icon}
            label    = "Reset modifiers"
            on_click = {on_reset}
          />
          <__IconAction
            active = {__mods?.noclip_enabled ?? false}
            color  = {__control_colors.speed}
            fill
            icon     = {__eye_icon}
            label    = "Noclip"
            on_click = {() => void on_commit({ noclip_enabled: !__mods?.noclip_enabled })}
          />
          <__IconAction
            active = {__mods?.spinbot_enabled ?? false}
            color  = {__control_colors.flight}
            fill
            icon     = {__heart_icon}
            label    = "Spin"
            on_click = {() => void on_commit({ spinbot_enabled: !__mods?.spinbot_enabled })}
          />
          <__IconAction
            active = {__mods?.freecam_enabled ?? false}
            color  = {__control_colors.jump}
            fill
            icon     = {__camera_icon}
            label    = "Free Cam"
            on_click = {() => void on_commit({ freecam_enabled: !__mods?.freecam_enabled })}
          />
        </div>
      </div>
      {control_error && (
        <motion.p
          animate    = {{ opacity: 1, y: 0 }}
          className  = "absolute right-[24px] bottom-[10px] left-[24px] m-0 truncate text-center text-[9px] leading-none font-medium text-[#ff8f9a]"
          initial    = {{ opacity: 0, y: 2 }}
          title      = {control_error}
          transition = {transition}
        >
          {control_error}
        </motion.p>
      )}
    </motion.div>

  );

}
