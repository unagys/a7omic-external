import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { motion, useReducedMotion, type Transition } from "motion/react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";

import __logo from "../assets/__logo.svg";
import __arrow_icon from "../assets/icons/central-icons-fill/arrow-up-right.svg";
import __camera_icon from "../assets/icons/central-icons-fill/camera-1.svg";
import __clock_icon from "../assets/icons/central-icons-fill/clock.svg";
import __eye_icon from "../assets/icons/central-icons-fill/eye-slash.svg";
import __heart_icon from "../assets/icons/central-icons-fill/heart-2.svg";
import __reset_icon from "../assets/icons/central-icons-fill/arrow-rotate-counter-clockwise.svg";
import __refresh_icon from "../assets/icons/central-icons-fill/arrow-rotate-clockwise.svg";
import __shuffle_icon from "../assets/icons/central-icons-fill/shuffle.svg";
import __spin_icon from "../assets/icons/central-icons-fill/around.svg";
import __speed_icon from "../assets/icons/central-icons-fill/speed-high.svg";
import __ping_icon from "../assets/icons/central-icons-fill/wifi-full.svg";
import { __Button } from "./__button";
import { __Icon } from "./__icon";

type home_state = {

  a7mc_version: string;
  auth_active: boolean;
  game_name: string | null;
  ping_ms: number | null;
  player: player_state | null;
  player_count: number | null;
  player_mods: player_mods;
  roblox_version: string | null;
  server_capacity: number | null;
  thumbnail_url: string | null;

};

type player_state = {

  avatar_url: string | null;
  created_at: string | null;
  display_name: string;
  friends: number | null;
  friends_joined: number | null;
  friends_online: number | null;
  name: string;
  user_id: number;

};

type player_mods = {

  camera_fov_degrees: number;
  camera_fov_enabled: boolean;
  fly_enabled: boolean;
  fly_speed: number;
  jump_power: number;
  jump_power_enabled: boolean;
  noclip_enabled: boolean;
  spinbot_enabled: boolean;
  spinbot_speed: number;
  walkspeed: number;
  walkspeed_enabled: boolean;

};

type ball_state = {

  ping_ms: number | null;

};

const __enter = {

  duration: 0.42,
  ease: [0.16, 1, 0.3, 1],

} as const;

