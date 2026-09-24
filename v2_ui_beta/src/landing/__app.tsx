import { AnimatePresence, MotionConfig, motion, useReducedMotion, type Variants } from "motion/react";
import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";

import { __Dock } from "../components/__dock";
import { __Home } from "../components/__home";
import { __HotkeyList } from "../components/__hotkey_list";
import { __ArrayList } from "../components/__array_list";
import { __LiveMetrics } from "../components/__live_metrics";
import { __MusicPlayer } from "../components/__music_player";
import { __NotificationHost, __NotificationStack, type a7omic_notification } from "../components/__notifications";
import { __RequestModal } from "../components/__request_modal";
import { __SnowEffect } from "../components/__snow_effect";
import {
  get_hotkeys,
  hotkey_batch_conflicts,
  hotkey_batch_patch,
  hotkey_patch,
  type hotkey_batch_request,
  type hotkey_item,
} from "../lib/__hotkeys";
import { format_key_code, get_key_code } from "../lib/__keybind";
import { get_runtime_mode, invoke_backend } from "../lib/__bridge";
import type { dock_item } from "../lib/__navigation";
import { create_settings_port, create_settings_store, type settings_snapshot } from "../lib/__settings_state";
import { shallow_equal, use_settings } from "../lib/__use_settings";

function select_shell(snapshot: settings_snapshot) {

  return {

    behavior: snapshot.state?.settings.application.preferences.behavior,
    cleanup: snapshot.state?.cleanup_receipt,
    has_state: Boolean(snapshot.state),
    hotkeys: get_hotkeys(snapshot.state),
    interface: snapshot.state?.settings.application.preferences.interface,
    keybinds: snapshot.state?.settings.application.preferences.keybinds,
    menu_open: snapshot.state?.menu_open,
    panic_stopped: snapshot.state?.panic_stopped,
    save_state: snapshot.save_state,
    target_generation: snapshot.state?.target_generation,
    selected_game: snapshot.state?.selected_game,
    universal: snapshot.state?.settings.universal,

  };

}

function same_shell(left: ReturnType<typeof select_shell>, right: ReturnType<typeof select_shell>) {

  return left.behavior === right.behavior
    && left.has_state === right.has_state
    && left.interface === right.interface
    && left.keybinds === right.keybinds
    && left.menu_open === right.menu_open
    && left.panic_stopped === right.panic_stopped
    && left.save_state === right.save_state
    && left.target_generation === right.target_generation
    && left.selected_game === right.selected_game
    && left.universal === right.universal
    && Boolean(left.cleanup) === Boolean(right.cleanup)
    && left.cleanup?.status === right.cleanup?.status
    && shallow_equal(left.cleanup?.pending, right.cleanup?.pending)
    && shallow_equal(left.cleanup?.errors, right.cleanup?.errors)
    && left.hotkeys.length === right.hotkeys.length
    && left.hotkeys.every((item, index) => shallow_equal(item, right.hotkeys[index]));

}

let __explorer_module: Promise<typeof import("./__explorer")> | undefined;
let __features_module: Promise<typeof import("./__features")> | undefined;
let __settings_module: Promise<typeof import("./__settings")> | undefined;
let __workspace_module: Promise<typeof import("./__universal_luavm")> | undefined;

const __Explorer = lazy(() => load_explorer().then((module) => ({ default: module.__Explorer })));
const __Features = lazy(() => load_features().then((module) => ({ default: module.__Features })));
const __Settings = lazy(() => load_settings().then((module) => ({ default: module.__Settings })));
const __Workspace = lazy(() => load_workspace().then((module) => ({ default: module.__UniversalLuaVm })));

type shell_stage = "hidden" | "visible";

type v2_window = Window & {

  __A7MC_V2_SHELL_OPEN__?: boolean;

};

const __shell_ease = [0.22, 1, 0.36, 1] as const;

const __shell_motion = {

  hidden: (reduced: boolean) => ({

    transition: reduced
      ? { duration: 0 }
      : { staggerChildren: 0.045, staggerDirection: -1, when: "afterChildren" },

  }),
  visible: (reduced: boolean) => ({

    transition: reduced
      ? { duration: 0 }
      : { delayChildren: 0.03, staggerChildren: 0.055, when: "beforeChildren" },

  }),

} as const;

const __backdrop_motion = {

  hidden: (custom: { opacity: number; reduced: boolean }) => ({ opacity: 0, transition: { duration: custom.reduced ? 0 : 0.26, ease: __shell_ease } }),
  visible: (custom: { opacity: number; reduced: boolean }) => ({ opacity: custom.opacity, transition: { duration: custom.reduced ? 0 : 0.42, ease: __shell_ease } }),
  waiting: (custom: { opacity: number; reduced: boolean }) => ({ opacity: 0, transition: { duration: custom.reduced ? 0 : 0.5, ease: __shell_ease } }),

} as const;

