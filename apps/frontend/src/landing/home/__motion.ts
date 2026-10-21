import { AnimatePresence, motion, useReducedMotion, type Transition, type Variants } from "motion/react";
import { get_icon } from "../../lib/icons/__services";
import type { player_action } from "../../lib/players/__roster";

export const __back_icon      = get_icon("arrow-left");
export const __camera_icon    = get_icon("camera-1");
export const __chevron_icon   = get_icon("arrow-right");
export const __close_icon     = get_icon("minimize-45");
export const __distance_icon  = get_icon("ruler");
export const __eye_icon       = get_icon("eye-slash");
export const __health_icon    = get_icon("heart-beat");
export const __heart_icon     = get_icon("heart-2");
export const __open_icon      = get_icon("expand-45");
export const __player_id_icon = get_icon("people-id-card");
export const __reset_icon     = get_icon("arrow-rotate-counter-clockwise");
export const __refresh_icon   = get_icon("arrow-rotate-clockwise");
export const __fling_icon     = get_icon("rocket-2");
export const __search_icon    = get_icon("magnifying-glass", "reversed");
export const __shuffle_icon   = get_icon("shuffle");
export const __spectate_icon  = get_icon("eye-open");
export const __spin_icon      = get_icon("around");
export const __team_icon      = get_icon("team");
export const __teleport_icon  = get_icon("location");
export const __track_icon     = get_icon("radar");

export const __enter = {

  duration: 0.42,
  ease: [0.16, 1, 0.3, 1]

} as const;

export const __ease_out_back: [number, number, number, number] = [0.175, 0.885, 0.32, 1.275];
export const __frame_stagger                                   = 0.065;

export const __frame_open = {

  delayChildren: 0.1,
  opacity: { duration: 0.16, ease: "easeOut" },
  staggerChildren: 0.022,
  x: { duration: 0.5, ease: __ease_out_back }

} satisfies Transition;

export const __frame_close = {

  opacity: { duration: 0.2, ease: [0.4, 0, 1, 1] },
  staggerChildren: 0.018,
  staggerDirection: -1,
  x: { duration: 0.3, ease: [0.22, 1, 0.36, 1] }

} satisfies Transition;

export const __home_stack: Variants = {

  hidden: {
    transition: { staggerChildren: 0.06, staggerDirection: -1, when: "afterChildren" }
  },
  visible: {
    transition: { delayChildren: 0.04, staggerChildren: 0.075, when: "beforeChildren" }
  }

};

export const __item_variants: Variants = {

  detail: {
    opacity: 1,
    transition: { duration: 0.2, ease: [0.22, 1, 0.36, 1] },
    y: 0
  },
  hidden: {
    opacity: 0,
    transition: { duration: 0.1, ease: "easeIn" },
    y: 8
  },
  visible: {
    opacity: 1,
    transition: { duration: 0.3, ease: __ease_out_back },
    y: 0
  }

};

export const __greeting_variants: Variants = {

  hidden: {
    opacity: 0,
    transition: { duration: 0.16, ease: "easeIn" },
    x: -32
  },
  visible: {
    opacity: 1,
    transition: {
      delayChildren: 0.1,
      opacity: { duration: 0.18, ease: "easeOut" },
      staggerChildren: 0.055,
      x: { duration: 0.5, ease: __ease_out_back }
    },
    x: 0
  }

};

export const __control_motion = {

  duration: 0.16,
  ease: "easeOut"

} as const;

export const __control_colors = {

  flight: "#c83f91",
  jump: "#4b53dc",
  speed: "#963fe8"

} as const;

export const __player_actions: readonly { action: player_action; icon: string; label: string }[] = [

  { action: "teleport", icon: __teleport_icon, label: "Teleport" },
  { action: "spectate", icon: __spectate_icon, label: "Spectate" },
  { action: "track", icon: __track_icon, label: "Track" }

];