/**begin home */
export function __Home() {

  const [clock, set_clock]                 = useState(() => new Date());
  const [fps, set_fps]                     = useState<number | null>(null);
  const [ping, set_ping]                   = useState<number | null>(null);
  const [state, set_state]                 = useState<home_state | null>(null);
  const [running, set_running]             = useState(false);
  const [run_error, set_run_error]         = useState(false);
  const [control_error, set_control_error] = useState("");
  const __session_started                  = useRef(Date.now());
  const __reduced_motion                   = useReducedMotion();
  const __motion                           = __reduced_motion ? { duration: 0 } : __enter;
  const __game                             = state?.game_name ?? "Roblox";
  const __ping                             = ping ?? state?.ping_ms ?? null;
  const __roblox_version                   = state?.roblox_version ?? "Waiting for Roblox";

  useEffect(() => {

    const __timer = window.setInterval(() => set_clock(new Date()), 1000);

    return () => window.clearInterval(__timer);

  }, []);

  useEffect(() => {

    __session_started.current = Date.now();

  }, [state?.player?.user_id]);

  useEffect(() => {

    let __frame = 0;
    let __frames = 0;
    let __started = performance.now();

    function sample_fps(now: number) {

      __frames += 1;
      const __elapsed = now - __started;
      if (__elapsed >= 500) {

        set_fps(Math.round((__frames * 1000) / __elapsed));
        __frames = 0;
        __started = now;

      }
      __frame = window.requestAnimationFrame(sample_fps);

    }

    __frame = window.requestAnimationFrame(sample_fps);

    return () => window.cancelAnimationFrame(__frame);

  }, []);

  useEffect(() => {

    if (!("__TAURI_INTERNALS__" in window)) return;
    let __active = true;
    const __unlisten: UnlistenFn[] = [];

    async function sync_state() {

      try {

        const __state = await invoke<home_state>("get_v2_home_state");
        if (__active) set_state(__state);

      } catch {

        if (__active) set_state(null);

      }

    }

    void sync_state();
    void listen<ball_state>("app://ball-state", ({ payload }) => set_ping(payload.ping_ms)).then((stop) => __unlisten.push(stop));

    const __timer = window.setInterval(sync_state, 10_000);

    return () => {

      __active = false;
      window.clearInterval(__timer);
      __unlisten.forEach((stop) => stop());

    };

  }, []);

  async function run_game() {

    if (running) return;
    set_running(true);
    set_run_error(false);

    try {

      await invoke("rescan_game");
      for (let __attempt = 0; __attempt < 12; __attempt += 1) {

        const __state = await invoke<home_state>("get_v2_home_state");
        set_state(__state);
        if (__state.roblox_version) break;
        await wait(350);

      }

    } catch {

      set_run_error(true);

    } finally {

      set_running(false);

    }

  }

  async function refresh_home() {

    try {

      set_state(await invoke<home_state>("get_v2_home_state"));

    } catch (error) {

      set_control_error(String(error));

    }

  }

  function set_mods(patch: Partial<player_mods>) {

    set_state((current) => current ? {

      ...current,
      player_mods: { ...current.player_mods, ...patch },

    } : current);

  }

  async function patch_mods(patch: Partial<player_mods>) {

    if (!state?.auth_active) {

      set_control_error("Authentication required for controls");
      return;

    }

    const __previous = state.player_mods;
    set_control_error("");
    set_mods(patch);

    try {

      await invoke("update_settings", { patch: { player_mods: patch } });

    } catch (error) {

      set_state((current) => current ? { ...current, player_mods: __previous } : current);
      set_control_error(String(error));

    }

  }

  function reset_mods() {

    void patch_mods({

      camera_fov_degrees: 70,
      camera_fov_enabled: false,
      fly_enabled: false,
      fly_speed: 50,
      jump_power: 50,
      jump_power_enabled: false,
      noclip_enabled: false,
      spinbot_enabled: false,
      spinbot_speed: 5,
      walkspeed: 32,
      walkspeed_enabled: false,

    });

  }

  return (

    <>
      <__PlayerPanel
        control_error={control_error}
        elapsed={format_elapsed(clock.getTime() - __session_started.current)}
        on_commit={patch_mods}
        on_refresh={refresh_home}
        on_rescan={run_game}
        on_reset={reset_mods}
        on_value={set_mods}
        ping={__ping}
        state={state}
        transition={__motion}
      />
      <motion.section
        animate={{ filter: "blur(0px)", opacity: 1, x: 0 }}
        aria-label="Live game metrics"
        className="absolute bottom-5 left-6 flex h-14 items-center gap-7 [filter:drop-shadow(0_3px_8px_rgba(0,0,0,0.72))]"
        initial={{ filter: "blur(4px)", opacity: 0, x: -10 }}
        transition={{ ...__motion, delay: __reduced_motion ? 0 : 0.06 }}
      >
        <__Metric icon={__clock_icon} label="Time" value={format_time(clock)} />
        <__Metric icon={__ping_icon} label="Ping" value={__ping === null ? "-- ms" : `${Math.round(__ping)} ms`} />
        <__Metric icon={__speed_icon} label="FPS" value={fps === null ? "--" : String(fps)} />
      </motion.section>

      <motion.section
        animate={{ filter: "blur(0px)", opacity: 1, x: 0 }}
        aria-label="Current game"
        className="absolute right-5 bottom-5 h-[136px] w-[342px] overflow-hidden rounded-xl bg-[radial-gradient(120%_150%_at_100%_100%,rgba(78,140,255,0.22)_0%,rgba(78,140,255,0)_56%),linear-gradient(112deg,#151719_0%,#101214_100%)] shadow-[0_14px_36px_rgba(0,0,0,0.46),0_0_24px_rgba(59,224,188,0.16),0_0_46px_rgba(78,140,255,0.12),inset_0_1px_rgba(255,255,255,0.025)]"
        initial={{ filter: "blur(4px)", opacity: 0, x: 12 }}
        transition={{ ...__motion, delay: __reduced_motion ? 0 : 0.1 }}
      >
        {state?.thumbnail_url ? (

          <img
            alt=""
            aria-hidden="true"
            className="absolute inset-y-0 right-0 h-full w-[190px] object-cover opacity-85 [mask-image:linear-gradient(90deg,transparent_0%,rgba(0,0,0,0.12)_16%,rgba(0,0,0,0.72)_44%,#000_70%)] [-webkit-mask-image:linear-gradient(90deg,transparent_0%,rgba(0,0,0,0.12)_16%,rgba(0,0,0,0.72)_44%,#000_70%)]"
            src={state.thumbnail_url}
          />

        ) : (

          <div aria-hidden="true" className="absolute -right-12 -bottom-16 size-[210px] rotate-[-8deg] opacity-[0.075]">
            <img alt="" className="size-full object-contain" src={__logo} />
          </div>

        )}
        <div aria-hidden="true" className="absolute inset-y-0 right-0 w-[224px] bg-[linear-gradient(90deg,#121416_0%,rgba(18,20,22,0.98)_20%,rgba(18,20,22,0.78)_42%,rgba(18,20,22,0.34)_68%,rgba(18,20,22,0.04)_100%)]" />
        <div aria-hidden="true" className="absolute -right-8 top-0 h-full w-[178px] bg-[linear-gradient(118deg,transparent_4%,rgba(59,224,188,0.08)_52%,rgba(78,140,255,0.15)_100%)] [clip-path:polygon(36%_0,100%_0,100%_100%,0_100%)]" />

        <div className="relative z-10 flex h-full w-[220px] flex-col px-[18px] py-[16px]">
          <__GameTitle title={__game} />
          <div className="grid gap-0.5 text-[10px] leading-[1.35] text-white/46">
            <p className="m-0 truncate">Roblox <span className="text-white/72">{__roblox_version}</span></p>
            <p className="m-0">a7mc <span className="text-white/72">{state?.a7mc_version ?? "1.0.0"}</span></p>
          </div>
        </div>
        <__Button
          aria-busy={running}
          aria-label={run_error ? "Execute failed. Try again" : "Execute game external"}
          className="absolute right-[18px] bottom-[13px] z-20"
          disabled={running}
          icon={__arrow_icon}
          label={running ? "Executing..." : "Execute"}
          onClick={run_game}
        />
      </motion.section>
    </>

  );

}