const __content_motion = {

  hidden: (reduced: boolean) => ({

    filter: reduced ? "blur(0px)" : "blur(3px)",
    opacity: 0,
    transition: reduced
      ? { duration: 0 }
      : { duration: 0.3, ease: __shell_ease, when: "afterChildren" },
    x: reduced ? 0 : -18,

  }),
  visible: (reduced: boolean) => ({

    filter: "blur(0px)",
    opacity: 1,
    transition: reduced
      ? { duration: 0 }
      : { duration: 0.4, ease: __shell_ease, when: "beforeChildren" },
    x: 0,

  }),

} as const;

const __metrics_motion = {

  hidden: (reduced: boolean) => ({ filter: reduced ? "blur(0px)" : "blur(2px)", opacity: 0, x: reduced ? 0 : -14, y: reduced ? 0 : 4, transition: { duration: reduced ? 0 : 0.32, ease: __shell_ease } }),
  visible: (reduced: boolean) => ({ filter: "blur(0px)", opacity: 1, x: 0, y: 0, transition: { duration: reduced ? 0 : 0.4, ease: __shell_ease } }),

} as const;

const __dock_motion = {

  hidden: (reduced: boolean) => ({ filter: reduced ? "blur(0px)" : "blur(3px)", opacity: 0, y: reduced ? 0 : 18, transition: { duration: reduced ? 0 : 0.34, ease: __shell_ease } }),
  visible: (reduced: boolean) => ({ filter: "blur(0px)", opacity: 1, y: 0, transition: { duration: reduced ? 0 : 0.42, ease: __shell_ease } }),

} as const;

const __notification_motion = {

  hidden: (reduced: boolean) => ({ filter: reduced ? "blur(0px)" : "blur(2px)", opacity: 0, x: reduced ? 0 : 14, transition: { duration: reduced ? 0 : 0.28, ease: __shell_ease } }),
  visible: (reduced: boolean) => ({ filter: "blur(0px)", opacity: 1, x: 0, transition: { duration: reduced ? 0 : 0.36, ease: __shell_ease } }),

} as const;

const __page_motion: Variants = {

  exit: (reduced: boolean) => ({

    filter: reduced ? "blur(0px)" : ["blur(0px)", "blur(6px)", "blur(6px)"],
    opacity: reduced ? 0 : [1, 0, 0],
    scale: reduced ? 1 : [1, 0.98, 0.98],
    transition: reduced ? { duration: 0 } : { duration: 0.3, ease: [0.4, 0, 0.2, 1], times: [0, 0.62, 1] },
    y: reduced ? 0 : [0, -26, 34],

  }),
  parked: (reduced: boolean) => ({

    filter: reduced ? "blur(0px)" : "blur(6px)",
    opacity: 0,
    scale: reduced ? 1 : 0.98,
    y: reduced ? 0 : 34,

  }),
  visible: (reduced: boolean) => ({

    filter: "blur(0px)",
    opacity: 1,
    scale: 1,
    transition: reduced ? { duration: 0 } : {

      filter: { duration: 0.3, ease: __shell_ease },
      opacity: { duration: 0.24, ease: __shell_ease },
      scale: { damping: 28, mass: 0.78, stiffness: 270, type: "spring" },
      y: { damping: 28, mass: 0.78, stiffness: 270, type: "spring" },

    },
    y: 0,

  }),

};

const __overlay_page_motion: Variants = {

  exit: (reduced: boolean) => ({

    filter: reduced ? "blur(0px)" : "blur(6px)",
    opacity: 0,
    scale: reduced ? 1 : 0.98,
    transition: reduced ? { duration: 0 } : { duration: 0.2, ease: [0.4, 0, 0.2, 1] },
    y: reduced ? 0 : -26,

  }),
  parked: (reduced: boolean) => ({

    filter: reduced ? "blur(0px)" : "blur(6px)",
    opacity: 0,
    scale: reduced ? 1 : 0.98,
    y: reduced ? 0 : 34,

  }),
  visible: (reduced: boolean) => ({

    filter: "blur(0px)",
    opacity: 1,
    scale: 1,
    transition: reduced ? { duration: 0 } : {

      filter: { duration: 0.3, ease: __shell_ease },
      opacity: { duration: 0.24, ease: __shell_ease },
      scale: { damping: 28, mass: 0.78, stiffness: 270, type: "spring" },
      y: { damping: 28, mass: 0.78, stiffness: 270, type: "spring" },

    },
    y: 0,

  }),

};

