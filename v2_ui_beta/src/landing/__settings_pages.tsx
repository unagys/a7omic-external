import {
  RiCloseLine,
  RiDeleteBinLine,
  RiDownloadCloud2Line,
  RiFileCopyLine,
  RiLogoutCircleRLine,
  RiRefreshLine,
  RiSaveLine,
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
  __SettingsSelect as __Select,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __Row,
} from "../components/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../lib/__bridge";
import { sign_out as sign_out_auth } from "../lib/__auth";
import { get_icon } from "../lib/__icon_services";
import { __Icon } from "../components/__icon";
import type {
  app_state,
  application_settings,
  settings_patch,
  settings_snapshot,
  settings_store,
} from "../lib/__settings_state";

export type settings_page_id =
  | "about"
  | "client"
  | "configuration"
  | "designsystem"
  | "diagnostics"
  | "fflags"
  | "launch"
  | "notifications"
  | "performance"
  | "performance_alerts"
  | "performance_runtime"
  | "preferences"
  | "preferences_behavior"
  | "preferences_interface"
  | "preferences_keybinds"
  | "profile"
  | "security"
  | "updates";

type settings_pages_props = {

  flush_slider: () => Promise<void>;
  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  on_notify: () => void;
  page: settings_page_id;
  queue_slider: (patch: settings_patch) => void;
  retry: () => Promise<void>;
  snapshot: settings_snapshot;
  update: settings_store["update"];

};

type auth_state = {

  build_id: string | null;
  device_id: string | null;
  expires_at_s: string | null;
  failure_code: string | null;
  generation: string | null;
  release_id: string | null;
  retryable: boolean;
  session_id: string | null;
  status: "active" | "authenticating" | "denied" | "expired" | "signed_out" | "unavailable";

};