type player_panel_props = {

  control_error: string;
  elapsed: string;
  on_commit: (patch: Partial<player_mods>) => Promise<void>;
  on_refresh: () => Promise<void>;
  on_rescan: () => Promise<void>;
  on_reset: () => void;
  on_value: (patch: Partial<player_mods>) => void;
  ping: number | null;
  state: home_state | null;
  transition: Transition;

};

/**begin player panel */
function __CompactPlayerPanel({ control_error, elapsed, on_commit, on_reset, on_value, ping, state, transition }: player_panel_props) {

  const __player = state?.player;
  const __mods   = state?.player_mods;

  return (

    <motion.section
      animate={{ filter: "blur(0px)", opacity: 1, x: 0 }}
      aria-label="Player controls"
      className="absolute bottom-[86px] left-6 h-[300px] w-[328px]"
      initial={{ filter: "blur(5px)", opacity: 0, x: -12 }}
      transition={{ ...transition, delay: 0.08 }}
    >
      <div aria-hidden="true" className="absolute -inset-2 rounded-[22px] bg-[radial-gradient(90%_100%_at_14%_18%,rgba(59,224,188,0.2),transparent_62%),radial-gradient(85%_90%_at_92%_88%,rgba(78,140,255,0.17),transparent_68%)] blur-xl" />
      <div className="relative flex size-full flex-col overflow-hidden rounded-[18px] bg-[linear-gradient(135deg,rgba(20,23,25,0.98),rgba(13,15,17,0.97))] p-[14px] shadow-[0_18px_42px_rgba(0,0,0,0.48),inset_0_1px_rgba(255,255,255,0.025)]">
        <div className="flex h-[62px] items-center gap-3">
          <div className="relative size-[58px] shrink-0 rounded-full bg-[linear-gradient(135deg,#3be0bc,#4e8cff_54%,#9b5cff)] p-[2px] shadow-[0_0_20px_rgba(78,140,255,0.22)]">
            <div className="size-full overflow-hidden rounded-full bg-[#1b1e21]">
              {__player?.avatar_url ? (

                <img alt={`${__player.display_name} avatar`} className="size-full object-cover" src={__player.avatar_url} />

              ) : (

                <div className="grid size-full place-items-center text-white/26"><__Icon class_name="size-6" src={__logo} /></div>

              )}
            </div>
          </div>
          <div className="min-w-0 flex-1">
            <p className="m-0 truncate text-[16px] leading-tight font-medium tracking-[-0.03em] text-white/94">{__player?.display_name ?? "Reading Roblox..."}</p>
            <p className="mt-1 mb-0 truncate text-[10px] leading-none text-white/36">{__player ? `@${__player.name}` : "Waiting for player data"}</p>
          </div>
          <span className={`size-2 rounded-full ${__player ? "bg-[#3be0bc] shadow-[0_0_10px_rgba(59,224,188,0.72)]" : "bg-white/18"}`} />
        </div>

        <div className="mt-2 grid grid-cols-5 gap-1 text-center">
          <__Fact label="Joined" value={format_joined(__player?.created_at)} />
          <__Fact label="Friends" value={format_count(__player?.friends)} />
          <__Fact label="Players" value={format_count(state?.player_count)} />
          <__Fact label="Session" value={elapsed} />
          <__Fact label="Ping" value={ping === null ? "--" : `${Math.round(ping)}ms`} />
        </div>

        <div className="mt-3 grid gap-2">
          <__ModRow
            active={__mods?.fly_enabled ?? false}
            label="Flight"
            max={500}
            min={1}
            on_change={(value) => on_value({ fly_speed: value })}
            on_commit={(value) => on_commit({ fly_speed: value })}
            on_toggle={() => void on_commit({ fly_enabled: !__mods?.fly_enabled })}
            unit="s/s"
            value={__mods?.fly_speed ?? 50}
          />
          <__ModRow
            active={__mods?.walkspeed_enabled ?? false}
            label="Speed"
            max={500}
            min={0}
            on_change={(value) => on_value({ walkspeed: value })}
            on_commit={(value) => on_commit({ walkspeed: value })}
            on_toggle={() => void on_commit({ walkspeed_enabled: !__mods?.walkspeed_enabled })}
            unit="s/s"
            value={__mods?.walkspeed ?? 32}
          />
          <__ModRow
            active={__mods?.jump_power_enabled ?? false}
            label="Jump"
            max={500}
            min={0}
            on_change={(value) => on_value({ jump_power: value })}
            on_commit={(value) => on_commit({ jump_power: value })}
            on_toggle={() => void on_commit({ jump_power_enabled: !__mods?.jump_power_enabled })}
            unit="studs"
            value={__mods?.jump_power ?? 50}
          />
        </div>

        <div className="mt-auto flex items-end justify-between gap-2">
          <div className="flex gap-2">
            <__IconAction active={false} icon={__reset_icon} label="Reset modifiers" on_click={on_reset} />
            <__IconAction active={__mods?.noclip_enabled ?? false} icon={__eye_icon} label="Noclip" on_click={() => void on_commit({ noclip_enabled: !__mods?.noclip_enabled })} />
            <__IconAction active={__mods?.spinbot_enabled ?? false} icon={__spin_icon} label="Spin" on_click={() => void on_commit({ spinbot_enabled: !__mods?.spinbot_enabled })} />
            <__IconAction active={__mods?.camera_fov_enabled ?? false} icon={__camera_icon} label="Camera FOV" on_click={() => void on_commit({ camera_fov_enabled: !__mods?.camera_fov_enabled })} />
          </div>
          <p className={`m-0 max-w-[108px] truncate text-right text-[8px] leading-tight ${control_error ? "text-[#ff8f9a]" : state?.auth_active ? "text-[#3be0bc]/64" : "text-white/24"}`} title={control_error}>
            {control_error || (state?.auth_active ? "Controls live" : "Auth required")}
          </p>
        </div>
      </div>
    </motion.section>

  );

}

