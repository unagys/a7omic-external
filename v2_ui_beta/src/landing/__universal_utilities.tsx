import { useEffect, useState, useSyncExternalStore } from "react";

import {
  __SettingsColorPicker as __ColorPicker,
  __SettingsNotice as __Notice,
  __SettingsSlider as __Slider,
  __SettingsToggle as __Toggle,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __Row,
} from "../components/__settings_frame";
import { get_runtime_mode } from "../lib/__bridge";
import type { settings_snapshot, settings_store } from "../lib/__settings_state";
import {
  __universal_defaults,
  type universal_crosshair_settings,
} from "../lib/__universal";

const __empty_snapshot: settings_snapshot = {

  error: null,
  loading: false,
  pending_fields: [],
  revision: 0,
  save_state: "idle",
  state: null,

};

function empty_subscribe() {

  return () => undefined;

}

function empty_snapshot() {

  return __empty_snapshot;

}

/**begin universal utilities */
export function __UniversalUtilities({ store }: { store?: settings_store | undefined }) {

  const __mode                         = get_runtime_mode();
  const __snapshot                     = useSyncExternalStore(
    store?.subscribe ?? empty_subscribe,
    store?.get_snapshot ?? empty_snapshot,
    store?.get_snapshot ?? empty_snapshot,
  );
  const [crosshair, set_crosshair]      = useState<universal_crosshair_settings>(__universal_defaults.utilities.crosshair);
  const [notice_hidden, set_notice_hidden] = useState(false);
  const __state                        = __snapshot.state;
  const __available                    = Boolean(store) && (
    __mode === "template" || (
      __state?.connection === "attached"
      && __state.selected_game === "universal"
      && __state.profile_status === "active"
    )
  );

  useEffect(() => {

    const next = __snapshot.state?.settings.universal?.utilities.crosshair;

    if (next) set_crosshair(next);

  }, [__snapshot.revision, __snapshot.state]);

  useEffect(() => {

    set_notice_hidden(false);

  }, [__snapshot.error, __snapshot.loading, __state?.connection, __state?.profile_error, __state?.profile_status]);

  function save(values: Partial<universal_crosshair_settings>, delayed = false) {

    if (!__available || !store) return;
    set_crosshair((current) => ({ ...current, ...values }));
    const patch = { universal: { utilities: { crosshair: values } } };

    if (delayed) store.queue_slider(patch);
    else void store.update(patch);

  }

  const __unavailable_reason = __available
    ? null
    : !store
      ? "The shared settings owner is unavailable."
      : __snapshot.loading
        ? "Checking the active Universal session."
        : __state?.profile_status === "error"
          ? __state.profile_error ?? "Universal utilities stopped after a runtime error."
          : __snapshot.error
            ?? (__state?.connection !== "attached"
              ? "Attach the verified Roblox target before changing utilities."
              : "Run the Universal profile before changing utilities.");
  const __notice_description = __snapshot.error ?? __unavailable_reason;
  const __notice_title       = __snapshot.error && __available
    ? "Crosshair settings were not saved"
    : "Utilities unavailable";

  return (

    <div className="flex min-w-0 flex-col gap-6" data-layout="grouped-rows">
      {!notice_hidden && __notice_description ? <__Notice
        description={__notice_description}
        on_close={() => set_notice_hidden(true)}
        title={__notice_title}
        tone="warning"
      /> : null}
      <fieldset aria-label="Universal utility controls" className="contents" disabled={!__available}>
        <__SettingsGroup label="Crosshair">
          <__Card>
            <__Row description="Draw a fixed crosshair at the center of the Roblox viewport." label="Enabled">
              <__Toggle checked={crosshair.enabled} label="Crosshair enabled" on_change={(enabled) => save({ enabled })} />
            </__Row>
            <__Row label="Color">
              <__ColorPicker label="Crosshair color" on_change={(color) => save({ color })} value={crosshair.color} />
            </__Row>
            <__Row label="Size">
              <__Slider label="Crosshair size" max={30} min={2} on_change={(size) => save({ size }, true)} step={1} suffix=" px" value={crosshair.size} />
            </__Row>
            <__Row label="Gap">
              <__Slider label="Crosshair gap" max={20} min={0} on_change={(gap) => save({ gap }, true)} step={1} suffix=" px" value={crosshair.gap} />
            </__Row>
            <__Row label="Thickness">
              <__Slider label="Crosshair thickness" max={5} min={1} on_change={(thickness) => save({ thickness }, true)} step={0.5} suffix=" px" value={crosshair.thickness} />
            </__Row>
          </__Card>
        </__SettingsGroup>
      </fieldset>
    </div>

  );

}
