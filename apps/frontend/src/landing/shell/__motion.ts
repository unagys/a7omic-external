import type { Variants } from "motion/react";

const __shell_ease = [0.22, 1, 0.36, 1] as const;

export const __shell_motion = {

  hidden: (reduced: boolean) => ({
    transition: reduced ? { duration: 0 } : { staggerChildren: 0.045, staggerDirection: -1, when: "afterChildren" }
  }),
  visible: (reduced: boolean) => ({
    transition: reduced ? { duration: 0 } : { delayChildren: 0.03, staggerChildren: 0.055, when: "beforeChildren" }
  })

} as const;

export const __backdrop_motion = {

  hidden: (custom: { opacity: number; reduced: boolean }) => ({
    opacity: 0,
    transition: { duration: custom.reduced ? 0 : 0.26, ease: __shell_ease }
  }),
  visible: (custom: { opacity: number; reduced: boolean }) => ({
    opacity: custom.opacity,
    transition: { duration: custom.reduced ? 0 : 0.42, ease: __shell_ease }
  }),
  waiting: (custom: { opacity: number; reduced: boolean }) => ({
    opacity: 0,
    transition: { duration: custom.reduced ? 0 : 0.5, ease: __shell_ease }
  })

} as const;

export const __content_motion = {

  hidden: (reduced: boolean) => ({
    filter: reduced ? "blur(0px)" : "blur(3px)",
    opacity: 0,
    transition: reduced ? { duration: 0 } : { duration: 0.3, ease: __shell_ease, when: "afterChildren" },
    x: reduced ? 0 : -18
  }),
  visible: (reduced: boolean) => ({
    filter: "blur(0px)",
    opacity: 1,
    transition: reduced ? { duration: 0 } : { duration: 0.4, ease: __shell_ease, when: "beforeChildren" },
    x: 0
  })

} as const;

export const __metrics_motion = {

  hidden: (reduced: boolean) => ({
    filter: reduced ? "blur(0px)" : "blur(2px)",
    opacity: 0,
    x: reduced ? 0 : -14,
    y: reduced ? 0 : 4,
    transition: { duration: reduced ? 0 : 0.32, ease: __shell_ease }
  }),
  visible: (reduced: boolean) => ({
    filter: "blur(0px)",
    opacity: 1,
    x: 0,
    y: 0,
    transition: { duration: reduced ? 0 : 0.4, ease: __shell_ease }
  })

} as const;

export const __dock_motion = {

  hidden: (reduced: boolean) => ({
    filter: reduced ? "blur(0px)" : "blur(3px)",
    opacity: 0,
    y: reduced ? 0 : 18,
    transition: { duration: reduced ? 0 : 0.34, ease: __shell_ease }
  }),
  visible: (reduced: boolean) => ({
    filter: "blur(0px)",
    opacity: 1,
    y: 0,
    transition: { duration: reduced ? 0 : 0.42, ease: __shell_ease }
  })

} as const;

export const __notification_motion = {

  hidden: (reduced: boolean) => ({
    filter: reduced ? "blur(0px)" : "blur(2px)",
    opacity: 0,
    x: reduced ? 0 : 14,
    transition: { duration: reduced ? 0 : 0.28, ease: __shell_ease }
  }),
  visible: (reduced: boolean) => ({
    filter: "blur(0px)",
    opacity: 1,
    x: 0,
    transition: { duration: reduced ? 0 : 0.36, ease: __shell_ease }
  })

} as const;

