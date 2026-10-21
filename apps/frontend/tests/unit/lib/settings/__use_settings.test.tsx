import { Profiler } from "react";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { settings_snapshot, settings_store } from "../../../../src/lib/settings/__store";
import { shallow_equal, use_settings } from "../../../../src/lib/settings/__use_settings";

function create_store(error = "first") {

  let snapshot: settings_snapshot = {
    error,
    loading: false,
    pending_fields: [],
    revision: 0,
    save_state: "idle",
    state: null
  };
  const listeners                 = new Set<() => void>();
  const store: settings_store = {

    flush_slider: async () => undefined,
    get_snapshot: () => snapshot,
    queue_slider: () => undefined,
    retry: async () => undefined,
    start: async () => undefined,
    stop: () => undefined,
    subscribe(listener) {

      listeners.add(listener);
      return () => {

        listeners.delete(listener);

      };

    },
    update: async () => ({ error: null, state: null, status: "saved" })

  };

  function emit(patch: Partial<settings_snapshot>) {

    snapshot = { ...snapshot, ...patch };
    for (const listener of listeners) listener();

  }

  return { emit, listeners, store };

}

function select_error(snapshot: settings_snapshot) {

  return { text: snapshot.error };

}

function select_save(snapshot: settings_snapshot) {

  return { text: snapshot.save_state };

}

function __probe({
  store,
  select = select_error
}: {
  store?: settings_store | undefined;
  select?: typeof select_error;
}) {

  const value = use_settings(store, select, shallow_equal);

  return <output data-testid="selection">{value.text ?? "empty"}</output>;

}

const __Probe = __probe;

describe("settings selection", () => {

  afterEach(cleanup);

  it("skips unrelated commits and publishes a real branch change synchronously", () => {

    const { emit, store } = create_store();
    const commits         = vi.fn();

    render(
      <Profiler id="selection" onRender={commits}>
        <__Probe store={store} />
      </Profiler>
    );
    commits.mockClear();
    for (let index = 0; index < 100; index += 1) act(() => emit({ revision: index + 1 }));
    expect(commits.mock.calls.length).toBe(0);
    act(() => emit({ error: "changed" }));
    expect(screen.getByTestId("selection").textContent).toBe("changed");
    expect(commits.mock.calls.length).toBe(1);

  });

  it("reselects the same snapshot when the selector changes", () => {

    const { store }    = create_store();
    const { rerender } = render(<__Probe store={store} />);

    expect(screen.getByTestId("selection").textContent).toBe("first");
    rerender(<__Probe select={select_save} store={store} />);
    expect(screen.getByTestId("selection").textContent).toBe("idle");

  });

  it("switches stores and optional defaults without retaining a stale subscription", () => {

    const first        = create_store("first");
    const second       = create_store("second");
    const { rerender } = render(<__Probe store={first.store} />);

    rerender(<__Probe store={second.store} />);
    expect(screen.getByTestId("selection").textContent).toBe("second");
    expect(first.listeners.size).toBe(0);
    expect(second.listeners.size).toBe(1);
    act(() => first.emit({ error: "stale" }));
    expect(screen.getByTestId("selection").textContent).toBe("second");
    rerender(<__Probe />);
    expect(screen.getByTestId("selection").textContent).toBe("empty");
    expect(second.listeners.size).toBe(0);
    rerender(<__Probe store={first.store} />);
    expect(screen.getByTestId("selection").textContent).toBe("stale");

  });

  it("applies a changed equality function to the current store value", () => {

    const { emit, store } = create_store();
    const equal           = () => true;

    function __equality({ compare }: { compare: typeof shallow_equal }) {

      const value = use_settings(store, select_error, compare);

      return <output data-testid="selection">{value.text}</output>;

    }

    const __Equality = __equality;

    const { rerender } = render(<__Equality compare={equal} />);

    act(() => emit({ error: "newest" }));
    expect(screen.getByTestId("selection").textContent).toBe("first");
    rerender(<__Equality compare={shallow_equal} />);
    expect(screen.getByTestId("selection").textContent).toBe("newest");

  });

});