/**begin roster row variants */
export function get_roster_row_variants(reduced_motion: boolean, index: number): Variants {

  if (reduced_motion)
    return {
      detail: { filter: "blur(0px)", opacity: 1, scale: 1, y: 0, transition: { duration: 0 } },
      enter: { filter: "blur(0px)", opacity: 1, scale: 1, y: 0 },
      exit: { filter: "blur(0px)", opacity: 0, scale: 1, y: 0, transition: { duration: 0 } },
      hidden: { filter: "blur(0px)", opacity: 0, scale: 1, y: 0, transition: { duration: 0 } },
      visible: { filter: "blur(0px)", opacity: 1, scale: 1, y: 0, transition: { duration: 0 } }
    };

  const __delay = Math.min(index, 8) * 0.028;
  const __show = {

    delay: __delay,
    duration: 0.34,
    ease: [0.16, 1, 0.3, 1] as const

  };

  return {
    detail: { filter: "blur(0px)", opacity: 1, scale: 1, transition: __show, y: 0 },
    enter: { filter: "blur(4px)", opacity: 0, scale: 0.965, y: 10 },
    exit: {
      filter: "blur(3px)",
      opacity: 0,
      scale: 0.975,
      transition: { duration: 0.18, ease: [0.4, 0, 1, 1] },
      y: -6
    },
    hidden: { filter: "blur(2px)", opacity: 0, scale: 0.985, transition: { duration: 0.14, ease: "easeIn" }, y: 8 },
    visible: { filter: "blur(0px)", opacity: 1, scale: 1, transition: __show, y: 0 }
  };

}

/**begin dashboard variants */
export function get_dashboard_variants(reduced_motion: boolean): Variants {

  if (reduced_motion)
    return {
      hidden: { transition: { duration: 0 } },
      visible: { transition: { duration: 0 } }
    };

  return {
    hidden: { transition: { when: "afterChildren" } },
    visible: { transition: { when: "beforeChildren" } }
  };

}

/**begin frame variants */
export function get_frame_variants(reduced_motion: boolean, frame_index: number): Variants {

  if (reduced_motion)
    return {
      hidden: { opacity: 0, transition: { duration: 0 }, x: 0 },
      visible: { opacity: 1, transition: { duration: 0 }, x: 0 }
    };

  const __delay = frame_index * __frame_stagger;

  return {
    hidden: {
      opacity: 0,
      transition: {
        ...__frame_close,
        delayChildren: __delay,
        opacity: { ...__frame_close.opacity, delay: __delay },
        x: { ...__frame_close.x, delay: __delay }
      },
      x: -44
    },
    visible: {
      opacity: 1,
      transition: {
        ...__frame_open,
        delayChildren: __frame_open.delayChildren + __delay,
        opacity: { ...__frame_open.opacity, delay: __delay },
        x: { ...__frame_open.x, delay: __delay }
      },
      x: 0
    }
  };

}

/**begin activity variants */
export function get_activity_variants(reduced_motion: boolean): Variants {

  if (reduced_motion)
    return {
      detail: { height: 622, left: 0, opacity: 1, top: 0, transition: { duration: 0 }, width: 680, x: 0 },
      detail_hidden: { height: 622, left: 0, opacity: 0, top: 0, transition: { duration: 0 }, width: 680, x: 0 },
      hidden: { opacity: 0, transition: { duration: 0 }, x: 0 },
      visible: { height: 400, left: 376, opacity: 1, top: 222, transition: { duration: 0 }, width: 384, x: 0 }
    };

  const __delay  = 2 * __frame_stagger;
  const __resize = { damping: 28, mass: 0.85, stiffness: 230, type: "spring" as const };

  return {
    detail: {
      height: 622,
      left: 0,
      opacity: 1,
      top: 0,
      transition: {
        height: __resize,
        left: __resize,
        opacity: { duration: 0.16, ease: "easeOut" },
        top: __resize,
        width: __resize,
        x: { duration: 0.36, ease: [0.22, 1, 0.36, 1] }
      },
      width: 680,
      x: 0
    },
    detail_hidden: {
      height: 622,
      left: 0,
      opacity: 0,
      top: 0,
      transition: {
        ...__frame_close,
        delayChildren: __delay,
        opacity: { ...__frame_close.opacity, delay: __delay },
        x: { ...__frame_close.x, delay: __delay }
      },
      width: 680,
      x: -44
    },
    hidden: {
      opacity: 0,
      transition: {
        ...__frame_close,
        delayChildren: __delay,
        opacity: { ...__frame_close.opacity, delay: __delay },
        x: { ...__frame_close.x, delay: __delay }
      },
      x: -44
    },
    visible: {
      height: 400,
      left: 376,
      opacity: 1,
      top: 222,
      transition: {
        ...__frame_open,
        delayChildren: __frame_open.delayChildren + __delay,
        height: __resize,
        left: __resize,
        opacity: { ...__frame_open.opacity, delay: __delay },
        top: __resize,
        width: __resize,
        x: { ...__frame_open.x, delay: __delay }
      },
      width: 384,
      x: 0
    }
  };

}
