import { getCurrentWindow } from "@tauri-apps/api/window";
import { AnimatePresence, motion } from "motion/react";
import { useCallback, useEffect, useRef, useState, type MouseEvent as react_mouse_event } from "react";

import __logo from "../assets/__logo.svg";
import { __BoardSidebar, type board_sidebar_item } from "../components/__board_sidebar";
import { __Icon } from "../components/__icon";
import { __Keybind } from "../components/__keybind";
import { __Select, type select_option } from "../components/__select";
import { __Slider } from "../components/__slider";
import { __Status, __StreamproofStatus } from "../components/__status";
import { __Toggle } from "../components/__toggle";
import { get_app_state, listen_state, shutdown, update_settings } from "../lib/__api";
import { __navigation, type panel_key } from "../lib/__navigation";
import type { app_settings, app_state_dto, settings_patch, streamproof_status } from "../lib/__types";
import { __LoginPage } from "./features/login/__login_page";

const __default_navigation = __navigation[0]!;
const __sidebar_items: readonly board_sidebar_item[] = __navigation.map((item) => ({

  group: item.group,
  icon: item.icon,
  id: item.id,
  label: item.label,

}));

const __styles = {

  __animation_grid: "grid grid-cols-2 border-t border-[#2a2d35] p-2 [&>label]:min-h-0 [&>label]:flex-col [&>label]:items-start [&>label]:gap-2 [&>label]:border-t-0 [&>label]:px-3 [&>label]:py-3 [&_select]:w-full [&_select]:max-w-none",
  __app_shell: "grid size-full grid-rows-[42px_minmax(0,1fr)] overflow-hidden rounded-[18px] border border-white/[0.11] bg-[rgba(15,17,19,0.58)] shadow-[0_28px_80px_rgba(0,0,0,0.65),inset_0_1px_rgba(255,255,255,0.05)] backdrop-blur-[30px] backdrop-saturate-150",
  __brand_mark: "grid size-[22px] place-items-center rounded-full border border-white/[0.12] bg-white/[0.035] [&>img]:h-[14px] [&>img]:w-[17px]",
  __breadcrumb: "flex min-w-0 items-center gap-2 overflow-hidden whitespace-nowrap text-[11px] text-[#777b81] [&>strong]:font-semibold [&>strong]:text-[#b9bcc1]",
  __card: "min-w-0 overflow-hidden rounded-2xl border border-[#2b2e36] bg-[#1a1c21] shadow-[0_10px_30px_rgba(0,0,0,0.16),inset_0_1px_rgba(255,255,255,0.025)]",
  __content: "m-[0_8px_8px_0] min-h-0 min-w-0 overflow-auto rounded-[15px] border border-white/[0.07] bg-[rgba(17,18,20,0.9)] shadow-[0_14px_40px_rgba(0,0,0,0.2),inset_0_1px_rgba(255,255,255,0.02)]",
  __history_controls: "flex items-center gap-1",
  __legal_copy: "mx-1 -mt-2 text-[10px] leading-normal text-[#676c77]",
  __navigation: "min-h-0 flex-1 overflow-auto py-3",
  __nav_group: "mb-4 [&>h2]:mb-1.5 [&>h2]:px-2.5 [&>h2]:text-[9px] [&>h2]:font-semibold [&>h2]:uppercase [&>h2]:tracking-[0.12em] [&>h2]:text-[#646976]",
  __page_footer: "mt-8 flex justify-between gap-5 px-1 text-[9px] text-[#555b67]",
  __page_header: "mb-5 grid grid-cols-[minmax(0,1fr)_auto] items-start gap-4 [&>div>span]:mb-1.5 [&>div>span]:block [&>div>span]:text-[9px] [&>div>span]:font-semibold [&>div>span]:uppercase [&>div>span]:tracking-[0.12em] [&>div>span]:text-[#4f8dff] [&_h1]:m-0 [&_h1]:text-[26px] [&_h1]:font-semibold [&_h1]:tracking-[-0.035em] [&_h1]:text-[#f5f6f8] [&_p]:mt-1.5 [&_p]:text-[11px] [&_p]:leading-5 [&_p]:text-[#7c818c]",
  __panel_motion: "mx-auto min-h-full w-full max-w-[720px] px-8 pb-7 pt-7 max-[790px]:px-5",
  __runtime_error: "overflow-hidden text-ellipsis whitespace-nowrap text-[#f3777f]",
  __search_box: "flex min-h-9 items-center gap-2.5 rounded-xl border border-[#2b2e35] bg-[#202228] px-3 text-[#777d89] shadow-[inset_0_1px_rgba(255,255,255,0.025)] focus-within:border-[#3e6fbf] focus-within:ring-2 focus-within:ring-[#2478ff]/15 [&>img]:size-4",
  __settings_group: "[&>h2]:mb-2.5 [&>h2]:pl-1 [&>h2]:text-[10px] [&>h2]:font-semibold [&>h2]:uppercase [&>h2]:tracking-[0.08em] [&>h2]:text-[#707581]",
  __settings_stack: "grid gap-6",
  __sidebar: "flex min-h-0 flex-col overflow-hidden rounded-[22px] border border-[#2c2f36] bg-[#181a1f] p-2.5 shadow-[0_18px_45px_rgba(0,0,0,0.28),inset_0_1px_rgba(255,255,255,0.035)]",
  __sidebar_footer: "flex min-h-[52px] items-center gap-2.5 rounded-xl border border-transparent px-2.5 py-2 text-[#707682] hover:border-[#30343c] hover:bg-[#202228] [&>img]:size-[17px] [&>span]:grid [&>span]:min-w-0 [&>span]:gap-0.5 [&_small]:truncate [&_small]:text-[9px] [&_small]:text-[#666c77] [&_strong]:truncate [&_strong]:text-[10px] [&_strong]:font-semibold [&_strong]:text-[#cdd0d6]",
  __tab: "group relative flex min-h-9 w-full items-center gap-2.5 overflow-hidden rounded-xl border border-transparent bg-transparent px-2.5 text-left text-[11px] font-medium text-[#9297a2] hover:bg-[#21242a] hover:text-[#e0e2e7] [&>img]:size-4",
  __tab_active: "border-[#3a83ff] bg-[#2478ff] text-white shadow-[0_8px_20px_rgba(36,120,255,0.3),inset_0_1px_rgba(255,255,255,0.18)] [&>img]:opacity-100",
  __target_avatar: "grid size-10 place-items-center rounded-xl bg-[#2478ff] shadow-[0_8px_22px_rgba(36,120,255,0.28)] [&>img]:size-5 [&>img]:opacity-100",
  __target_card: "mb-6 grid min-h-[64px] grid-cols-[40px_minmax(0,1fr)_auto] items-center gap-3.5 rounded-2xl border border-[#2c3650] bg-[linear-gradient(135deg,rgba(36,120,255,0.12),rgba(26,28,33,0.92)_48%)] px-4 py-2.5 shadow-[inset_0_1px_rgba(255,255,255,0.025)] max-[790px]:grid-cols-[40px_minmax(0,1fr)]",
  __target_copy: "grid min-w-0 gap-1 [&>span]:overflow-hidden [&>span]:text-ellipsis [&>span]:whitespace-nowrap [&>span]:text-[10px] [&>span]:text-[#797f8a] [&>strong]:overflow-hidden [&>strong]:text-ellipsis [&>strong]:whitespace-nowrap [&>strong]:text-xs [&>strong]:font-semibold [&>strong]:text-[#e9eaf0]",
  __three_columns: "grid grid-cols-3 border-t border-[#2a2d35] p-2 [&>label]:min-h-0 [&>label]:flex-col [&>label]:items-start [&>label]:gap-2 [&>label]:border-t-0 [&>label]:px-3 [&>label]:py-3 [&_select]:w-full [&_select]:max-w-none",
  __titlebar: "grid min-w-0 grid-cols-[78px_30px_86px_minmax(0,1fr)_64px] items-center border-b border-white/[0.07] bg-[rgba(29,32,35,0.66)] px-2.5 text-[#8f949e] shadow-[inset_0_1px_rgba(255,255,255,0.025)] backdrop-blur-[24px] backdrop-saturate-150 select-none",
  __toolbar_button: "grid size-[26px] cursor-pointer place-items-center rounded-lg border-0 bg-transparent text-[#969ca7] hover:bg-white/[0.06] hover:text-[#e5e7ec] disabled:cursor-default disabled:opacity-25 [&>img]:size-4",
  __toolbar_state: "grid size-[26px] cursor-pointer place-items-center rounded-lg border-0 bg-transparent hover:bg-white/[0.06] [&>img]:size-4",
  __window_control: "group grid size-[11px] cursor-pointer place-items-center overflow-hidden rounded-full border-0 p-0 [&>img]:size-[9px] [&>img]:opacity-0 [&>img]:group-hover:opacity-100",
  __window_controls: "flex items-center gap-[7px] pl-1",
  __workspace: "flex min-h-0",

} as const;

