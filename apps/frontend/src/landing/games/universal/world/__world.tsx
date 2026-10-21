import { use_settings } from "../../../../lib/settings/__use_settings";
import { useEffect, useRef, useState } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import {
  __settings_button as __Button,
  __settings_notice as __Notice
} from "../../../../components/controls/settings/__controls";
import { __settings_card as __Card, __settings_row as __Row } from "../../../../components/layout/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../../../../lib/bridge/__bridge";
import type { app_state, settings_patch, settings_snapshot, settings_store } from "../../../../lib/settings/__store";
import {
  __universal_defaults,
  type freecam_teleport,
  type universal_settings,
  type universal_state
} from "../../../../lib/__universal";
import { __universal_camera as __UniversalCamera, type universal_camera_settings } from "./__camera";
import { __universal_lighting as __UniversalLighting } from "./__lighting";

export type universal_world_page = "universal_lighting" | "universal_camera";

type world_app_state = app_state & {
  settings: app_state["settings"] & {
    universal: universal_settings;
  };
};

type props = {
  on_hotkey_change?: ((id: string, keybind: number) => void) | undefined;
  page?: universal_world_page | undefined;
  store?: settings_store | undefined;
};

type runtime_receipt = universal_state & {
  target_generation?: string | null;
};

type teleport_receipt = freecam_teleport & {
  target_generation?: string | null;
};

function same_runtime(left: universal_state | null, right: universal_state) {

  return (

    Boolean(left) === Boolean(right) &&
    Boolean(left?.freecam) === Boolean(right.freecam) &&
    left?.freecam?.active === right.freecam?.active &&
    left?.freecam?.cleanup_pending === right.freecam?.cleanup_pending &&
    left?.freecam?.error === right.freecam?.error &&
    Boolean(left?.freecam?.position) === Boolean(right.freecam?.position)

  );

}

function same_panel(left: settings_snapshot, right: settings_snapshot) {

  return (

    Boolean(left.state) === Boolean(right.state) &&
    left.state?.state_epoch === right.state?.state_epoch &&
    left.error === right.error &&
    left.loading === right.loading &&
    left.save_state === right.save_state &&
    left.revision === right.revision &&
    left.state?.connection === right.state?.connection &&
    left.state?.selected_game === right.state?.selected_game &&
    left.state?.profile_status === right.state?.profile_status &&
    left.state?.profile_error === right.state?.profile_error &&
    left.state?.target_generation === right.state?.target_generation &&
    left.state?.settings.universal.world === right.state?.settings.universal.world &&
    left.state?.settings.universal.player_mods.camera_fov === right.state?.settings.universal.player_mods.camera_fov &&
    left.state?.settings.universal.utilities.freecam === right.state?.settings.universal.utilities.freecam

  );

}

const __camera_defaults: universal_camera_settings = {

  camera_fov: __universal_defaults.player_mods.camera_fov,
  freecam: __universal_defaults.utilities.freecam

};

const __runtime_poll_ms  = 1_000;
const __runtime_stale_ms = 3_000;

function error_text(error: unknown) {

  return error instanceof Error ? error.message : String(error);

}

function freecam_ready(runtime: universal_state | null) {

  return Boolean(runtime?.freecam?.position && !runtime.freecam.error && !runtime.freecam.cleanup_pending);

}

