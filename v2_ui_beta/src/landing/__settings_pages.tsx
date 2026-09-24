import {
  RiCheckboxCircleFill,
  RiCheckLine,
  RiCloseLine,
  RiDeleteBin6Line,
  RiFileCopyLine,
  RiRefreshLine,
  RiSubtractLine,
  RiUploadCloud2Line,
} from "@remixicon/react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";

import {
  __SettingsButton as __Button,
  __SettingsKeybind as __Keybind,
  __SettingsNotice as __Notice,
  __SettingsNotify as __Notify,
  __SettingsSelect as __Select,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import type { a7omic_notification } from "../components/__notifications";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __Row,
} from "../components/__settings_frame";
import { __CentralIcon } from "../components/__central_icon";
import { __FflagsStatus } from "../components/__fflags_status";
import { get_runtime_mode, invoke_backend } from "../lib/__bridge";
import { get_auth_state, listen_auth_state, sign_out as sign_out_auth, type auth_state } from "../lib/__auth";
import type {
  app_state,
  application_settings,
  settings_patch,
  settings_snapshot,
  settings_store,
} from "../lib/__settings_state";
import { __UniversalOverlay } from "./__universal_settings";
import { __ParryTrace, type parry_trace_status } from "./__parry_trace";

export type settings_page_id =
  | "about"
  | "client"
  | "configuration"
  | "designsystem"
  | "fflags"
  | "launch"
  | "notifications"
  | "overlay"
  | "performance"
  | "performance_alerts"
  | "performance_runtime"
  | "preferences"
  | "preferences_behavior"
  | "preferences_interface"
  | "preferences_keybinds"
  | "profile"
  | "security";

type settings_pages_props = {

  config_locked?: boolean;
  flush_slider: () => Promise<void>;
  on_config_loaded?: ((state: app_state) => void) | undefined;
  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  on_notify: (notification?: a7omic_notification) => void;
  page: settings_page_id;
  queue_slider: (patch: settings_patch) => void;
  retry: () => Promise<void>;
  snapshot: settings_snapshot;
  update: settings_store["update"];

};

type profile_state = {

  account_created_at_s: string | null;
  profile_available: boolean;
  session_since_s: string | null;
  identity_available: boolean;
  license_expires_at_s: string | null;
  license_available: boolean;
  discord_avatar_url?: string | null;
  discord_display_name?: string | null;
  discord_id?: string | null;
  discord_username: string | null;
  license_key: string | null;
  streak_days?: number | null;

};

const __dev_profile: profile_state = {

  account_created_at_s: null,
  profile_available: false,
  session_since_s: null,
  identity_available: true,
  license_expires_at_s: null,
  license_available: false,
  discord_avatar_url: null,
  discord_display_name: "L",
  discord_id: "1118453649727823974",
  discord_username: "shangenbao",
  license_key: null,
  streak_days: null,

};

type runtime_lane = {

  deadline_misses: number;
  p50_us: number;
  p95_us: number;
  p99_us: number;
  samples: number;

};

type system_metric = {

  available: boolean;
  value: number | null;

};

type runtime_perf = {

  alerts?: performance_alert[];
  auto_parry_trace?: parry_trace_status;
  present_render?: runtime_lane;

  coalesced_events: number;
  control: runtime_lane;
  dropped_frames: number;
  gpu?: system_metric;
  gpu_memory_mb?: system_metric;
  maintenance: runtime_lane;
  output_intent_age_ms: number | null;
  ping_ms: number | null;
  present_fps: number;
  present_interval: runtime_lane;
  process_cpu?: system_metric;
  process_memory_mb?: system_metric;
  ram?: system_metric;
  refresh_hz: number;
  render: runtime_lane;
  roblox_cpu?: system_metric;
  roblox_fps: number | null;
  system_cpu?: system_metric;
  temperature_c?: system_metric;
  trace_enabled: boolean;
  trace_events_buffered: number;
  updated_at_ms: number;
  viewport_age_ms: number | null;
  world_age_ms: number | null;

};

type fflags_export_modal_props = {

  content: string;
  count: number;
  on_close: () => void;

};

type fflags_import_modal_props = {

  on_close: () => void;
  on_import: (values: Record<string, unknown>) => Promise<boolean>;

};

type performance_alert = {

  level: "critical" | "normal" | "warning";
  metric: string;
  recovery: boolean;
  threshold: number;
  timestamp_ms: number;
  value: number;

};

type config_scope = "bundle" | "settings" | "universal" | "violence_district";

type config_entry = {

  auto_load: boolean;
  id?: string;
  modified_at_ms: number;
  name: string;
  profile: "universal" | "violence_district" | null;
  scope: config_scope;
  size: number;
  version?: number;

};

const __empty_lane: runtime_lane = { deadline_misses: 0, p50_us: 0, p95_us: 0, p99_us: 0, samples: 0 };
const __template_fastflags: Record<string, unknown> = {

  DFFlagDebugPauseVoxelizer: true,
  DFIntClientPacketMaxFrameMicroseconds: 200,
  FFlagDebugGraphicsPreferD3D11: true,
  FFlagDisablePostFx: true,
  FFlagMovePrerender: true,
  FIntDebugForceMSAASamples: 1,
  FIntDebugFRMQualityLevelOverride: 1,
  FIntDebugTextureManagerSkipMips: 44,

};

type fflags_export_tab = "json" | "single";

function error_text(error: unknown) {

  return error instanceof Error ? error.message : String(error);

}

function format_profile_date(value: string | null | undefined) {

  if (!value) return "Unavailable";
  const seconds = Number(value);
  const date    = new Date(seconds * 1_000);

  if (!Number.isSafeInteger(seconds) || !Number.isFinite(date.getTime())) return "Unavailable";
  return new Intl.DateTimeFormat("en", {

    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
    month: "short",
    year: "numeric",

  }).format(date);

}

function profile_auth_key(value: auth_state | null) {

  if (!value || value.status !== "active" || !value.session_id) return null;

  return [value.session_id, value.generation, value.expires_at_s, value.build_id, value.release_id].join(":");

}

function is_dev_profile(value: auth_state | null) {

  return import.meta.env.DEV
    && value?.status === "active"
    && value.build_id === "a7mc-dev-bypass"
    && value.release_id === "00000000-0000-4000-8000-00000000d003";

}

function format_profile_status(value: auth_state["status"] | null | undefined) {

  if (!value) return "Unavailable";
  return value
    .split("_")
    .map((part) => `${part.charAt(0).toUpperCase()}${part.slice(1)}`)
    .join(" ");

}

function format_streak(value: number | null | undefined) {

  if (value === null || value === undefined || !Number.isFinite(value) || value < 0) return "Unavailable";
  const days = Math.round(value);

  return `${days.toLocaleString()} ${days === 1 ? "day" : "days"}`;

}

function get_profile_stack_shape(index: number, length: number) {

  if (length === 1) return "rounded-[18px]";
  if (index === 0) return "rounded-t-[18px] rounded-b-[8px]";
  if (index === length - 1) return "rounded-t-[8px] rounded-b-[18px]";
  return "rounded-[8px]";

}