const __targets: readonly select_option[] = [

  { label: "Head", value: 0 },
  { label: "Root part", value: 1 },

];

const __origins: readonly select_option[] = [

  { label: "Cursor", value: 0 },
  { label: "Center", value: 1 },
  { label: "Top", value: 2 },
  { label: "Bottom", value: 3 },
  { label: "Local head", value: 4 },
  { label: "Local root", value: 5 },

];

const __destinations: readonly select_option[] = [

  { label: "Head", value: 0 },
  { label: "Root part", value: 1 },
  { label: "Closest", value: 2 },

];

const __line_styles: readonly select_option[] = [

  { label: "Straight", value: 0 },
  { label: "Curved", value: 1 },
  { label: "Dashed", value: 2 },

];

const __animation_names = [

  "Default", "Ninja", "Mage", "Pirate", "Robot", "Stylish", "Superhero", "Toy", "Vampire", "Werewolf", "Zombie", "Oldschool",

] as const;

const __animation_options: readonly select_option[] = __animation_names.map((label, value) => ({ label, value }));

const __initial_settings: app_settings = {
  team_check: false,
  aimbot: {
    enabled: false,
    show_fov: false,
    fov_radius: 100,
    smoothing: 5,
    aim_target: 0,
    aim_method: 0,
    aimbot_key: 2,
  },
  esp: {
    enabled: false,
    boxes: false,
    names: false,
    distance: false,
    health_bar: false,
    snaplines: false,
    snaplines_origin: 3,
    snaplines_destination: 0,
    snaplines_style: 0,
    snaplines_thickness: 1,
    snaplines_outline: true,
    skeleton: false,
    skeleton_thickness: 2,
    skeleton_outline: true,
    dead_check: true,
  },
  exploits: {
    animation_changer: false,
    idle_animation: 0,
    run_animation: 0,
    walk_animation: 0,
    jump_animation: 0,
    fall_animation: 0,
    climb_animation: 0,
    swim_animation: 0,
  },
  local: {
    speed_enabled: false,
    walk_speed: 16,
    jump_enabled: false,
    jump_power: 50,
    desync_enabled: false,
  },
  misc: {
    stream_proof: false,
  },
};