const __workspace_motion = {

  closed: (reduced: boolean) => ({

    filter: reduced ? "blur(0px)" : "blur(3px)",
    opacity: 0,
    scale: reduced ? 1 : 0.965,
    transition: { duration: reduced ? 0 : 0.18, ease: __shell_ease },
    y: reduced ? 0 : 34,

  }),
  minimized: (reduced: boolean) => ({

    filter: reduced ? "blur(0px)" : ["blur(0px)", "blur(4px)", "blur(4px)"],
    opacity: reduced ? 0 : [1, 0, 0],
    scale: reduced ? 1 : [1, 0.96, 0.96],
    transition: reduced ? { duration: 0 } : { duration: 0.3, ease: __shell_ease, times: [0, 0.62, 1] },
    y: reduced ? 0 : [0, -26, 34],

  }),
  visible: (reduced: boolean) => ({

    filter: "blur(0px)",
    opacity: 1,
    scale: 1,
    transition: { duration: reduced ? 0 : 0.32, ease: __shell_ease },
    y: 0,

  }),

} as const;

const __hotkey_motion = {

  hidden: (reduced: boolean) => ({ filter: reduced ? "blur(0px)" : "blur(3px)", opacity: 0, scale: reduced ? 1 : 0.98, transition: { duration: reduced ? 0 : 0.2, ease: __shell_ease }, x: reduced ? 0 : 12 }),
  visible: (reduced: boolean) => ({ filter: "blur(0px)", opacity: 1, scale: 1, transition: { duration: reduced ? 0 : 0.32, ease: __shell_ease }, x: 0 }),

} as const;

const __slot_motion = {

  hidden: { transition: { when: "afterChildren" } },
  visible: { transition: { when: "beforeChildren" } },

} as const;

const __waiting_slot_motion = {

  damping: 24,
  mass: 0.82,
  stiffness: 210,
  type: "spring",

} as const;

const __native_host = "__TAURI_INTERNALS__" in window;

function is_toggle_blocked() {

  const __active = document.activeElement;

  if (!(__active instanceof HTMLElement)) return false;

  return __active.matches("input, textarea, select, [contenteditable='true']")
    || __active.getAttribute("aria-label")?.includes("press a shortcut") === true;

}

/**begin app */
export function __App() {

  if (new URLSearchParams(window.location.search).get("view") === "notifications") return <__NotificationHost />;

  return <__Shell />;

}

function prepare_page(id: dock_item["id"]) {

  if (id === "features") void load_features().catch(() => undefined);
  if (id === "settings") void load_settings().catch(() => undefined);
  if (id === "explorer") void load_explorer().catch(() => undefined);
  if (id === "workspace") void load_workspace().catch(() => undefined);

}

function load_explorer() {

  return __explorer_module ??= import("./__explorer");

}

function load_features() {

  return __features_module ??= import("./__features");

}

function load_settings() {

  return __settings_module ??= import("./__settings");

}

function load_workspace() {

  return __workspace_module ??= import("./__universal_luavm");

}