type profile_state = {

  active_since_s: string | null;
  discord_username: string | null;
  license_key: string | null;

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
const __empty_fastflags: Record<string, unknown> = {};

function error_text(error: unknown) {

  return error instanceof Error ? error.message : String(error);

}

function redact(value: string | null) {

  if (!value) return "Unavailable";
  if (value.length <= 8) return "••••";
  return `${value.slice(0, 4)}••••${value.slice(-4)}`;

}

function format_expiry(value: string | null) {

  if (!value) return "Unavailable";
  const seconds = Number(value);

  if (!Number.isFinite(seconds)) return "Unavailable";
  return new Date(seconds * 1_000).toLocaleString();

}

function format_active_since(value: string | null) {

  if (!value) return "Unavailable";
  const seconds = Number(value);

  if (!Number.isFinite(seconds)) return "Unavailable";
  return new Intl.DateTimeFormat("en", {

    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
    month: "short",
    year: "numeric",

  }).format(new Date(seconds * 1_000));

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

function scope_value(label: string): config_scope | null {

  return ({

    "Full Bundle": "bundle",
    "Settings": "settings",
    "Universal External": "universal",
    "Violence District": "violence_district",

  } as const)[label as "Full Bundle" | "Settings" | "Universal External" | "Violence District"] ?? null;

}

function config_args(entry: config_entry) {

  return entry.version === 3 ? { name: entry.name, scope: entry.scope } : { name: entry.name };

}

function download_config(name: string, content: string) {

  const blob = new Blob([content], { type: "application/json" });
  const href = URL.createObjectURL(blob);
  const link = document.createElement("a");

  link.download = `${name}.json`;
  link.href = href;
  link.click();
  URL.revokeObjectURL(href);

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

function __FflagsExportModal({ content, count, on_close }: fflags_export_modal_props) {

  const [copy_state, set_copy_state] = useState("Ready to export");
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

  async function copy_json() {

    try {

      await navigator.clipboard.writeText(content);
      set_copy_state("Copied JSON");

    } catch {

      set_copy_state("Copy failed");

    }

  }

  return (

    <motion.div animate={{ opacity: 1 }} className="fixed inset-0 z-[220] grid place-items-center p-4" exit={{ opacity: 0 }} initial={{ opacity: 0 }} transition={{ duration: __reduced_motion ? 0 : 0.16, ease: "easeOut" }}>
      <motion.button aria-label="Close FFlags export" className="absolute inset-0 cursor-default border-0 bg-black/78 backdrop-blur-[5px]" onClick={on_close} type="button" />
      <motion.section animate={{ opacity: 1, scale: 1, y: 0 }} aria-describedby="fflags-export-description" aria-labelledby="fflags-export-title" aria-modal="true" className="relative flex max-h-[min(720px,calc(100dvh-32px))] w-full max-w-[720px] flex-col overflow-hidden rounded-2xl border border-settings-border bg-settings-full text-settings-text-primary shadow-[0_24px_80px_rgba(0,0,0,0.68)] outline-none" exit={{ opacity: 0, scale: __reduced_motion ? 1 : 0.98, y: __reduced_motion ? 0 : 8 }} initial={{ opacity: 0, scale: __reduced_motion ? 1 : 0.97, y: __reduced_motion ? 0 : 12 }} role="dialog" transition={{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}>
        <header className="flex h-14 shrink-0 items-center justify-between border-b border-settings-separator px-4">
          <span>
            <h2 className="m-0 text-[16px] leading-5 font-medium" id="fflags-export-title">Export FFlags</h2>
            <p className="m-0 text-[12px] leading-4 text-settings-text-tertiary" id="fflags-export-description">{count} configured flag{count === 1 ? "" : "s"} as JSON</p>
          </span>
          <motion.button aria-label="Close FFlags export" className="grid size-8 cursor-pointer place-items-center rounded-lg border-0 bg-transparent text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]" onClick={on_close} ref={__close_ref} type="button" whileHover={{ backgroundColor: "lab(27.036% 0 0)", color: "lab(98.26% 0 0)" }} whileTap={{ scale: __reduced_motion ? 1 : 0.94 }}><RiCloseLine aria-hidden="true" className="size-5" /></motion.button>
        </header>
        <div className="min-h-0 flex-1 overflow-auto bg-settings-primary p-4">
          <pre className="m-0 whitespace-pre-wrap break-words font-sans text-[13px] leading-5 text-settings-text-secondary">{content}</pre>
        </div>
        <footer className="flex min-h-14 shrink-0 items-center gap-2 border-t border-settings-separator px-4 py-3">
          <span aria-live="polite" className="mr-auto text-[12px] leading-4 text-settings-text-tertiary">{copy_state}</span>
          <__Button icon={RiFileCopyLine} label="Copy JSON" on_click={() => void copy_json()} />
          <__Button icon={RiDownloadCloud2Line} label="Download JSON" on_click={() => download_config("fflags", content)} />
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

function __SaveState({ retry, snapshot }: { retry: () => Promise<void>; snapshot: settings_snapshot }) {

  if (snapshot.save_state === "idle") return null;
  if (snapshot.save_state === "failed") return (

    <__Notice
      description={snapshot.error ?? "The backend rejected the change."}
      on_close={() => void retry()}
      title="Settings were not saved. Select this notice to retry."
      tone="warning"
    />

  );
  return (

    <div aria-live="polite" className="flex h-7 items-center justify-end text-[12px] leading-4 text-settings-text-tertiary">
      {snapshot.save_state === "saving" ? "Saving..." : "Saved"}
    </div>

  );

}

function use_auth_state() {

  const [state, set_state] = useState<auth_state | null>(null);
  const [error, set_error] = useState<string | null>(null);

  const load = useCallback(async () => {

    try {

      set_state(await invoke_backend<auth_state>("get_auth_state"));
      set_error(null);

    } catch (error) {

      set_error(error_text(error));

    }

  }, []);

  useEffect(() => {

    if (get_runtime_mode() === "template") return;
    void load();

  }, [load]);

  return { error, load, state };

}

function use_profile_state() {

  const [state, set_state] = useState<profile_state | null>(() => get_runtime_mode() === "template" ? {

    active_since_s: String(Math.floor(Date.now() / 1_000) - 86_400),
    discord_username: "xxxx",
    license_key: "0123456789ABCDEF0123456789ABCDEF",

  } : null);
  const [error, set_error] = useState<string | null>(null);

  const load = useCallback(async () => {

    try {

      set_state(await invoke_backend<profile_state>("get_profile_state"));
      set_error(null);

    } catch (error) {

      set_error(error_text(error));

    }

  }, []);

  useEffect(() => {

    if (get_runtime_mode() === "template") return;
    void load();

  }, [load]);

  return { error, load, state };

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

function use_fastflag_values(fallback: Record<string, unknown>, revision: number) {

  const [values, set_values] = useState<Record<string, unknown>>(() => get_runtime_mode() === "template" ? fallback : {});
  const [error, set_error]    = useState<string | null>(null);

  const load = useCallback(async () => {

    if (get_runtime_mode() === "template") {

      set_values(fallback);
      set_error(null);
      return;

    }
    try {

      set_values(await invoke_backend<Record<string, unknown>>("get_fastflag_values"));
      set_error(null);

    } catch (error) {

      set_error(error_text(error));

    }

  }, [fallback]);

  useEffect(() => {

    void load();

  }, [load, revision]);

  return { error, load, values };

}

/**begin settings pages */
export function __SettingsPages({ flush_slider, on_hotkey_change, on_notify, page, queue_slider, retry, snapshot, update }: settings_pages_props) {

  if (snapshot.loading) return <__Notice description="Reading the authoritative application state." on_close={() => undefined} title="Loading settings" />;
  if (!snapshot.state) return <__Notice description={snapshot.error ?? "The application state is unavailable."} on_close={() => void retry()} title="Settings unavailable" tone="warning" />;

  const props = { flush_slider, on_hotkey_change, queue_slider, state: snapshot.state, update };
  let content;

  if (page === "profile") content = <__ProfilePage />;
  else if (page === "preferences") content = <__PreferencesOverview application={snapshot.state.settings.application} />;
  else if (page === "preferences_interface") content = <__InterfacePage {...props} />;
  else if (page === "preferences_behavior") content = <__BehaviorPage {...props} />;
  else if (page === "preferences_keybinds") content = <__KeybindsPage {...props} />;
  else if (page === "configuration") content = <__ConfigurationPage state={snapshot.state} />;
  else if (page === "security") content = <__SecurityPage {...props} />;
  else if (page === "performance") content = <__PerformanceOverview />;
  else if (page === "performance_alerts") content = <__PerformanceAlertsPage {...props} />;
  else if (page === "performance_runtime") content = <__PerformanceRuntimePage />;
  else if (page === "client") content = <__ClientPage {...props} />;
  else if (page === "launch") content = <__LaunchPage {...props} />;
  else if (page === "fflags") content = <__FflagsPage state={snapshot.state} />;
  else if (page === "notifications") content = <__NotificationsPage on_notify={on_notify} {...props} />;
  else if (page === "diagnostics") content = <__DiagnosticsPage state={snapshot.state} />;
  else if (page === "updates") content = <__UpdatesPage />;
  else if (page === "designsystem") content = <__DesignSystemPage />;
  else content = <__AboutPage />;

  return (

    <div className="flex w-full flex-col gap-4">
      <__SaveState retry={retry} snapshot={snapshot} />
      {content}
    </div>

  );

}

function __ProfilePage() {

  const auth                         = use_auth_state();
  const profile                      = use_profile_state();
  const [key_visible, set_key_visible] = useState(false);
  const value                        = auth.state;
  const key                          = profile.state?.license_key ?? null;
  const key_label                    = key ? (key_visible ? key : "•".repeat(key.length)) : "Unavailable";

  async function sign_out() {

    await sign_out_auth();
    await auth.load();

  }

  return (

    <div className="flex flex-col gap-6">
      {auth.error ? <__Notice description={auth.error} on_close={() => void auth.load()} title="Authentication state unavailable" tone="warning" /> : null}
      {profile.error ? <__Notice description={profile.error} on_close={() => void profile.load()} title="Profile state unavailable" tone="warning" /> : null}
      <__SettingsGroup label="Account">
        <__Card>
          <__Row label="Discord Username"><__Value>{profile.state?.discord_username ?? "xxxx"}</__Value></__Row>
          <__Row label="Key">
            <span className="flex min-w-0 items-center gap-2">
              <__Value>{key_label}</__Value>
              <button
                aria-label={key_visible ? "Hide key" : "Show key"}
                className="grid size-7 shrink-0 cursor-pointer place-items-center rounded-lg border border-settings-border bg-settings-primary text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]"
                disabled={!key}
                onClick={() => set_key_visible((current) => !current)}
                type="button"
              >
                <__Icon class_name="size-4" src={get_icon(key_visible ? "eye-closed" : "eye-open")} />
              </button>
            </span>
          </__Row>
          <__Row label="Active Since"><__Value>{format_active_since(profile.state?.active_since_s ?? null)}</__Value></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Authentication">
        <__Card>
          <__Row label="Access expires"><__Value>{format_expiry(value?.expires_at_s ?? null)}</__Value></__Row>
          <__Row label="Device ID"><__Value>{redact(value?.device_id ?? null)}</__Value></__Row>
          <__Row label="Release"><__Value>{value?.release_id ?? "Unavailable"}</__Value></__Row>
          <__Row label="Build"><__Value>{value?.build_id ?? "Unavailable"}</__Value></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Session controls">
        <__Card>
          <__Row description="End this local session and detach the active runtime" label="Sign out"><__Button icon={RiLogoutCircleRLine} label="Sign out" on_click={() => void sign_out()} /></__Row>
        </__Card>
      </__SettingsGroup>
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

function __InterfacePage({ flush_slider, queue_slider, state, update }: application_page_props) {

  const value = state.settings.application.preferences.interface;

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup description="Only the existing dark token system is exposed." label="Interface">
        <__Card>
          <__Row description="Light theme stays hidden until every V2 surface supports it" label="Theme"><__Select disabled label="Dark" options={["Dark"]} value="Dark" /></__Row>
          <__Row label="Interface scale"><div onBlur={() => void flush_slider()} onPointerUp={() => void flush_slider()}><__Slider label="Interface scale" max={150} min={75} on_change={(next) => queue_slider({ application: { preferences: { interface: { scale: next / 100 } } } })} suffix="%" value={Math.round(value.scale * 100)} /></div></__Row>
          <__Row label="Interface motion"><__Toggle checked={value.motion} label="Interface motion" on_change={(motion) => void update({ application: { preferences: { interface: { motion } } } })} /></__Row>
          <__Row label="Background dimming"><__Toggle checked={value.background_dimming} label="Background dimming" on_change={(background_dimming) => void update({ application: { preferences: { interface: { background_dimming } } } })} /></__Row>
          <__Row label="Dimming strength"><div onBlur={() => void flush_slider()} onPointerUp={() => void flush_slider()}><__Slider disabled={!value.background_dimming} label="Dimming strength" on_change={(dimming_strength) => queue_slider({ application: { preferences: { interface: { dimming_strength } } } })} value={value.dimming_strength} /></div></__Row>
          <__Row description="The current dock geometry has no compact native hit-region contract yet" label="Compact dock"><__Unavailable /></__Row>
          <__Row description="Wallpaper consumers are not implemented in the current V2 shell" label="Wallpaper source"><__Unavailable /></__Row>
          <__Row description="Accent remains controlled by the existing token system" label="Accent color"><__Unavailable /></__Row>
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
          <__Row label="Menu key"><__Keybind disabled={!value.menu_key_enabled} label="Menu key" on_change={(menu_keybind) => on_hotkey_change ? on_hotkey_change("menu", menu_keybind) : set({ menu_keybind })} value={value.menu_keybind} /></__Row>
          <__Row label="Panic key"><__Keybind disabled={!value.panic_key_enabled} label="Panic key" on_change={(panic_keybind) => on_hotkey_change ? on_hotkey_change("panic", panic_keybind) : set({ panic_keybind })} value={value.panic_keybind} /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Shortcut policy">
        <__Card>
          <__Row label="Menu key enabled"><__Toggle checked={value.menu_key_enabled} label="Menu key enabled" on_change={(menu_key_enabled) => set({ menu_key_enabled })} /></__Row>
          <__Row label="Menu key mode"><__Select label={value.menu_key_mode === "hold" ? "Hold" : "Toggle"} on_change={(next) => set({ menu_key_mode: next.toLowerCase() as "hold" | "toggle" })} options={["Toggle", "Hold"]} value={value.menu_key_mode === "hold" ? "Hold" : "Toggle"} /></__Row>
          <__Row label="Menu key notification"><__Toggle checked={value.menu_key_notify} label="Menu key notification" on_change={(menu_key_notify) => set({ menu_key_notify })} /></__Row>
          <__Row label="Panic key enabled"><__Toggle checked={value.panic_key_enabled} label="Panic key enabled" on_change={(panic_key_enabled) => set({ panic_key_enabled })} /></__Row>
          <__Row label="Panic key notification"><__Toggle checked={value.panic_key_notify} label="Panic key notification" on_change={(panic_key_notify) => set({ panic_key_notify })} /></__Row>
          <__Row description="Allow the menu key to open the shell while editing inputs" label="Allow while typing"><__Toggle checked={value.allow_while_typing} label="Allow while typing" on_change={(allow_while_typing) => set({ allow_while_typing })} /></__Row>
          <__Row description="Enable the active menu and panic shortcuts" label="Global shortcuts"><__Toggle checked={value.global_shortcuts} label="Global shortcuts" on_change={(global_shortcuts) => set({ global_shortcuts })} /></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function affinity_label(value: app_state["streamproof"]["menu"]) {

  if (!value.requested) return "Disabled";
  if (value.error) return value.applied ? "Partially protected" : "Failed";
  return value.applied ? "Protected" : "Applying";

}

function __SecurityPage({ state, update }: application_page_props) {

  const auth = use_auth_state();
  const value = state.settings.application.security;
  const [private_error, set_private_error] = useState<string | null>(null);
  const set = (patch: Partial<typeof value>) => void update({ application: { security: patch } });

  async function sign_out() {

    await sign_out_auth();
    await auth.load();

  }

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
      <__SettingsGroup description="Requested state and native affinity are shown separately per surface." label="Capture protection">
        <__Card>
          <__Row description="Requests native capture affinity for supported surfaces" label="Streamproof"><__Toggle checked={value.stream_proof} label="Streamproof" on_change={(stream_proof) => set({ stream_proof })} /></__Row>
          {(["menu", "overlay", "notifications"] as const).map((surface) => {

            const status = state.streamproof[surface];

            return <__Row description={`Requested: ${status.requested ? "yes" : "no"} · Affinity: ${status.affinity} · ${status.error ?? "No native error"}`} key={surface} label={surface === "menu" ? "V2 menu" : surface === "overlay" ? "Overlay" : "Notifications"}><__Value>{affinity_label(status)}</__Value></__Row>;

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
          <__Row label="Clipboard protection"><__Toggle checked={value.clipboard_protection} label="Clipboard protection" on_change={(clipboard_protection) => set({ clipboard_protection })} /></__Row>
          <__Row label="Redact diagnostics"><__Toggle checked={value.redact_diagnostics} label="Redact diagnostics" on_change={(redact_diagnostics) => set({ redact_diagnostics })} /></__Row>
          <__Row description="Sensitive previews remain disabled while streamer mode is active" label="Sensitive notification previews"><__Toggle checked={value.sensitive_notification_previews} label="Sensitive notification previews" on_change={(sensitive_notification_previews) => set({ sensitive_notification_previews })} /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Private local data">
        <__Card>
          <__Row description="Removes the DPAPI saved login and local diagnostics files. Settings and configs are kept." label="Clear private data"><__Button label="Clear" on_click={() => void clear_private_data()} tone="danger" /></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Session">
        <__Card>
          <__Row label="Active session"><__Value>{auth.state?.status ?? "Unavailable"}</__Value></__Row>
          <__Row description="Successful license login is stored through the DPAPI credential store" label="Remember device"><__Value>{auth.state?.status === "active" ? "Saved login available" : "Unavailable"}</__Value></__Row>
          <__Row label="Sign out"><__Button icon={RiLogoutCircleRLine} label="Sign out" on_click={() => void sign_out()} tone="danger" /></__Row>
          <__Row label="Clear saved login"><__Button label="Clear" on_click={() => void invoke_backend("clear_saved_login")} tone="danger" /></__Row>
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
  const perf = use_runtime_performance();
  const alerts = perf.state?.alerts ?? [];

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup description="Only sustained alert states are shown. Unavailable metrics never enter this list." label="Active alerts">
        <__Card>
          {alerts.length ? alerts.map((alert) => <__Row description={`Threshold ${alert.threshold.toFixed(1)} · ${new Date(alert.timestamp_ms).toLocaleTimeString()}`} key={alert.metric} label={alert.metric.replaceAll("_", " ")}><__Value>{`${alert.level} · ${alert.value.toFixed(1)}`}</__Value></__Row>) : <__Row label="Runtime status"><__Value>{perf.state ? "No active alerts" : "Unavailable"}</__Value></__Row>}
        </__Card>
      </__SettingsGroup>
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
    </div>

  );

}

function __ClientPage({ state, update }: application_page_props) {

  const value = state.settings.application.client;
  const set = (patch: Partial<typeof value>) => void update({ application: { client: patch } });

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup description="Target identity is accepted only after backend discovery and validation." label="Detected client">
        <__Card>
          <__Row label="Connection"><__Value>{state.connection}</__Value></__Row>
          <__Row label="Process ID"><__Value>{state.target_pid ? String(state.target_pid) : "Unavailable"}</__Value></__Row>
          <__Row label="Version"><__Value>{state.target_version ?? "Unavailable"}</__Value></__Row>
          <__Row label="Path"><__Value>{state.target_path ?? "Unavailable"}</__Value></__Row>
          <__Row label="Release channel"><__Unavailable /></__Row>
          <__Row label="Exact identity"><__Value>{state.target_identity_verified ? "Verified by backend" : "Unavailable"}</__Value></__Row>
        </__Card>
      </__SettingsGroup>
      <__SettingsGroup label="Discovery">
        <__Card>
          <__Row label="Auto-detect Roblox"><__Toggle checked={value.auto_detect} label="Auto-detect Roblox" on_change={(auto_detect) => set({ auto_detect })} /></__Row>
          <__Row label="Watch Roblox process"><__Toggle checked={value.watch_process} label="Watch Roblox process" on_change={(watch_process) => set({ watch_process })} /></__Row>
          <__Row description="No Roblox client-log reader is active" label="Client log policy"><__Unavailable /></__Row>
          <__Row description="Ask the backend watcher to rescan without restarting Roblox" label="Rescan"><__Button icon={RiRefreshLine} label="Rescan" on_click={() => void invoke_backend("rescan_game")} /></__Row>
        </__Card>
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

function __FflagsPage({ state }: { state: app_state }) {

  const [export_open, set_export_open] = useState(false);
  const universal                     = (state.settings.universal ?? {}) as { fastflags?: Record<string, unknown> };
  const resolved                      = use_fastflag_values(universal.fastflags ?? __empty_fastflags, state.settings_revision);
  const flags                         = resolved.values;
  const entries                       = Object.entries(flags).sort(([left], [right]) => left.localeCompare(right));
  const content                       = JSON.stringify(Object.fromEntries(entries), null, 2);

  return (

    <div className="flex flex-col gap-3">
      {resolved.error ? <__Notice description={resolved.error} on_close={() => void resolved.load()} title="FFlags could not be resolved" tone="warning" /> : null}
      <div className="flex min-h-8 items-center gap-3">
        <span className="mr-auto text-[13px] leading-[18px] text-settings-text-secondary">{entries.length} configured FFlag{entries.length === 1 ? "" : "s"}</span>
        <__Button icon={RiDownloadCloud2Line} label="Export FFlags" on_click={() => set_export_open(true)} />
      </div>
      <div className="overflow-hidden rounded-2xl border border-settings-separator bg-settings-secondary">
        <div className="max-h-[440px] overflow-auto">
          <table className="w-full min-w-[520px] border-collapse text-left">
            <thead className="sticky top-0 bg-settings-secondary">
              <tr className="border-b border-settings-separator text-[12px] leading-4 text-settings-text-tertiary">
                <th className="w-[62%] px-3 py-2 font-normal" scope="col">FFlag</th>
                <th className="px-3 py-2 font-normal" scope="col">Value</th>
              </tr>
            </thead>
            <tbody>
              {entries.length ? entries.map(([name, value]) => (

                <tr className="border-b border-settings-separator last:border-b-0" key={name}>
                  <th className="break-words px-3 py-2.5 text-[13px] leading-[18px] font-normal text-settings-text-primary" scope="row">{name}</th>
                  <td className="break-words px-3 py-2.5 text-[13px] leading-[18px] text-settings-text-secondary"><span data-fflag-type={flag_type(value)}>{flag_value(value)}</span></td>
                </tr>

              )) : <tr><td className="px-3 py-8 text-center text-[13px] text-settings-text-secondary" colSpan={2}>No FFlags configured.</td></tr>}
            </tbody>
          </table>
        </div>
      </div>
      {createPortal(

        <AnimatePresence>{export_open && <__FflagsExportModal content={content} count={entries.length} on_close={() => set_export_open(false)} />}</AnimatePresence>,
        document.body,

      )}
    </div>

  );

}

function __NotificationsPage({ on_notify, state, update }: application_page_props & { on_notify: () => void }) {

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

function __ConfigurationPage({ state }: { state: app_state }) {

  const [entries, set_entries] = useState<config_entry[]>([]);
  const [query, set_query] = useState("");
  const [scope, set_scope] = useState("All scopes");
  const [sort, set_sort] = useState("Modified");
  const [selected, set_selected] = useState<string[]>([]);
  const [error, set_error] = useState<string | null>(null);

  const load = useCallback(async () => {

    try {

      set_entries(await invoke_backend<config_entry[]>("list_configs"));
      set_error(null);

    } catch (error) {

      set_entries([]);
      set_selected([]);
      set_error(error_text(error));

    }

  }, []);

  useEffect(() => {

    if (get_runtime_mode() !== "template") void load();

  }, [load]);

  const visible = useMemo(() => entries.filter((entry) => {

    const matches_query = entry.name.toLowerCase().includes(query.trim().toLowerCase());
    const matches_scope = scope === "All scopes" || scope_label(entry) === scope;

    return matches_query && matches_scope;

  }).sort((left, right) => {

    if (sort === "Name") return left.name.localeCompare(right.name);
    if (sort === "Size") return right.size - left.size;
    return right.modified_at_ms - left.modified_at_ms;

  }), [entries, query, scope, sort]);

  function select(entry: config_entry) {

    set_selected((current) => current.includes(entry.id ?? entry.name)
      ? current.filter((id) => id !== (entry.id ?? entry.name))
      : [...current, entry.id ?? entry.name]);

  }

  async function save_config() {

    const name = window.prompt("Config name");

    if (!name) return;
    const fallback = scope_value(scope) ?? "settings";
    const requested = window.prompt("Scope: settings, universal, violence_district, or bundle", fallback);

    if (!requested || !(["settings", "universal", "violence_district", "bundle"] as string[]).includes(requested)) return;
    try {

      await invoke_backend("save_config", { name, scope: requested });
      await load();

    } catch (error) {

      set_error(error_text(error));

    }

  }

  async function load_config(entry: config_entry) {

    try {

      let affected = scope_label(entry);
      if (entry.version === 3) {

        const preview = await invoke_backend<{ affected_scopes: config_scope[] }>("preview_config", config_args(entry));

        affected = preview.affected_scopes.map((item) => scope_label({ profile: null, scope: item })).join(", ");

      }
      if (!window.confirm(`Load ${entry.name}? Affected scopes: ${affected}.`)) return;
      await invoke_backend("load_config", config_args(entry));
      await load();

    } catch (error) {

      set_error(error_text(error));

    }

  }

  async function delete_config(entry: config_entry) {

    if (!window.confirm(`Delete ${entry.name}? This cannot be undone.`)) return;
    try {

      await invoke_backend("delete_config", config_args(entry));
      await load();

    } catch (error) {

      set_error(error_text(error));

    }

  }

  async function set_auto_load(entry: config_entry) {

    try {

      await invoke_backend("set_config_auto_load", { ...config_args(entry), name: entry.auto_load ? null : entry.name });
      await load();

    } catch (error) {

      set_error(error_text(error));

    }

  }

  async function export_entry(entry: config_entry) {

    if (entry.version !== 3) throw new Error("Export this legacy config by loading and saving it as a version 3 scope first.");
    const content = await invoke_backend<string>("export_config", config_args(entry));

    download_config(entry.name, content);

  }

  async function export_selected() {

    try {

      const chosen = entries.filter((entry) => selected.includes(entry.id ?? entry.name));

      if (!chosen.length) throw new Error("Select at least one version 3 config first.");
      for (const entry of chosen) await export_entry(entry);
      set_error(null);

    } catch (error) {

      set_error(error_text(error));

    }

  }

  async function delete_selected() {

    const chosen = entries.filter((entry) => selected.includes(entry.id ?? entry.name));

    if (!chosen.length || !window.confirm(`Delete ${chosen.length} selected config${chosen.length === 1 ? "" : "s"}? This cannot be undone.`)) return;
    try {

      for (const entry of chosen) await invoke_backend("delete_config", config_args(entry));
      set_selected([]);
      await load();

    } catch (error) {

      set_error(error_text(error));

    }

  }

  async function import_content(content: string) {

    try {

      await invoke_backend("import_config", { content, replace: false });

    } catch (error) {

      if (!error_text(error).includes("already exists")) throw error;
      if (window.confirm("A config with this name already exists. Replace it?")) {

        await invoke_backend("import_config", { content, replace: true });

      } else {

        const name = window.prompt("Enter a new config name");

        if (!name) return;
        const value = JSON.parse(content) as { name?: string };

        value.name = name;
        await invoke_backend("import_config", { content: JSON.stringify(value), replace: false });

      }

    }
    await load();

  }

  function import_config() {

    const input = document.createElement("input");

    input.accept = "application/json,.json";
    input.type = "file";
    input.onchange = () => {

      const file = input.files?.[0];

      if (!file) return;
      if (file.size > 8 * 1024 * 1024) {

        set_error("Config import exceeds the 8 MB limit.");
        return;

      }
      void file.text().then(import_content).catch((error) => set_error(error_text(error)));

    };
    input.click();

  }

  async function duplicate(entry: config_entry, remove_original = false) {

    try {

      if (entry.version !== 3) throw new Error("Load and save legacy configs as version 3 before renaming or duplicating them.");
      const name = window.prompt(remove_original ? "New config name" : "Duplicate name", `${entry.name} copy`);

      if (!name || name === entry.name) return;
      const content = await invoke_backend<string>("export_config", config_args(entry));
      const value = JSON.parse(content) as { name: string };

      value.name = name;
      await invoke_backend("import_config", { content: JSON.stringify(value), replace: false });
      if (remove_original) await invoke_backend("delete_config", config_args(entry));
      await load();

    } catch (error) {

      set_error(error_text(error));

    }

  }

  return (

    <div className="flex flex-col gap-4">
      {error ? <__Notice description={error} on_close={() => void load()} title="Configs could not be loaded" tone="warning" /> : null}
      <div className="flex flex-wrap items-center gap-2">
        <__Button icon={RiSaveLine} label="New config" on_click={() => void save_config()} />
        <__Button icon={RiUploadCloud2Line} label="Import" on_click={import_config} />
        <__Button disabled={selected.length !== 1} label="Load selected" on_click={() => {

          const entry = entries.find((item) => selected.includes(item.id ?? item.name));

          if (entry) void load_config(entry);

        }} />
        <__Button disabled={!selected.length} icon={RiDownloadCloud2Line} label="Export selected" on_click={() => void export_selected()} />
        <__Button disabled={!selected.length} icon={RiDeleteBinLine} label="Delete selected" on_click={() => void delete_selected()} tone="danger" />
        <__Button icon={RiRefreshLine} label="Refresh" on_click={() => void load()} />
        <label className="ml-auto flex h-8 min-w-[170px] items-center rounded-lg border border-settings-border bg-settings-primary px-2">
          <input aria-label="Search configs" className="w-full border-0 bg-transparent text-[13px] outline-none placeholder:text-settings-text-tertiary" onChange={(event) => set_query(event.target.value)} placeholder="Search configs" value={query} />
        </label>
        <__Select label={scope} on_change={set_scope} options={["All scopes", "Settings", "Universal External", "Violence District", "Full Bundle"]} value={scope} />
        <__Select label={sort} on_change={set_sort} options={["Modified", "Name", "Size"]} value={sort} />
      </div>
      <div className="overflow-x-auto rounded-2xl border border-settings-separator bg-settings-secondary">
        <div className="grid min-w-[1160px] grid-cols-[24px_minmax(130px,1fr)_130px_110px_110px_90px_430px] gap-2 border-b border-settings-separator px-3 py-2 text-[12px] text-settings-text-tertiary">
          <span /><span>Name</span><span>Scope</span><span>Profile</span><span>Modified</span><span>Size</span><span>Actions</span>
        </div>
        {visible.length === 0 ? <div className="p-5 text-center text-[13px] text-settings-text-secondary">{entries.length ? "No configs match these filters." : "No saved configs yet."}</div> : visible.map((entry) => (

          <div className="grid min-w-[1160px] grid-cols-[24px_minmax(130px,1fr)_130px_110px_110px_90px_430px] items-center gap-2 border-b border-settings-separator px-3 py-2 last:border-b-0" key={entry.id ?? `${entry.profile}/${entry.name}`}>
            <input aria-label={`Select ${entry.name}`} checked={selected.includes(entry.id ?? entry.name)} onChange={() => select(entry)} type="checkbox" />
            <div className="min-w-0"><p className="m-0 truncate text-[13px] text-settings-text-primary">{entry.name}</p><p className="m-0 text-[11px] text-settings-text-tertiary">{entry.auto_load ? "Auto-load" : state.selected_game === entry.profile ? "Active scope" : "Saved locally"}</p></div>
            <span className="truncate text-[12px] text-settings-text-secondary">{scope_label(entry)}</span>
            <span className="truncate text-[12px] text-settings-text-secondary">{entry.profile ? scope_label({ profile: entry.profile, scope: entry.profile }) : "Application"}</span>
            <span className="text-[12px] text-settings-text-secondary">{new Date(entry.modified_at_ms).toLocaleDateString()}</span>
            <span className="text-[12px] text-settings-text-secondary">{format_bytes(entry.size)}</span>
            <div className="flex gap-1"><__Button label="Load" on_click={() => void load_config(entry)} /><__Button icon={RiDownloadCloud2Line} label="Export" on_click={() => void export_entry(entry).catch((error) => set_error(error_text(error)))} /><__Button icon={RiFileCopyLine} label="Copy" on_click={() => void duplicate(entry)} /><__Button label="Rename" on_click={() => void duplicate(entry, true)} /><__Button label={entry.auto_load ? "Unset" : "Auto"} on_click={() => void set_auto_load(entry)} /><__Button icon={RiDeleteBinLine} label="Delete" on_click={() => void delete_config(entry)} tone="danger" /></div>
          </div>

        ))}
      </div>
      <__Notice description="Version 3 configs validate the entire payload before writing. Credentials, sessions, device secrets, and live process state are not part of the envelope." on_close={() => undefined} title="Transactional scoped configuration" />
    </div>

  );

}

function redacted_report(state: app_state, performance: runtime_perf | null) {

  return JSON.stringify({

    connection: state.connection,
    error: state.error,
    profile_error: state.profile_error,
    profile_status: state.profile_status,
    selected_game: state.selected_game,
    settings_revision: state.settings_revision,
    streamproof: state.streamproof,
    runtime: performance ? {

      alerts: performance.alerts,
      control: performance.control,
      dropped_frames: performance.dropped_frames,
      maintenance: performance.maintenance,
      present_fps: performance.present_fps,
      present_interval: performance.present_interval,
      refresh_hz: performance.refresh_hz,
      render: performance.render,
      trace_enabled: performance.trace_enabled,
      trace_events_buffered: performance.trace_events_buffered,

    } : null,
    target: {

      attached: state.target_pid !== null,
      version: state.target_version,

    },

  }, null, 2);

}

function __DiagnosticsPage({ state }: { state: app_state }) {

  const performance = use_runtime_performance();

  async function copy() {

    await navigator.clipboard.writeText(redacted_report(state, performance.state));

  }

  function download() {

    const blob = new Blob([redacted_report(state, performance.state)], { type: "application/json" });
    const href = URL.createObjectURL(blob);
    const link = document.createElement("a");

    link.download = "a7omic-diagnostics-redacted.json";
    link.href = href;
    link.click();
    URL.revokeObjectURL(href);

  }

  return (

    <div className="flex flex-col gap-6">
      <__SettingsGroup description="Reports exclude credentials, session IDs, raw device IDs, bridge tokens, and raw process memory." label="Redacted diagnostics">
        <__Card>
          <__Row label="Connection"><__Value>{state.connection}</__Value></__Row>
          <__Row label="Profile"><__Value>{state.selected_game ?? "None"}</__Value></__Row>
          <__Row label="Latest native error"><__Value>{state.error ?? state.profile_error ?? "None"}</__Value></__Row>
          <__Row label="Runtime performance"><__Value>{performance.state ? `${performance.state.present_fps.toFixed(1)} present FPS` : "Unavailable"}</__Value></__Row>
          <__Row label="Runtime trace"><__Value>{performance.state?.trace_enabled ? `${performance.state.trace_events_buffered} buffered events` : "Unavailable"}</__Value></__Row>
          <__Row label="Capture surfaces"><__Value>{`${Object.values(state.streamproof).filter((surface) => surface.applied).length}/3 applied`}</__Value></__Row>
          <__Row label="Copy report"><__Button icon={RiFileCopyLine} label="Copy" on_click={() => void copy()} /></__Row>
          <__Row label="Export report"><__Button icon={RiDownloadCloud2Line} label="Export" on_click={download} /></__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}

function __UpdatesPage() {

  return <__SettingsGroup label="Updates"><__Card><__Row description="No authoritative update service is exposed by the current backend" label="Update status"><__Unavailable /></__Row></__Card></__SettingsGroup>;

}

function __AboutPage() {

  const auth = use_auth_state();

  return <__SettingsGroup label="A7OMIC External"><__Card><__Row label="Release"><__Value>{auth.state?.release_id ?? "Unavailable"}</__Value></__Row><__Row label="Build"><__Value>{auth.state?.build_id ?? "Unavailable"}</__Value></__Row><__Row label="Settings storage"><__Value>Local, atomic</__Value></__Row></__Card></__SettingsGroup>;

}

function __DesignSystemPage() {

  return <__SettingsGroup description="This route is visible only in development builds." label="Design system"><__Card><__Row label="Settings shell"><__Value>V2 dense</__Value></__Row><__Row label="Motion"><__Value>motion/react</__Value></__Row></__Card></__SettingsGroup>;

}