const __initial_state: app_state_dto = {
  connection: "searching",
  target_pid: null,
  target_version: null,
  menu_open: true,
  error: null,
  settings: __initial_settings,
  streamproof: {
    menu: { requested: false, applied: false, affinity: 0, error: null },
    overlay: { requested: false, applied: false, affinity: 0, error: null },
  },
};

function merge_patch(settings: app_settings, patch: settings_patch): app_settings {

  return {
    ...settings,
    ...patch,
    aimbot: { ...settings.aimbot, ...patch.aimbot },
    esp: { ...settings.esp, ...patch.esp },
    exploits: { ...settings.exploits, ...patch.exploits },
    local: { ...settings.local, ...patch.local },
    misc: { ...settings.misc, ...patch.misc },
  };

}

async function minimize_window() {

  await getCurrentWindow().minimize();

}

async function maximize_window() {

  await getCurrentWindow().toggleMaximize();

}

async function start_dragging(event: react_mouse_event<HTMLElement>) {

  if (event.button !== 0) return;
  const target = event.target as HTMLElement;
  if (target.closest("button, input, select, a")) return;
  await getCurrentWindow().startDragging();

}

interface __panel_props {
  patch: (patch: settings_patch) => void;
  settings: app_settings;
}

function __AimbotPanel({ patch, settings }: __panel_props) {

  const aimbot = settings.aimbot;

  return (

    <div className={__styles.__settings_stack}>
      <section className={__styles.__settings_group}>
        <h2>Targeting</h2>
        <div className={__styles.__card}>
          <__Toggle checked={aimbot.enabled} label="Enable aimbot" on_change={(enabled) => patch({ aimbot: { enabled } })} />
          <__Toggle checked={aimbot.show_fov} label="Show field of view" on_change={(show_fov) => patch({ aimbot: { show_fov } })} />
          <__Slider label="Field of view radius" max={500} min={10} on_change={(fov_radius) => patch({ aimbot: { fov_radius } })} suffix=" px" value={aimbot.fov_radius} />
          <__Slider label="Smoothing" max={20} min={1} on_change={(smoothing) => patch({ aimbot: { smoothing } })} step={0.1} value={aimbot.smoothing} />
        </div>
      </section>
      <section className={__styles.__settings_group}>
        <h2>Input</h2>
        <div className={__styles.__card}>
          <__Select label="Aim target" on_change={(aim_target) => patch({ aimbot: { aim_target } })} options={__targets} value={aimbot.aim_target} />
          <__Keybind label="Aim key" on_change={(aimbot_key) => patch({ aimbot: { aimbot_key } })} value={aimbot.aimbot_key} />
        </div>
      </section>
    </div>

  );

}