export const __page_motion: Variants = {

  exit: (reduced: boolean) => ({
    filter: reduced ? "blur(0px)" : ["blur(0px)", "blur(6px)", "blur(6px)"],
    opacity: reduced ? 0 : [1, 0, 0],
    scale: reduced ? 1 : [1, 0.98, 0.98],
    transition: reduced ? { duration: 0 } : { duration: 0.3, ease: [0.4, 0, 0.2, 1], times: [0, 0.62, 1] },
    y: reduced ? 0 : [0, -26, 34]
  }),
  parked: (reduced: boolean) => ({
    filter: reduced ? "blur(0px)" : "blur(6px)",
    opacity: 0,
    scale: reduced ? 1 : 0.98,
    y: reduced ? 0 : 34
  }),
  visible: (reduced: boolean) => ({
    filter: "blur(0px)",
    opacity: 1,
    scale: 1,
    transition: reduced
      ? { duration: 0 }
      : {
          filter: { duration: 0.3, ease: __shell_ease },
          opacity: { duration: 0.24, ease: __shell_ease },
          scale: { damping: 28, mass: 0.78, stiffness: 270, type: "spring" },
          y: { damping: 28, mass: 0.78, stiffness: 270, type: "spring" }
        },
    y: 0
  })

};

export const __overlay_page_motion: Variants = {

  exit: (reduced: boolean) => ({
    filter: reduced ? "blur(0px)" : "blur(6px)",
    opacity: 0,
    scale: reduced ? 1 : 0.98,
    transition: reduced ? { duration: 0 } : { duration: 0.2, ease: [0.4, 0, 0.2, 1] },
    y: reduced ? 0 : -26
  }),
  parked: (reduced: boolean) => ({
    filter: reduced ? "blur(0px)" : "blur(6px)",
    opacity: 0,
    scale: reduced ? 1 : 0.98,
    y: reduced ? 0 : 34
  }),
  visible: (reduced: boolean) => ({
    filter: "blur(0px)",
    opacity: 1,
    scale: 1,
    transition: reduced
      ? { duration: 0 }
      : {
          filter: { duration: 0.3, ease: __shell_ease },
          opacity: { duration: 0.24, ease: __shell_ease },
          scale: { damping: 28, mass: 0.78, stiffness: 270, type: "spring" },
          y: { damping: 28, mass: 0.78, stiffness: 270, type: "spring" }
        },
    y: 0
  })

};

export const __workspace_motion = {

  closed: (reduced: boolean) => ({
    filter: reduced ? "blur(0px)" : "blur(3px)",
    opacity: 0,
    scale: reduced ? 1 : 0.965,
    transition: { duration: reduced ? 0 : 0.18, ease: __shell_ease },
    y: reduced ? 0 : 34
  }),
  minimized: (reduced: boolean) => ({
    filter: reduced ? "blur(0px)" : ["blur(0px)", "blur(4px)", "blur(4px)"],
    opacity: reduced ? 0 : [1, 0, 0],
    scale: reduced ? 1 : [1, 0.96, 0.96],
    transition: reduced ? { duration: 0 } : { duration: 0.3, ease: __shell_ease, times: [0, 0.62, 1] },
    y: reduced ? 0 : [0, -26, 34]
  }),
  visible: (reduced: boolean) => ({
    filter: "blur(0px)",
    opacity: 1,
    scale: 1,
    transition: { duration: reduced ? 0 : 0.32, ease: __shell_ease },
    y: 0
  })

} as const;

export const __hotkey_motion = {

  hidden: (reduced: boolean) => ({
    filter: reduced ? "blur(0px)" : "blur(3px)",
    opacity: 0,
    scale: reduced ? 1 : 0.98,
    transition: { duration: reduced ? 0 : 0.2, ease: __shell_ease },
    x: reduced ? 0 : 12
  }),
  visible: (reduced: boolean) => ({
    filter: "blur(0px)",
    opacity: 1,
    scale: 1,
    transition: { duration: reduced ? 0 : 0.32, ease: __shell_ease },
    x: 0
  })

} as const;

export const __slot_motion = {

  hidden: { transition: { when: "afterChildren" } },
  visible: { transition: { when: "beforeChildren" } }

} as const;

export const __waiting_slot_motion = {

  damping: 24,
  mass: 0.82,
  stiffness: 210,
  type: "spring"

} as const;
