import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useState } from "react";

import { __icon as __Icon } from "../../components/icons/__icon";
import { has_backend } from "../../lib/bridge/__bridge";
import type { player_action, server_player_state } from "../../lib/players/__roster";
import { __control_motion, __player_actions, get_roster_row_variants } from "./__motion";

type server_player_row_props = {
  active_actions: readonly player_action[];
  index: number;
  on_action: (action: player_action) => void;
  on_select: () => void;
  player: server_player_state;
  reduced_motion: boolean;
  refresh_revision: number;
  selected: boolean;
  shape: string;
  stage: "detail" | "hidden" | "visible";
};

type player_action_button_props = {
  active: boolean;
  icon: string;
  label: string;
  on_click: () => void;
};

function __player_action_button({ active, icon, label, on_click }: player_action_button_props) {

  const __reduced_motion = useReducedMotion();

  return (

    <motion.button
      aria-label   = {label}
      aria-pressed = {active}
      className    = "grid size-8 shrink-0 cursor-pointer place-items-center rounded-[9px] border border-settings-border outline-none focus-visible:ring-2 focus-visible:ring-[#4e8cff]"
      onClick      = {on_click}
      style={{
        backgroundColor: active ? "rgba(78,140,255,0.9)" : "var(--color-v2-panel-inset)",
        color: active ? "#ffffff" : "var(--color-settings-text-secondary)"
      }}
      title      = {label}
      transition = {__control_motion}
      type       = "button"
      whileHover={{
        backgroundColor: active ? "rgba(78,140,255,1)" : "var(--color-v2-panel-inset-hover)",
        color: active ? "#ffffff" : "var(--color-settings-text-primary)"
      }}
      whileTap={{ scale: __reduced_motion ? 1 : 0.92 }}
    >
      <__Icon class_name="size-4" src={icon} />
    </motion.button>

  );

}

/**begin server player row */
export function __server_player_row({
  active_actions,
  index,
  on_action,
  on_select,
  player,
  reduced_motion,
  refresh_revision,
  selected,
  shape,
  stage
}: server_player_row_props) {

  const __PlayerActionButton = __player_action_button;

  const __initial                    = player.display_name.trim().charAt(0).toUpperCase() || "?";
  const [focused, set_focused]       = useState(false);
  const __actions_visible            = Boolean(player.player_generation || !has_backend());
  const __variants                   = get_roster_row_variants(reduced_motion, index);
  const __selected_opacity           = selected ? 0.075 : focused ? 0.03 : 0;
  const __layout_transition          = reduced_motion
    ? { duration: 0 }
    : { damping: 34, mass: 0.72, stiffness: 420, type: "spring" as const };
  const __refresh_overlay_transition = reduced_motion
    ? { duration: 0 }
    : { duration: 0.48, ease: [0.16, 1, 0.3, 1] as const };

  return (

    <motion.div
      animate              = {stage}
      aria-expanded        = {focused}
      aria-label           = {`Focus ${player.display_name}`}
      aria-pressed         = {selected}
      className            = {`relative isolate grid h-[60px] cursor-pointer grid-cols-[36px_minmax(0,1fr)_auto] items-center gap-2 overflow-hidden bg-v2-panel-inset px-2.5 outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500 ${shape}`}
      data-roster-revision = {refresh_revision}
      data-roster-row      = {player.name}
      exit                 = "exit"
      initial              = {stage === "hidden" ? "hidden" : "enter"}
      layout               = {reduced_motion ? false : "position"}
      onClick={() => {

        set_focused(true);
        on_select();

      }}
      onKeyDown={(event) => {

        if (event.key !== "Enter" && event.key !== " ") return;

        event.preventDefault();
        set_focused(true);
        on_select();

      }}
      onMouseLeave = {() => set_focused(false)}
      role         = "button"
      tabIndex     = {0}
      transition   = {{ layout: __layout_transition }}
      variants     = {__variants}
    >
      <motion.span
        animate     = {{ opacity: __selected_opacity }}
        aria-hidden = "true"
        className   = "pointer-events-none absolute inset-0 z-0 bg-settings-text-primary"
        data-player-selected-fill
        initial    = {false}
        transition = {__control_motion}
      />
      <motion.span
        animate     = {{ opacity: 0 }}
        aria-hidden = "true"
        className   = "pointer-events-none absolute inset-0 z-0 bg-settings-text-primary"
        initial     = {{ opacity: reduced_motion ? 0 : 0.07 }}
        key         = {refresh_revision}
        transition  = {__refresh_overlay_transition}
      />
      <div className="relative z-10 size-9 overflow-hidden rounded-full border border-settings-border bg-v2-panel-muted">
        {player.avatar_url ? (
          <img alt={`${player.display_name} avatar`} className="size-full object-cover" src={player.avatar_url} />
        ) : (
          <div className="grid size-full place-items-center bg-[linear-gradient(145deg,#30343b,#202226)] text-[18px] font-semibold text-white/62">
            {__initial}
          </div>
        )}
      </div>
      <div className="relative z-10 min-w-0">
        <p className="m-0 truncate text-[14px] leading-[18px] font-semibold tracking-[-0.01em] text-settings-text-primary">
          {player.display_name}
        </p>
        <AnimatePresence initial={false}>
          {focused || selected ? (
            <motion.p
              animate    = {{ height: 14, opacity: 1, y: 0 }}
              className  = "mt-0.5 mb-0 truncate text-[10px] leading-[14px] font-medium text-settings-text-secondary"
              exit       = {{ height: 0, opacity: 0, y: -2 }}
              initial    = {{ height: 0, opacity: 0, y: -2 }}
              transition = {__control_motion}
            >
              @{player.name}
            </motion.p>
          ) : null}
        </AnimatePresence>
      </div>
      <AnimatePresence initial={false}>
        {focused && __actions_visible ? (
          <motion.div
            animate    = {{ opacity: 1, scale: 1, x: 0 }}
            className  = "relative z-10 flex items-center gap-1"
            exit       = {{ opacity: 0, scale: 0.96, x: 4 }}
            initial    = {{ opacity: 0, scale: 0.96, x: 4 }}
            transition = {__control_motion}
          >
            {__player_actions
              .filter((action) => !player.bot || action.action === "teleport")
              .map((action) => (
                <__PlayerActionButton
                  active   = {active_actions.includes(action.action)}
                  icon     = {action.icon}
                  key      = {action.action}
                  label    = {`${action.label} ${player.display_name}`}
                  on_click = {() => on_action(action.action)}
                />
              ))}
          </motion.div>
        ) : null}
      </AnimatePresence>
    </motion.div>

  );

}
