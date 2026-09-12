import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import { __SettingsNotice as __Notice } from "../components/__settings_controls";
import { get_runtime_mode, invoke_backend } from "../lib/__bridge";
import type { settings_patch, settings_snapshot, settings_store } from "../lib/__settings_state";
import {
  __universal_defaults,
  type macro_state,
  type universal_state,
} from "../lib/__universal";
import {
  __UniversalAutomation,
  type universal_macro_action,
} from "./__universal_automation";
import {
  __UniversalServer,
  type universal_server_state,
} from "./__universal_server";
import { __UniversalUtility } from "./__universal_utility";

export type universal_misc_page =
  | "universal_automation"
  | "universal_server"
  | "universal_utility";

type props = {

  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  page?: universal_misc_page | undefined;
  store?: settings_store | undefined;

};

const __empty_snapshot: settings_snapshot = {

  error: null,
  loading: false,
  pending_fields: [],
  revision: 0,
  save_state: "idle",
  state: null,

};

const __app_poll_ms    = 2_000;
const __native_poll_ms = 10_000;

function empty_subscribe() {

  return () => undefined;

}

function empty_snapshot() {

  return __empty_snapshot;

}

/**begin universal utilities */
export function __UniversalUtilities({ on_hotkey_change, page = "universal_utility", store }: props) {

  const __mode                            = get_runtime_mode();
  const __snapshot                        = useSyncExternalStore(
    store?.subscribe ?? empty_subscribe,
    store?.get_snapshot ?? empty_snapshot,
    store?.get_snapshot ?? empty_snapshot,
  );
  const __state                           = __snapshot.state;
  const __generation                      = useRef(__state?.target_generation);
  const [notice_hidden, set_notice_hidden]     = useState(false);
  const [runtime, set_runtime]                 = useState<universal_state | null>(null);
  const [runtime_error, set_runtime_error]     = useState<string | null>(null);
  const [listener_error, set_listener_error]   = useState<string | null>(null);
  const [macro_error, set_macro_error]         = useState<string | null>(null);
  const [macro_pending, set_macro_pending]     = useState(false);
  const [home, set_home]                       = useState<universal_server_state | null>(null);
  const [home_error, set_home_error]           = useState<string | null>(null);
  const [home_generation, set_home_generation] = useState<string | null>(null);
  const [home_loading, set_home_loading]       = useState(false);
  const [panic_error, set_panic_error]         = useState<string | null>(null);
  const [stopping, set_stopping]               = useState(false);
  const __runtime_control_version              = useRef(0);
  const __runtime_event_version                = useRef(0);
  const __runtime_effect_version               = useRef(0);
  const utilities                              = __state?.settings.universal.utilities ?? __universal_defaults.utilities;
  const __settings_ready                       = Boolean(store) && (
    __mode === "template" || Boolean(__state?.settings.application && !__snapshot.loading)
  );
  const __automation_available                 = __settings_ready && (
    __mode === "template" || (
      __state?.connection === "attached"
      && (__state.selected_game === "universal" || __state.selected_game === "hypershot")
      && __state.profile_status === "active"
    )
  );
  const __tools_available                      = __mode === "template" || Boolean(runtime?.session_tools && !runtime_error);
  const __home_ready                           = Boolean(
    home
    && !home_error
    && __state?.target_generation
    && home_generation === __state.target_generation
  );

  __generation.current = __state?.target_generation;

  useEffect(() => {

    set_notice_hidden(false);

  }, [__snapshot.error, __snapshot.loading, __state?.connection, __state?.profile_error, __state?.profile_status, listener_error, page]);

  useEffect(() => {

    const effect_version = ++__runtime_effect_version.current;

    __runtime_control_version.current += 1;
    __runtime_event_version.current += 1;
    set_runtime(null);
    set_runtime_error(null);
    set_listener_error(null);
    set_macro_error(null);
    set_macro_pending(false);
    if (page !== "universal_automation" || !__automation_available || __mode === "template") return;
    let active                      = true;
    let loading                     = false;
    let load_pending                = false;
    let request_version             = 0;
    let newest                      = 0;
    let poll: number | null         = null;
    let unlisten: UnlistenFn | null = null;
    const target_generation         = __state?.target_generation;

    function is_current(control?: number) {

      return active
        && __generation.current === target_generation
        && __runtime_effect_version.current === effect_version
        && (control === undefined || __runtime_control_version.current === control);

    }

    function receive(value: universal_state, source: "event" | "request") {

      if (!is_current() || (value.updated_at_ms ?? 0) < newest) return;
      if (source === "event") {

        request_version += 1;
        __runtime_event_version.current += 1;

      }
      newest = value.updated_at_ms ?? 0;
      set_runtime(value);
      set_runtime_error(null);

    }

    function failed(error: unknown, request: number, control: number) {

      if (is_current(control) && request === request_version) set_runtime_error(error instanceof Error ? error.message : String(error));

    }

    async function load_runtime() {

      if (!is_current()) return;
      if (loading) {

        load_pending = true;
        return;

      }
      loading       = true;
      load_pending  = false;
      const request = ++request_version;
      const control = __runtime_control_version.current;

      try {

        const value = await invoke_backend<universal_state>("get_universal_state");

        if (is_current(control) && request === request_version) receive(value, "request");

      } catch (error) {

        failed(error, request, control);

      } finally {

        loading = false;
        if (is_current() && load_pending) void load_runtime();

      }

    }

    function start_poll() {

      if (!is_current() || poll !== null) return;
      poll = window.setInterval(() => void load_runtime(), __mode === "app" ? __app_poll_ms : __native_poll_ms);

    }

    async function start_native() {

      try {

        const stop = await listen<universal_state>("app://universal-state", (event) => receive(event.payload, "event"));

        if (!is_current()) {

          stop();
          return;

        }
        unlisten = stop;

      } catch (error) {

        if (!is_current()) return;
        set_listener_error(error instanceof Error ? error.message : String(error));

      }
      if (!is_current()) return;
      void load_runtime();
      start_poll();

    }

    if (__mode === "native") void start_native();
    else {

      void load_runtime();
      start_poll();

    }
    return () => {

      active = false;
      __runtime_effect_version.current += 1;
      __runtime_control_version.current += 1;
      __runtime_event_version.current += 1;
      if (poll !== null) window.clearInterval(poll);
      unlisten?.();

    };

  }, [__automation_available, __mode, __state?.target_generation, page]);

  useEffect(() => {

    set_home(null);
    set_home_error(null);
    set_home_generation(null);
    set_home_loading(false);
    if (page !== "universal_server" || __mode === "template" || __state?.connection !== "attached" || !__state.target_generation) return;
    const target_generation = __state.target_generation;
    let active           = true;
    let loading          = false;
    let load_pending     = false;
    let request_version  = 0;
    const poll           = window.setInterval(() => void load_home(), __mode === "app" ? __app_poll_ms : __native_poll_ms);

    function is_current() {

      return active && __generation.current === target_generation;

    }

    function fail_home(error: unknown, request: number) {

      if (!is_current() || request !== request_version) return;
      set_home(null);
      set_home_generation(null);
      set_home_error(error instanceof Error ? error.message : String(error));

    }

    async function load_home() {

      if (loading) {

        load_pending = true;
        return;

      }
      loading      = true;
      load_pending = false;
      const request = ++request_version;
      if (is_current()) set_home_loading(true);

      try {

        const value = await invoke_backend<universal_server_state>("get_v2_home_state");

        if (!is_current() || request !== request_version) return;
        if (value.target_generation !== target_generation) {

          fail_home("Server status response did not match the current target generation.", request);
          return;

        }
        set_home(value);
        set_home_generation(target_generation);
        set_home_error(null);

      } catch (error) {

        fail_home(error, request);

      } finally {

        loading = false;
        if (is_current() && request === request_version) set_home_loading(false);
        if (is_current() && load_pending) void load_home();

      }

    }

    void load_home();
    return () => {

      active = false;
      window.clearInterval(poll);

    };

  }, [__mode, __state?.connection, __state?.target_generation, page]);

  useEffect(() => () => {

    void store?.flush_slider();

  }, [store]);

  function save_tools(patch: settings_patch, slider = false) {

    if (!__automation_available || !__tools_available || !store) return;
    if (slider) store.queue_slider(patch);
    else void store.update(patch);

  }

  async function macro_action(action: universal_macro_action) {

    const target_generation = __state?.target_generation;
    const macro             = runtime?.session_tools?.macro_recorder;

    if (!target_generation || macro_pending || !macro || __mode === "template") return;
    const __control       = ++__runtime_control_version.current;
    const __event_version = __runtime_event_version.current;
    set_macro_pending(true);
    set_macro_error(null);
    try {

      const receipt = await invoke_backend<macro_state>("set_macro_action", { action, targetGeneration: target_generation });

      if (__generation.current === target_generation && __control === __runtime_control_version.current && __event_version === __runtime_event_version.current) set_runtime((current) => current?.session_tools
        ? { ...current, session_tools: { ...current.session_tools, macro_recorder: receipt } }
        : current);

    } catch (error) {

      if (__generation.current === target_generation && __control === __runtime_control_version.current && __event_version === __runtime_event_version.current) set_macro_error(error instanceof Error ? error.message : String(error));

    } finally {

      if (__generation.current === target_generation && __control === __runtime_control_version.current) set_macro_pending(false);

    }

  }

  async function stop_runtime() {

    if (__mode === "template" || stopping) return;
    set_stopping(true);
    set_panic_error(null);
    try {

      await invoke_backend("panic_stop");

    } catch (error) {

      set_panic_error(error instanceof Error ? error.message : String(error));

    } finally {

      set_stopping(false);

    }

  }

  const __unavailable_reason = __settings_ready
    ? page === "universal_automation" && !__automation_available
      ? __state?.profile_status === "error"
        ? __state.profile_error ?? "Universal automation stopped after a runtime error."
        : __state?.connection !== "attached"
          ? "Attach the verified Roblox target before changing automation."
          : "Run the Universal profile before changing automation."
      : null
    : !store
      ? "The shared settings owner is unavailable."
      : __snapshot.loading
        ? "Checking application settings."
        : "Application settings are unavailable.";
  const __runtime_notice     = page === "universal_automation" ? listener_error : null;
  const __notice_description = __snapshot.error ?? __runtime_notice ?? __unavailable_reason;
  const __notice_title       = __snapshot.error && __settings_ready
    ? "Utility settings were not saved"
    : __runtime_notice
      ? "Automation event stream unavailable"
      : "Misc controls unavailable";

  return (

    <div className="flex min-w-0 flex-col gap-6" data-layout="grouped-rows">
      {!notice_hidden && __notice_description ? <__Notice description={__notice_description} on_close={() => set_notice_hidden(true)} title={__notice_title} tone="warning" /> : null}
      <fieldset aria-label="Universal utility controls" className="contents">
        {page === "universal_automation" && <__UniversalAutomation
          available={__automation_available}
          command_available={__mode !== "template"}
          macro_error={macro_error}
          macro_pending={macro_pending}
          on_hotkey_change={on_hotkey_change}
          on_macro_action={(action) => void macro_action(action)}
          runtime={runtime}
          runtime_error={runtime_error}
          save={save_tools}
          settings={utilities}
          tools_available={__tools_available}
        />}
        {page === "universal_server" && <__UniversalServer actions_ready={__home_ready} home={home} home_error={home_error} home_loading={home_loading} ready={__settings_ready} state={__state} store={store} />}
        {page === "universal_utility" && <__UniversalUtility command_available={__mode !== "template"} panic_error={panic_error} ready={__settings_ready} state={__state} stopping={stopping} stop_runtime={() => void stop_runtime()} store={store} />}
      </fieldset>
    </div>

  );

}