type fact_props = {

  label: string;
  value: string;

};

/**begin fact */
function __Fact({ label, value }: fact_props) {

  return (

    <div className="min-w-0 border-r border-white/[0.055] last:border-r-0">
      <p className="m-0 truncate text-[9px] leading-tight font-medium text-white/72">{value}</p>
      <p className="mt-0.5 mb-0 truncate text-[7px] leading-none text-white/24">{label}</p>
    </div>

  );

}

type mod_row_props = {

  active: boolean;
  label: string;
  max: number;
  min: number;
  on_change: (value: number) => void;
  on_commit: (value: number) => Promise<void>;
  on_toggle: () => void;
  unit: string;
  value: number;

};

/**begin mod row */
function __ModRow({ active, label, max, min, on_change, on_commit, on_toggle, unit, value }: mod_row_props) {

  return (

    <div className="grid h-9 grid-cols-[52px_1fr_54px] items-center gap-2 rounded-lg bg-white/[0.035] px-2">
      <div className="min-w-0">
        <p className="m-0 text-[10px] leading-none font-medium text-white/76">{label}</p>
        <p className="mt-1 mb-0 text-[7px] leading-none text-white/26">{Math.round(value)} {unit}</p>
      </div>
      <input
        aria-label={`${label} value`}
        className="h-1 w-full cursor-pointer appearance-none rounded-full bg-white/10 accent-[#3be0bc] disabled:cursor-not-allowed disabled:opacity-30"
        max={max}
        min={min}
        onChange={(event) => on_change(Number(event.currentTarget.value))}
        onKeyUp={(event) => void on_commit(Number(event.currentTarget.value))}
        onPointerUp={(event) => void on_commit(Number(event.currentTarget.value))}
        step="1"
        type="range"
        value={value}
      />
      <motion.button
        animate={{ backgroundColor: active ? "rgba(59,224,188,0.86)" : "rgba(255,255,255,0.07)", color: active ? "#071411" : "rgba(255,255,255,0.48)" }}
        className="h-6 cursor-pointer rounded-md border-0 text-[9px] font-medium outline-0"
        onClick={on_toggle}
        type="button"
        whileTap={{ scale: 0.95 }}
      >
        {active ? "On" : "Off"}
      </motion.button>
    </div>

  );

}

