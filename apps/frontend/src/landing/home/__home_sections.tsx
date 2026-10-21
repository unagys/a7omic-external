import { AnimatePresence, motion, useReducedMotion, type Transition, type Variants } from "motion/react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { __icon as __Icon } from "../../components/icons/__icon";
import { __control_motion, __greeting_variants, __item_variants } from "./__motion";

export type fact_props = {
  label: string;
  value: string;
};

/**begin fact */
export function __fact({ label, value }: fact_props) {

  return (

    <div className="min-w-0 border-r border-white/[0.055] last:border-r-0">
      <p className="m-0 truncate text-[9px] leading-tight font-medium text-white/72">{value}</p>
      <p className="mt-0.5 mb-0 truncate text-[7px] leading-none text-white/24">{label}</p>
    </div>

  );

}

export type greeting_props = {
  date: Date;
  days_left: number | null;
  discord_name: string;
};

/**begin greeting */
export function __greeting({ date, days_left, discord_name }: greeting_props) {

  return (

    <motion.section aria-label="Account greeting" className="relative z-10 w-[510px]" variants={__greeting_variants}>
      <motion.p
        className = "m-0 truncate text-[30px] leading-[1.08] font-medium tracking-[-0.035em] text-white"
        variants  = {__item_variants}
      >
        {get_greeting(date)}, {discord_name}
      </motion.p>
      <motion.p
        className = "mt-[9px] mb-0 text-[14px] leading-none font-medium tracking-[-0.01em] text-white/38"
        variants  = {__item_variants}
      >
        {format_days_left(days_left)}
      </motion.p>
    </motion.section>

  );

}

/**begin greeting copy */
export function get_greeting(date: Date) {

  const __hour = date.getHours();
  if (__hour >= 5 && __hour < 12) return "Good Morning";
  if (__hour >= 12 && __hour < 17) return "Good Afternoon";
  if (__hour >= 17 && __hour < 22) return "Good Evening";
  return "Good Night";

}

/**begin days left */
export function format_days_left(value: number | null) {

  if (value === null) return "You have -- days left";
  const __days = Math.max(0, Math.floor(value));
  return `You have ${__days} ${__days === 1 ? "day" : "days"} left`;

}

export type profile_fact_props = {
  label: string;
  value: string;
};

/**begin player identity skeleton */
export function __player_identity_skeleton({ reduced_motion }: { reduced_motion: boolean }) {

  const __PlayerSkeletonShape = __player_skeleton_shape;

  return (

    <motion.div
      aria-label                 = "Loading Roblox player"
      className                  = "flex w-full flex-col items-center"
      data-skeleton-animation    = "left-to-right"
      data-skeleton-repeat-delay = "0.9"
      role                       = "status"
      variants                   = {__item_variants}
    >
      <__PlayerSkeletonShape
        class_name     = "size-[180px] shrink-0 rounded-full bg-v2-panel-inset-hover"
        reduced_motion = {reduced_motion}
      />
      <__PlayerSkeletonShape
        class_name     = "mt-[22px] h-[22px] w-[148px] rounded-full bg-v2-panel-hover"
        reduced_motion = {reduced_motion}
      />
      <__PlayerSkeletonShape
        class_name     = "mt-2 h-[14px] w-[96px] rounded-full bg-v2-panel-inset-hover"
        reduced_motion = {reduced_motion}
      />
      <div className="mt-[24px] grid h-[48px] w-full grid-cols-3 text-center">
        {[0, 1, 2].map((item) => (
          <div
            className = "grid min-w-0 content-center justify-items-center gap-1.5 border-r border-settings-border px-2 last:border-r-0"
            key       = {item}
          >
            <__PlayerSkeletonShape
              class_name     = "h-[10px] w-[54px] rounded-full bg-v2-panel-hover"
              reduced_motion = {reduced_motion}
            />
            <__PlayerSkeletonShape
              class_name     = "h-[10px] w-[38px] rounded-full bg-v2-panel-inset-hover"
              reduced_motion = {reduced_motion}
            />
          </div>
        ))}
      </div>
    </motion.div>

  );

}

export type player_skeleton_shape_props = {
  class_name: string;
  reduced_motion: boolean;
};