function __VisualsPanel({ patch, settings }: __panel_props) {

  const esp = settings.esp;

  return (

    <div className={__styles.__settings_stack}>
      <section className={__styles.__settings_group}>
        <h2>Player overlays</h2>
        <div className={__styles.__card}>
          <__Toggle checked={esp.enabled} label="Enable ESP" on_change={(enabled) => patch({ esp: { enabled } })} />
          <__Toggle checked={esp.boxes} label="Boxes" on_change={(boxes) => patch({ esp: { boxes } })} />
          <__Toggle checked={esp.names} label="Names" on_change={(names) => patch({ esp: { names } })} />
          <__Toggle checked={esp.distance} label="Distance" on_change={(distance) => patch({ esp: { distance } })} />
          <__Toggle checked={esp.health_bar} label="Health bar" on_change={(health_bar) => patch({ esp: { health_bar } })} />
          <__Toggle checked={esp.dead_check} label="Dead check" on_change={(dead_check) => patch({ esp: { dead_check } })} />
        </div>
      </section>
      <section className={__styles.__settings_group}>
        <h2>Skeleton</h2>
        <div className={__styles.__card}>
          <__Toggle checked={esp.skeleton} label="Skeleton" on_change={(skeleton) => patch({ esp: { skeleton } })} />
          <__Slider label="Skeleton thickness" max={5} min={0.5} on_change={(skeleton_thickness) => patch({ esp: { skeleton_thickness } })} step={0.5} suffix=" px" value={esp.skeleton_thickness} />
          <__Toggle checked={esp.skeleton_outline} label="Skeleton outline" on_change={(skeleton_outline) => patch({ esp: { skeleton_outline } })} />
        </div>
      </section>
      <section className={__styles.__settings_group}>
        <h2>Snaplines</h2>
        <div className={__styles.__card}>
          <__Toggle checked={esp.snaplines} label="Snaplines" on_change={(snaplines) => patch({ esp: { snaplines } })} />
          <div className={__styles.__three_columns}>
            <__Select label="Origin" on_change={(snaplines_origin) => patch({ esp: { snaplines_origin } })} options={__origins} value={esp.snaplines_origin} />
            <__Select label="Destination" on_change={(snaplines_destination) => patch({ esp: { snaplines_destination } })} options={__destinations} value={esp.snaplines_destination} />
            <__Select label="Style" on_change={(snaplines_style) => patch({ esp: { snaplines_style } })} options={__line_styles} value={esp.snaplines_style} />
          </div>
          <__Slider label="Snapline thickness" max={5} min={0.5} on_change={(snaplines_thickness) => patch({ esp: { snaplines_thickness } })} step={0.5} suffix=" px" value={esp.snaplines_thickness} />
          <__Toggle checked={esp.snaplines_outline} label="Snapline outline" on_change={(snaplines_outline) => patch({ esp: { snaplines_outline } })} />
        </div>
      </section>
    </div>

  );

}