type icon_action_props = {

  active: boolean;
  icon: string;
  label: string;
  on_click: () => void;

};

/**begin icon action */
function __IconAction({ active, icon, label, on_click }: icon_action_props) {

  return (

    <motion.button
      animate={{ backgroundColor: active ? "rgba(78,140,255,0.74)" : "rgba(255,255,255,0.06)", color: active ? "#ffffff" : "rgba(255,255,255,0.48)" }}
      aria-label={label}
      className="grid size-[52px] cursor-pointer place-items-center rounded-[9px] border-0 outline-0 shadow-[0_10px_22px_rgba(0,0,0,0.28)]"
      onClick={on_click}
      title={label}
      type="button"
      whileTap={{ scale: 0.92 }}
    >
      <__Icon class_name="size-5" src={icon} />
    </motion.button>

  );

}

/**begin player panel */
function __PlayerPanel({ control_error, elapsed, on_commit, on_refresh, on_rescan, on_reset, on_value, ping, state, transition }: player_panel_props) {

  const __player = state?.player;
  const __mods   = state?.player_mods;

  return (

    <motion.section
      animate={{ filter: "blur(0px)", opacity: 1, x: 0 }}
      aria-label="Player dashboard"
      className="absolute bottom-[86px] left-6 grid h-[700px] w-[760px] grid-cols-[350px_384px] gap-[26px]"
      initial={{ filter: "blur(5px)", opacity: 0, x: -14 }}
      transition={{ ...transition, delay: 0.08 }}
    >
      <div className="relative flex h-full flex-col items-center overflow-hidden rounded-[18px] bg-[#131415]/[0.97] px-[24px] pt-[24px] pb-[22px] shadow-[0_24px_56px_rgba(0,0,0,0.64)]">
        <div className="relative size-[180px] shrink-0 rounded-full bg-[#4e8cff] p-[4px] shadow-[0_12px_30px_rgba(0,0,0,0.52)]">
          <div className="size-full overflow-hidden rounded-full bg-[#202225] p-[8px]">
            <div className="size-full overflow-hidden rounded-full bg-[#191b1d]">
              {__player?.avatar_url ? (

                <img alt={`${__player.display_name} avatar`} className="size-full object-cover" src={__player.avatar_url} />

              ) : (

                <div className="grid size-full place-items-center opacity-20"><img alt="" className="w-16" src={__logo} /></div>

              )}
            </div>
          </div>
        </div>

        <p className="mt-[22px] mb-0 max-w-full truncate text-[22px] leading-tight font-medium tracking-[-0.025em] text-white">{__player?.display_name ?? "Reading Roblox..."}</p>
        <p className="mt-2 mb-0 max-w-full truncate text-[14px] leading-tight font-medium text-white/28">{__player?.name ?? "Waiting for player data"}</p>

        <div className="mt-[24px] grid h-[48px] w-full grid-cols-3 text-center">
          <__ProfileFact label="Joined" value={format_joined_long(__player?.created_at)} />
          <__ProfileFact label={`${format_count(__player?.friends_joined)} friends`} value="joined" />
          <__ProfileFact label={`${format_count(__player?.friends_online)} friends`} value="online" />
        </div>

        <div className="mt-[28px] grid w-full gap-[10px]">
          <__ControlRow
            active={__mods?.fly_enabled ?? false}
            color="#3be0bc"
            label="Flight"
            max={500}
            min={1}
            on_change={(value) => on_value({ fly_speed: value })}
            on_commit={(value) => on_commit({ fly_speed: value })}
            on_toggle={() => void on_commit({ fly_enabled: !__mods?.fly_enabled })}
            unit="studs/s"
            value={__mods?.fly_speed ?? 50}
          />
          <__ControlRow
            active={__mods?.walkspeed_enabled ?? false}
            color="#46b7f2"
            label="Speed"
            max={500}
            min={0}
            on_change={(value) => on_value({ walkspeed: value })}
            on_commit={(value) => on_commit({ walkspeed: value })}
            on_toggle={() => void on_commit({ walkspeed_enabled: !__mods?.walkspeed_enabled })}
            unit="studs/s"
            value={__mods?.walkspeed ?? 32}
          />
          <__ControlRow
            active={__mods?.jump_power_enabled ?? false}
            color="#5f65ff"
            label="Jump"
            max={500}
            min={0}
            on_change={(value) => on_value({ jump_power: value })}
            on_commit={(value) => on_commit({ jump_power: value })}
            on_toggle={() => void on_commit({ jump_power_enabled: !__mods?.jump_power_enabled })}
            unit="studs"
            value={__mods?.jump_power ?? 50}
          />
        </div>

        <div className="mt-auto flex w-full justify-center gap-[10px]">
          <__IconAction active={false} icon={__reset_icon} label="Reset modifiers" on_click={on_reset} />
          <__IconAction active={__mods?.noclip_enabled ?? false} icon={__eye_icon} label="Noclip" on_click={() => void on_commit({ noclip_enabled: !__mods?.noclip_enabled })} />
          <__IconAction active={__mods?.spinbot_enabled ?? false} icon={__heart_icon} label="Spin" on_click={() => void on_commit({ spinbot_enabled: !__mods?.spinbot_enabled })} />
          <__IconAction active={__mods?.camera_fov_enabled ?? false} icon={__camera_icon} label="Camera FOV" on_click={() => void on_commit({ camera_fov_enabled: !__mods?.camera_fov_enabled })} />
        </div>
        {control_error && <p className="absolute right-4 bottom-1 left-4 m-0 truncate text-center text-[9px] font-medium text-[#ff8f9a]" title={control_error}>{control_error}</p>}
      </div>

      <div className="grid min-h-0 grid-rows-[196px_1fr] gap-[26px]">
        <div className="relative overflow-hidden rounded-[18px] bg-[#131415]/[0.97] px-[26px] py-[25px] shadow-[0_24px_56px_rgba(0,0,0,0.64)]">
          <p className="m-0 text-[22px] leading-none font-medium tracking-[-0.025em] text-white">Server</p>
          <div className="mt-[27px] grid gap-[17px] text-[15px] leading-none font-medium text-white/82">
            <p className="m-0">{format_server_count(state?.player_count, state?.server_capacity)} <span className="text-white/38">players</span></p>
            <p className="m-0">{elapsed} <span className="text-white/38">elapsed</span></p>
            <p className="m-0">{ping === null ? "--" : Math.round(ping)} <span className="text-white/38">ms ping</span></p>
          </div>
          <div className="absolute top-[45px] right-[24px] grid gap-[12px]">
            <__ServerAction icon={__shuffle_icon} label="Rescan Roblox" on_click={() => void on_rescan()} />
            <__ServerAction icon={__refresh_icon} label="Refresh data" on_click={() => void on_refresh()} />
          </div>
        </div>

        <div className="relative overflow-hidden rounded-[18px] bg-[#131415]/[0.97] px-[26px] py-[27px] shadow-[0_24px_56px_rgba(0,0,0,0.64)]">
          <p className="m-0 text-[22px] leading-none font-medium tracking-[-0.025em] text-white">Friend Activity</p>
          {((__player?.friends_online ?? 0) > 0 || (__player?.friends_joined ?? 0) > 0) && (

            <div className="grid h-[calc(100%-28px)] place-items-center text-center">
              <div className="text-white/20">
                <p className="m-0 text-[14px] font-medium">{format_count(__player?.friends_online)} friends online</p>
                <p className="mt-1 mb-0 text-[11px] font-medium">{format_count(__player?.friends_joined)} joined this game</p>
              </div>
            </div>

          )}
        </div>
      </div>
    </motion.section>

  );

}

