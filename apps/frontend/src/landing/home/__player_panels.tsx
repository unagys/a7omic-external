import { AnimatePresence, motion, type Transition } from "motion/react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { get_runtime_mode, invoke_backend } from "../../lib/bridge/__bridge";
import { __icon as __Icon } from "../../components/icons/__icon";
import { get_player_key } from "../../lib/players/__roster";
import type { player_action, player_roster_state, server_player_state } from "../../lib/players/__roster";
import {
  __close_icon,
  __control_motion,
  __item_variants,
  __open_icon,
  __refresh_icon,
  __search_icon,
  __shuffle_icon,
  get_activity_variants,
  get_dashboard_variants,
  get_frame_variants
} from "./__motion";
import {
  __player_roster_skeleton as __PlayerRosterSkeleton,
  __server_action as __ServerAction,
  __server_facts_skeleton as __ServerFactsSkeleton
} from "./__home_sections";
import {
  __loading_player_roster,
  format_server_count,
  get_player_actions,
  get_player_roster_message,
  get_stack_shape,
  is_player_action_once,
  sort_server_players
} from "./__model";
import { __local_player_frame as __LocalPlayerFrame } from "./__local_player_frame";
import { __selected_player_panel as __SelectedPlayerPanel } from "./__selected_player_panel";
import { __server_player_row as __ServerPlayerRow } from "./__roster_row";
import type { home_state, player_mods } from "./__model";

type player_panel_props = {
  active?: boolean;
  control_error: string;
  elapsed: string;
  on_commit: (patch: Partial<player_mods>) => Promise<void>;
  on_refresh: () => Promise<void>;
  on_rescan: () => Promise<void>;
  on_reset: () => void;
  on_player_action: (player: server_player_state, action: player_action, enabled: boolean) => Promise<void>;
  on_value: (patch: Partial<player_mods>) => void;
  ping: number | null;
  player_action_failed: boolean;
  player_action_message: string;
  state: home_state | null;
  transition: Transition;
};