function __LocalPanel({ patch, settings }: __panel_props) {

  const local = settings.local;

  return (

    <div className={__styles.__settings_stack}>
      <section className={__styles.__settings_group}>
        <h2>Movement</h2>
        <div className={__styles.__card}>
          <__Toggle checked={local.speed_enabled} label="Override walk speed" on_change={(speed_enabled) => patch({ local: { speed_enabled } })} />
          <__Slider label="Walk speed" max={200} min={16} on_change={(walk_speed) => patch({ local: { walk_speed } })} value={local.walk_speed} />
          <__Toggle checked={local.jump_enabled} label="Override jump power" on_change={(jump_enabled) => patch({ local: { jump_enabled } })} />
          <__Slider label="Jump power" max={200} min={50} on_change={(jump_power) => patch({ local: { jump_power } })} value={local.jump_power} />
          <__Toggle checked={local.desync_enabled} label="Desync" on_change={(desync_enabled) => patch({ local: { desync_enabled } })} />
        </div>
      </section>
    </div>

  );

}

function __AnimationsPanel({ patch, settings }: __panel_props) {

  const exploits = settings.exploits;

  return (

    <div className={__styles.__settings_stack}>
      <section className={__styles.__settings_group}>
        <h2>Animation changer</h2>
        <div className={__styles.__card}>
          <__Toggle checked={exploits.animation_changer} label="Enable animation changer" on_change={(animation_changer) => patch({ exploits: { animation_changer } })} />
          <div className={__styles.__animation_grid}>
            <__Select label="Idle" on_change={(idle_animation) => patch({ exploits: { idle_animation } })} options={__animation_options} value={exploits.idle_animation} />
            <__Select label="Run" on_change={(run_animation) => patch({ exploits: { run_animation } })} options={__animation_options} value={exploits.run_animation} />
            <__Select label="Walk" on_change={(walk_animation) => patch({ exploits: { walk_animation } })} options={__animation_options} value={exploits.walk_animation} />
            <__Select label="Jump" on_change={(jump_animation) => patch({ exploits: { jump_animation } })} options={__animation_options} value={exploits.jump_animation} />
            <__Select label="Fall" on_change={(fall_animation) => patch({ exploits: { fall_animation } })} options={__animation_options} value={exploits.fall_animation} />
            <__Select label="Climb" on_change={(climb_animation) => patch({ exploits: { climb_animation } })} options={__animation_options} value={exploits.climb_animation} />
            <__Select label="Swim" on_change={(swim_animation) => patch({ exploits: { swim_animation } })} options={__animation_options} value={exploits.swim_animation} />
          </div>
        </div>
      </section>
    </div>

  );

}

interface __misc_panel_props extends __panel_props {
  streamproof: streamproof_status;
}

function __MiscPanel({ patch, settings, streamproof }: __misc_panel_props) {

  return (

    <div className={__styles.__settings_stack}>
      <section className={__styles.__settings_group}>
        <h2>Filtering</h2>
        <div className={__styles.__card}>
          <__Toggle checked={settings.team_check} label="Team check" note="Ignore players on the local team." on_change={(team_check) => patch({ team_check })} />
        </div>
      </section>
      <section className={__styles.__settings_group}>
        <h2>Capture</h2>
        <div className={__styles.__card}>
          <__Toggle checked={settings.misc.stream_proof} label="Stream proof" note="Best-effort protection for supported Windows capture APIs." on_change={(stream_proof) => patch({ misc: { stream_proof } })} />
          <__StreamproofStatus status={streamproof} />
        </div>
      </section>
    </div>

  );

}