type profile_fact_props = {

  label: string;
  value: string;

};

/**begin profile fact */
function __ProfileFact({ label, value }: profile_fact_props) {

  return (

    <div className="grid min-w-0 content-center border-r border-white/10 px-2 last:border-r-0">
      <p className="m-0 truncate text-[11px] leading-tight font-medium text-white/72">{label}</p>
      <p className="m-0 truncate text-[11px] leading-tight font-medium text-white/72">{value}</p>
    </div>

  );

}

type control_row_props = {

  active: boolean;
  color: string;
  label: string;
  max: number;
  min: number;
  on_change: (value: number) => void;
  on_commit: (value: number) => Promise<void>;
  on_toggle: () => void;
  unit: string;
  value: number;

};

/**begin control row */
function __ControlRow({ active, color, label, max, min, on_change, on_commit, on_toggle, unit, value }: control_row_props) {

  const __progress = Math.max(0, Math.min(100, ((value - min) / (max - min)) * 100));

  return (

    <div className="grid h-[50px] grid-cols-[1fr_90px] gap-[12px]">
      <div className="relative overflow-hidden rounded-[8px] bg-white/[0.055] shadow-[0_10px_22px_rgba(0,0,0,0.24)]">
        <div className="absolute inset-y-0 left-0" style={{ background: color, width: `${Math.max(22, __progress)}%` }} />
        <p className="pointer-events-none absolute inset-0 z-10 m-0 grid place-items-center text-[13px] font-medium text-white">{Math.round(value)} {unit}</p>
        <input
          aria-label={`${label} value`}
          className="absolute inset-0 z-20 size-full cursor-ew-resize opacity-0"
          max={max}
          min={min}
          onChange={(event) => on_change(Number(event.currentTarget.value))}
          onKeyUp={(event) => void on_commit(Number(event.currentTarget.value))}
          onPointerUp={(event) => void on_commit(Number(event.currentTarget.value))}
          step="1"
          type="range"
          value={value}
        />
      </div>
      <motion.button
        animate={{ background: active ? color : "rgba(255,255,255,0.055)", color: active ? "#ffffff" : "rgba(255,255,255,0.3)" }}
        className="cursor-pointer rounded-[8px] border-0 text-[13px] font-medium outline-0 shadow-[0_10px_22px_rgba(0,0,0,0.24)]"
        onClick={on_toggle}
        type="button"
        whileTap={{ scale: 0.96 }}
      >
        {label}
      </motion.button>
    </div>

  );

}