/**begin player panel */
export function __player_panel(props: player_panel_props) {

  const {
    active = true,
    control_error,
    elapsed,
    on_commit,
    on_player_action,
    on_refresh,
    on_rescan,
    on_reset,
    on_value,
    ping,
    player_action_failed,
    player_action_message,
    state,
    transition
  } = props;

  const [detail, set_detail]                    = useState(false);
  const [query, set_query]                      = useState("");
  const [selected_player_key, set_selected_key] = useState<string | null>(null);
  const __last_generation                       = useRef<string | null>(null);

  const __player  = state?.player;
  const __mods    = state?.player_mods;
  const __actions = state?.player_actions ?? { spectate: null, track: null };
  const __roster  = state?.player_roster ?? __loading_player_roster;

  const __server_players   = useMemo(
    () => sort_server_players(__roster.players, __actions.track),
    [__roster.players, __actions.track]
  );
  const __search           = query.trim().toLowerCase();
  const __filtered_players =
    __search.length === 0
      ? __server_players
      : __server_players.filter(
          (player) =>
            player.display_name.toLowerCase().includes(__search) || player.name.toLowerCase().includes(__search)
        );
  const __selected_player  =
    selected_player_key === null
      ? null
      : (__server_players.find((player) => get_player_key(player) === selected_player_key) ?? null);
  const __roster_message   = get_player_roster_message(__roster);

  const __reduced_motion = transition.duration === 0;
  const __dashboard      = get_dashboard_variants(__reduced_motion);
  const __player_frame   = get_frame_variants(__reduced_motion, 0);
  const __server_frame   = get_frame_variants(__reduced_motion, 1);
  const __activity_frame = get_activity_variants(__reduced_motion);
  const __side_stage     = active && !detail ? "visible" : "hidden";
  const __activity_stage = !active ? (detail ? "detail_hidden" : "hidden") : detail ? "detail" : "visible";
  const __item_stage     = !active ? "hidden" : detail ? "detail" : "visible";

  useEffect(() => {

    if (active) return;

    set_selected_key(null);

  }, [active]);

  useEffect(() => {

    const generation = state?.target_generation ?? null;
    if (__last_generation.current !== null && __last_generation.current !== generation) {
      set_query("");
      set_selected_key(null);
      set_detail(false);
    }
    __last_generation.current = generation;

  }, [state?.target_generation]);

  return (

    <motion.section
      aria-label         = "Player dashboard"
      className          = "relative h-[622px] max-h-[622px] w-[760px]"
      data-detail-view   = {detail}
      data-v2-theme-zone = "home"
      variants           = {__dashboard}
    >
      <__LocalPlayerFrame
        control_error  = {control_error}
        detail         = {detail}
        frame          = {__player_frame}
        mods           = {__mods}
        on_commit      = {on_commit}
        on_reset       = {on_reset}
        on_value       = {on_value}
        player         = {__player}
        reduced_motion = {__reduced_motion}
        stage          = {__side_stage}
        transition     = {transition}
      />

      <motion.div
        animate       = {__side_stage}
        aria-hidden   = {detail}
        className     = "absolute top-0 left-[376px] z-10 h-[196px] w-[384px] overflow-visible rounded-[28px] bg-v2-panel px-[26px] py-[25px] text-settings-text-primary shadow-[0_24px_56px_rgba(0,0,0,0.34)] [corner-shape:squircle]"
        data-v2-frame = "server"
        inert         = {detail}
        initial       = "hidden"
        variants      = {__server_frame}
      >
        <motion.p
          className = "m-0 text-[22px] leading-none font-medium tracking-[-0.025em] text-settings-text-primary"
          variants  = {__item_variants}
        >
          Server</motion.p>
        {__player ? (
          <div className="mt-[27px] grid gap-[17px] text-[15px] leading-none font-medium text-settings-text-primary">
            <motion.p className="m-0" variants={__item_variants}>
              {format_server_count(state?.player_count, state?.server_capacity)}{" "}
              <span className="text-settings-text-secondary">players</span>
            </motion.p>
            <motion.p className="m-0" variants={__item_variants}>
              {elapsed} <span className="text-settings-text-secondary">elapsed</span>
            </motion.p>
            <motion.p className="m-0" variants={__item_variants}>
              {ping === null ? "--" : Math.round(ping)} <span className="text-settings-text-secondary">ms ping</span>
            </motion.p>
          </div>
        ) : (
          <__ServerFactsSkeleton reduced_motion={__reduced_motion} />
        )}
        <div className="absolute top-[45px] right-[24px] grid gap-[12px]">
          <__ServerAction icon={__shuffle_icon} label="Rescan Roblox" on_click={() => void on_rescan()} />
          <__ServerAction icon={__refresh_icon} label="Refresh data" on_click={() => void on_refresh()} />
        </div>
      </motion.div>

      <motion.div
        animate       = {__activity_stage}
        className     = "absolute top-[222px] left-[376px] z-20 h-[400px] w-[384px] min-h-0 overflow-hidden rounded-[28px] bg-v2-panel px-[26px] py-[27px] text-settings-text-primary shadow-[0_24px_56px_rgba(0,0,0,0.34)] [corner-shape:squircle]"
        data-expanded = {detail}
        data-v2-frame = "activity"
        initial       = "hidden"
        variants      = {__activity_frame}
      >
        <div className="flex items-center gap-4">
          <motion.p
            className = "m-0 min-w-0 shrink-0 truncate text-[22px] leading-none font-normal tracking-[-0.025em] text-settings-text-primary"
            variants  = {__item_variants}
          >
            Players in Server</motion.p>
          <AnimatePresence initial={false}>
            {detail ? (
              <motion.label
                animate   = {{ filter: "blur(0px)", opacity: 1, scale: 1, x: 0 }}
                className = "ml-auto flex h-[38px] w-[200px] shrink-0 items-center gap-2 rounded-full border border-settings-border bg-v2-panel-inset px-3.5 text-settings-text-secondary focus-within:border-[#4e8cff]/55 focus-within:ring-2 focus-within:ring-[#4e8cff]/14"
                exit={{
                  filter: __reduced_motion ? "blur(0px)" : "blur(3px)",
                  opacity: 0,
                  scale: __reduced_motion ? 1 : 0.96,
                  x: __reduced_motion ? 0 : 10
                }}
                initial={{
                  filter: __reduced_motion ? "blur(0px)" : "blur(3px)",
                  opacity: 0,
                  scale: __reduced_motion ? 1 : 0.96,
                  x: __reduced_motion ? 0 : 10
                }}
                transition={{ duration: __reduced_motion ? 0 : 0.22, ease: [0.22, 1, 0.36, 1] }}
              >
                <__Icon class_name="size-[15px] text-settings-text-secondary" src={__search_icon} />
                <input
                  aria-label   = "Search Player"
                  autoComplete = "off"
                  className    = "min-w-0 flex-1 border-0 bg-transparent p-0 text-[13px] font-normal text-settings-text-primary outline-none placeholder:text-settings-text-tertiary"
                  onChange     = {(event) => set_query(event.target.value)}
                  placeholder  = "Search Player"
                  spellCheck   = {false}
                  type         = "search"
                  value        = {query}
                />
              </motion.label>
            ) : null}
          </AnimatePresence>
          <motion.button
            aria-label    = {detail ? "Close player details" : "Show player details"}
            aria-expanded = {detail}
            className     = {`${detail ? "" : "ml-auto"} grid size-10 shrink-0 cursor-pointer place-items-center border-0 bg-transparent p-0 text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#4e8cff]`}
            onClick={() =>
              set_detail((current) => {

                if (current) {
                  set_query("");
                  set_selected_key(null);
                }
                return !current;

              })
            }
            title      = {detail ? "Close player details" : "Show player details"}
            transition = {__control_motion}
            type       = "button"
            whileHover = {{ color: "var(--color-settings-text-primary)" }}
            whileTap   = {{ scale: __reduced_motion ? 1 : 0.92 }}
          >
            <AnimatePresence initial={false} mode="wait">
              <motion.span
                animate   = {{ filter: "blur(0px)", opacity: 1, rotate: 0, scale: 1 }}
                className = "grid place-items-center"
                exit={{
                  filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
                  opacity: 0,
                  rotate: __reduced_motion ? 0 : -14,
                  scale: __reduced_motion ? 1 : 0.72
                }}
                initial={{
                  filter: __reduced_motion ? "blur(0px)" : "blur(2px)",
                  opacity: 0,
                  rotate: __reduced_motion ? 0 : 14,
                  scale: __reduced_motion ? 1 : 0.72
                }}
                key        = {detail ? "close" : "open"}
                transition = {{ duration: __reduced_motion ? 0 : 0.18, ease: [0.22, 1, 0.36, 1] }}
              >
                {detail ? (
                  <span data-detail-icon="close">
                    <__Icon class_name="size-[18px]" src={__close_icon} />
                  </span>
                ) : (
                  <span data-detail-icon="open">
                    <__Icon class_name="size-[18px]" src={__open_icon} />
                  </span>
                )}
              </motion.span>
            </AnimatePresence>
          </motion.button>
        </div>
        <motion.div
          aria-live = "polite"
          className = "mt-4 grid max-h-[calc(100%-56px)] gap-[2px] overflow-y-auto pr-1 pb-7 [mask-image:linear-gradient(to_bottom,#000_0%,#000_calc(100%-32px),transparent_100%)] [scrollbar-color:var(--color-settings-border-hover)_transparent] [scrollbar-width:thin]"
          variants  = {__item_variants}
        >
          {__roster.status === "stale" && __server_players.length > 0 ? (
            <div
              className = "rounded-[10px] border border-v2-warning/20 bg-v2-warning/8 px-3 py-2 text-[11px] font-medium text-v2-warning"
              title     = {__roster.error ?? undefined}
            >
              Roster may be outdated</div>
          ) : null}
          <AnimatePresence initial={false}>
            {__filtered_players.length > 0 ? (
              __filtered_players.map((player, index) => {

                const __key    = get_player_key(player);
                const __active = get_player_actions(__actions, __key);

                return (

                  <__ServerPlayerRow
                    active_actions = {__active}
                    index          = {index}
                    key            = {__key}
                    on_action={(action) =>
                      void on_player_action(player, action, is_player_action_once(action) || !__active.includes(action))
                    }
                    on_select={() => {

                      if (detail) set_selected_key(__key);

                    }}
                    player           = {player}
                    reduced_motion   = {__reduced_motion}
                    refresh_revision = {__roster.generation}
                    selected         = {detail && selected_player_key === __key}
                    shape            = {get_stack_shape(index, __filtered_players.length)}
                    stage            = {__item_stage}
                  />

                );

              })
            ) : __roster.status === "loading" && !__search ? (
              <__PlayerRosterSkeleton key="roster-loading" reduced_motion={__reduced_motion} />
            ) : (
              <motion.div
                animate   = {{ filter: "blur(0px)", opacity: 1, y: 0 }}
                className = "grid min-h-36 place-items-center px-4 text-center text-[13px] font-medium text-settings-text-tertiary"
                exit={{
                  filter: __reduced_motion ? "blur(0px)" : "blur(3px)",
                  opacity: 0,
                  y: __reduced_motion ? 0 : -6
                }}
                initial={{
                  filter: __reduced_motion ? "blur(0px)" : "blur(3px)",
                  opacity: 0,
                  y: __reduced_motion ? 0 : 8
                }}
                key        = {__search ? "roster-search-empty" : `roster-${__roster.status}`}
                title      = {__roster.error ?? undefined}
                transition = {__reduced_motion ? { duration: 0 } : { duration: 0.22, ease: [0.22, 1, 0.36, 1] }}
              >
                {__search ? "No players found" : __roster_message}
              </motion.div>
            )}
          </AnimatePresence>
        </motion.div>
      </motion.div>

      <AnimatePresence mode="popLayout">
        {detail && __selected_player ? (
          <__SelectedPlayerPanel
            active_actions = {get_player_actions(__actions, selected_player_key ?? "")}
            action_failed  = {Boolean(control_error) || player_action_failed}
            action_message = {control_error || player_action_message}
            key            = {selected_player_key}
            on_action={(action) =>
              void on_player_action(
                __selected_player,
                action,
                is_player_action_once(action) ||
                  !get_player_actions(__actions, selected_player_key ?? "").includes(action)
              )
            }
            on_close       = {() => set_selected_key(null)}
            page_active    = {active}
            player         = {__selected_player}
            reduced_motion = {__reduced_motion}
          />
        ) : null}
      </AnimatePresence>
    </motion.section>

  );

}