function __Shell() {

  const __params                                           = new URLSearchParams(window.location.search);
  const __view                                             = __params.get("view");
  const __loading_only                                     = __params.get("onloading") === "true"
    || __params.get("onloadingbutrobloxnotopenned") === "true";
  const [active_id, set_active_id]                         = useState<dock_item["id"]>("home");
  const [dock_ready, set_dock_ready]                       = useState(false);
  const [features_mounted, set_features_mounted]           = useState(false);
  const [features_closing, set_features_closing]           = useState(false);
  const [workspace_mounted, set_workspace_mounted]         = useState(false);
  const [workspace_present, set_workspace_present]         = useState(false);
  const [features_present, set_features_present]           = useState(false);
  const [shell_present, set_shell_present]                 = useState(false);
  const [waiting_for_roblox, set_waiting_for_roblox]       = useState(false);
  const [notification_batch, set_notification_batch]       = useState(0);
  const [notification_preview, set_notification_preview]   = useState<a7omic_notification | null>(null);
  const [request_modal_open, set_request_modal_open]       = useState(() => __view === "request-modal");
  const [hotkey_conflict, set_hotkey_conflict]             = useState<{ request: hotkey_batch_request; conflicts: hotkey_item[]; epoch: string; profile: string | null } | null>(null);
  const [hotkey_saving, set_hotkey_saving]                 = useState(false);
  const [hotkey_list_collapsed, set_hotkey_list_collapsed] = useState(false);
  const [hotkey_list_visible, set_hotkey_list_visible]     = useState(true);
  const [shell_open, set_shell_open]                       = useState(() => (window as v2_window).__A7MC_V2_SHELL_OPEN__ === true);
  const [settings_store]                                   = useState(() => create_settings_store(create_settings_port()));
  const __shell_ref                                        = useRef<HTMLElement>(null);
  const __pending_active_id                                = useRef<dock_item["id"] | null>(null);
  const __hotkey_save_generation                           = useRef(0);
  const __hotkey_saves                                     = useRef(0);
  const __settings_snapshot                                = use_settings(settings_store, select_shell, same_shell);
  const __backend_menu_open                                = __settings_snapshot.menu_open;
  const __interface                                        = __settings_snapshot.interface;
  const __behavior                                         = __settings_snapshot.behavior;
  const __keybinds                                         = __settings_snapshot.keybinds;
  const __allow_while_typing                               = __keybinds?.allow_while_typing ?? false;
  const __hotkey_items                                     = __settings_snapshot.hotkeys;
  const __cleanup                                          = __settings_snapshot.cleanup;
  const __universal                                        = __settings_snapshot.universal;
  const __interface_scale                                  = __interface?.scale ?? 1;
  const __interface_theme                                  = __interface?.theme ?? "dark";
  const __system_reduced_motion                            = useReducedMotion();
  const __reduced_motion                                   = Boolean(__system_reduced_motion || __interface?.motion === false);

  useEffect(() => {

    document.documentElement.dataset.v2Theme = __interface_theme;

    return () => {

      delete document.documentElement.dataset.v2Theme;

    };

  }, [__interface_theme]);
  const __stage: shell_stage                               = shell_open || waiting_for_roblox ? "visible" : "hidden";

  async function save_hotkeys(request: hotkey_batch_request, release: readonly hotkey_item[] = []) {

    const generation = __hotkey_save_generation.current + 1;

    __hotkey_save_generation.current = generation;
    __hotkey_saves.current += 1;
    set_hotkey_saving(true);
    try {

      let receipt = await settings_store.update(hotkey_batch_patch(request.changes, release, request.patch));

      if (receipt.status === "superseded") receipt = await settings_store.barrier!();
      if (generation === __hotkey_save_generation.current) {

        if (receipt.status === "failed") show_hotkey_error(receipt.error);

      }

    } catch (error) {

      if (generation === __hotkey_save_generation.current) {

        show_hotkey_error(error);

      }

    } finally {

      __hotkey_saves.current -= 1;
      if (__hotkey_saves.current === 0) set_hotkey_saving(false);

    }

  }

  function update_hotkeys(request: hotkey_batch_request) {

    const state = settings_store.get_snapshot().state;
    const items = get_hotkeys(state, true);

    if (!state) return;
    let conflicts: hotkey_item[];

    try {

      conflicts = hotkey_batch_conflicts(items, request.changes);

    } catch (error) {

      show_hotkey_error(error);
      return;

    }
    if (conflicts.length > 0) set_hotkey_conflict({ request, conflicts, epoch: state.state_epoch, profile: state.selected_game });
    else void save_hotkeys(request);

  }

  function update_hotkey(id: string, keybind: number) {

    update_hotkeys({ changes: [{ id, keybind }], patch: hotkey_patch(id, keybind) });

  }

  function confirm_hotkey() {

    if (!hotkey_conflict) return;
    const { request, conflicts: approved } = hotkey_conflict;
    const state = settings_store.get_snapshot().state;
    const items = get_hotkeys(state, true);

    if (state?.state_epoch !== hotkey_conflict.epoch || state.selected_game !== hotkey_conflict.profile || request.changes.some((change) => !items.some((item) => item.id === change.id))) {

      set_hotkey_conflict(null);
      show_hotkey_error("The active profile changed. Choose the shortcut again.");
      return;

    }
    let conflicts: hotkey_item[];

    try {

      conflicts = hotkey_batch_conflicts(items, request.changes);

    } catch (error) {

      set_hotkey_conflict(null);
      show_hotkey_error(error);
      return;

    }

    if (conflicts.some((item) => !approved.some((entry) => entry.id === item.id))) {

      set_hotkey_conflict({ ...hotkey_conflict, conflicts });
      return;

    }
    set_hotkey_conflict(null);
    void save_hotkeys(request, conflicts);

  }

  function navigate(id: dock_item["id"]) {

    prepare_page(id);
    if (id === "features") set_features_mounted(true);
    if (id === "workspace") set_workspace_mounted(true);

    if (features_closing) {

      if (id === "features") {

        __pending_active_id.current = null;
        set_features_closing(false);
        return;

      }

      __pending_active_id.current = id;
      return;

    }

    if (id === active_id) return;

    if (active_id === "features") {

      __pending_active_id.current = id;
      set_features_closing(true);
      return;

    }

    set_active_id(id);

  }

  const finish_features_close = useCallback(() => {

    const __next = __pending_active_id.current;

    __pending_active_id.current = null;
    set_features_closing(false);
    if (__next !== null) set_active_id(__next);

  }, []);

  const show_dock = useCallback(() => {

    set_waiting_for_roblox(false);
    set_dock_ready(true);
    (window as v2_window).__A7MC_V2_SHELL_OPEN__ = true;
    set_shell_open(true);
    void invoke_backend("set_menu_open", { open: true }).catch(() => undefined);

  }, []);

  const show_notification_preview = useCallback((notification?: a7omic_notification) => {

    set_notification_preview(notification ?? null);
    set_notification_batch((current) => current + 1);

  }, []);

  function show_hotkey_error(error: unknown, fallback = "Shortcut could not be saved.") {

    const description = error instanceof Error
      ? error.message
      : typeof error === "string" && error.trim()
        ? error
        : fallback;

    show_notification_preview({ description, kind: "warning", title: "Shortcut could not be saved" });

  }

  useEffect(() => {

    void settings_store.start();
    return settings_store.stop;

  }, [settings_store]);

  useEffect(() => {

    if (get_runtime_mode() === "template") return;
    let previous: boolean | undefined;

    function sync_capture() {

      const captured = document.hasFocus() && ((is_toggle_blocked() && !__allow_while_typing) || Boolean(document.querySelector("[data-key-capture='true']")));

      if (captured === previous) return;
      previous = captured;
      void invoke_backend("set_input_capture", { captured }).catch((error: unknown) => {

        if (captured) show_hotkey_error(error, "Shortcut input guard is unavailable.");

      });

    }

    function sync_focus() {

      queueMicrotask(sync_capture);

    }

    window.addEventListener("a7mc:key-capture", sync_capture);
    window.addEventListener("focus", sync_capture);
    window.addEventListener("blur", sync_capture);
    document.addEventListener("focusin", sync_focus);
    document.addEventListener("focusout", sync_focus);
    sync_capture();

    return () => {

      window.removeEventListener("a7mc:key-capture", sync_capture);
      window.removeEventListener("focus", sync_capture);
      window.removeEventListener("blur", sync_capture);
      document.removeEventListener("focusin", sync_focus);
      document.removeEventListener("focusout", sync_focus);
      void invoke_backend("set_input_capture", { captured: false }).catch(() => undefined);

    };

  }, [__allow_while_typing]);

  useEffect(() => {

    if (__backend_menu_open === undefined) return;

    (window as v2_window).__A7MC_V2_SHELL_OPEN__ = __backend_menu_open;
    set_shell_open(__backend_menu_open);

  }, [__backend_menu_open]);

  useEffect(() => {

    if (__behavior) set_hotkey_list_visible(__behavior.hotkey_overlay_visible);

  }, [__behavior?.hotkey_overlay_visible]);

  useEffect(() => {

    function open_shell() {

      (window as v2_window).__A7MC_V2_SHELL_OPEN__ = true;
      set_shell_open(true);

    }

    function close_shell() {

      (window as v2_window).__A7MC_V2_SHELL_OPEN__ = false;
      set_shell_open(false);

    }

    function toggle_shell(event: KeyboardEvent) {

      const __capture_active = Boolean(document.querySelector("[data-key-capture='true']"));

      if (__native_host || !__keybinds?.global_shortcuts || !__keybinds.menu_key_enabled || get_key_code(event) !== __keybinds.menu_keybind || event.repeat || __capture_active || (is_toggle_blocked() && !__allow_while_typing)) return;

      event.preventDefault();
      set_shell_open((current) => {

        const __next = !current;

        (window as v2_window).__A7MC_V2_SHELL_OPEN__ = __next;
        return __next;

      });

    }

    window.addEventListener("a7mc:v2-shell-open", open_shell);
    window.addEventListener("a7mc:v2-shell-close", close_shell);
    window.addEventListener("keydown", toggle_shell);

    return () => {

      window.removeEventListener("a7mc:v2-shell-open", open_shell);
      window.removeEventListener("a7mc:v2-shell-close", close_shell);
      window.removeEventListener("keydown", toggle_shell);

    };

  }, [__allow_while_typing, __keybinds?.global_shortcuts, __keybinds?.menu_key_enabled, __keybinds?.menu_keybind]);

  return (

    <MotionConfig reducedMotion={__interface?.motion === false ? "always" : "user"}>
    <main
      aria-hidden={false}
      className="pointer-events-none relative isolate size-full min-w-0 overflow-hidden bg-transparent font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] text-settings-text-primary"
      ref={__shell_ref}
      style={{ height: `${100 / __interface_scale}%`, width: `${100 / __interface_scale}%`, zoom: __interface_scale, opacity: (__interface?.menu_opacity ?? 100) / 100 }}
    >
      <motion.div
        animate={__stage}
        aria-hidden={__stage === "hidden"}
        className={`absolute inset-0 ${shell_open || waiting_for_roblox ? "pointer-events-auto" : "pointer-events-none"}`}
        custom={__reduced_motion}
        initial={__reduced_motion ? false : "hidden"}
        style={{ visibility: shell_open || waiting_for_roblox || shell_present ? "visible" : "hidden" }}
        onAnimationComplete={(stage) => {

          if (stage === "hidden" && !shell_open) set_shell_present(false);

        }}
        onAnimationStart={(stage) => {

          if (stage === "visible") set_shell_present(true);

        }}
        variants={__shell_motion}
      >
      {dock_ready && <motion.div
        animate={waiting_for_roblox ? "waiting" : __stage}
        aria-hidden="true"
        className="pointer-events-none absolute inset-0 z-0 bg-[radial-gradient(82%_92%_at_0%_100%,rgba(2,4,9,0.48)_0%,rgba(2,4,9,0.18)_44%,transparent_72%),linear-gradient(90deg,rgba(2,4,9,0.3)_0%,rgba(2,4,9,0.12)_17%,transparent_36%),linear-gradient(0deg,rgba(2,4,9,0.52)_0%,rgba(2,4,9,0.2)_22%,transparent_48%)]"
        custom={{ opacity: __interface?.background_dimming === false ? 0 : (__interface?.dimming_strength ?? 100) / 100, reduced: __reduced_motion }}
        variants={__backdrop_motion}
      />}
      {dock_ready && shell_present && __interface?.snow_effect && <__SnowEffect reduced={__reduced_motion} />}
      {!__loading_only && !waiting_for_roblox && <motion.div className="absolute inset-0 z-10" custom={__reduced_motion} variants={__content_motion}>
        {dock_ready && (

          <motion.div
            animate={active_id === "home" ? "visible" : "exit"}
            aria-hidden={active_id !== "home"}
            className={`absolute inset-0 z-0 origin-left ${active_id === "home" ? "pointer-events-auto" : "pointer-events-none"}`}
            custom={__reduced_motion}
            data-page-motion="up"
            data-shell-page="home"
            initial="parked"
            inert={active_id !== "home"}
            key="home"
            variants={__page_motion}
          >
            <__Home active={(shell_open || shell_present) && active_id === "home"} store={settings_store} />
          </motion.div>

        )}
        {dock_ready && features_mounted && (

          <motion.div
            animate={active_id === "features" ? "visible" : "exit"}
            aria-hidden={active_id !== "features"}
            className={`absolute inset-0 z-30 ${active_id === "features" ? "pointer-events-auto" : "pointer-events-none"}`}
            custom={__reduced_motion}
            data-page-motion="up"
            data-shell-page="features"
            initial="parked"
            inert={active_id !== "features"}
            key="features"
            style={{ visibility: active_id === "features" || features_present ? "visible" : "hidden" }}
            onAnimationComplete={() => {

              if (active_id !== "features") set_features_present(false);

            }}
            onAnimationStart={() => {

              if (active_id === "features") set_features_present(true);

            }}
            variants={__page_motion}
          >
            <Suspense fallback={null}>
              <__Features
                on_close={() => navigate("home")}
                on_hotkey_batch_change={update_hotkeys}
                on_hotkey_change={update_hotkey}
                on_prompt_exit_complete={finish_features_close}
                preview_active={(shell_open || shell_present) && (active_id === "features" || features_present)}
                prompt_active={active_id === "features" && !features_closing}
                store={settings_store}
              />
            </Suspense>
          </motion.div>

        )}
        <AnimatePresence initial={false} onExitComplete={() => set_workspace_present(false)}>
          {dock_ready && workspace_mounted && (

            <motion.div
              animate          = {active_id === "workspace" ? "visible" : "minimized"}
              aria-hidden      = {active_id !== "workspace"}
              className        = {`absolute inset-0 z-30 origin-bottom ${active_id === "workspace" ? "pointer-events-auto" : "pointer-events-none"}`}
              custom           = {__reduced_motion}
              data-page-motion = "up"
              exit             = "closed"
              initial          = "closed"
              inert            = {active_id !== "workspace"}
              key              = "workspace"
              onAnimationComplete={(stage) => {

                if (stage === "minimized" && active_id !== "workspace") set_workspace_present(false);

              }}
              onAnimationStart={(stage) => {

                if (stage === "visible") set_workspace_present(true);

              }}
              style            = {{ visibility: active_id === "workspace" || workspace_present ? "visible" : "hidden" }}
              variants         = {__workspace_motion}
            >
              <Suspense fallback={null}>
                <__Workspace on_close={() => { navigate("home"); set_workspace_mounted(false); }} on_minimize={() => navigate("home")} store={settings_store} workspace />
              </Suspense>
            </motion.div>

          )}
        </AnimatePresence>
        <AnimatePresence custom={__reduced_motion} mode="sync">
          {dock_ready && active_id === "settings" && (

            <motion.div
              animate="visible"
              className="absolute inset-0 z-30"
              custom={__reduced_motion}
              data-page-motion="up"
              data-shell-page="settings"
              exit="exit"
              initial="parked"
              key="settings"
              variants={__overlay_page_motion}
            >
              <Suspense fallback={null}>
                <__Settings
                  hotkey_list_visible={hotkey_list_visible}
                  manage_store={false}
                  on_close={() => navigate("home")}
                  on_hotkey_change={update_hotkey}
                  on_hotkey_list_change={set_hotkey_list_visible}
                  on_notify={show_notification_preview}
                  store={settings_store}
                />
              </Suspense>
            </motion.div>

          )}
          {dock_ready && active_id === "explorer" && (

            <motion.div
              animate="visible"
              className="absolute inset-0 z-30"
              custom={__reduced_motion}
              data-page-motion="up"
              data-shell-page="explorer"
              exit="exit"
              initial="parked"
              key="explorer"
              variants={__overlay_page_motion}
            >
              <Suspense fallback={null}>
                <__Explorer on_close={() => navigate("home")} target_generation={__settings_snapshot.target_generation ?? null} />
              </Suspense>
            </motion.div>

          )}
        </AnimatePresence>
      </motion.div>}
      <motion.div
        className={`${dock_ready ? "v2-dock-shell " : ""}absolute z-20 ${waiting_for_roblox ? "top-5 right-5" : dock_ready ? "bottom-5 left-1/2 -translate-x-1/2" : "top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2"}`}
        layout="position"
        layoutDependency={`${dock_ready}-${waiting_for_roblox}`}
        transition={__reduced_motion ? { duration: 0 } : __waiting_slot_motion}
        variants={__slot_motion}
      >
        <motion.div custom={__reduced_motion} variants={__dock_motion}>
          <__Dock
            active_id={active_id}
            loading_only={__loading_only}
            on_navigate={navigate}
            on_prepare={prepare_page}
            on_ready={show_dock}
            on_waiting_change={set_waiting_for_roblox}
          />
        </motion.div>
      </motion.div>
      {!__loading_only && !waiting_for_roblox && <motion.div className="pointer-events-none absolute inset-0 z-[100]" custom={__reduced_motion} variants={__notification_motion}>
        <__NotificationStack notification={notification_preview} sequence={notification_batch} visible={notification_batch > 0} />
      </motion.div>}
      {!__loading_only && !waiting_for_roblox && <motion.div
        className={`absolute inset-0 z-[200] ${request_modal_open ? "pointer-events-auto" : "pointer-events-none"}`}
        custom={__reduced_motion}
        variants={__notification_motion}
      >
        <AnimatePresence>
          {request_modal_open && <__RequestModal on_close={() => set_request_modal_open(false)} />}
        </AnimatePresence>
      </motion.div>}
      </motion.div>
      {!__loading_only && !waiting_for_roblox && dock_ready && <motion.div
        animate="visible"
        className="pointer-events-none absolute inset-0 z-40"
        custom={__reduced_motion}
        initial="hidden"
        variants={__metrics_motion}
      >
        <__LiveMetrics display_fps={__behavior?.display_fps} display_ping={__behavior?.display_ping} lag_notifier={__universal?.utilities?.lag_notifier_enabled} />
      </motion.div>}
      {!__loading_only && !waiting_for_roblox && dock_ready && (__settings_snapshot.selected_game === "universal" || __settings_snapshot.selected_game === "hypershot") ? <>
        <__ArrayList right_offset={hotkey_list_visible} settings={__universal ?? null} visible={Boolean(__universal?.utilities?.array_list_enabled)} />
      </> : null}
      {!__loading_only && !waiting_for_roblox && dock_ready ? <__MusicPlayer visible={Boolean(__universal?.utilities?.music_player_enabled)} /> : null}
      <AnimatePresence initial={false}>
        {!__loading_only && !waiting_for_roblox && dock_ready && ((active_id !== "settings" && active_id !== "workspace") || !shell_open) && hotkey_list_visible && (

          <motion.aside
            animate="visible"
            aria-label="Hotkey list overlay"
            className="pointer-events-auto absolute top-6 right-10 z-50 cursor-grab touch-none active:cursor-grabbing"
            custom={__reduced_motion}
            data-v2-frame="hotkey-list"
            drag
            dragConstraints={__shell_ref}
            dragElastic={0.04}
            dragMomentum={false}
            exit="hidden"
            initial="hidden"
            variants={__hotkey_motion}
            whileDrag={{ scale: __reduced_motion ? 1 : 1.01 }}
          >
            <__HotkeyList
              collapsed={hotkey_list_collapsed}
              disabled={!__settings_snapshot.has_state || __settings_snapshot.save_state === "saving" || hotkey_conflict !== null}
              items={__hotkey_items}
              on_change={update_hotkey}
              on_collapsed_change={set_hotkey_list_collapsed}
            />
          </motion.aside>

        )}
      </AnimatePresence>
      {hotkey_saving && <aside className="pointer-events-auto absolute top-6 right-6 z-[270] max-w-[320px] rounded-xl bg-settings-full p-3 text-[12px] shadow-xl">
        <p className="m-0 text-settings-text-secondary" role="status">Saving shortcut…</p>
      </aside>}
      {hotkey_conflict && <div className="pointer-events-auto absolute inset-0 z-[260] flex items-center justify-center bg-v2-overlay">
        <div
          aria-labelledby="hotkey-conflict-title"
          aria-modal="true"
          className="w-[360px] rounded-2xl bg-settings-full p-5 text-[13px] shadow-xl"
          data-key-capture="true"
          onKeyDown={(event) => {

            if (event.key === "Escape") { event.stopPropagation(); set_hotkey_conflict(null); }
            if (event.key === "Tab") {

              const buttons = event.currentTarget.querySelectorAll<HTMLButtonElement>("button");
              const first = buttons[0];
              const last = buttons[buttons.length - 1];

              if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last?.focus(); }
              if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first?.focus(); }

            }

          }}
          role="alertdialog"
        >
          <p className="m-0 font-semibold" id="hotkey-conflict-title">Shortcut already in use</p>
          <p className="my-3 text-settings-text-secondary">{hotkey_conflict.request.changes.length === 1 ? `${format_key_code(hotkey_conflict.request.changes[0]?.keybind ?? 0)} is` : "Requested shortcuts are"} assigned to {hotkey_conflict.conflicts.map((item) => item.label).join(", ")}. Reassigning will clear those shortcuts.</p>
          <div className="flex justify-end gap-2">
            <button autoFocus className="rounded-lg bg-settings-primary px-3 py-2" onClick={() => set_hotkey_conflict(null)} type="button">Cancel</button>
            <button className="rounded-lg bg-settings-accent-500 px-3 py-2" onClick={confirm_hotkey} type="button">Reassign shortcut</button>
          </div>
        </div>
      </div>}
      {(__cleanup?.status === "pending" || __cleanup?.status === "failed" || __settings_snapshot.panic_stopped) && <aside
        aria-label="Runtime cleanup"
        className="pointer-events-auto absolute right-6 bottom-6 z-[250] max-h-[35vh] w-[320px] overflow-y-auto rounded-2xl bg-settings-full p-4 text-[13px] shadow-xl"
        role={__cleanup?.status === "failed" ? "alert" : "status"}
      >
        <p className="m-0 font-semibold">{__settings_snapshot.panic_stopped ? "Panic stop" : "Runtime cleanup"}</p>
        <p className="my-2 text-settings-text-secondary">{__cleanup?.status === "failed" ? "Cleanup needs attention." : __settings_snapshot.panic_stopped || __cleanup?.status === "succeeded" ? "Features stopped. Select a profile to resume." : "Stopping active features…"}</p>
        {Boolean(__cleanup?.pending.length) && <p className="my-2 text-settings-text-secondary">Pending: {__cleanup?.pending.join(", ")}</p>}
        {__cleanup?.errors.map((error, index) => <p className="my-2 text-v2-danger" key={index}>{error}</p>)}
      </aside>}
    </main>
    </MotionConfig>

  );

}