type server_action_props = {

  icon: string;
  label: string;
  on_click: () => void;

};

/**begin server action */
function __ServerAction({ icon, label, on_click }: server_action_props) {

  return (

    <motion.button
      aria-label={label}
      className="grid size-[54px] cursor-pointer place-items-center rounded-[9px] border-0 bg-white/[0.055] text-white/44 outline-0 shadow-[0_10px_24px_rgba(0,0,0,0.28)]"
      onClick={on_click}
      title={label}
      type="button"
      whileHover={{ color: "rgba(255,255,255,0.82)" }}
      whileTap={{ scale: 0.93 }}
    >
      <__Icon class_name="size-5" src={icon} />
    </motion.button>

  );

}

type game_title_props = {

  title: string;

};

/**begin game title */
function __GameTitle({ title }: game_title_props) {

  const __frame_ref                  = useRef<HTMLDivElement>(null);
  const __text_ref                   = useRef<HTMLParagraphElement>(null);
  const [distance, set_distance]     = useState(0);
  const __reduced_motion             = useReducedMotion();
  const __travel                     = __reduced_motion ? 0 : distance;
  const __duration                   = Math.max(4.8, 3.4 + distance / 24);
  const __scroll_motion: Transition  = {

    duration: __duration,
    ease: "easeInOut",
    repeat: Infinity,
    times: [0, 0.34, 0.56, 0.9, 1],

  };

  useLayoutEffect(() => {

    const __frame = __frame_ref.current;
    const __text  = __text_ref.current;
    if (!__frame || !__text) return;

    function measure() {

      if (!__frame || !__text) return;
      set_distance(Math.max(0, __text.scrollWidth - __frame.clientWidth));

    }

    measure();
    const __observer = new ResizeObserver(measure);
    __observer.observe(__frame);
    __observer.observe(__text);

    return () => __observer.disconnect();

  }, [title]);

  return (

    <div
      ref={__frame_ref}
      className="relative mb-2 w-full overflow-hidden"
    >
      <motion.p
        ref={__text_ref}
        animate={{ x: __travel > 0 ? [0, -__travel, -__travel, 0, 0] : 0 }}
        className="m-0 w-max whitespace-nowrap text-[17px] leading-tight font-medium tracking-[-0.03em] text-white"
        transition={__travel > 0 ? __scroll_motion : { duration: 0 }}
      >
        {title}
      </motion.p>
      {__travel > 0 && (

        <>
          <motion.span
            animate={{ opacity: [0, 1, 1, 0, 0] }}
            aria-hidden="true"
            className="pointer-events-none absolute inset-y-0 left-0 z-10 w-4 bg-[linear-gradient(90deg,#141618_0%,rgba(20,22,24,0)_100%)]"
            transition={__scroll_motion}
          />
          <motion.span
            animate={{ opacity: [1, 1, 0, 1, 1] }}
            aria-hidden="true"
            className="pointer-events-none absolute inset-y-0 right-0 z-10 w-4 bg-[linear-gradient(270deg,#141618_0%,rgba(20,22,24,0)_100%)]"
            transition={__scroll_motion}
          />
        </>

      )}
    </div>

  );

}

