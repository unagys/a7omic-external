import __animation from "../assets/icons/central-icons-reversed/animation.svg";
import __arrow_left from "../assets/icons/central-icons-reversed/arrow-left.svg";
import __arrow_right from "../assets/icons/central-icons-reversed/arrow-right.svg";
import __ball from "../assets/icons/central-icons-reversed/kickball.svg";
import __capture from "../assets/icons/central-icons-reversed/capture.svg";
import __chevron_right from "../assets/icons/central-icons-reversed/chevron-right-small.svg";
import __chat from "../assets/icons/central-icons-reversed/chat-bubble-7.svg";
import __cloud from "../assets/icons/central-icons-reversed/cloud.svg";
import __close from "../assets/icons/central-icons-reversed/cross-small.svg";
import __flag from "../assets/icons/central-icons-reversed/flag-1.svg";
import __folder from "../assets/icons/central-icons-reversed/folder-2.svg";
import __gamecontroller from "../assets/icons/central-icons-reversed/gamecontroller.svg";
import __maximize from "../assets/icons/central-icons-reversed/full-screen.svg";
import __minimize from "../assets/icons/central-icons-reversed/minus-small.svg";
import __mouse_click from "../assets/icons/central-icons-reversed/cursor-click.svg";
import __refresh from "../assets/icons/central-icons-reversed/arrow-rotate-clockwise.svg";
import __search from "../assets/icons/central-icons-reversed/magnifying-glass.svg";
import __settings from "../assets/icons/central-icons-reversed/settings-slider-three.svg";
import __shield from "../assets/icons/central-icons-reversed/shield-check.svg";
import __sidebar from "../assets/icons/central-icons-reversed/sidebar-simple-left-wide.svg";
import __target from "../assets/icons/central-icons-reversed/target-2.svg";
import __thumb_up from "../assets/icons/central-icons-reversed/thumb-up-curved.svg";
import __user from "../assets/icons/central-icons-reversed/user.svg";
import __visuals from "../assets/icons/central-icons-reversed/eye-open.svg";

const __icons = {

  animation: __animation,
  arrow_left: __arrow_left,
  arrow_right: __arrow_right,
  ball: __ball,
  capture: __capture,
  chat: __chat,
  chevron_right: __chevron_right,
  cloud: __cloud,
  close: __close,
  flag: __flag,
  folder: __folder,
  gamecontroller: __gamecontroller,
  maximize: __maximize,
  minimize: __minimize,
  mouse_click: __mouse_click,
  refresh: __refresh,
  search: __search,
  settings: __settings,
  shield: __shield,
  sidebar: __sidebar,
  target: __target,
  thumb_up: __thumb_up,
  user: __user,
  visuals: __visuals,

} as const;

export type icon_name = keyof typeof __icons;

interface __icon_props {
  class_name?: string;
  dark?: boolean;
  name: icon_name;
}

/**begin __icon */
export function __Icon({ class_name = "", dark = false, name }: __icon_props) {

  return (

    <img
      alt=""
      aria-hidden="true"
      className={`inline-block size-[18px] shrink-0 object-contain ${dark ? "opacity-70" : "brightness-0 invert opacity-60"} ${class_name}`}
      draggable={false}
      src={__icons[name]}
    />

  );

}