/**begin player skeleton shape */
export function __player_skeleton_shape({ class_name, reduced_motion }: player_skeleton_shape_props) {

  return (

    <div className={`relative overflow-hidden ${class_name}`} data-skeleton-shape="true">
      {!reduced_motion ? (
        <motion.span
          animate               = {{ x: ["-240%", "330%"] }}
          aria-hidden           = "true"
          className             = "absolute inset-y-0 left-0 w-[44%] bg-gradient-to-r from-transparent via-white/[0.11] to-transparent"
          data-skeleton-shimmer = "left-to-right"
          transition            = {{ duration: 1.05, ease: [0.4, 0, 0.2, 1], repeat: Infinity, repeatDelay: 0.9 }}
        />
      ) : null}
    </div>

  );

}

/**begin server facts skeleton */
export function __server_facts_skeleton({ reduced_motion }: { reduced_motion: boolean }) {

  const __pulse = reduced_motion ? { opacity: 0.62 } : { opacity: [0.42, 0.78, 0.42] };
  const __loop  = reduced_motion ? { duration: 0 } : { duration: 1.45, ease: "easeInOut" as const, repeat: Infinity };

  return (

    <motion.div
      aria-label = "Loading server details"
      className  = "mt-[27px] grid gap-[17px]"
      role       = "status"
      variants   = {__item_variants}
    >
      <motion.div animate={__pulse} className="h-[15px] w-[112px] rounded-full bg-v2-panel-hover" transition={__loop} />
      <motion.div
        animate    = {__pulse}
        className  = "h-[15px] w-[82px] rounded-full bg-v2-panel-inset-hover"
        transition = {{ ...__loop, delay: reduced_motion ? 0 : 0.06 }}
      />
      <motion.div
        animate    = {__pulse}
        className  = "h-[15px] w-[96px] rounded-full bg-v2-panel-inset"
        transition = {{ ...__loop, delay: reduced_motion ? 0 : 0.12 }}
      />
    </motion.div>

  );

}

/**begin player roster skeleton */
export function __player_roster_skeleton({ reduced_motion }: { reduced_motion: boolean }) {

  const __PlayerSkeletonShape = __player_skeleton_shape;

  return (

    <motion.div aria-label="Loading server players" className="grid gap-[2px]" role="status" variants={__item_variants}>
      {[0, 1, 2].map((item) => (
        <div
          className = "grid h-[60px] grid-cols-[36px_minmax(0,1fr)] items-center gap-2 bg-v2-panel-inset px-2.5 first:rounded-t-[11px] last:rounded-b-[11px]"
          key       = {item}
        >
          <__PlayerSkeletonShape class_name="size-9 rounded-full bg-v2-panel-hover" reduced_motion={reduced_motion} />
          <div className="grid gap-2">
            <__PlayerSkeletonShape
              class_name     = {`h-[12px] rounded-full bg-v2-panel-hover ${item === 1 ? "w-[116px]" : "w-[92px]"}`}
              reduced_motion = {reduced_motion}
            />
            <__PlayerSkeletonShape
              class_name     = {`h-[9px] rounded-full bg-v2-panel-inset-hover ${item === 2 ? "w-[72px]" : "w-[58px]"}`}
              reduced_motion = {reduced_motion}
            />
          </div>
        </div>
      ))}
    </motion.div>

  );

}

/**begin profile fact */
export function __profile_fact({ label, value }: profile_fact_props) {

  return (

    <motion.div
      className = "grid min-w-0 content-center border-r border-settings-border px-2 last:border-r-0"
      variants  = {__item_variants}
    >
      <p className="m-0 truncate text-[11px] leading-tight font-medium text-settings-text-primary">{label}</p>
      <p className="m-0 truncate text-[11px] leading-tight font-medium text-settings-text-primary">{value}</p>
    </motion.div>

  );

}