/**begin wait */
function wait(duration: number) {

  return new Promise<void>((resolve) => window.setTimeout(resolve, duration));

}

type metric_props = {

  icon: string;
  label: string;
  value: string;

};

/**begin metric */
function __Metric({ icon, label, value }: metric_props) {

  return (

    <div className="flex min-w-[82px] items-center gap-2.5">
      <span className="text-white/88"><__Icon class_name="size-[17px]" src={icon} /></span>
      <span className="grid gap-px">
        <span className="text-[9px] leading-none font-medium text-white/30">{label}</span>
        <span className="whitespace-nowrap text-[13px] leading-tight font-medium tracking-[-0.02em] text-white/88">{value}</span>
      </span>
    </div>

  );

}

/**begin format time */
function format_time(date: Date) {

  return new Intl.DateTimeFormat("en-US", {

    hour: "numeric",
    minute: "2-digit",

  }).format(date);

}

/**begin format joined */
function format_joined(value: string | null | undefined) {

  if (!value) return "--";
  const __date = new Date(value);
  if (Number.isNaN(__date.getTime())) return "--";

  return new Intl.DateTimeFormat("en-US", {

    month: "short",
    year: "2-digit",

  }).format(__date);

}

/**begin format joined long */
function format_joined_long(value: string | null | undefined) {

  if (!value) return "--";
  const __date = new Date(value);
  if (Number.isNaN(__date.getTime())) return "--";

  return new Intl.DateTimeFormat("en-US", {

    day: "2-digit",
    month: "2-digit",
    year: "numeric",

  }).format(__date);

}

/**begin format server count */
function format_server_count(current: number | null | undefined, capacity: number | null | undefined) {

  const __current  = current ?? "--";
  const __capacity = capacity ?? "--";

  return `${__current} / ${__capacity}`;

}

/**begin format count */
function format_count(value: number | null | undefined) {

  if (value === null || value === undefined) return "--";

  return new Intl.NumberFormat("en-US", {

    notation: value >= 1_000 ? "compact" : "standard",

  }).format(value);

}

/**begin format elapsed */
function format_elapsed(duration: number) {

  const __seconds = Math.max(0, Math.floor(duration / 1000));
  const __minutes = Math.floor(__seconds / 60);
  if (__minutes < 1) return `${__seconds}s`;
  if (__minutes < 60) return `${__minutes}m`;

  return `${Math.floor(__minutes / 60)}h`;

}