/**begin universal world */
export function __universal_world({ on_hotkey_change, page = "universal_lighting", store }: props) {

  const __mode                                   = get_runtime_mode();
  const __snapshot                               = use_settings(store, (snapshot) => snapshot, same_panel);
  const __state                                  = __snapshot.state as world_app_state | null;
  const [lighting, set_lighting]                 = useState<universal_settings["world"]>(__universal_defaults.world);
  const [camera, set_camera]                     = useState<universal_camera_settings>(__camera_defaults);
  const [notice_hidden, set_notice_hidden]       = useState(false);
  const __runtime_view                           = useRef<universal_state | null>(null);
  const [runtime, set_runtime]                   = useState<universal_state | null>(null);
  const [runtime_error, set_runtime_error]       = useState<string | null>(null);
  const [runtime_verified, set_runtime_verified] = useState(false);
  const [teleport, set_teleport]                 = useState<freecam_teleport | null>(null);
  const [teleport_error, set_teleport_error]     = useState<string | null>(null);
  const [teleport_pending, set_teleport_pending] = useState(false);
  const __control_version                        = useRef(0);
  const __generation_version                     = useRef(0);
  const __target_generation                      = __state?.target_generation ?? null;
  const __generation                             = useRef(__target_generation);
  const __runtime                                = useRef(runtime);
  const __runtime_verified                       = useRef(runtime_verified);
  const __settings_ready                         =
    __mode === "template" || Boolean(store && __state?.settings.universal && !__snapshot.loading);
  const __available                              =
    __settings_ready &&
    (__mode === "template" ||
      (__state?.connection === "attached" &&
        (__state.selected_game === "universal" || __state.selected_game === "hypershot") &&
        __state.profile_status === "active"));
  const __can_disable                            =
    __mode !== "template" &&
    __settings_ready &&
    __state?.profile_status === "error" &&
    (camera.camera_fov.binding.enabled ||
      camera.freecam.binding.enabled ||
      lighting.time.enabled ||
      lighting.brightness.enabled ||
      lighting.exposure?.enabled ||
      lighting.ambient.enabled ||
      lighting.fog.enabled);

  __generation.current = __target_generation;
  __runtime_verified.current = runtime_verified;

  useEffect(() => {

    const universal = (__snapshot.state as world_app_state | null)?.settings.universal;

    if (!universal) return;
    set_lighting(universal.world);
    set_camera({
      camera_fov: universal.player_mods.camera_fov,
      freecam: universal.utilities?.freecam ?? __universal_defaults.utilities.freecam
    });

  }, [__snapshot.revision, __snapshot.state]);

  useEffect(() => {

    const __effect_version = ++__generation_version.current;

    __control_version.current += 1;
    __runtime.current = null;
    __runtime_verified.current = false;
    __runtime_view.current = null;
    set_runtime(null);
    set_runtime_error(null);
    set_runtime_verified(false);
    set_teleport(null);
    set_teleport_error(null);
    set_teleport_pending(false);

    if (page !== "universal_camera" || !__available || __mode === "template" || !__target_generation) return;

    const __expected_generation       = __target_generation;
    let __active                      = true;
    let __loading                     = false;
    let __load_pending                = false;
    let __request_version             = 0;
    let __newest                      = 0;
    let __healthy                     = false;
    let __poll: number | null         = null;
    let __stale: number | null        = null;
    let __unlisten: UnlistenFn | null = null;

    function is_current() {

      return (

        __active && __generation.current === __expected_generation && __generation_version.current === __effect_version

      );

    }

    function clear_stale() {

      if (__stale !== null) window.clearTimeout(__stale);
      __stale = null;

    }

    function fail_runtime(error: unknown) {

      if (!is_current()) return;
      clear_stale();
      __healthy = false;
      __control_version.current += 1;
      __runtime_verified.current = false;
      set_runtime_error(error_text(error));
      set_runtime_verified(false);
      set_teleport(null);
      set_teleport_pending(false);

    }

    function arm_stale() {

      clear_stale();
      __stale = window.setTimeout(() => {

        fail_runtime("Universal runtime receipt is stale.");
        start_poll();

      }, __runtime_stale_ms);

    }

    function receive(value: runtime_receipt, source: "event" | "request") {

      if (!is_current()) return;
      if (source === "event" && __poll !== null) {
        window.clearInterval(__poll);
        __poll = null;
      }
      if (value.target_generation !== undefined && value.target_generation !== __expected_generation) {
        fail_runtime("Universal runtime response did not match the current target generation.");
        return;
      }
      const __updated_at = value.updated_at_ms ?? 0;

      if (__updated_at < __newest) return;
      const was_ready = freecam_ready(__runtime.current);

      __newest = __updated_at;
      __request_version += 1;
      __runtime.current = value;
      __runtime_verified.current = true;
      if (!same_runtime(__runtime_view.current, value)) {
        __runtime_view.current = value;
        set_runtime(value);
      }
      if (!__healthy) {
        set_runtime_error(null);
        set_runtime_verified(true);
      }
      __healthy = true;
      if (!freecam_ready(value)) {
        __control_version.current += 1;
        if (was_ready) {
          set_teleport(null);
          set_teleport_pending(false);
        }
      }
      arm_stale();

    }

    async function load_runtime() {

      if (__loading) {
        __load_pending = true;
        return;
      }
      __loading = true;
      __load_pending = false;
      const __request = ++__request_version;
      const __control = __control_version.current;

      try {
        const __next = await invoke_backend<runtime_receipt>("get_universal_state");

        if (is_current() && __request === __request_version && __control === __control_version.current)
          receive(__next, "request");
      } catch (error) {
        if (is_current() && __request === __request_version && __control === __control_version.current)
          fail_runtime(error);
      } finally {
        __loading = false;
        if (is_current() && __load_pending) void load_runtime();
      }

    }

    function start_poll() {

      if (__poll !== null || !is_current()) return;
      __poll = window.setInterval(() => void load_runtime(), __runtime_poll_ms);

    }

    async function start_native() {

      try {
        const unlisten = await listen<runtime_receipt>("app://universal-state", (event) =>
          receive(event.payload, "event")
        );

        if (!is_current()) {
          unlisten();
          return;
        }
        __unlisten = unlisten;
      } catch (error) {
        if (!is_current()) return;
        fail_runtime(error);
        start_poll();
      }
      if (is_current()) void load_runtime();

    }

    if (__mode === "native") void start_native();
    else {
      void load_runtime();
      start_poll();
    }

    return () => {

      __active = false;
      clear_stale();
      if (__poll !== null) window.clearInterval(__poll);
      __unlisten?.();

    };

  }, [__available, __mode, __target_generation, page]);

  useEffect(
    () => () => {

      void store?.flush_slider();

    },
    [store]
  );

  function save(patch: settings_patch, update: () => void, delayed = false) {

    if (!__available) return;
    update();
    if (__mode === "template" || !store) return;

    if (delayed) store.queue_slider(patch);
    else void store.update(patch);

  }

  function save_lighting(patch: Record<string, unknown>, next: universal_settings["world"], delayed = false) {

    save({ universal: { world: patch } }, () => set_lighting(next), delayed);

  }

  function save_camera(patch: settings_patch, next: universal_camera_settings, delayed = false) {

    save(patch, () => set_camera(next), delayed);

  }

  async function set_teleport_destination(confirm: boolean) {

    const __expected_generation = __generation.current;
    const __ticket              = confirm ? teleport?.ticket : null;

    if (
      __mode === "template" ||
      !__expected_generation ||
      teleport_pending ||
      (confirm && !__ticket) ||
      !__runtime_verified.current ||
      !freecam_ready(__runtime.current)
    )
      return;
    const __version = ++__control_version.current;

    set_teleport_pending(true);
    set_teleport_error(null);
    try {
      const __receipt = await invoke_backend<teleport_receipt>("set_freecam_teleport", {
        targetGeneration: __expected_generation,
        ticket: __ticket
      });

      if (__generation.current !== __expected_generation || __control_version.current !== __version) return;
      if (__receipt.target_generation !== undefined && __receipt.target_generation !== __expected_generation) {
        set_teleport(null);
        set_teleport_error("Teleport response did not match the current target generation.");
        return;
      }
      if (!__runtime_verified.current || !freecam_ready(__runtime.current)) {
        set_teleport(null);
        set_teleport_error("Freecam state changed before the teleport response was verified.");
        return;
      }
      set_teleport(__receipt);
    } catch (error) {
      if (__generation.current === __expected_generation && __control_version.current === __version) {
        set_teleport(null);
        set_teleport_error(error_text(error));
      }
    } finally {
      if (__generation.current === __expected_generation && __control_version.current === __version)
        set_teleport_pending(false);
    }

  }

  function cancel_teleport() {

    __control_version.current += 1;
    set_teleport(null);
    set_teleport_error(null);
    set_teleport_pending(false);

  }

  function disable_world() {

    if (!__can_disable || !store) return;
    void store.update({
      universal: {
        player_mods: { camera_fov: { binding: { enabled: false } } },
        utilities: { freecam: { binding: { enabled: false } } },
        world: {
          ambient: { enabled: false },
          brightness: { enabled: false },
          exposure: { enabled: false },
          fog: { enabled: false },
          sky: { enabled: false },
          time: { enabled: false }
        }
      }
    });

  }

  const __unavailable_reason =
    __mode === "template" || __available
      ? null
      : __snapshot.loading
        ? "Checking the active Universal session."
        : __state?.profile_status === "error"
          ? (__state.profile_error ?? "Universal world controls stopped after a runtime error.")
          : (__snapshot.error ??
            (__state?.connection !== "attached"
              ? "Attach the verified Roblox target before changing world values."
              : "Run the Universal profile before changing world values."));
  const __notice_description = __snapshot.error ?? __unavailable_reason;
  const __notice_title       =
    __snapshot.error && __available ? "World settings were not saved" : "World controls unavailable";

  useEffect(() => {

    set_notice_hidden(false);

  }, [__notice_description, __notice_title]);

  return (

    <div className="flex min-w-0 flex-col gap-6" data-layout="grouped-rows" data-universal-page="world">
      {__notice_description && !notice_hidden ? (
        <__Notice
          description = {__notice_description}
          on_close    = {() => set_notice_hidden(true)}
          title       = {__notice_title}
          tone        = "warning"
        />
      ) : null}
      {__can_disable && (
        <__Card>
          <__Row
            description = "Turn off saved camera and lighting overrides before starting Universal again."
            label       = "Saved overrides"
          >
            <__Button
              disabled = {__snapshot.save_state === "saving"}
              label    = "Disable world controls"
              on_click = {disable_world}
            />
          </__Row>
        </__Card>
      )}
      <fieldset aria-label="Universal world controls" className="contents" disabled={!__available}>
        {page === "universal_lighting" && <__UniversalLighting save={save_lighting} settings={lighting} />}
        {page === "universal_camera" && (
          <__UniversalCamera
            cancel_teleport   = {cancel_teleport}
            command_available = {__mode !== "template"}
            confirm_teleport  = {() => void set_teleport_destination(true)}
            on_hotkey_change  = {on_hotkey_change}
            review_teleport   = {() => void set_teleport_destination(false)}
            runtime           = {runtime}
            runtime_error     = {runtime_error}
            runtime_verified  = {runtime_verified}
            save              = {save_camera}
            settings          = {camera}
            teleport          = {teleport}
            teleport_error    = {teleport_error}
            teleport_pending  = {teleport_pending}
          />
        )}
      </fieldset>
    </div>

  );

}