export type control_row_props = {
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
export function __control_row({
  active,
  color,
  label,
  max,
  min,
  on_change,
  on_commit,
  on_toggle,
  unit,
  value
}: control_row_props) {

  const __progress       = Math.max(0, Math.min(100, ((value - min) / (max - min)) * 100));
  const __fill           = Math.max(22, __progress);
  const __reduced_motion = useReducedMotion();
  const __transition     = __reduced_motion ? { duration: 0 } : __control_motion;

  return (

    <motion.div className="grid h-[50px] grid-cols-[1fr_90px] gap-[12px]" variants={__item_variants}>
      <div className="relative">
        <motion.span
          animate     = {{ backgroundColor: color, opacity: 0.48, width: `${__fill}%` }}
          aria-hidden = "true"
          className   = "pointer-events-none absolute inset-y-[5px] left-0 rounded-[10px] blur-[10px]"
          initial     = {false}
          transition  = {__transition}
        />
        <div className="relative size-full overflow-hidden rounded-[8px] bg-v2-panel-muted">
          <motion.div
            animate    = {{ backgroundColor: color, width: `${__fill}%` }}
            className  = "absolute inset-y-0 left-0"
            initial    = {false}
            transition = {__transition}
          />
          <p className="pointer-events-none absolute inset-0 z-10 m-0 grid place-items-center text-[13px] font-semibold text-settings-text-primary">
            {Math.round(value)} {unit}
          </p>
          <input
            aria-label  = {`${label} value`}
            className   = "absolute inset-0 z-20 size-full cursor-ew-resize opacity-0"
            max         = {max}
            min         = {min}
            onChange    = {(event) => on_change(Number(event.currentTarget.value))}
            onKeyUp     = {(event) => void on_commit(Number(event.currentTarget.value))}
            onPointerUp = {(event) => void on_commit(Number(event.currentTarget.value))}
            step        = "1"
            type        = "range"
            value       = {value}
          />
        </div>
      </div>
      <div className="relative">
        <motion.span
          animate     = {{ backgroundColor: color, opacity: active ? 0.5 : 0, scale: active ? 1 : 0.92 }}
          aria-hidden = "true"
          className   = "pointer-events-none absolute inset-[5px] rounded-[10px] blur-[10px]"
          initial     = {false}
          transition  = {__transition}
        />
        <motion.button
          className = "relative size-full cursor-pointer rounded-[8px] border-0 text-[13px] font-semibold outline-0"
          onClick   = {on_toggle}
          style={{
            backgroundColor: active ? color : "var(--color-v2-panel-muted)",
            color: active ? "#ffffff" : "var(--color-settings-text-secondary)"
          }}
          transition = {__transition}
          type       = "button"
          whileTap   = {{ scale: 0.96 }}
        >
          {label}
        </motion.button>
      </div>
    </motion.div>

  );

}

export type server_action_props = {
  icon: string;
  label: string;
  on_click: () => void;
};

/**begin server action */
export function __server_action({ icon, label, on_click }: server_action_props) {

  const [open, set_open] = useState(false);
  const __reduced_motion = useReducedMotion();
  const __tooltip_in     = __reduced_motion ? { duration: 0 } : ({ delay: 0.08, duration: 0.15, ease: "easeOut" } as const);
  const __tooltip_out    = __reduced_motion ? { duration: 0 } : ({ duration: 0.05, ease: "easeOut" } as const);

  return (

    <motion.div
      className    = "relative"
      onMouseEnter = {() => set_open(true)}
      onMouseLeave = {() => set_open(false)}
      variants     = {__item_variants}
    >
      <motion.button
        aria-label = {label}
        className  = "grid size-[54px] cursor-pointer place-items-center rounded-[9px] border-0 bg-v2-panel-inset text-settings-text-secondary outline-0 focus-visible:ring-2 focus-visible:ring-settings-accent-500"
        onBlur     = {() => set_open(false)}
        onClick    = {on_click}
        onFocus    = {() => set_open(true)}
        type       = "button"
        whileHover={{
          backgroundColor: "var(--color-v2-panel-inset-hover)",
          color: "var(--color-settings-text-primary)"
        }}
        whileTap={{ scale: 0.93 }}
      >
        <__Icon class_name="size-5" src={icon} />
      </motion.button>

      <AnimatePresence>
        {open && (
          <div className="absolute top-1/2 left-full z-50 -translate-y-1/2 pl-[10px]">
            <motion.span
              animate    = {{ opacity: 1, scale: 1, x: 0 }}
              className  = "relative block origin-left cursor-default whitespace-nowrap rounded-[14px] bg-v2-tooltip px-[15px] py-[11px] text-[12px] leading-none font-medium text-settings-text-primary shadow-[0_12px_34px_rgba(0,0,0,0.28)] ring-1 ring-settings-border"
              exit       = {{ opacity: 0, scale: 0.98, transition: __tooltip_out, x: -3 }}
              initial    = {{ opacity: 0, scale: 0.98, x: -5 }}
              role       = "tooltip"
              transition = {__tooltip_in}
            >
              <svg
                aria-hidden = "true"
                className   = "absolute top-1/2 -left-[5px] size-[9px] -translate-y-1/2 rotate-90 fill-v2-tooltip"
                viewBox     = "0 0 12 12"
              >
                <path d="M0 0C5.48 8 6.5 8 12 0Z" />
              </svg>
              <span className="relative">{label}</span>
            </motion.span>
          </div>
        )}
      </AnimatePresence>
    </motion.div>

  );

}
