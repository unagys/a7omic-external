import { useMemo, useSyncExternalStore } from "react";
import type { settings_snapshot, settings_store } from "./__store";

const __empty_snapshot: settings_snapshot = {

  error: null,
  loading: false,
  pending_fields: [],
  revision: 0,
  save_state: "idle",
  state: null

};

function empty_subscribe() {

  return () => undefined;

}

/**begin shallow equal */
export function shallow_equal<value>(left: value, right: value) {

  if (Object.is(left, right)) return true;
  if (!left || !right || typeof left !== "object" || typeof right !== "object") return false;
  const keys = Object.keys(left);

  return (

    keys.length === Object.keys(right).length &&
    keys.every(
      (key) =>
        Object.prototype.hasOwnProperty.call(right, key) &&
        Object.is((left as Record<string, unknown>)[key], (right as Record<string, unknown>)[key])
    )

  );

}

/**begin use settings */
export function use_settings<value>(
  store: settings_store | undefined,
  select: (snapshot: settings_snapshot) => value,
  equal: (left: value, right: value) => boolean = Object.is
) {

  const get_snapshot = useMemo(() => {

    let previous: settings_snapshot | undefined;
    let selected: value;

    return () => {

      const snapshot = store?.get_snapshot() ?? __empty_snapshot;

      if (snapshot !== previous) {
        const next = select(snapshot);

        if (previous === undefined || !equal(selected, next)) selected = next;
        previous = snapshot;
      }

      return selected;

    };

  }, [store, select, equal]);

  return useSyncExternalStore(store?.subscribe ?? empty_subscribe, get_snapshot, get_snapshot);

}