function __CapturePanel({ patch, settings, streamproof }: __misc_panel_props) {

  return (

    <div className={__styles.__settings_stack}>
      <section className={__styles.__settings_group}>
        <h2>Window visibility</h2>
        <div className={__styles.__card}>
          <__Toggle checked={settings.misc.stream_proof} label="Stream proof" note="Hide the menu and overlay from supported public capture APIs." on_change={(stream_proof) => patch({ misc: { stream_proof } })} />
          <__StreamproofStatus status={streamproof} />
        </div>
      </section>
      <p className={__styles.__legal_copy}>Display affinity is best-effort protection. It is not a guarantee against every recording method.</p>
    </div>

  );

}

interface __target_card_props {
  state: app_state_dto;
}

function __TargetCard({ state }: __target_card_props) {

  return (

    <section className={__styles.__target_card}>
      <div className={__styles.__target_avatar}>
        <__Icon dark name="gamecontroller" />
      </div>
      <div className={__styles.__target_copy}>
        <strong>Authorized test target</strong>
        <span>{state.target_version ?? "Waiting for a compatible client build"}</span>
      </div>
      <__Status state={state} />
    </section>

  );

}

function __ControlPanel() {

  const [selected_panel, set_selected_panel] = useState<panel_key>("aimbot");
  const [sidebar_open, set_sidebar_open]      = useState(true);
  const [state, set_state]                    = useState<app_state_dto>(__initial_state);
  const patch_queue                           = useRef<Promise<void>>(Promise.resolve());

  useEffect(() => {

    let disposed = false;
    let unlisten: (() => void) | undefined;

    void get_app_state()
      .then((next_state) => {

        if (!disposed) set_state(next_state);

      })
      .catch(() => undefined);

    void listen_state((next_state) => set_state(next_state))
      .then((stop) => {

        if (disposed) stop();
        else unlisten = stop;

      })
      .catch(() => undefined);

    return () => {

      disposed = true;
      unlisten?.();

    };

  }, []);

  const patch = useCallback((next_patch: settings_patch) => {

    set_state((current) => ({ ...current, settings: merge_patch(current.settings, next_patch) }));
    patch_queue.current = patch_queue.current
      .then(() => update_settings(next_patch))
      .then((next_state) => set_state(next_state))
      .catch((error: unknown) => {

        set_state((current) => ({ ...current, error: String(error) }));

      });

  }, []);

  const active_item         = __navigation.find((item) => item.id === selected_panel) ?? __default_navigation;
  const active_index        = __navigation.findIndex((item) => item.id === selected_panel);

  const panels = {

    aimbot: <__AimbotPanel patch={patch} settings={state.settings} />,
    animations: <__AnimationsPanel patch={patch} settings={state.settings} />,
    capture: <__CapturePanel patch={patch} settings={state.settings} streamproof={state.streamproof} />,
    local: <__LocalPanel patch={patch} settings={state.settings} />,
    misc: <__MiscPanel patch={patch} settings={state.settings} streamproof={state.streamproof} />,
    visuals: <__VisualsPanel patch={patch} settings={state.settings} />,

  } as const;

  const handle_back = () => {

    const next_index = Math.max(0, active_index - 1);
    set_selected_panel(__navigation[next_index]!.id);

  };

  const handle_forward = () => {

    const next_index = Math.min(__navigation.length - 1, active_index + 1);
    set_selected_panel(__navigation[next_index]!.id);

  };

  const handle_refresh = () => {

    void get_app_state().then((next_state) => set_state(next_state)).catch(() => undefined);

  };

  const handle_select = (id: string) => {

    if (__navigation.some((item) => item.id === id)) set_selected_panel(id as panel_key);

  };

  return (

    <main className={`dark ${__styles.__app_shell}`}>
      <header aria-label="Window toolbar" className={__styles.__titlebar} data-tauri-drag-region onMouseDown={(event) => void start_dragging(event).catch(() => undefined)}>
        <div className={__styles.__window_controls}>
          <button aria-label="Close" className={`${__styles.__window_control} bg-[#ff5f57]`} onClick={() => void shutdown().catch(() => undefined)} type="button">
            <__Icon dark name="close" />
          </button>
          <button aria-label="Minimize" className={`${__styles.__window_control} bg-[#febc2e]`} onClick={() => void minimize_window().catch(() => undefined)} type="button">
            <__Icon dark name="minimize" />
          </button>
          <button aria-label="Maximize" className={`${__styles.__window_control} bg-[#28c840]`} onClick={() => void maximize_window().catch(() => undefined)} type="button">
            <__Icon dark name="maximize" />
          </button>
        </div>

        <button aria-label={sidebar_open ? "Collapse sidebar" : "Expand sidebar"} className={`${__styles.__toolbar_button} justify-self-center`} onClick={() => set_sidebar_open((current) => !current)} type="button">
          <__Icon name="sidebar" />
        </button>

        <div className={__styles.__history_controls}>
          <button aria-label="Previous section" className={__styles.__toolbar_button} disabled={active_index === 0} onClick={handle_back} type="button">
            <__Icon name="arrow_left" />
          </button>
          <button aria-label="Next section" className={__styles.__toolbar_button} disabled={active_index === __navigation.length - 1} onClick={handle_forward} type="button">
            <__Icon name="arrow_right" />
          </button>
          <button aria-label="Refresh state" className={__styles.__toolbar_button} onClick={handle_refresh} type="button">
            <__Icon name="refresh" />
          </button>
        </div>

        <div className={__styles.__breadcrumb} data-tauri-drag-region>
          <span className={__styles.__brand_mark}><img alt="" aria-hidden="true" draggable={false} src={__logo} /></span>
          <strong>Fatomic</strong>
          <span className="mx-1 h-[22px] w-px bg-white/[0.09]" />
          <span>Settings</span>
          <__Icon class_name="size-3" name="chevron_right" />
          <span>{active_item.label}</span>
        </div>

        <div className="flex items-center justify-end gap-1">
          <button aria-label="Toggle maximize" className={__styles.__toolbar_state} onClick={() => void maximize_window().catch(() => undefined)} type="button">
            <__Icon class_name={state.connection === "attached" ? "opacity-70" : "opacity-35"} name="maximize" />
          </button>
          <button aria-label="Send feedback" className={__styles.__toolbar_state} type="button">
            <__Icon name="thumb_up" />
          </button>
        </div>
      </header>

      <div className={__styles.__workspace}>
        <__BoardSidebar
          active_id={selected_panel}
          items={__sidebar_items}
          on_expand={() => set_sidebar_open(true)}
          on_select={handle_select}
          visible={sidebar_open}
        />

        <section className={`${__styles.__content} flex-1`}>
          <AnimatePresence mode="wait">
            <motion.div animate={{ opacity: 1, y: 0 }} className={__styles.__panel_motion} exit={{ opacity: 0, y: 7 }} initial={{ opacity: 0, y: 7 }} key={selected_panel} transition={{ duration: 0.16 }}>
              <header className={__styles.__page_header}>
                <div>
                  <span>Feature settings</span>
                  <h1>{active_item.label}</h1>
                  <p>{active_item.description}</p>
                </div>
                <div />
              </header>
              <__TargetCard state={state} />
              {panels[selected_panel]}
              <footer className={__styles.__page_footer}>
                <span>Fatomic v1.0.0</span>
                {state.error ? <span className={__styles.__runtime_error}>{state.error}</span> : <span>Rust native runtime</span>}
              </footer>
            </motion.div>
          </AnimatePresence>
        </section>
      </div>
    </main>

  );

}

/**begin __app */
export function __App() {

  const [authenticated, set_authenticated] = useState(false);

  return (

    <AnimatePresence mode="wait">
      {authenticated ? (
        <motion.div animate={{ opacity: 1 }} className="size-full" initial={{ opacity: 0 }} key="control_panel" transition={{ duration: 0.24 }}>
          <__ControlPanel />
        </motion.div>
      ) : (
        <__LoginPage key="login" on_login={() => set_authenticated(true)} />
      )}
    </AnimatePresence>

  );

}
