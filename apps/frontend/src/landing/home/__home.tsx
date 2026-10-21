import { motion } from "motion/react";
import type { settings_store } from "../../lib/settings/__store";
import { format_elapsed } from "./__model";
import { __home_stack } from "./__motion";
import { __greeting as __Greeting } from "./__home_sections";
import { __player_panel as __PlayerPanel } from "./__player_panels";
import { use_home } from "./__use_home";

/**begin home */
export function __home({ active = true, store }: { active?: boolean; store?: settings_store | undefined }) {

  const {
    clock,
    __security,
    state,
    __hide_players,
    control_error,
    __session_started,
    patch_mods,
    refresh_home,
    run_game,
    reset_mods,
    run_player_action,
    set_mods,
    __ping,
    player_action_failed,
    player_action_message,
    __visible_state,
    __motion
  } = use_home({ active, store });

  return (

    <>
      <div className="v2-home-canvas size-full">
        <motion.div
          className = "absolute bottom-[86px] left-6 flex w-[760px] flex-col gap-[64px]"
          variants  = {__home_stack}
        >
          <__Greeting
            date={clock}
            days_left={
              __security?.streamer_mode || __security?.hide_account_details
                ? null
                : (state?.subscription_days_left ?? null)
            }
            discord_name={
              __hide_players || __security?.hide_account_details
                ? "User"
                : (state?.discord_name ?? state?.player?.display_name ?? "User")
            }
          />
          <__PlayerPanel
            active                = {active}
            key                   = {__hide_players ? "private" : "visible"}
            control_error         = {__hide_players ? "" : control_error}
            elapsed               = {format_elapsed(clock.getTime() - __session_started.current)}
            on_commit             = {patch_mods}
            on_refresh            = {refresh_home}
            on_rescan             = {run_game}
            on_reset              = {reset_mods}
            on_player_action      = {run_player_action}
            on_value              = {set_mods}
            ping                  = {__ping}
            player_action_failed  = {player_action_failed}
            player_action_message = {__hide_players ? "" : player_action_message}
            state                 = {__visible_state}
            transition            = {__motion}
          />
        </motion.div>
      </div>
    </>

  );

}
