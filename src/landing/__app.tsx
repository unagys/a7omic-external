import { getCurrentWindow } from "@tauri-apps/api/window";
import { AnimatePresence, motion } from "motion/react";
import { useState, type MouseEvent as react_mouse_event } from "react";

import __logo from "../assets/__logo.svg";
import { __BoardSidebar, type board_sidebar_item } from "../components/__board_sidebar";
import { __Icon } from "../components/__icon";
import { get_app_state, shutdown } from "../lib/__api";
import { __navigation, type panel_key } from "../lib/__navigation";
import { __AutoParryPanel } from "./__auto_parry_panel";
import { __LoginPage } from "./features/login/__login_page";
import { __DesignPlayground } from "./__design_playground";
import { __SettingsCanvas } from "./__settings_canvas";

const __default_navigation = __navigation[0]!;
const __sidebar_items: readonly board_sidebar_item[] = __navigation.map((item) => ({

  group: item.group,
  icon: item.icon,
  id: item.id,
  label: item.label,

}));

const __styles = {

  __app_shell: "relative grid size-full grid-rows-[52px_minmax(0,1fr)] overflow-hidden rounded-[24px] border border-white/[0.12] bg-[rgba(31,32,34,0.99)] shadow-[0_30px_90px_rgba(0,0,0,0.56),inset_0_1px_rgba(255,255,255,0.055)] backdrop-blur-[14px] backdrop-saturate-105",
  __brand_mark: "grid size-[24px] place-items-center [&>img]:h-[15px] [&>img]:w-[18px]",
  __breadcrumb: "flex min-w-0 items-center gap-2.5 overflow-hidden pl-5 whitespace-nowrap text-[13px] text-[#85878b] max-[850px]:pl-3 [&>strong]:font-semibold [&>strong]:text-[#bcbec1]",
  __content: "m-[0_4px_4px_0] min-h-0 min-w-0 flex-1 rounded-[20px] border border-white/[0.1] bg-[rgba(25,26,27,0.99)] shadow-[0_16px_44px_rgba(0,0,0,0.22),inset_0_1px_rgba(255,255,255,0.018)]",
  __history_controls: "flex items-center gap-1",
  __titlebar: "grid min-w-0 grid-cols-[82px_38px_94px_minmax(0,1fr)_70px] items-center bg-transparent px-3 text-[#919397] select-none max-[850px]:grid-cols-[76px_34px_90px_minmax(0,1fr)_66px]",
  __toolbar_button: "grid size-[30px] cursor-pointer place-items-center rounded-lg border-0 bg-transparent text-[#96989b] hover:bg-white/[0.055] hover:text-[#e5e5e6] disabled:cursor-default disabled:opacity-25 [&>img]:size-[18px]",
  __window_control: "group grid size-[13px] cursor-pointer place-items-center overflow-hidden rounded-full border-0 p-0 [&>img]:size-[9px] [&>img]:opacity-0 [&>img]:group-hover:opacity-100",
  __window_controls: "flex items-center gap-2.5 pl-1",
  __workspace: "flex min-h-0",

} as const;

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

interface __control_panel_props {
  on_sign_out: () => void;
}

function __ControlPanel({ on_sign_out }: __control_panel_props) {

  const [selected_panel, set_selected_panel] = useState<panel_key>("autoparry");
  const [sidebar_open, set_sidebar_open]      = useState(true);

  const active_item  = __navigation.find((item) => item.id === selected_panel) ?? __default_navigation;
  const active_index = __navigation.findIndex((item) => item.id === selected_panel);

  const handle_back = () => {

    const next_index = Math.max(0, active_index - 1);
    set_selected_panel(__navigation[next_index]!.id);

  };

  const handle_forward = () => {

    const next_index = Math.min(__navigation.length - 1, active_index + 1);
    set_selected_panel(__navigation[next_index]!.id);

  };

  const handle_refresh = () => {

    void get_app_state().catch(() => undefined);

  };

  const handle_select = (id: string) => {

    if (__navigation.some((item) => item.id === id)) set_selected_panel(id as panel_key);

  };

  return (

    <main className={`dark ${__styles.__app_shell}`} data-app-shell>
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
          <strong>Atomic</strong>
          <span className="mx-1 h-[22px] w-px bg-white/[0.09]" />
          <span>Settings</span>
          <__Icon class_name="size-3" name="chevron_right" />
          <span>{active_item.label}</span>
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

        <section aria-label="Workspace canvas" className={__styles.__content}>
          {selected_panel === "autoparry" ? <__AutoParryPanel /> : null}
          {selected_panel === "settings" ? <__SettingsCanvas on_sign_out={on_sign_out} /> : null}
          {selected_panel === "design_playground" ? <__DesignPlayground /> : null}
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
          <__ControlPanel on_sign_out={() => set_authenticated(false)} />
        </motion.div>
      ) : (
        <__LoginPage key="login" on_login={() => set_authenticated(true)} />
      )}
    </AnimatePresence>

  );

}