function __SignOutModal({ on_close, on_confirm }: { on_close: () => void; on_confirm: () => Promise<void> }) {

  const [busy, set_busy]     = useState(false);
  const __close_ref          = useRef<HTMLButtonElement>(null);
  const __reduced_motion     = Boolean(useReducedMotion());

  useEffect(() => {

    function close_on_escape(event: KeyboardEvent) {

      if (event.key !== "Escape" || busy) return;

      event.preventDefault();
      on_close();

    }

    __close_ref.current?.focus();
    window.addEventListener("keydown", close_on_escape);

    return () => window.removeEventListener("keydown", close_on_escape);

  }, [busy, on_close]);

  async function confirm_sign_out() {

    set_busy(true);

    try {

      await on_confirm();
      on_close();

    } finally {

      set_busy(false);

    }

  }

  return (

    <motion.div animate={{ opacity: 1 }} className="absolute inset-0 z-[70] grid place-items-center bg-v2-overlay px-5 py-6 font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] backdrop-blur-[6px]" exit={{ opacity: 0 }} initial={{ opacity: 0 }} transition={{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}>
      <motion.button aria-label="Close sign out confirmation" className="absolute inset-0 cursor-default border-0 bg-transparent" disabled={busy} onClick={on_close} type="button" />
      <motion.section animate={{ opacity: 1, scale: 1 }} aria-describedby="sign-out-description" aria-labelledby="sign-out-title" aria-modal="true" className="relative flex w-full max-w-[410px] flex-col overflow-hidden rounded-[14px] border border-settings-border bg-settings-primary text-settings-text-primary shadow-[0_28px_90px_rgba(0,0,0,0.36)] outline-none" exit={{ opacity: 0, scale: __reduced_motion ? 1 : 0.98 }} initial={{ opacity: 0, scale: __reduced_motion ? 1 : 1.04 }} role="dialog" transition={{ duration: __reduced_motion ? 0 : 0.25, ease: [0.22, 1, 0.36, 1] }}>
        <header className="flex shrink-0 items-start justify-between px-[14px] py-[13px]">
          <span className="min-w-0 pr-3">
            <h2 className="m-0 text-[14px] leading-[18px] font-normal tracking-[-0.025em] text-settings-text-primary" id="sign-out-title">Sign out?</h2>
            <p className="mt-1 mb-0 text-[13px] leading-5 text-settings-text-secondary" id="sign-out-description">This ends the local session and detaches the active runtime.</p>
          </span>
          <motion.button aria-label="Close sign out confirmation" className="-mt-1 -mr-1 grid size-8 shrink-0 cursor-pointer place-items-center rounded-full border-0 bg-transparent text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] disabled:cursor-default disabled:opacity-40" disabled={busy} onClick={on_close} ref={__close_ref} type="button" whileHover={{ backgroundColor: "var(--color-settings-primary-hover)", color: "var(--color-settings-text-primary)" }} whileTap={{ scale: __reduced_motion ? 1 : 0.94 }}><RiCloseLine aria-hidden="true" className="size-[18px]" /></motion.button>
        </header>
        <footer className="flex min-h-[58px] shrink-0 items-center justify-end gap-2 px-[14px] py-3">
          <__Button disabled={busy} label="Cancel" on_click={on_close} pill />
          <__Button aria_label="Confirm sign out" disabled={busy} label={busy ? "Signing out" : "Sign out"} on_click={() => void confirm_sign_out()} pill tone="danger" />
        </footer>
      </motion.section>
    </motion.div>

  );

}

function format_bytes(value: number) {

  if (value < 1_024) return `${value} B`;
  if (value < 1_048_576) return `${(value / 1_024).toFixed(1)} KB`;
  return `${(value / 1_048_576).toFixed(1)} MB`;

}

function format_metric(value: number | null | undefined, suffix = "") {

  return value === null || value === undefined || !Number.isFinite(value) ? "Unavailable" : `${value.toFixed(1)}${suffix}`;

}

function scope_label(entry: Pick<config_entry, "profile" | "scope">): string {

  const scope = entry.scope ?? entry.profile;

  return ({

    bundle: "Full Bundle",
    settings: "Settings",
    universal: "Universal External",
    violence_district: "Violence District",

  } as const)[scope];

}

function config_args(entry: config_entry) {

  return entry.version === 3 ? { name: entry.name, scope: entry.scope } : { name: entry.name };

}

function flag_value(value: unknown) {

  if (typeof value === "string") return value;
  if (value === undefined) return "undefined";

  return JSON.stringify(value) ?? String(value);

}

function flag_type(value: unknown) {

  if (value === null) return "null";
  if (Array.isArray(value)) return "array";

  return typeof value;

}

function parse_flag_value(value: string) {

  const trimmed = value.trim();

  if (!trimmed) return "";

  try {

    return JSON.parse(trimmed) as unknown;

  } catch {

    return value;

  }

}

function valid_flag_value(value: unknown) {

  return typeof value === "boolean" || (typeof value === "number" && Number.isInteger(value) && value >= -2_147_483_648 && value <= 4_294_967_295);

}

function valid_flag_name(value: string) {

  return /^(?:D?F(?:Flag|Int|String|Log))[A-Za-z0-9_]+$/.test(value);

}

function sort_flags(values: Record<string, unknown>) {

  return Object.fromEntries(Object.entries(values).sort(([left], [right]) => left.localeCompare(right)));

}

function __FflagsCheck({ checked, label, mixed = false, on_click }: { checked: boolean; label: string; mixed?: boolean; on_click: () => void }) {

  const __reduced_motion = useReducedMotion();
  const __active         = checked || mixed;

  return (

    <motion.button
      aria-checked={mixed ? "mixed" : checked}
      aria-label={label}
      className={`grid size-[17px] cursor-pointer place-items-center rounded-[5px] border opacity-100 outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${__active ? "border-settings-accent-500 bg-settings-accent-500 text-white" : "border-settings-border bg-settings-primary text-transparent"}`}
      onClick={on_click}
      role="checkbox"
      transition={{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
      type="button"
      whileTap={{ scale: __reduced_motion ? 1 : 0.9 }}
    >
      {mixed ? <RiSubtractLine aria-hidden="true" className="size-[13px]" /> : <RiCheckLine aria-hidden="true" className="size-[13px]" />}
    </motion.button>

  );

}

function __FflagsDetailModal({ name, on_close, value }: { name: string; on_close: () => void; value: unknown }) {

  const __close_ref      = useRef<HTMLButtonElement>(null);
  const __reduced_motion = useReducedMotion();

  useEffect(() => {

    function close_on_escape(event: KeyboardEvent) {

      if (event.key !== "Escape") return;

      event.preventDefault();
      on_close();

    }

    __close_ref.current?.focus();
    window.addEventListener("keydown", close_on_escape);

    return () => window.removeEventListener("keydown", close_on_escape);

  }, [on_close]);

  return (

    <motion.div animate={{ opacity: 1 }} className="absolute inset-0 z-[60] grid place-items-center bg-v2-overlay px-5 py-6 font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] backdrop-blur-[6px]" exit={{ opacity: 0 }} initial={{ opacity: 0 }} transition={{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}>
      <motion.button aria-label="Close FFlag details" className="absolute inset-0 cursor-default border-0 bg-transparent" onClick={on_close} type="button" />
      <motion.section animate={{ opacity: 1, scale: 1 }} aria-labelledby="fflags-detail-title" aria-modal="true" className="relative flex w-full max-w-[430px] flex-col overflow-hidden rounded-[14px] border border-settings-border bg-v2-panel text-settings-text-primary shadow-[0_28px_90px_rgba(0,0,0,0.34)] outline-none" exit={{ opacity: 0, scale: __reduced_motion ? 1 : 0.98 }} initial={{ opacity: 0, scale: __reduced_motion ? 1 : 1.04 }} role="dialog" transition={{ duration: __reduced_motion ? 0 : 0.25, ease: [0.22, 1, 0.36, 1] }}>
        <header className="flex min-h-[52px] shrink-0 items-center justify-between px-[14px]">
          <h2 className="m-0 text-[14px] leading-[18px] font-normal tracking-[-0.025em] text-settings-text-primary" id="fflags-detail-title">FFlag details</h2>
          <motion.button aria-label="Close FFlag details" className="grid size-8 cursor-pointer place-items-center rounded-full border-0 bg-transparent text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500" onClick={on_close} ref={__close_ref} type="button" whileHover={{ backgroundColor: "var(--color-settings-primary-hover)", color: "var(--color-settings-text-primary)" }} whileTap={{ scale: __reduced_motion ? 1 : 0.94 }}><RiCloseLine aria-hidden="true" className="size-[18px]" /></motion.button>
        </header>
        <dl className="m-0 grid grid-cols-[58px_minmax(0,1fr)] gap-x-3 gap-y-3 px-[14px] pb-4 text-[13px] leading-5">
          <dt className="text-settings-text-secondary">Name</dt><dd className="m-0 break-words text-settings-text-primary">{name}</dd>
          <dt className="text-settings-text-secondary">Value</dt><dd className="m-0 break-words text-settings-text-primary">{flag_value(value)}</dd>
          <dt className="text-settings-text-secondary">Type</dt><dd className="m-0 text-settings-text-primary">{flag_type(value)}</dd>
        </dl>
        <footer className="flex min-h-[54px] shrink-0 items-center justify-end border-t border-settings-separator px-[14px] py-3">
          <__Button label="Close" on_click={on_close} pill />
        </footer>
      </motion.section>
    </motion.div>

  );

}

function __FflagsEditModal({ name, on_close, on_save, value }: { name: string; on_close: () => void; on_save: (value: unknown) => Promise<boolean>; value: unknown }) {

  const [error, set_error]       = useState<string | null>(null);
  const [input, set_input]       = useState(flag_value(value));
  const __close_ref              = useRef<HTMLButtonElement>(null);
  const __reduced_motion         = useReducedMotion();

  useEffect(() => {

    function close_on_escape(event: KeyboardEvent) {

      if (event.key !== "Escape") return;

      event.preventDefault();
      on_close();

    }

    window.addEventListener("keydown", close_on_escape);

    return () => window.removeEventListener("keydown", close_on_escape);

  }, [on_close]);

  async function save_value() {

    const next = parse_flag_value(input);

    if (!valid_flag_value(next)) {

      set_error("FastFlag values must be booleans or 32-bit integers.");
      return;

    }

    set_error(null);
    await on_save(next);

  }

  return (

    <motion.div animate={{ opacity: 1 }} className="absolute inset-0 z-[60] grid place-items-center bg-v2-overlay px-5 py-6 font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] backdrop-blur-[6px]" exit={{ opacity: 0 }} initial={{ opacity: 0 }} transition={{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}>
      <motion.button aria-label="Close FFlag editor" className="absolute inset-0 cursor-default border-0 bg-transparent" onClick={on_close} type="button" />
      <motion.section animate={{ opacity: 1, scale: 1 }} aria-labelledby="fflags-edit-title" aria-modal="true" className="relative flex w-full max-w-[430px] flex-col overflow-hidden rounded-[14px] border border-settings-border bg-v2-panel text-settings-text-primary shadow-[0_28px_90px_rgba(0,0,0,0.34)] outline-none" exit={{ opacity: 0, scale: __reduced_motion ? 1 : 0.98 }} initial={{ opacity: 0, scale: __reduced_motion ? 1 : 1.04 }} role="dialog" transition={{ duration: __reduced_motion ? 0 : 0.25, ease: [0.22, 1, 0.36, 1] }}>
        <header className="flex min-h-[52px] shrink-0 items-center justify-between px-[14px]">
          <h2 className="m-0 text-[14px] leading-[18px] font-normal tracking-[-0.025em] text-settings-text-primary" id="fflags-edit-title">Edit FFlag</h2>
          <motion.button aria-label="Close FFlag editor" className="grid size-8 cursor-pointer place-items-center rounded-full border-0 bg-transparent text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500" onClick={on_close} ref={__close_ref} type="button" whileHover={{ backgroundColor: "var(--color-settings-primary-hover)", color: "var(--color-settings-text-primary)" }} whileTap={{ scale: __reduced_motion ? 1 : 0.94 }}><RiCloseLine aria-hidden="true" className="size-[18px]" /></motion.button>
        </header>
        <div className="grid grid-cols-[58px_minmax(0,1fr)] items-center gap-x-3 gap-y-3 px-[14px] pb-4 text-[13px] leading-5">
          <span className="text-settings-text-secondary">Name</span><span className="min-w-0 break-words text-settings-text-primary">{name}</span>
          <label className="text-settings-text-secondary" htmlFor="fflags-edit-value">Value</label>
          <input autoFocus autoComplete="off" className="h-9 min-w-0 rounded-[9px] border border-settings-border bg-settings-primary px-3 text-[13px] leading-5 text-settings-text-primary outline-none focus:border-settings-border-hover focus:ring-2 focus:ring-settings-accent-500/20" id="fflags-edit-value" onChange={(event) => set_input(event.target.value)} value={input} />
          {error && <span aria-live="polite" className="col-span-2 text-[12px] leading-4 text-[#ff8d8d]">{error}</span>}
        </div>
        <footer className="flex min-h-[54px] shrink-0 items-center justify-end gap-2 border-t border-settings-separator px-[14px] py-3">
          <__Button label="Cancel" on_click={on_close} pill />
          <__Button label="Save" on_click={() => void save_value()} pill />
        </footer>
      </motion.section>
    </motion.div>

  );

}

function __FflagsCopyModal({ content, count, on_close, on_notify }: fflags_export_modal_props & { on_notify: (notification?: a7omic_notification) => void }) {

  const [copied, set_copied] = useState(false);
  const __close_ref      = useRef<HTMLButtonElement>(null);
  const __reduced_motion = useReducedMotion();

  useEffect(() => {

    function close_on_escape(event: KeyboardEvent) {

      if (event.key !== "Escape") return;

      event.preventDefault();
      on_close();

    }

    __close_ref.current?.focus();
    window.addEventListener("keydown", close_on_escape);

    return () => {

      window.removeEventListener("keydown", close_on_escape);

    };

  }, [on_close]);

  async function copy_json() {

    try {

      await navigator.clipboard.writeText(content);
      set_copied(true);
      on_notify({ description: `${count} configured FFlags copied to your clipboard.`, kind: "success", title: "FFlags copied" });

    } catch {

      on_notify({ description: "Clipboard access failed.", kind: "warning", title: "FFlags export failed" });

    }

  }

  return (

    <motion.div animate={{ opacity: 1 }} className="absolute inset-0 z-[60] grid place-items-center bg-v2-overlay px-5 py-6 font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] backdrop-blur-[6px]" exit={{ opacity: 0 }} initial={{ opacity: 0 }} transition={{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}>
      <motion.button aria-label="Close FFlags export confirmation" className="absolute inset-0 cursor-default border-0 bg-transparent" onClick={on_close} type="button" />
      <motion.section animate={{ opacity: 1, scale: 1 }} aria-describedby="fflags-copy-description" aria-labelledby="fflags-copy-title" aria-modal="true" className="relative flex w-full max-w-[410px] flex-col overflow-hidden rounded-[14px] border border-settings-border bg-v2-panel text-settings-text-primary shadow-[0_28px_90px_rgba(0,0,0,0.34)] outline-none" exit={{ opacity: 0, scale: __reduced_motion ? 1 : 0.98 }} initial={{ opacity: 0, scale: __reduced_motion ? 1 : 1.04 }} role="dialog" transition={{ duration: __reduced_motion ? 0 : 0.25, ease: [0.22, 1, 0.36, 1] }}>
        <header className="flex shrink-0 items-start justify-between px-[14px] py-[13px]">
          <span className="min-w-0 pr-3">
            <h2 className="m-0 text-[14px] leading-[18px] font-normal tracking-[-0.025em] text-settings-text-primary" id="fflags-copy-title">Export FFlags</h2>
            <p className="mt-1 mb-0 text-[13px] leading-5 text-settings-text-secondary" id="fflags-copy-description">Would you like to copy all {count} configured FFlags to your clipboard?</p>
          </span>
          <motion.button aria-label="Close FFlags export confirmation" className="-mt-1 -mr-1 grid size-8 shrink-0 cursor-pointer place-items-center rounded-full border-0 bg-transparent text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500" onClick={on_close} ref={__close_ref} type="button" whileHover={{ backgroundColor: "var(--color-settings-primary-hover)", color: "var(--color-settings-text-primary)" }} whileTap={{ scale: __reduced_motion ? 1 : 0.94 }}><RiCloseLine aria-hidden="true" className="size-[18px]" /></motion.button>
        </header>
        <footer className="flex min-h-[58px] shrink-0 items-center justify-end gap-2 border-t border-settings-separator px-[14px] py-3">
          <__Button label="Cancel" on_click={on_close} pill />
          <__Button animated_text_weight={copied ? "normal" : "inherit"} aria_label={copied ? "Copied to clipboard" : "Copy to clipboard"} icon={copied ? RiCheckboxCircleFill : RiFileCopyLine} label={copied ? "Copied" : "Copy"} on_click={() => { if (!copied) void copy_json(); }} pill press_scale={1.035} text_prefix="Cop" tone={copied ? "success" : "primary"} />
          {copied ? <__FeedbackClock on_complete={() => set_copied(false)} /> : null}
        </footer>
      </motion.section>
    </motion.div>

  );

}

function __FeedbackClock({ on_complete }: { on_complete: () => void }) {

  return <motion.span animate={{ scaleX: 1 }} aria-hidden="true" className="pointer-events-none absolute size-px opacity-0" initial={{ scaleX: 0 }} onAnimationComplete={on_complete} transition={{ duration: 2, ease: "linear" }} />;

}

function __FflagsImportModal({ on_close, on_import }: fflags_import_modal_props) {

  const [error, set_error]           = useState<string | null>(null);
  const [flag_name, set_flag_name]   = useState("");
  const [flag_value_input, set_flag_value_input] = useState("");
  const [json_input, set_json_input] = useState("");
  const [tab, set_tab]               = useState<fflags_export_tab>("single");
  const __close_ref                  = useRef<HTMLButtonElement>(null);
  const __reduced_motion             = useReducedMotion();

  useEffect(() => {

    function close_on_escape(event: KeyboardEvent) {

      if (event.key !== "Escape") return;

      event.preventDefault();
      on_close();

    }

    __close_ref.current?.focus();
    window.addEventListener("keydown", close_on_escape);

    return () => window.removeEventListener("keydown", close_on_escape);

  }, [on_close]);

  function get_import_values() {

    if (tab === "single") {

      const __name = flag_name.trim();
      const __value = parse_flag_value(flag_value_input);

      if (!__name) throw new Error("Enter a FastFlag name.");
      if (!valid_flag_name(__name)) throw new Error("Use a valid FastFlag name such as DFIntS2PhysicsSenderRate.");
      if (!valid_flag_value(__value)) throw new Error("FastFlag values must be booleans or 32-bit integers.");

      return { [__name]: __value };

    }

    if (!json_input.trim()) throw new Error("Paste a FastFlag JSON object.");

    const imported = JSON.parse(json_input) as unknown;

    if (!imported || Array.isArray(imported) || typeof imported !== "object") throw new Error("Import JSON must be an object of FastFlag names and values.");
    for (const [name, value] of Object.entries(imported)) {

      if (!valid_flag_name(name)) throw new Error(`Invalid FastFlag name: ${name}`);
      if (!valid_flag_value(value)) throw new Error(`${name} must use a boolean or 32-bit integer value.`);

    }

    return imported as Record<string, unknown>;

  }

  async function import_values() {

    try {

      set_error(null);
      await on_import(get_import_values());

    } catch (error) {

      set_error(error instanceof Error ? error.message : "Import failed");

    }

  }

  return (

    <motion.div animate={{ opacity: 1 }} className="absolute inset-0 z-[60] grid place-items-center bg-v2-overlay px-5 py-6 font-['Inter_Variable',Inter,ui-sans-serif,system-ui,sans-serif] backdrop-blur-[6px]" exit={{ opacity: 0 }} initial={{ opacity: 0 }} transition={{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}>
      <motion.button aria-label="Close FFlags import" className="absolute inset-0 cursor-default border-0 bg-transparent" onClick={on_close} type="button" />
      <motion.section animate={{ opacity: 1, scale: 1 }} aria-describedby="fflags-export-description" aria-labelledby="fflags-export-title" aria-modal="true" className="relative flex w-full max-w-[482px] flex-col overflow-hidden rounded-[14px] border border-settings-border bg-v2-panel text-settings-text-primary shadow-[0_28px_90px_rgba(0,0,0,0.34)] outline-none" data-v2-frame="fflags-export-modal" exit={{ opacity: 0, scale: __reduced_motion ? 1 : 0.98 }} initial={{ opacity: 0, scale: __reduced_motion ? 1 : 1.04 }} role="dialog" transition={{ duration: __reduced_motion ? 0 : 0.25, ease: [0.22, 1, 0.36, 1] }}>
        <header className="flex min-h-[58px] shrink-0 items-center justify-between px-[14px]">
          <span>
            <h2 className="m-0 text-[14px] leading-[18px] font-normal tracking-[-0.025em] text-settings-text-primary" id="fflags-export-title">Import FFlags</h2>
            <p className="mt-1 mb-0 text-[12px] leading-4 tracking-[-0.015em] text-settings-text-secondary" id="fflags-export-description">Add one flag or merge a JSON object.</p>
          </span>
          <motion.button aria-label="Close FFlags import" className="grid size-8 cursor-pointer place-items-center rounded-full border-0 bg-transparent text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500" onClick={on_close} ref={__close_ref} type="button" whileHover={{ backgroundColor: "var(--color-settings-primary-hover)", color: "var(--color-settings-text-primary)" }} whileTap={{ scale: __reduced_motion ? 1 : 0.94 }}><RiCloseLine aria-hidden="true" className="size-[18px]" /></motion.button>
        </header>
        <div className="mx-[14px] flex h-9 rounded-[10px] bg-settings-primary p-1" role="tablist" aria-label="FFlags import input">
          {(["single", "json"] as const).map((item) => {

            const __active = tab === item;
            const __label  = item === "single" ? "Add Single" : "Import JSON";

            return (

                <motion.button aria-controls={`fflags-export-${item}`} aria-selected={__active} className={`relative flex-1 cursor-pointer rounded-[7px] border-0 bg-transparent text-[12px] leading-4 font-medium outline-none focus-visible:ring-2 focus-visible:ring-settings-accent-500 ${__active ? "text-white" : "text-settings-text-secondary"}`} id={`fflags-export-${item}-tab`} key={item} onClick={() => { set_tab(item); set_error(null); }} role="tab" type="button" whileTap={{ scale: __reduced_motion ? 1 : 0.98 }}>
                  {__active ? <motion.span className="absolute inset-0 rounded-[7px] bg-[#2a2a2a] shadow-[inset_0_1px_rgba(255,255,255,0.04)]" layoutId="fflags-export-active-tab" transition={{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }} /> : null}
                <span className="relative z-10">{__label}</span>
              </motion.button>

            );

          })}
        </div>
        <div className="min-h-[148px] px-[14px] py-4">
          <AnimatePresence initial={false} mode="wait">
            {tab === "single" ? (

              <motion.div animate={{ opacity: 1, y: 0 }} aria-labelledby="fflags-export-single-tab" className="grid grid-cols-[78px_minmax(0,1fr)] items-center gap-x-3 gap-y-3" exit={{ opacity: 0, y: __reduced_motion ? 0 : -4 }} id="fflags-export-single" initial={{ opacity: 0, y: __reduced_motion ? 0 : 4 }} key="single" role="tabpanel" transition={{ duration: __reduced_motion ? 0 : 0.16, ease: "easeOut" }}>
                <label className="text-[13px] leading-5 text-settings-text-primary" htmlFor="fflags-export-name">Name</label>
                <input autoComplete="off" className="h-9 min-w-0 rounded-[9px] border border-settings-border bg-settings-primary px-3 text-[13px] leading-5 text-settings-text-primary outline-none placeholder:text-settings-text-tertiary focus:border-settings-border-hover focus:ring-2 focus:ring-settings-accent-500/20" id="fflags-export-name" onChange={(event) => set_flag_name(event.target.value)} placeholder="DFIntS2PhysicsSenderRate" value={flag_name} />
                <label className="text-[13px] leading-5 text-settings-text-primary" htmlFor="fflags-export-value">Value</label>
                <input autoComplete="off" className="h-9 min-w-0 rounded-[9px] border border-settings-border bg-settings-primary px-3 text-[13px] leading-5 text-settings-text-primary outline-none placeholder:text-settings-text-tertiary focus:border-settings-border-hover focus:ring-2 focus:ring-settings-accent-500/20" id="fflags-export-value" onChange={(event) => set_flag_value_input(event.target.value)} placeholder="15" value={flag_value_input} />
              </motion.div>

            ) : (

              <motion.div animate={{ opacity: 1, y: 0 }} aria-labelledby="fflags-export-json-tab" exit={{ opacity: 0, y: __reduced_motion ? 0 : -4 }} id="fflags-export-json" initial={{ opacity: 0, y: __reduced_motion ? 0 : 4 }} key="json" role="tabpanel" transition={{ duration: __reduced_motion ? 0 : 0.16, ease: "easeOut" }}>
                <label className="sr-only" htmlFor="fflags-export-json-input">FastFlag JSON</label>
                <textarea className="min-h-[116px] w-full resize-none rounded-[9px] border border-settings-border bg-settings-primary px-3 py-2.5 font-sans text-[13px] leading-5 text-settings-text-primary outline-none placeholder:text-settings-text-tertiary focus:border-settings-border-hover focus:ring-2 focus:ring-settings-accent-500/20" id="fflags-export-json-input" onChange={(event) => set_json_input(event.target.value)} placeholder={'{\n  "FFlagDebugDisplayFPS": true\n}'} spellCheck={false} value={json_input} />
              </motion.div>

            )}
          </AnimatePresence>
        </div>
        <footer className="flex min-h-[58px] shrink-0 items-center justify-end gap-2 border-t border-settings-separator px-[14px] py-3">
          {error && <span aria-live="polite" className="mr-auto text-[12px] leading-4 text-[#ff8d8d]">{error}</span>}
          <__Button label="Cancel" on_click={on_close} pill />
          <__Button label="Import" on_click={() => void import_values()} pill tone="primary" />
        </footer>
      </motion.section>
    </motion.div>

  );

}

function __Value({ children }: { children: string }) {

  return <span className="max-w-[300px] truncate text-right text-[13px] leading-[18px] text-settings-text-secondary">{children}</span>;

}

function __Unavailable({ label = "Unavailable" }: { label?: string }) {

  return <span className="text-[13px] leading-[18px] text-settings-text-tertiary">{label}</span>;

}

function use_auth_state() {

  const [state, set_state] = useState<auth_state | null>(() => get_runtime_mode() === "template" ? {

    build_id: "preview",
    device_id: null,
    expires_at_s: null,
    failure_code: null,
    generation: null,
    release_id: null,
    retryable: false,
    session_id: null,
    status: "unavailable",

  } : null);
  const [error, set_error] = useState<string | null>(null);
  const request                    = useRef(0);

  const load = useCallback(async () => {

    const current = ++request.current;

    try {

      const next = await get_auth_state();

      if (current !== request.current) return;
      set_state(next);
      set_error(null);

    } catch (error) {

      if (current !== request.current) return;
      set_error(error_text(error));

    }

  }, []);

  useEffect(() => {

    if (get_runtime_mode() === "template") return;
    let active = true;
    let unlisten: UnlistenFn | null = null;

    function accept(next: auth_state) {

      if (!active) return;

      request.current += 1;
      set_state(next);
      set_error(null);

    }

    void listen_auth_state(accept).then((stop) => {

      if (active) unlisten = stop;
      else stop();

    });
    void load();

    return () => {

      active = false;
      request.current += 1;
      unlisten?.();

    };

  }, [load]);

  return { error, load, state };

}

function use_profile_state(hidden: boolean, auth: auth_state | null) {

  const [state, set_state] = useState<profile_state | null>(() => get_runtime_mode() === "template" ? {

    account_created_at_s: null,
    profile_available: false,
    session_since_s: null,
    identity_available: false,
    license_expires_at_s: null,
    license_available: false,
    discord_avatar_url: null,
    discord_display_name: null,
    discord_id: null,
    discord_username: null,
    license_key: null,
    streak_days: null,

  } : null);
  const [error, set_error] = useState<string | null>(null);
  const [loaded_key, set_loaded_key] = useState<string | null>(null);
  const auth_key                = profile_auth_key(auth);
  const request                 = useRef(0);
  const active                  = auth_key !== null;
  const dev_profile             = is_dev_profile(auth);

  const load = useCallback(async () => {

    const current = ++request.current;
    if (hidden || !active || !auth_key) {

      set_state(null);
      set_loaded_key(null);
      set_error(null);
      return;

    }
    try {

      const next = await invoke_backend<profile_state>("get_profile_state");

      if (dev_profile && next.discord_id && next.discord_id !== __dev_profile.discord_id) {

        throw new Error("The backend returned a different Discord account.");

      }

      if (current !== request.current) return;
      set_state(dev_profile ? next.profile_available && next.discord_id === __dev_profile.discord_id ? {

        ...next,
        discord_display_name: next.discord_display_name || __dev_profile.discord_display_name || null,
        discord_username: next.discord_username || __dev_profile.discord_username,

      } : __dev_profile : next);
      set_loaded_key(auth_key);
      set_error(null);

    } catch (error) {

      if (current !== request.current) return;
      set_state(null);
      set_loaded_key(auth_key);
      set_error(error_text(error));

    }

  }, [active, auth_key, dev_profile, hidden]);

  useEffect(() => {

    if (get_runtime_mode() === "template") return;
    void load();
    return () => {

      request.current += 1;

    };

  }, [load]);

  return { error: active && !hidden && loaded_key === auth_key ? error : null, load, state: active && !hidden && loaded_key === auth_key ? state : null };

}

function use_runtime_performance() {

  const [state, set_state] = useState<runtime_perf | null>(null);
  const [error, set_error] = useState<string | null>(null);

  useEffect(() => {

    if (get_runtime_mode() === "template") return;
    let active = true;
    let unlisten: UnlistenFn | null = null;

    async function load() {

      try {

        const next = await invoke_backend<runtime_perf>("get_runtime_performance");

        if (active) {

          set_state(next);
          set_error(null);

        }

      } catch (error) {

        if (active) set_error(error_text(error));

      }

    }

    void load();
    const poll = window.setInterval(() => void load(), 1_000);
    if (get_runtime_mode() === "native") {

      void listen<runtime_perf>("app://runtime-performance", (event) => {

        if (active) set_state(event.payload);

      }).then((stop) => {

        if (active) unlisten = stop;
        else stop();

      });

    }

    return () => {

      active = false;
      window.clearInterval(poll);
      unlisten?.();

    };

  }, []);

  return { error, state };

}

function use_fastflag_values(revision: number, profile: app_state["selected_game"], custom_values: Record<string, unknown>, excluded_flags: readonly string[]) {

  const [values, set_values] = useState<Record<string, unknown>>(() => get_runtime_mode() === "template" ? __template_fastflags : {});
  const [error, set_error]    = useState<string | null>(null);
  const request_generation   = useRef(0);

  const load = useCallback(async () => {

    const request = ++request_generation.current;
    if (get_runtime_mode() === "template") {

      const next = { ...__template_fastflags, ...custom_values };

      for (const name of excluded_flags) delete next[name];

      set_values(next);
      set_error(null);
      return;

    }
    try {

      const next = {

        ...await invoke_backend<Record<string, unknown>>("get_fastflag_values"),
        ...custom_values,

      };

      for (const name of excluded_flags) delete next[name];

      if (request !== request_generation.current) return;
      set_values(next);
      set_error(null);

    } catch (error) {

      if (request === request_generation.current) set_error(error_text(error));

    }

  }, [custom_values, excluded_flags]);

  useEffect(() => {

    void load();

    return () => { request_generation.current += 1; };

  }, [load, revision, profile]);

  return { error, load, values };

}

/**begin settings pages */
export function __SettingsPages({ config_locked = false, flush_slider, on_config_loaded, on_hotkey_change, on_notify, page, queue_slider, retry, snapshot, update }: settings_pages_props) {

  if (snapshot.loading) return <__Notice description="Reading the authoritative application state." on_close={() => undefined} title="Loading settings" />;
  if (!snapshot.state) return <__Notice description={snapshot.error ?? "The application state is unavailable."} on_close={() => void retry()} title="Settings unavailable" tone="warning" />;

  const props = { flush_slider, on_hotkey_change, queue_slider, state: snapshot.state, update };
  let content;

  if (page === "profile") content = <__ProfilePage security={snapshot.state.settings.application.security} />;
  else if (page === "preferences") content = <__PreferencesOverview application={snapshot.state.settings.application} />;
  else if (page === "preferences_interface") content = <__InterfacePage {...props} />;
  else if (page === "overlay") content = <__UniversalOverlay snapshot={snapshot} update={update} />;
  else if (page === "preferences_behavior") content = <__BehaviorPage {...props} />;
  else if (page === "preferences_keybinds") content = <__KeybindsPage {...props} />;
  else if (page === "configuration") content = <__ConfigurationPage locked={config_locked} on_loaded={on_config_loaded} on_notify={on_notify} />;
  else if (page === "security") content = <__SecurityPage {...props} />;
  else if (page === "performance") content = <__PerformanceOverview />;
  else if (page === "performance_alerts") content = <__PerformanceAlertsPage {...props} />;
  else if (page === "performance_runtime") content = <__PerformanceRuntimePage />;
  else if (page === "client") content = <__ClientPage {...props} />;
  else if (page === "launch") content = <__LaunchPage {...props} />;
  else if (page === "fflags") content = <__FflagsPage on_notify={on_notify} state={snapshot.state} update={update} />;
  else if (page === "notifications") content = <__NotificationsPage on_notify={on_notify} {...props} />;
  else if (page === "designsystem") content = <__DesignSystemPage />;
  else content = <__AboutPage />;

  return (

    <div className={`flex w-full flex-col gap-4 ${page === "profile" ? "h-full" : ""}`}>
      {content}
    </div>

  );

}

function __ProfilePage({ security }: { security: application_settings["security"] }) {

  const __reduced_motion               = Boolean(useReducedMotion());
  const hidden                         = security.streamer_mode || security.hide_account_details;
  const auth                           = use_auth_state();
  const dev_profile                    = is_dev_profile(auth.state);
  const profile                        = use_profile_state(hidden, auth.state);
  const [avatar_failed, set_avatar_failed] = useState(false);
  const avatar_url_ref                 = useRef<string | null>(null);
  const [confirm_open, set_confirm_open] = useState(false);
  const [key_visible, set_key_visible] = useState(false);
  const profile_available              = profile.state?.profile_available === true;
  const identity_available             = !hidden && profile.state?.identity_available === true;
  const display_name                   = hidden ? "Private account" : identity_available ? profile.state?.discord_display_name?.trim() || profile.state?.discord_username?.trim() || "A7OMIC Account" : "A7OMIC Account";
  const username                       = hidden ? "Account details hidden" : identity_available && profile.state?.discord_username?.trim() ? `@${profile.state.discord_username.trim()}` : !profile_available ? "Profile unavailable" : "Discord not linked";
  const avatar_url                     = identity_available ? profile.state?.discord_avatar_url?.trim() || null : null;
  const key                            = hidden ? null : profile.state?.license_key ?? null;
  const key_label                      = key ? (key_visible ? key : "•".repeat(Math.min(key.length, 18))) : "Unavailable";
  const __details                      = [

    { icon: "people-id-card", label: "Discord ID", value: hidden ? "Hidden" : identity_available ? profile.state?.discord_id?.trim() || "Unavailable" : !profile_available ? "Unavailable" : "Not linked" },
    { icon: "calendar-clock", label: "Session since", value: hidden ? "Hidden" : format_profile_date(profile.state?.session_since_s ?? null) },
    { icon: "hourglass", label: "Session expires", value: hidden ? "Hidden" : dev_profile ? "No lease in bypass" : format_profile_date(auth.state?.expires_at_s ?? null) },
    { icon: "hourglass", label: "License expires", value: hidden ? "Hidden" : !profile_available ? "Unavailable" : profile.state?.license_expires_at_s === null ? "Lifetime" : format_profile_date(profile.state?.license_expires_at_s) },
    { icon: "calendar-clock", label: "Account created", value: hidden ? "Hidden" : !profile_available ? "Unavailable" : format_profile_date(profile.state?.account_created_at_s) },
    { icon: "fire-1", label: "Streak", value: hidden ? "Hidden" : format_streak(profile.state?.streak_days) },
    { icon: "shield-check", label: "Status", value: dev_profile ? "Development bypass" : format_profile_status(auth.state?.status) },

  ] as const;
  const __modal_root                    = document.querySelector<HTMLElement>('[data-v2-frame="settings-sections"]') ?? document.body;

  useEffect(() => {

    if (key_visible) set_key_visible(false);

  }, [hidden, profile.state?.license_key]);

  useEffect(() => {

    if (avatar_url_ref.current === avatar_url) return;
    avatar_url_ref.current = avatar_url;
    set_avatar_failed(false);

  }, [avatar_url]);

  async function sign_out() {

    await sign_out_auth();
    await auth.load();

  }

  return (

    <div className="flex h-full flex-col gap-4">
      {auth.error ? <__Notice description={auth.error} on_close={() => void auth.load()} title="Authentication state unavailable" tone="warning" /> : null}
      {profile.error ? <__Notice description={profile.error} on_close={() => void profile.load()} title="Profile state unavailable" tone="warning" /> : null}
      <motion.section
        animate={{ opacity: 1, y: 0 }}
        aria-label="Account profile"
        className="flex h-full w-full flex-col"
        initial={{ opacity: 0, y: __reduced_motion ? 0 : 8 }}
        transition={{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}
      >
        <div className="flex flex-col items-center pt-1">
          <div className="size-[92px] overflow-hidden rounded-full border border-settings-border bg-settings-secondary p-[3px] shadow-[0_14px_32px_rgba(0,0,0,0.18)]">
            <div className="grid size-full place-items-center overflow-hidden rounded-full bg-[#202225] text-white/82">
              {avatar_url && !avatar_failed ? (

                <img alt={`${display_name} avatar`} className="size-full object-cover" onError={() => set_avatar_failed(true)} src={avatar_url} />

              ) : (

                <span aria-label={`${display_name} default avatar`} className="grid size-full place-items-center text-settings-text-tertiary" role="img">
                  <__CentralIcon class_name="size-10" icon_name="user" tint />
                </span>

              )}
            </div>
          </div>
          <p className="mt-[10px] mb-0 max-w-full truncate text-[24px] leading-[30px] font-medium tracking-[-0.035em] text-settings-text-primary">{display_name}</p>
          <p className="mt-0.5 mb-0 max-w-full truncate text-[13px] leading-[17px] font-normal text-settings-text-secondary">{username}</p>
          {!hidden && dev_profile ? <p className="mt-2 max-w-[360px] text-center text-[12px] text-settings-text-secondary">{profile_available ? "Development bypass. Account data loaded from the backend." : "Development bypass. Waiting for account data from the backend."}</p> : null}
          {!hidden && !dev_profile && !profile_available ? <p className="mt-2 max-w-[360px] text-center text-[12px] text-settings-text-secondary">Verified profile metadata is unavailable. Session expiry is not your license expiry.</p> : null}
          {!hidden && profile_available && !identity_available ? <p className="mt-2 max-w-[360px] text-center text-[12px] text-settings-text-secondary">Discord identity is not linked. Session expiry is not your license expiry.</p> : null}
        </div>

        <div className="mt-[12px] grid gap-[2px]" data-profile-fields>
          {__details.map((detail, index) => (

            <div className={`flex h-[48px] items-center gap-2.5 bg-settings-secondary px-3.5 text-[12px] leading-none ${get_profile_stack_shape(index, __details.length)}`} data-profile-field={detail.label} key={detail.label}>
              <span className="grid shrink-0 place-items-center text-settings-text-tertiary">
                <__CentralIcon class_name="size-[18px]" icon_name={detail.icon} tint />
              </span>
              <span className="shrink-0 font-normal text-settings-text-secondary">{detail.label}</span>
              <span className="ml-auto min-w-0 truncate text-right font-medium text-settings-text-primary" title={detail.value}>{detail.value}</span>
            </div>

          ))}
        </div>

        <div className="mt-[12px]">
          <p className="mb-[7px] text-[11px] leading-none font-normal text-settings-text-secondary">Actions</p>
          <div className="grid gap-[2px]" data-profile-actions>
            <div className="flex h-[50px] items-center gap-2.5 rounded-t-[18px] rounded-b-[8px] bg-settings-secondary px-3.5">
              <span className="text-settings-text-tertiary"><__CentralIcon class_name="size-[17px]" icon_name="key-3" tint /></span>
              <span className="text-[12px] font-normal text-settings-text-primary">License Key</span>
              <span className="ml-auto max-w-[160px] truncate text-right text-[12px] font-medium text-settings-text-secondary" title={key_visible && key ? key : undefined}>{key_label}</span>
              <motion.button
                aria-label={key_visible ? "Hide key" : "Show key"}
                className="grid size-7 shrink-0 cursor-pointer place-items-center border-0 bg-transparent p-0 text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#4e8cff] disabled:cursor-default disabled:opacity-[0.35]"
                disabled={!key}
                onClick={() => set_key_visible((current) => !current)}
                transition={{ duration: __reduced_motion ? 0 : 0.14, ease: "easeOut" }}
                type="button"
                whileHover={{ color: "var(--color-settings-text-primary)" }}
                whileTap={{ scale: __reduced_motion ? 1 : 0.92 }}
              >
                <__CentralIcon class_name="size-4" icon_name={key_visible ? "eye-closed" : "eye-open"} tint />
              </motion.button>
            </div>
            <motion.button
              aria-label="Sign out"
              className="flex h-[50px] w-full cursor-pointer items-center gap-2.5 rounded-t-[8px] rounded-b-[18px] border-0 bg-settings-secondary px-3.5 text-left outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#4e8cff]"
              onClick={() => set_confirm_open(true)}
              transition={{ duration: __reduced_motion ? 0 : 0.14, ease: "easeOut" }}
              type="button"
              whileHover={{ backgroundColor: "var(--color-settings-secondary-hover)" }}
              whileTap={{ scale: __reduced_motion ? 1 : 0.99 }}
            >
              <span className="text-settings-text-tertiary"><__CentralIcon class_name="size-[17px]" icon_name="door" tint /></span>
              <span className="text-[12px] font-normal text-settings-text-primary">Sign out</span>
              <span className="ml-auto text-[12px] font-medium text-[#e77777]">End session</span>
              <span className="text-[#e77777]/65"><__CentralIcon class_name="size-[15px]" icon_name="arrow-right" tint /></span>
            </motion.button>
          </div>
        </div>
        <div className="mt-[12px]">
          <p className="mb-[7px] text-[11px] leading-none font-normal text-settings-text-secondary">A7OMIC</p>
          <motion.a
            aria-label="Join A7OMIC Discord"
            className="flex h-[50px] w-full items-center gap-2.5 rounded-[18px] bg-settings-secondary px-3.5 text-left no-underline outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#4e8cff]"
            href="https://discord.gg/getsades"
            rel="noopener noreferrer"
            target="_blank"
            transition={{ duration: __reduced_motion ? 0 : 0.14, ease: "easeOut" }}
            whileHover={{ backgroundColor: "var(--color-settings-secondary-hover)" }}
            whileTap={{ scale: __reduced_motion ? 1 : 0.99 }}
          >
            <span className="text-settings-text-tertiary"><__CentralIcon class_name="size-[17px]" icon_name="discord" tint /></span>
            <span className="text-[12px] font-normal text-settings-text-primary">Join Discord</span>
            <span className="ml-auto text-[12px] font-medium text-settings-text-secondary">Join</span>
            <span className="text-settings-text-tertiary"><__CentralIcon class_name="size-[15px]" icon_name="arrow-out-of-box" tint /></span>
          </motion.a>
        </div>
        <footer className="mt-auto pt-8 pb-5 text-[11px] leading-[16px] font-normal text-settings-text-tertiary" aria-label="Profile credits">
          <p className="m-0">© 2026 A7OMIC — Backed by 7Conductor</p>
          <p className="mt-0.5 mb-0">UI Made by Tibo</p>
        </footer>
      </motion.section>
      {createPortal(

        <AnimatePresence>{confirm_open && <__SignOutModal on_close={() => set_confirm_open(false)} on_confirm={sign_out} />}</AnimatePresence>,
        __modal_root,

      )}
    </div>

  );

}

function __PreferencesOverview({ application }: { application: application_settings }) {

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup description="Current values from the application settings snapshot." label="Overview">
        <__Card>
          <__Row label="Interface motion"><__Value>{application.preferences.interface.motion ? "Enabled" : "Reduced"}</__Value></__Row>
          <__Row label="Interface scale"><__Value>{`${Math.round(application.preferences.interface.scale * 100)}%`}</__Value></__Row>
          <__Row label="Auto reconnect"><__Value>{application.preferences.behavior.auto_reconnect ? "Enabled" : "Disabled"}</__Value></__Row>
          <__Row label="Menu key"><__Value>{application.preferences.keybinds.menu_key_enabled ? "Enabled" : "Disabled"}</__Value></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

type application_page_props = {

  flush_slider: () => Promise<void>;
  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  queue_slider: (patch: settings_patch) => void;
  state: app_state;
  update: settings_store["update"];

};

function __InterfacePage({ on_hotkey_change, queue_slider, state, update }: application_page_props) {

  const value    = state.settings.application.preferences.interface;
  const keybinds = state.settings.application.preferences.keybinds;
  const set_interface = (patch: Partial<typeof value>) => void update({ application: { preferences: { interface: patch } } });
  const set_keybinds  = (patch: Partial<typeof keybinds>) => void update({ application: { preferences: { keybinds: patch } } });

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup description="Appearance changes apply across every V2 surface after saving." label="Appearance">
        <__Card>
          <__Row description="Switch every V2 surface between light and dark colors" label="Theme"><__Select label="Theme" on_change={(theme) => set_interface({ theme: theme === "Light" ? "light" : "dark" })} options={["Light", "Dark"]} value={value.theme === "light" ? "Light" : "Dark"} /></__Row>
          <__Row label="Interface scale"><__Slider label="Interface scale" max={1.25} min={0.75} on_change={(scale) => queue_slider({ application: { preferences: { interface: { scale } } } })} step={0.05} suffix="x" value={value.scale} /></__Row>
          <__Row label="Interface opacity"><__Slider label="Interface opacity" max={100} min={35} on_change={(menu_opacity) => queue_slider({ application: { preferences: { interface: { menu_opacity } } } })} suffix="%" value={value.menu_opacity} /></__Row>
          <__Row description="Reduce movement while keeping state changes immediate" label="Motion"><__Select label="Motion" on_change={(motion) => set_interface({ motion: motion === "Full" })} options={["Full", "Reduced"]} value={value.motion ? "Full" : "Reduced"} /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Window">
        <__Card>
          <__Row description="Keep A7OMIC above the Roblox window" label="Always on top"><__Toggle checked={value.always_on_top} label="Always on top" on_change={(always_on_top) => set_interface({ always_on_top })} /></__Row>
          <__Row description="Dim the game while the menu is open" label="Background dimming"><__Toggle checked={value.background_dimming} label="Background dimming" on_change={(background_dimming) => set_interface({ background_dimming })} /></__Row>
          <__Row label="Dimming strength"><__Slider disabled={!value.background_dimming} label="Dimming strength" on_change={(dimming_strength) => queue_slider({ application: { preferences: { interface: { dimming_strength } } } })} suffix="%" value={value.dimming_strength} /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup description="Click a key field, then press the replacement key." label="Shortcuts">
        <__Card>
          <__Row label="Menu key">
            <div aria-label="Menu key controls" className="flex items-center justify-end gap-2">
              <__Notify checked={keybinds.menu_key_notify} label="Menu key notification" on_change={(menu_key_notify) => set_keybinds({ menu_key_notify })} />
              <__Select label="Menu key activation" on_change={(next) => set_keybinds({ menu_key_mode: next.toLowerCase() as "hold" | "toggle" })} options={["Toggle", "Hold"]} value={keybinds.menu_key_mode === "hold" ? "Hold" : "Toggle"} />
              <__Keybind disabled={!keybinds.menu_key_enabled} label="Menu key" on_change={(menu_keybind) => on_hotkey_change ? on_hotkey_change("menu", menu_keybind) : set_keybinds({ menu_keybind })} value={keybinds.menu_keybind} />
              <__Toggle checked={keybinds.menu_key_enabled} label="Menu key enabled" on_change={(menu_key_enabled) => set_keybinds({ menu_key_enabled })} />
            </div>
          </__Row>
          <__Row label="Panic key">
            <div aria-label="Panic key controls" className="flex items-center justify-end gap-2">
              <__Notify checked={keybinds.panic_key_notify} label="Panic key notification" on_change={(panic_key_notify) => set_keybinds({ panic_key_notify })} />
              <__Keybind disabled={!keybinds.panic_key_enabled} label="Panic key" on_change={(panic_keybind) => on_hotkey_change ? on_hotkey_change("panic", panic_keybind) : set_keybinds({ panic_keybind })} value={keybinds.panic_keybind} />
              <__Toggle checked={keybinds.panic_key_enabled} label="Panic key enabled" on_change={(panic_key_enabled) => set_keybinds({ panic_key_enabled })} />
            </div>
          </__Row>
          <__Row description="Enable the active menu and panic shortcuts" label="Global shortcuts"><__Toggle checked={keybinds.global_shortcuts} label="Global shortcuts" on_change={(global_shortcuts) => set_keybinds({ global_shortcuts })} /></__Row>
          <__Row description="Allow menu shortcuts while an input is focused" label="Allow while typing"><__Toggle checked={keybinds.allow_while_typing} label="Allow while typing" on_change={(allow_while_typing) => set_keybinds({ allow_while_typing })} /></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __BehaviorPage({ state, update }: application_page_props) {

  const value = state.settings.application.preferences.behavior;
  const set = (patch: Partial<typeof value>) => void update({ application: { preferences: { behavior: patch } } });

  return (

    <__SettingsGroup description="Runtime behavior stays separate from game profile selection." label="Behavior">
      <__Card>
        <__Row label="Fast loading"><__Toggle checked={value.fast_loading} label="Fast loading" on_change={(fast_loading) => set({ fast_loading })} /></__Row>
        <__Row description="Reconnect when the active Roblox target disappears; does not select a game profile" label="Auto reconnect"><__Toggle checked={value.auto_reconnect} label="Auto reconnect" on_change={(auto_reconnect) => set({ auto_reconnect })} /></__Row>
        <__Row label="Auto-detect Roblox"><__Toggle checked={value.auto_detect_roblox} label="Auto-detect Roblox" on_change={(auto_detect_roblox) => set({ auto_detect_roblox })} /></__Row>
        <__Row label="Display FPS"><__Toggle checked={value.display_fps} label="Display FPS" on_change={(display_fps) => set({ display_fps })} /></__Row>
        <__Row label="Display ping"><__Toggle checked={value.display_ping} label="Display ping" on_change={(display_ping) => set({ display_ping })} /></__Row>
        <__Row label="Staff detection"><__Toggle checked={value.staff_detection} label="Staff detection" on_change={(staff_detection) => set({ staff_detection })} /></__Row>
        <__Row label="Hotkey overlay"><__Toggle checked={value.hotkey_overlay_visible} label="Hotkey overlay" on_change={(hotkey_overlay_visible) => set({ hotkey_overlay_visible })} /></__Row>
      </__Card>
    </__SettingsGroup>

  );

}

function __KeybindsPage({ on_hotkey_change, state, update }: application_page_props) {

  const value = state.settings.application.preferences.keybinds;
  const set = (patch: Partial<typeof value>) => void update({ application: { preferences: { keybinds: patch } } });

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup description="The backend rejects duplicate non-zero shortcuts." label="Global shortcuts">
        <__Card>
          <__Row description="No native shortcut consumer is active for this action" label="Open External"><__Unavailable /></__Row>
          <__Row description="No native shortcut consumer is active for this action" label="Toggle Home"><__Unavailable /></__Row>
          <__Row description="No native shortcut consumer is active for this action" label="Streamer mode"><__Unavailable /></__Row>
          <__Row description="Use the real Rescan button until a shortcut consumer is added" label="Rescan Roblox"><__Unavailable /></__Row>
          <__Row description="No transactional shortcut consumer is active yet" label="Apply active config"><__Unavailable /></__Row>
          <__Row description="No Roblox launcher command is active yet" label="Quick launch"><__Unavailable /></__Row>
          <__Row label="Menu key">
            <div aria-label="Menu key controls" className="flex items-center justify-end gap-2">
              <__Notify checked={value.menu_key_notify} label="Menu key notification" on_change={(menu_key_notify) => set({ menu_key_notify })} />
              <__Select label="Menu key activation" on_change={(next) => set({ menu_key_mode: next.toLowerCase() as "hold" | "toggle" })} options={["Toggle", "Hold"]} value={value.menu_key_mode === "hold" ? "Hold" : "Toggle"} />
              <__Keybind disabled={!value.menu_key_enabled} label="Menu key" on_change={(menu_keybind) => on_hotkey_change ? on_hotkey_change("menu", menu_keybind) : set({ menu_keybind })} value={value.menu_keybind} />
              <__Toggle checked={value.menu_key_enabled} label="Menu key enabled" on_change={(menu_key_enabled) => set({ menu_key_enabled })} />
            </div>
          </__Row>
          <__Row label="Panic key">
            <div aria-label="Panic key controls" className="flex items-center justify-end gap-2">
              <__Notify checked={value.panic_key_notify} label="Panic key notification" on_change={(panic_key_notify) => set({ panic_key_notify })} />
              <__Keybind disabled={!value.panic_key_enabled} label="Panic key" on_change={(panic_keybind) => on_hotkey_change ? on_hotkey_change("panic", panic_keybind) : set({ panic_keybind })} value={value.panic_keybind} />
              <__Toggle checked={value.panic_key_enabled} label="Panic key enabled" on_change={(panic_key_enabled) => set({ panic_key_enabled })} />
            </div>
          </__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Shortcut policy">
        <__Card>
          <__Row description="Allow the menu key to open the shell while editing inputs" label="Allow while typing"><__Toggle checked={value.allow_while_typing} label="Allow while typing" on_change={(allow_while_typing) => set({ allow_while_typing })} /></__Row>
          <__Row description="Enable the active menu and panic shortcuts" label="Global shortcuts"><__Toggle checked={value.global_shortcuts} label="Global shortcuts" on_change={(global_shortcuts) => set({ global_shortcuts })} /></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __SecurityPage({ state, update }: application_page_props) {

  const value = state.settings.application.security;
  const [private_error, set_private_error] = useState<string | null>(null);
  const set = (patch: Partial<typeof value>) => void update({ application: { security: patch } });

  async function clear_private_data() {

    if (!window.confirm("Clear the DPAPI saved login and local diagnostics files? Settings and saved configs will be kept.")) return;
    try {

      await invoke_backend("clear_private_data");
      set_private_error(null);

    } catch (error) {

      set_private_error(error_text(error));

    }

  }

  return (

    <div className="flex flex-col gap-6">
      {private_error ? <__Notice description={private_error} on_close={() => set_private_error(null)} title="Private data could not be cleared" tone="warning" /> : null}
      <__SettingsGroup description="Native overlay and notification protection is reported separately. The V2 control panel stays visible to capture." label="Capture protection">
        <__Card>
          <__Row description="Requests native capture affinity for supported surfaces" label="Streamproof"><__Toggle checked={value.stream_proof} label="Streamproof" on_change={(stream_proof) => set({ stream_proof })} /></__Row>
          {(["menu", "overlay", "notifications"] as const).map((surface) => {

            const status = state.streamproof?.[surface];
            const text = !status ? "Waiting for native status" : status.error ?? (status.applied ? (status.requested ? "Capture protection applied" : "Capture protection off") : "Not applied");

            return <__Row key={surface} label={`${surface.charAt(0).toUpperCase()}${surface.slice(1)} capture`}><span className="max-w-72 text-right text-[13px] text-settings-text-secondary">{text}</span></__Row>;

          })}
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup description="Stealth mode only hides the diagnostic console. It does not hide process identity or traffic." label="Stealth">
        <__Card>
          <__Row label="Stealth mode"><__Toggle checked={value.stealth_mode} label="Stealth mode" on_change={(stealth_mode) => set({ stealth_mode })} /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Privacy">
        <__Card>
          <__Row label="Streamer mode"><__Toggle checked={value.streamer_mode} label="Streamer mode" on_change={(streamer_mode) => set({ streamer_mode })} /></__Row>
          <__Row label="Hide account details"><__Toggle checked={value.hide_account_details} label="Hide account details" on_change={(hide_account_details) => set({ hide_account_details })} /></__Row>
          <__Row label="Hide player identity"><__Toggle checked={value.hide_player_identity} label="Hide player identity" on_change={(hide_player_identity) => set({ hide_player_identity })} /></__Row>
          <__Row label="Hide server details"><__Toggle checked={value.hide_server_details} label="Hide server details" on_change={(hide_server_details) => set({ hide_server_details })} /></__Row>
          <__Row description="Block copying player identity and debug information" label="Clipboard protection"><__Toggle checked={value.clipboard_protection} label="Clipboard protection" on_change={(clipboard_protection) => set({ clipboard_protection })} /></__Row>
          <__Row description="Remove names, IDs, addresses and paths from copied debug information" label="Redact diagnostics"><__Toggle checked={value.redact_diagnostics} label="Redact diagnostics" on_change={(redact_diagnostics) => set({ redact_diagnostics })} /></__Row>
          <__Row description="Sensitive previews remain disabled while streamer mode is active" label="Sensitive notification previews"><__Toggle checked={value.sensitive_notification_previews} label="Sensitive notification previews" on_change={(sensitive_notification_previews) => set({ sensitive_notification_previews })} /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Private local data">
        <__Card>
          <__Row description="Removes the DPAPI saved login and local diagnostics files. Settings and configs are kept." label="Clear private data"><__Button label="Clear" on_click={() => void clear_private_data()} tone="danger" /></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __PerformanceOverview() {

  const perf = use_runtime_performance();
  const value = perf.state;

  return (

    <div className="flex flex-col gap-6">
      {perf.error ? <__Notice description={perf.error} on_close={() => undefined} title="Runtime telemetry unavailable" tone="warning" /> : null}
      <__SettingsGroup description="Latest low-frequency runtime snapshot. Missing values are never synthesized." label="Overview">
        <__Card>
          <__Row label="Roblox FPS"><__Value>{format_metric(value?.roblox_fps, " FPS")}</__Value></__Row>
          <__Row label="Ping"><__Value>{format_metric(value?.ping_ms, " ms")}</__Value></__Row>
          <__Row label="Refresh rate"><__Value>{format_metric(value?.refresh_hz, " Hz")}</__Value></__Row>
          <__Row label="Present FPS"><__Value>{format_metric(value?.present_fps, " FPS")}</__Value></__Row>
          <__Row label="Dropped frames"><__Value>{value ? String(value.dropped_frames) : "Unavailable"}</__Value></__Row>
          <__Row label="Coalesced events"><__Value>{value ? String(value.coalesced_events) : "Unavailable"}</__Value></__Row>
          <__Row label="Viewport age"><__Value>{format_metric(value?.viewport_age_ms, " ms")}</__Value></__Row>
          <__Row label="World age"><__Value>{format_metric(value?.world_age_ms, " ms")}</__Value></__Row>
          <__Row label="Output intent age"><__Value>{format_metric(value?.output_intent_age_ms, " ms")}</__Value></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="System telemetry">
        <__Card>
          <__Row label="System CPU"><__Value>{value?.system_cpu?.available ? format_metric(value.system_cpu.value, "%") : "Unavailable"}</__Value></__Row>
          <__Row label="A7OMIC CPU"><__Value>{value?.process_cpu?.available ? format_metric(value.process_cpu.value, "%") : "Unavailable"}</__Value></__Row>
          <__Row label="Roblox CPU"><__Value>{value?.roblox_cpu?.available ? format_metric(value.roblox_cpu.value, "%") : "Unavailable"}</__Value></__Row>
          <__Row label="RAM"><__Value>{value?.ram?.available ? format_metric(value.ram.value, "%") : "Unavailable"}</__Value></__Row>
          <__Row label="Process memory"><__Value>{value?.process_memory_mb?.available ? format_metric(value.process_memory_mb.value, " MB") : "Unavailable"}</__Value></__Row>
          <__Row label="GPU"><__Value>{value?.gpu?.available ? format_metric(value.gpu.value, "%") : "Unavailable"}</__Value></__Row>
          <__Row label="GPU memory"><__Value>{value?.gpu_memory_mb?.available ? format_metric(value.gpu_memory_mb.value, " MB") : "Unavailable"}</__Value></__Row>
          <__Row label="GPU temperature"><__Value>{value?.temperature_c?.available ? format_metric(value.temperature_c.value, " °C") : "Unavailable"}</__Value></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __PerformanceAlertsPage({ flush_slider, queue_slider, state, update }: application_page_props) {

  const value = state.settings.application.performance;

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup description="A condition must persist across the configured sample count before it can notify." label="Alert engine">
        <__Card>
          <__Row label="Sampling interval"><__Select label={`${value.sample_interval_ms} ms`} on_change={(next) => void update({ application: { performance: { sample_interval_ms: Number(next.split(" ")[0]) } } })} options={["500 ms", "1000 ms", "2000 ms"]} value={`${value.sample_interval_ms} ms`} /></__Row>
          <__Row label="Sustained samples"><__Select label={`${value.sustained_samples} samples`} on_change={(next) => void update({ application: { performance: { sustained_samples: Number(next.split(" ")[0]) } } })} options={["2 samples", "3 samples", "4 samples", "5 samples"]} value={`${value.sustained_samples} samples`} /></__Row>
          <__Row label="Cooldown"><__Select label={`${value.cooldown_seconds} seconds`} on_change={(next) => void update({ application: { performance: { cooldown_seconds: Number(next.split(" ")[0]) } } })} options={["15 seconds", "30 seconds", "60 seconds", "120 seconds"]} value={`${value.cooldown_seconds} seconds`} /></__Row>
          <__Row label="Recovery notifications"><__Toggle checked={value.recovery_notifications} label="Recovery notifications" on_change={(recovery_notifications) => void update({ application: { performance: { recovery_notifications } } })} /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup description="Warning must remain lower than critical. FPS ratios invert because lower is worse." label="Thresholds">
        <__Card>
          {([

            ["CPU warning", "cpu_warning", value.cpu_warning, "%", 1, 99],
            ["CPU critical", "cpu_critical", value.cpu_critical, "%", 2, 100],
            ["RAM warning", "ram_warning", value.ram_warning, "%", 1, 99],
            ["RAM critical", "ram_critical", value.ram_critical, "%", 2, 100],
            ["Ping warning", "ping_warning_ms", value.ping_warning_ms, " ms", 10, 1000],
            ["Ping critical", "ping_critical_ms", value.ping_critical_ms, " ms", 20, 2000],

          ] as const).map(([label, key, current, suffix, min, max]) => (

            <__Row key={key} label={label}><div onBlur={() => void flush_slider()} onPointerUp={() => void flush_slider()}><__Slider label={label} max={max} min={min} on_change={(next) => queue_slider({ application: { performance: { [key]: next } } })} suffix={suffix} value={current} /></div></__Row>

          ))}
          <__Row label="FPS warning"><__Value>{`Below ${Math.round(value.fps_warning_ratio * 100)}% of refresh`}</__Value></__Row>
          <__Row label="FPS critical"><__Value>{`Below ${Math.round(value.fps_critical_ratio * 100)}% of refresh`}</__Value></__Row>
          <__Row label="Present warning"><__Value>{`Below ${Math.round(value.present_warning_ratio * 100)}% of refresh`}</__Value></__Row>
          <__Row label="Present critical"><__Value>{`Below ${Math.round(value.present_critical_ratio * 100)}% of refresh`}</__Value></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __PerformanceRuntimePage() {

  const perf = use_runtime_performance();
  const value = perf.state;
  const lanes = [

    ["Control", value?.control ?? __empty_lane],
    ["Render", value?.render ?? __empty_lane],
    ["GPU frame", value?.present_render ?? __empty_lane],
    ["Maintenance", value?.maintenance ?? __empty_lane],
    ["Present interval", value?.present_interval ?? __empty_lane],

  ] as const;

  return (

    <div className="flex flex-col gap-6">
      {lanes.map(([label, lane]) => (

        <__SettingsGroup key={label} label={label}>
          <__Card>
            <__Row label="p50"><__Value>{lane.samples ? `${lane.p50_us} µs` : "Unavailable"}</__Value></__Row>
            <__Row label="p95"><__Value>{lane.samples ? `${lane.p95_us} µs` : "Unavailable"}</__Value></__Row>
            <__Row label="p99"><__Value>{lane.samples ? `${lane.p99_us} µs` : "Unavailable"}</__Value></__Row>
            <__Row label="Deadline misses"><__Value>{lane.samples ? String(lane.deadline_misses) : "Unavailable"}</__Value></__Row>
          </__Card>
        </__SettingsGroup>

      ))}
      <__SettingsGroup label="Trace">
        <__Card>
          <__Row label="Runtime trace"><__Value>{value?.trace_enabled ? `${value.trace_events_buffered} buffered` : "Unavailable"}</__Value></__Row>
        </__Card>
      </__SettingsGroup>
      <__ParryTrace status={value?.auto_parry_trace} />
    </div>

  );

}

function __ClientPage({ state, update }: application_page_props) {

  const [rescanning, set_rescanning] = useState(false);
  const [error, set_error] = useState<string | null>(null);
  const value = state.settings.application.client;
  const set = (patch: Partial<typeof value>) => void update({ application: { client: patch } });

  async function rescan() {

    if (rescanning) return;
    set_rescanning(true);
    set_error(null);
    try {

      await invoke_backend("rescan_game");

    } catch (error) {

      set_error(error_text(error));

    } finally {

      set_rescanning(false);

    }

  }

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup label="Discovery">
        <__Card>
          <__Row label="Auto-detect Roblox"><__Toggle checked={value.auto_detect} label="Auto-detect Roblox" on_change={(auto_detect) => set({ auto_detect })} /></__Row>
          <__Row label="Watch Roblox process"><__Toggle checked={value.watch_process} label="Watch Roblox process" on_change={(watch_process) => set({ watch_process })} /></__Row>
          <__Row description="Ask the backend watcher to rescan without restarting Roblox" label="Rescan"><__Button disabled={rescanning || get_runtime_mode() === "template"} icon={RiRefreshLine} label={rescanning ? "Rescanning" : "Rescan"} on_click={() => void rescan()} /></__Row>
        </__Card>
        {error ? <__Notice description={error} on_close={() => set_error(null)} title="Rescan failed" tone="warning" /> : null}
      </__SettingsGroup>
    </div>

  );

}

function __LaunchPage({ state, update }: application_page_props) {

  const value = state.settings.application.launch;
  const set = (patch: Partial<typeof value>) => void update({ application: { launch: patch } });

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup description="The watcher exists only while A7OMIC is running and never registers Windows startup." label="Launch behavior">
        <__Card>
          <__Row description="A7OMIC currently watches an existing Roblox process; it does not launch Roblox" label="Launch mode"><__Unavailable /></__Row>
          <__Row description="Per-scope auto-load is applied at A7OMIC startup; no Roblox launch command exists" label="Apply active config before launch"><__Unavailable /></__Row>
          <__Row description="No Roblox launch lifecycle command is active" label="Minimize after launch"><__Unavailable /></__Row>
          <__Row description="No server restore consumer is active" label="Restore last server"><__Unavailable /></__Row>
          <__Row description="No OS join-link registration is installed" label="Default join-link handler"><__Unavailable /></__Row>
          <__Row description="Attach only after exact target identity succeeds" label="Auto-attach"><__Toggle checked={value.auto_attach} label="Auto-attach" on_change={(auto_attach) => set({ auto_attach })} /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Watcher">
        <__Card>
          <__Row label="Status"><__Value>{value.auto_attach ? state.connection : "Disabled"}</__Value></__Row>
          <__Row label="Last detection"><__Value>{state.target_pid ? `PID ${state.target_pid}` : state.profile_error ?? "No verified target"}</__Value></__Row>
          <__Row description="Game profile selection remains a separate explicit runtime action" label="Automatic profile selection"><__Value>Disabled</__Value></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __FflagsPage({ on_notify, state, update }: { on_notify: (notification?: a7omic_notification) => void; state: app_state; update: settings_store["update"] }) {

  const [detail_flag, set_detail_flag]     = useState<readonly [string, unknown] | null>(null);
  const [edit_flag, set_edit_flag]         = useState<readonly [string, unknown] | null>(null);
  const [bulk_copied, set_bulk_copied]     = useState(false);
  const [export_open, set_export_open]     = useState(false);
  const [import_open, set_import_open]     = useState(false);
  const [selected_flags, set_selected_flags] = useState<ReadonlySet<string>>(() => new Set());
  const fastflag_settings                   = state.settings.universal.fastflags;
  const resolved                            = use_fastflag_values(state.settings_revision, state.selected_game, fastflag_settings.custom_values, fastflag_settings.excluded_flags);
  const flags                               = resolved.values;
  const entries                             = useMemo(() => Object.entries(flags).sort(([left], [right]) => left.localeCompare(right)), [flags]);
  const selected_entries                    = useMemo(() => entries.filter(([name]) => selected_flags.has(name)), [entries, selected_flags]);
  const content                             = JSON.stringify(Object.fromEntries(entries), null, 2);
  const __modal_root                        = document.querySelector<HTMLElement>('[data-v2-frame="settings-sections"]') ?? document.body;
  const __all_selected                      = entries.length > 0 && entries.every(([name]) => selected_flags.has(name));
  const __some_selected                     = !__all_selected && entries.some(([name]) => selected_flags.has(name));
  const __reduced_motion                    = useReducedMotion();

  useEffect(() => {

    set_bulk_copied(false);

  }, [selected_flags]);

  function toggle_all() {

    set_selected_flags(__all_selected ? new Set() : new Set(entries.map(([name]) => name)));

  }

  function toggle_flag(name: string) {

    set_selected_flags((current) => {

      const next = new Set(current);

      if (next.has(name)) next.delete(name);
      else next.add(name);

      return next;

    });

  }

  async function copy_flags(values: readonly [string, unknown][], description: string) {

    try {

      await navigator.clipboard.writeText(JSON.stringify(Object.fromEntries(values), null, 2));
      on_notify({ description, kind: "success", title: "FFlags copied" });
      return true;

    } catch {

      on_notify({ description: "Clipboard access failed.", kind: "warning", title: "FFlags copy failed" });
      return false;

    }

  }

  async function copy_selected() {

    const copied = await copy_flags(selected_entries, `${selected_entries.length} selected FFlag${selected_entries.length === 1 ? "" : "s"} copied as JSON.`);

    if (!copied) return;

    set_bulk_copied(true);

  }

  async function import_flags(values: Record<string, unknown>, mode: "edit" | "import" = "import") {

    const names = new Set(Object.keys(values));
    const receipt = await update({ universal: { fastflags: {

      custom_values: { ...fastflag_settings.custom_values, ...values },
      excluded_flags: fastflag_settings.excluded_flags.filter((name) => !names.has(name)),

    } } });

    if (receipt.status !== "saved") {

      on_notify({ description: receipt.error ?? "The FastFlag values could not be staged.", kind: "warning", title: mode === "edit" ? "FFlag edit failed" : "FFlags import failed" });
      return false;

    }

    set_import_open(false);
    set_edit_flag(null);
    on_notify(mode === "edit"
      ? { description: `${Array.from(names)[0]} staged. Select Save to apply it.`, kind: "success", title: "FFlag staged" }
      : { description: `${names.size} FastFlag${names.size === 1 ? "" : "s"} staged. Select Save to apply them.`, kind: "success", title: "FFlags staged" });
    return true;

  }

  async function delete_flags(names: readonly string[]) {

    const removed       = new Set(names);
    const custom_values = { ...fastflag_settings.custom_values };

    for (const name of removed) delete custom_values[name];

    const receipt = await update({ universal: { fastflags: {

      custom_values,
      excluded_flags: Array.from(new Set([...fastflag_settings.excluded_flags, ...removed])).sort(),

    } } });

    if (receipt.status !== "saved") {

      on_notify({ description: receipt.error ?? "The selected FastFlags could not be staged for deletion.", kind: "warning", title: "FFlags delete failed" });
      return;

    }

    set_selected_flags((current) => new Set(Array.from(current).filter((name) => !removed.has(name))));
    on_notify({ description: `${removed.size} FastFlag${removed.size === 1 ? "" : "s"} staged for deletion. Select Save to apply.`, kind: "success", title: "FFlags staged" });

  }

  return (

    <div className="flex flex-col gap-6">
      {resolved.error ? <__Notice description={resolved.error} on_close={() => void resolved.load()} title="FFlags could not be resolved" tone="warning" /> : null}
      <__FflagsStatus state={state} />
      <__SettingsGroup
        action={(

          <div className="flex items-center gap-2">
            <__Button icon={RiUploadCloud2Line} label="Import" on_click={() => set_import_open(true)} pill />
            <__Button icon={RiFileCopyLine} label="Export" on_click={() => set_export_open(true)} pill />
          </div>

        )}
        label="Configured FFlags"
      >
        <div className="overflow-hidden">
          <table aria-label="FFlags" className="w-full table-fixed border-collapse text-left">
            <thead className="text-[12px] leading-4 font-normal text-settings-text-primary">
              <tr className="h-9">
                <th className="w-10 rounded-l-full bg-settings-primary px-2 pl-4 font-normal" scope="col"><__FflagsCheck checked={__all_selected} label="Select all FFlags" mixed={__some_selected} on_click={toggle_all} /></th>
                <th className="w-[58%] bg-settings-primary px-2 font-normal" scope="col">Name</th>
                <th className="bg-settings-primary px-3 font-normal" scope="col">Value</th>
                <th className="w-10 rounded-r-full bg-settings-primary pr-2 font-normal" scope="col"><span className="sr-only">Details</span></th>
              </tr>
            </thead>
            <tbody>
              {entries.length ? entries.map(([name, value]) => (

                <tr className={`h-[46px] border-b border-settings-separator ${selected_flags.has(name) ? "bg-settings-primary-hover" : ""}`} key={name}>
                  <td className="w-10 pl-4"><__FflagsCheck checked={selected_flags.has(name)} label={`${selected_flags.has(name) ? "Deselect" : "Select"} ${name}`} on_click={() => toggle_flag(name)} /></td>
                  <th className="min-w-0 px-2 py-2.5 font-normal" scope="row">
                    <span className="block truncate text-[14px] leading-5 text-settings-text-primary" title={name}>{name}</span>
                  </th>
                  <td className="truncate px-3 py-2.5 text-[14px] leading-5 text-settings-text-secondary" title={flag_value(value)}><span data-fflag-type={flag_type(value)}>{flag_value(value)}</span></td>
                  <td className="w-10 pr-2">
                    <__Select
                      appearance="icon"
                      icon_name="dot-grid-1x3-vertical-tight"
                      icon_style="reversed"
                      label={`Open actions for ${name}`}
                      on_change={(action) => {

                        if (action === "View") set_detail_flag([name, value]);
                        else if (action === "Delete") void delete_flags([name]);
                        else if (action === "Copy as JSON") void copy_flags([[name, value]], `${name} copied as JSON.`);
                        else if (action === "Edit") set_edit_flag([name, value]);

                      }}
                      option_icons={{

                        "Copy as JSON": "clipboard-2",
                        Delete: "trash-can-simple",
                        Edit: "pencil",
                        View: "eye-open",

                      }}
                      options={["View", "Delete", "Copy as JSON", "Edit"]}
                      value="Actions"
                    />
                  </td>
                </tr>

              )) : <tr><td className="py-7 text-center text-[13px] text-settings-text-secondary" colSpan={4}>No FFlags configured.</td></tr>}
            </tbody>
          </table>
        </div>
        <AnimatePresence initial={false}>
          {selected_entries.length ? (

            <motion.div animate={{ opacity: 1, y: 0 }} aria-label="FFlag bulk actions" className="mt-3 flex min-h-8 items-center justify-end" exit={{ opacity: 0, y: __reduced_motion ? 0 : -4 }} initial={{ opacity: 0, y: __reduced_motion ? 0 : 4 }} transition={{ duration: __reduced_motion ? 0 : 0.16, ease: "easeOut" }}>
              <div className="flex min-w-0 flex-wrap items-center justify-end gap-2">
                <__Button label="Clear selection" on_click={() => set_selected_flags(new Set())} pill />
                <__Button animated_text_weight={bulk_copied ? "normal" : "inherit"} aria_label={bulk_copied ? "Copied to clipboard" : "Copy selected"} icon={bulk_copied ? RiCheckboxCircleFill : RiFileCopyLine} label={bulk_copied ? "Copied" : "Copy"} on_click={() => { if (!bulk_copied) void copy_selected(); }} pill press_scale={1.035} text_prefix="Cop" tone={bulk_copied ? "success" : "default"} />
                {bulk_copied ? <__FeedbackClock on_complete={() => set_bulk_copied(false)} /> : null}
                <__Button icon={RiDeleteBin6Line} label="Delete selected" on_click={() => void delete_flags(selected_entries.map(([name]) => name))} pill tone="danger" />
              </div>
            </motion.div>

          ) : null}
        </AnimatePresence>
      </__SettingsGroup>
      {createPortal(

        <>
          <AnimatePresence>{import_open && <__FflagsImportModal on_close={() => set_import_open(false)} on_import={import_flags} />}</AnimatePresence>
          <AnimatePresence>{export_open && <__FflagsCopyModal content={content} count={entries.length} on_close={() => set_export_open(false)} on_notify={on_notify} />}</AnimatePresence>
          <AnimatePresence>{detail_flag && <__FflagsDetailModal name={detail_flag[0]} on_close={() => set_detail_flag(null)} value={detail_flag[1]} />}</AnimatePresence>
          <AnimatePresence>{edit_flag && <__FflagsEditModal name={edit_flag[0]} on_close={() => set_edit_flag(null)} on_save={(value) => import_flags({ [edit_flag[0]]: value }, "edit")} value={edit_flag[1]} />}</AnimatePresence>
        </>,
        __modal_root,

      )}
    </div>

  );

}

function __NotificationsPage({ on_notify, state, update }: application_page_props & { on_notify: (notification?: a7omic_notification) => void }) {

  const value = state.settings.application.notifications;
  const set = (patch: Partial<typeof value>) => void update({ application: { notifications: patch } });

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup description="All categories route through the normal V2 topmost notification window." label="Categories">
        <__Card>
          {([

            ["All notifications", "enabled"],
            ["Client connected / disconnected", "client_connection"],
            ["Config applied", "config_applied"],
            ["FFlags applied", "fflags_applied"],
            ["Feature status", "feature_status"],
            ["Performance warning", "performance_warning"],
            ["Performance critical", "performance_critical"],
            ["Performance recovery", "performance_recovery"],
            ["Update available", "update_available"],

          ] as const).map(([label, key]) => <__Row key={key} label={label}><__Toggle checked={value[key]} label={label} on_change={(next) => set({ [key]: next })} /></__Row>)}
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Sound">
        <__Card>
          <__Row description="No native audio consumer is active yet" label="Notification sounds"><__Unavailable /></__Row>
          <__Row description="Volume becomes available with the native audio consumer" label="Alert volume"><__Unavailable /></__Row>
          <__Row label="Preview"><__Button label="Preview" on_click={on_notify} /></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __ConfigurationPage({ locked, on_loaded, on_notify }: { locked: boolean; on_loaded?: ((state: app_state) => void) | undefined; on_notify: (notification?: a7omic_notification) => void }) {

  const [entries, set_entries] = useState<config_entry[]>([]);
  const [error, set_error]     = useState<string | null>(null);
  const [loading, set_loading] = useState(false);

  const load = useCallback(async () => {

    try {

      set_entries(await invoke_backend<config_entry[]>("list_configs"));
      set_error(null);

    } catch (error) {

      set_entries([]);
      set_error(error_text(error));

    }

  }, []);

  useEffect(() => {

    if (get_runtime_mode() !== "template") void load();

  }, [load]);

  useEffect(() => {

    if (!error) return;
    on_notify({ description: error, kind: "warning", title: "Configs could not be loaded" });

  }, [error, on_notify]);

  const visible = useMemo(
    () => [...entries].sort((left, right) => right.modified_at_ms - left.modified_at_ms),
    [entries],
  );

  async function load_config(entry: config_entry) {

    if (locked || loading) return;
    set_loading(true);
    try {

      let affected = scope_label(entry);
      if (entry.version === 3) {

        const preview = await invoke_backend<{ affected_scopes: config_scope[] }>("preview_config", config_args(entry));

        affected = preview.affected_scopes.map((item) => scope_label({ profile: null, scope: item })).join(", ");

      }
      if (!window.confirm(`Load ${entry.name}? Affected scopes: ${affected}.`)) return;
      const next = await invoke_backend<app_state>("load_config", config_args(entry));

      on_loaded?.(next);
      await load();

    } catch (error) {

      set_error(error_text(error));

    } finally {

      set_loading(false);

    }

  }

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup description={locked ? "Save or undo your pending changes before loading a configuration." : "Load a saved configuration into this session."} label="Saved configurations">
        <div className="overflow-hidden rounded-2xl bg-settings-secondary pl-3">
          <table aria-label="Saved configurations" className="w-full table-fixed border-collapse text-left">
            <thead className="sr-only">
              <tr><th scope="col">Name</th><th scope="col">Scope</th><th scope="col">Modified</th><th scope="col">Size</th><th scope="col">Action</th></tr>
            </thead>
            <tbody>
              {visible.length ? visible.map((entry) => (

                <tr className="h-[62px] border-b border-settings-separator last:border-b-0" key={entry.id ?? `${entry.profile}/${entry.name}`}>
                  <th className="w-[48%] min-w-0 py-2.5 pr-3 font-normal" scope="row">
                    <span className="block truncate text-[14px] leading-5 text-settings-text-primary">{entry.name}</span>
                    <span className="block truncate text-[13px] leading-[18px] text-settings-text-secondary">{entry.auto_load ? "Auto-load · " : ""}{scope_label(entry)}</span>
                  </th>
                  <td className="sr-only">{scope_label(entry)}</td>
                  <td className="w-[22%] truncate py-2.5 pr-3 text-[13px] leading-[18px] text-settings-text-secondary">{new Date(entry.modified_at_ms).toLocaleDateString()}</td>
                  <td className="w-[14%] truncate py-2.5 pr-3 text-[13px] leading-[18px] text-settings-text-secondary">{format_bytes(entry.size)}</td>
                  <td className="w-[16%] py-2.5 pr-2.5 text-right"><__Button disabled={locked || loading} label="Load" on_click={() => void load_config(entry)} /></td>
                </tr>

              )) : <tr><td className="py-7 pr-3 text-center text-[13px] text-settings-text-secondary" colSpan={5}>No saved configs yet.</td></tr>}
            </tbody>
          </table>
        </div>
      </__SettingsGroup>
    </div>

  );

}

function __AboutPage() {

  const auth = use_auth_state();

  return <__SettingsGroup label="A7OMIC External"><__Card><__Row label="Release"><__Value>{auth.state?.release_id ?? "Unavailable"}</__Value></__Row><__Row label="Build"><__Value>{auth.state?.build_id ?? "Unavailable"}</__Value></__Row><__Row label="Settings storage"><__Value>Local, atomic</__Value></__Row></__Card></__SettingsGroup>;

}

function __DesignSystemPage() {

  return <__SettingsGroup description="This route is visible only in development builds." label="Design system"><__Card><__Row label="Settings shell"><__Value>V2 dense</__Value></__Row><__Row label="Motion"><__Value>motion/react</__Value></__Row></__Card></__SettingsGroup>;

}
