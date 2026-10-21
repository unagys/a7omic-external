import { useLayoutEffect } from "react";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  __application_defaults,
  type app_state,
  type settings_patch,
  type settings_store
} from "../../../../../src/lib/settings/__store";
import { __universal_defaults } from "../../../../../src/lib/__universal";
import { __universal_server_browser as __UniversalServerBrowser } from "../../../../../src/landing/games/universal/server/__server_browser";
import {
  __universal_utilities as __UniversalUtilities,
  type universal_misc_page
} from "../../../../../src/landing/games/universal/__utilities";

const __bridge = vi.hoisted(() => ({
  invoke: vi.fn(),
  listen: vi.fn(),
  listeners: new Map<string, (event: { payload: unknown }) => void>(),
  mode: "native" as "app" | "native" | "template"
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: __bridge.listen
}));

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => __bridge.mode,
  invoke_backend: __bridge.invoke
}));

function create_store(active = true, target_generation = "misc-session", target_place_id = 987654321) {

  const update       = vi.fn();
  const queue_slider = vi.fn();
  const state = {

    connection: active ? "attached" : "searching",
    profile_error: null,
    profile_status: active ? "active" : "idle",
    selected_game: active ? "universal" : null,
    settings: {
      application: structuredClone(__application_defaults),
      universal: structuredClone(__universal_defaults)
    },
    target_generation: active ? target_generation : null,
    target_place_id: active ? target_place_id : null

  } as unknown as app_state;

  let confirmed = state;
  const barrier = vi.fn().mockImplementation(() => Promise.resolve({ error: null, state: confirmed, status: "saved" }));
  const snapshot = {

    error: null,
    loading: false,
    pending_fields: [],
    revision: 1,
    save_state: "idle",
    state

  } as const;

  update.mockImplementation((patch: settings_patch) => {

    const next    = structuredClone(state);
    const enabled = patch.application?.preferences?.behavior?.auto_reconnect;

    if (typeof enabled === "boolean") next.settings.application.preferences.behavior.auto_reconnect = enabled;
    confirmed = next;
    return Promise.resolve({ error: null, state: next, status: "saved" });

  });
  const store = {

    barrier,
    flush_slider: vi.fn().mockResolvedValue(undefined),
    get_snapshot: () => snapshot,
    queue_slider,
    subscribe: () => () => undefined,
    update

  } as unknown as settings_store;

  return { barrier, queue_slider, state, store, update };

}

function deferred<T>() {

  let reject!: (reason?: unknown) => void;
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((resolve_promise, reject_promise) => {

    reject = reject_promise;
    resolve = resolve_promise;

  });

  return { promise, reject, resolve };

}

async function flush() {

  await act(async () => {

    await Promise.resolve();
    await Promise.resolve();

  });

}

function home_state(player_count: number, target_generation?: string | null) {

  return {
    job_id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    player_count,
    server_region: "United States",
    server_capacity: 20,
    ...(target_generation === undefined ? {} : { target_generation })
  };

}

function runtime_state(status: "empty" | "recording", updated_at_ms: number) {

  return {
    ...__runtime,
    session_tools: {
      ...__runtime.session_tools,
      macro_recorder: { ...__runtime.session_tools.macro_recorder, status }
    },
    updated_at_ms
  };

}

function render_page(page: universal_misc_page, active = true) {

  const owner = create_store(active);
  const view  = render(<__UniversalUtilities page={page} store={owner.store} />);

  return { ...owner, ...view };

}

function __generation_commit({ fire, store }: { fire?: (() => void) | undefined; store: settings_store }) {

  useLayoutEffect(() => {

    fire?.();

  }, [fire]);

  return <__UniversalUtilities page="universal_automation" store={store} />;

}

const __GenerationCommit = __generation_commit;

const __runtime = {

  active: true,
  input_allowed: true,
  input_block_reason: null,
  session_tools: {
    anti_afk: { error: null, status: "disabled", submitted: 0 },
    auto_clicker: { error: null, status: "disabled", submitted: 0 },
    macro_recorder: { duration_ms: 0, error: null, events: 0, status: "empty", submitted: 0 }
  },
  updated_at_ms: 1

};

describe("Universal misc leaf pages", () => {

  afterEach(() => {

    cleanup();
    vi.useRealTimers();

  });

  beforeEach(() => {

    __bridge.invoke.mockReset();
    __bridge.listen.mockReset();
    __bridge.listen.mockImplementation((name: string, listener: (event: { payload: unknown }) => void) => {

      __bridge.listeners.set(name, listener);
      return Promise.resolve(() => __bridge.listeners.delete(name));

    });
    __bridge.listeners.clear();
    __bridge.mode = "native";

  });

  it("maps the working Automation controls", async () => {

    __bridge.invoke.mockImplementation((command: string) =>
      Promise.resolve(
        command === "set_macro_action"
          ? { ...__runtime.session_tools.macro_recorder, status: "armed_record" }
          : __runtime
      )
    );
    const { container, queue_slider, update } = render_page("universal_automation");
    const page                                = container.querySelector<HTMLElement>("[data-misc-page='automation']")!;

    await waitFor(() => expect(within(page).getByRole("switch", { name: "Auto Clicker enabled" })).toBeEnabled());
    expect(
      Array.from(page.querySelectorAll(":scope > fieldset > fieldset > section")).map(
        (section) => section.querySelector("p")?.textContent
      )
    ).toEqual(["Auto Clicker", "Macro", "Anti-AFK"]);
    fireEvent.click(within(page).getByRole("switch", { name: "Auto Clicker enabled" }));
    fireEvent.change(within(page).getByRole("slider", { name: "Auto Clicker CPS" }), { target: { value: "14" } });
    fireEvent.click(within(page).getByRole("switch", { name: "Anti-AFK enabled" }));
    fireEvent.change(within(page).getByRole("slider", { name: "Anti-AFK idle time" }), { target: { value: "300" } });

    expect(update).toHaveBeenCalledWith({ universal: { utilities: { auto_clicker: { binding: { enabled: true } } } } });
    expect(queue_slider).toHaveBeenCalledWith({
      universal: { utilities: { auto_clicker: { clicks_per_second: 14 } } }
    });
    expect(update).toHaveBeenCalledWith({ universal: { utilities: { anti_afk: { binding: { enabled: true } } } } });
    expect(queue_slider).toHaveBeenCalledWith({ universal: { utilities: { anti_afk: { idle_seconds: 300 } } } });

    fireEvent.click(within(page).getByRole("button", { name: "Record macro" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("set_macro_action", {
        action: "record",
        targetGeneration: "misc-session"
      })
    );
    await screen.findByText("Waiting for Roblox focus");

    for (const label of [
      "Auto Clicker variation unavailable",
      "Auto Clicker left click type unavailable",
      "Auto Clicker right click type unavailable",
      "Macro enabled unavailable",
      "Macro loop unavailable",
      "Macro playback speed unavailable",
      "Macro keybind unavailable"
    ])
      expect(within(page).queryByLabelText(label)).toBeNull();
    expect(screen.queryByRole("switch", { name: "FPS Counter" })).toBeNull();

  });

  it("renders the working Server statuses and actions", async () => {

    const write_text = vi.fn().mockResolvedValue(undefined);

    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: write_text } });
    __bridge.invoke.mockImplementation((command: string, args?: { serverId?: string | null }) => {

      if (command === "get_v2_home_state") return Promise.resolve(home_state(7, "misc-session"));
      if (command === "get_v2_server_list")
        return Promise.resolve({
          current_job_id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
          next_page_cursor: "next-page",
          place_id: "987654321",
          previous_page_cursor: null,
          servers: [
            {
              current: true,
              fps: 59.9,
              id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
              joinable: true,
              max_players: 20,
              ping_ms: 82,
              playing: 7
            },
            {
              current: false,
              fps: 60,
              id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
              joinable: true,
              max_players: 20,
              ping_ms: 34,
              playing: 4
            }
          ],
          target_generation: "misc-session"
        });
      if (command === "launch_v2_server")
        return Promise.resolve({
          launch_requested: true,
          place_id: "987654321",
          rejoin: args?.serverId === null,
          server_id: args?.serverId ?? "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
          target_generation: "misc-session"
        });

      return Promise.reject(new Error(`unexpected command ${command}`));

    });
    const { container, update } = render_page("universal_server");
    const page                  = container.querySelector<HTMLElement>("[data-misc-page='server']")!;

    await waitFor(() => expect(within(page).getByText("7 / 20")).toBeInTheDocument());
    expect(within(page).getByText("987654321")).toBeInTheDocument();
    expect(within(page).getByText("United States")).toBeInTheDocument();
    expect(__bridge.invoke).toHaveBeenCalledWith("get_v2_home_state");
    await waitFor(() => expect(within(page).getByText("bbbbbbbb…bbbb")).toBeInTheDocument());
    expect(within(page).getByText("4 / 20 players")).toBeInTheDocument();
    expect(within(page).getByText("34 ms")).toBeInTheDocument();
    expect(within(page).queryByRole("combobox", { name: "Server region" })).toBeNull();

    fireEvent.click(within(page).getByRole("button", { name: "Copy Place ID" }));
    await waitFor(() => expect(write_text).toHaveBeenCalledWith("987654321"));
    expect(await screen.findByText("Place ID copied")).toHaveAttribute("role", "status");
    expect(update).not.toHaveBeenCalled();

    fireEvent.click(within(page).getByRole("button", { name: "Copy Job ID" }));
    await waitFor(() => expect(write_text).toHaveBeenCalledWith("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"));
    fireEvent.click(within(page).getByRole("button", { name: "Rejoin server" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("launch_v2_server", {
        serverId: null,
        targetGeneration: "misc-session"
      })
    );
    fireEvent.click(within(page).getByRole("button", { name: "Hop server" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("launch_v2_server", {
        serverId: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
        targetGeneration: "misc-session"
      })
    );

  });

  it("auto refreshes the current server page every ten seconds and stops on cleanup", async () => {

    vi.useFakeTimers();
    __bridge.invoke.mockResolvedValue({
      current_job_id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
      next_page_cursor: null,
      place_id: "987654321",
      previous_page_cursor: null,
      servers: [],
      target_generation: "misc-session"
    });
    const view = render(
      <__UniversalServerBrowser
        actions_ready
        current_job_id    = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"
        target_generation = "misc-session"
      />
    );

    await flush();
    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "get_v2_server_list")).toHaveLength(1);
    fireEvent.click(screen.getByRole("switch", { name: "Auto refresh servers" }));
    await act(async () => vi.advanceTimersByTimeAsync(9_999));
    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "get_v2_server_list")).toHaveLength(1);
    await act(async () => vi.advanceTimersByTimeAsync(1));
    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "get_v2_server_list")).toHaveLength(2);

    view.unmount();
    await act(async () => vi.advanceTimersByTimeAsync(10_000));
    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "get_v2_server_list")).toHaveLength(2);

  });

  it("disables runtime Automation when no session-tool receipt exists", async () => {

    __bridge.invoke.mockResolvedValue({ active: true, updated_at_ms: 2 });
    const { container, update } = render_page("universal_automation");
    const page                  = container.querySelector<HTMLElement>("[data-misc-page='automation']")!;

    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("get_universal_state"));
    expect(within(page).getByRole("switch", { name: "Auto Clicker enabled" })).toBeDisabled();
    expect(within(page).getByRole("switch", { name: "Anti-AFK enabled" })).toBeDisabled();
    expect(within(page).getByRole("button", { name: "Record macro" })).toBeDisabled();
    expect(within(page).queryByText("Waiting for a runtime receipt")).toBeNull();
    expect(update).not.toHaveBeenCalled();

  });

  it("keeps app Automation polling bounded, coalesced, and cleaned up", async () => {

    vi.useFakeTimers();
    __bridge.mode = "app";
    const first = deferred<typeof __runtime>();
    let calls   = 0;

    __bridge.invoke.mockImplementation((command: string) => {

      if (command !== "get_universal_state") return Promise.resolve(undefined);
      calls += 1;
      return calls === 1 ? first.promise : Promise.resolve(__runtime);

    });
    const { unmount } = render_page("universal_automation");

    expect(calls).toBe(1);
    await act(async () => vi.advanceTimersByTimeAsync(6_000));
    expect(calls).toBe(1);
    await act(async () => {

      first.resolve(__runtime);
      await first.promise;

    });
    expect(calls).toBe(2);

    unmount();
    const calls_at_cleanup = calls;
    await act(async () => vi.advanceTimersByTimeAsync(6_000));
    expect(calls).toBe(calls_at_cleanup);

  });

  it("registers the native Automation listener before requesting its first snapshot", async () => {

    const ready = deferred<() => void>();
    const stop  = vi.fn();

    __bridge.listen.mockImplementation((name: string, listener: (event: { payload: unknown }) => void) =>
      ready.promise.then((unlisten) => {

        __bridge.listeners.set(name, listener);
        return unlisten;

      })
    );
    __bridge.invoke.mockResolvedValue(__runtime);
    const { unmount } = render_page("universal_automation");

    await flush();
    expect(__bridge.listen).toHaveBeenCalledWith("app://universal-state", expect.any(Function));
    expect(__bridge.invoke).not.toHaveBeenCalledWith("get_universal_state");

    await act(async () => {

      ready.resolve(stop);
      await ready.promise;

    });
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("get_universal_state"));
    expect(__bridge.listeners.has("app://universal-state")).toBe(true);

    unmount();
    expect(stop).toHaveBeenCalledOnce();

  });

  it("cleans up a native Automation listener that resolves after unmount", async () => {

    const ready = deferred<() => void>();
    const stop  = vi.fn();

    __bridge.listen.mockReturnValue(ready.promise);
    const { unmount } = render_page("universal_automation");

    await flush();
    expect(__bridge.invoke).not.toHaveBeenCalledWith("get_universal_state");
    unmount();
    await act(async () => {

      ready.resolve(stop);
      await ready.promise;

    });
    expect(stop).toHaveBeenCalledOnce();
    expect(__bridge.invoke).not.toHaveBeenCalledWith("get_universal_state");

  });

  it("rejects an old Automation event during a target-generation commit before effect cleanup", async () => {

    __bridge.invoke.mockResolvedValue(__runtime);
    const initial = create_store(true, "session-a");
    const view    = render(<__GenerationCommit store={initial.store} />);

    await waitFor(() => expect(screen.getByText("No clip recorded")).toBeInTheDocument());
    const old_event         = __bridge.listeners.get("app://universal-state")!;
    const changes: string[] = [];
    const observer = new MutationObserver((records) => {

      for (const record of records) {
        if (record.oldValue) changes.push(record.oldValue);
        for (const node of Array.from(record.addedNodes)) changes.push(node.textContent ?? "");
      }

    });

    observer.observe(view.container, {
      characterData: true,
      characterDataOldValue: true,
      childList: true,
      subtree: true
    });
    const next = create_store(true, "session-b");

    view.rerender(
      <__GenerationCommit fire={() => old_event({ payload: runtime_state("recording", 100) })} store={next.store} />
    );
    await flush();
    observer.disconnect();

    expect(changes.join(" ")).not.toContain("Recording Roblox input");
    expect(screen.queryByText("Recording Roblox input")).toBeNull();

  });

  it("ignores an older Automation poll after the target generation changes", async () => {

    const first = deferred<typeof __runtime>();
    let calls   = 0;

    __bridge.invoke.mockImplementation((command: string) => {

      if (command !== "get_universal_state") return Promise.resolve(undefined);
      calls += 1;
      return calls === 1 ? first.promise : Promise.resolve(runtime_state("empty", 20));

    });
    const initial = create_store(true, "session-a");
    const view    = render(<__UniversalUtilities page="universal_automation" store={initial.store} />);

    await flush();
    const next = create_store(true, "session-b");

    view.rerender(<__UniversalUtilities page="universal_automation" store={next.store} />);
    await waitFor(() => expect(calls).toBe(2));
    await act(async () => {

      first.resolve(runtime_state("recording", 100));
      await first.promise;

    });

    expect(screen.getByText("No clip recorded")).toBeInTheDocument();
    expect(screen.queryByText("Recording Roblox input")).toBeNull();

  });

  it("stops an Automation listener that settles after the target generation changes", async () => {

    const first = deferred<() => void>();
    const stop  = vi.fn();
    let listens = 0;

    __bridge.listen.mockImplementation((name: string, listener: (event: { payload: unknown }) => void) => {

      listens += 1;
      if (listens === 1) return first.promise;
      __bridge.listeners.set(name, listener);
      return Promise.resolve(() => __bridge.listeners.delete(name));

    });
    __bridge.invoke.mockResolvedValue(__runtime);
    const initial = create_store(true, "session-a");
    const view    = render(<__UniversalUtilities page="universal_automation" store={initial.store} />);

    await flush();
    const next = create_store(true, "session-b");

    view.rerender(<__UniversalUtilities page="universal_automation" store={next.store} />);
    await waitFor(() => expect(listens).toBe(2));
    await act(async () => {

      first.resolve(stop);
      await first.promise;

    });

    expect(stop).toHaveBeenCalledOnce();
    expect(__bridge.invoke.mock.calls.filter(([command]) => command === "get_universal_state")).toHaveLength(1);

  });

  it("surfaces a native Automation listener failure and keeps fallback polling bounded", async () => {

    vi.useFakeTimers();
    const first = deferred<typeof __runtime>();
    let calls   = 0;

    __bridge.listen.mockRejectedValue(new Error("event setup failed"));
    __bridge.invoke.mockImplementation((command: string) => {

      if (command !== "get_universal_state") return Promise.resolve(undefined);
      calls += 1;
      return calls === 1 ? first.promise : Promise.resolve(__runtime);

    });
    const { unmount } = render_page("universal_automation");

    await flush();
    expect(screen.getByText("event setup failed")).toBeInTheDocument();
    expect(calls).toBe(1);
    await act(async () => vi.advanceTimersByTimeAsync(30_000));
    expect(calls).toBe(1);

    await act(async () => {

      first.resolve(__runtime);
      await first.promise;

    });
    expect(calls).toBe(2);

    unmount();
    const calls_at_cleanup = calls;
    await act(async () => vi.advanceTimersByTimeAsync(20_000));
    expect(calls).toBe(calls_at_cleanup);

  });

  it("keeps a native Automation event ahead of an older deferred request", async () => {

    const first = deferred<typeof __runtime>();

    __bridge.invoke.mockImplementation((command: string) =>
      command === "get_universal_state" ? first.promise : Promise.resolve(undefined)
    );
    const { unmount } = render_page("universal_automation");

    await flush();
    expect(__bridge.listeners.has("app://universal-state")).toBe(true);
    act(() => __bridge.listeners.get("app://universal-state")?.({ payload: runtime_state("recording", 5) }));
    expect(screen.getByText("Recording Roblox input")).toBeInTheDocument();

    await act(async () => {

      first.resolve(runtime_state("empty", 100));
      await first.promise;

    });
    expect(screen.getByText("Recording Roblox input")).toBeInTheDocument();

    unmount();
    expect(__bridge.listeners.has("app://universal-state")).toBe(false);

  });

  it("does not let a late macro command receipt overwrite a newer runtime event", async () => {

    const action = deferred<typeof __runtime.session_tools.macro_recorder>();

    __bridge.invoke.mockImplementation((command: string) => {

      if (command === "get_universal_state") return Promise.resolve(__runtime);
      if (command === "set_macro_action") return action.promise;
      return Promise.resolve(undefined);

    });
    render_page("universal_automation");
    await waitFor(() => expect(screen.getByRole("button", { name: "Record macro" })).toBeEnabled());
    fireEvent.click(screen.getByRole("button", { name: "Record macro" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("set_macro_action", {
        action: "record",
        targetGeneration: "misc-session"
      })
    );

    act(() => __bridge.listeners.get("app://universal-state")?.({ payload: runtime_state("recording", 5) }));
    expect(screen.getByText("Recording Roblox input")).toBeInTheDocument();

    await act(async () => {

      action.resolve({ ...__runtime.session_tools.macro_recorder, status: "armed_record" });
      await action.promise;

    });
    expect(screen.getByText("Recording Roblox input")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Stop macro" })).toBeEnabled();

  });

  it("does not let a late macro command error overwrite a newer runtime event", async () => {

    const action = deferred<typeof __runtime.session_tools.macro_recorder>();

    __bridge.invoke.mockImplementation((command: string) => {

      if (command === "get_universal_state") return Promise.resolve(__runtime);
      if (command === "set_macro_action") return action.promise;
      return Promise.resolve(undefined);

    });
    render_page("universal_automation");
    await waitFor(() => expect(screen.getByRole("button", { name: "Record macro" })).toBeEnabled());
    fireEvent.click(screen.getByRole("button", { name: "Record macro" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("set_macro_action", {
        action: "record",
        targetGeneration: "misc-session"
      })
    );

    act(() => __bridge.listeners.get("app://universal-state")?.({ payload: runtime_state("recording", 5) }));
    expect(screen.getByText("Recording Roblox input")).toBeInTheDocument();

    await act(async () => {

      action.reject(new Error("older action failed"));
      await action.promise.catch(() => undefined);

    });
    expect(screen.getByText("Recording Roblox input")).toBeInTheDocument();
    expect(screen.queryByText("older action failed")).toBeNull();
    expect(screen.getByRole("button", { name: "Stop macro" })).toBeEnabled();

  });

  it("does not let an older fallback poll failure overwrite a newer macro receipt", async () => {

    vi.useFakeTimers();
    const poll      = deferred<typeof __runtime>();
    let state_calls = 0;

    __bridge.listen.mockRejectedValue(new Error("event setup failed"));
    __bridge.invoke.mockImplementation((command: string) => {

      if (command === "get_universal_state") {
        state_calls += 1;
        return state_calls === 1 ? Promise.resolve(__runtime) : poll.promise;
      }
      if (command === "set_macro_action")
        return Promise.resolve({ ...__runtime.session_tools.macro_recorder, status: "armed_record" });
      return Promise.resolve(undefined);

    });
    render_page("universal_automation");
    await flush();
    expect(screen.getByRole("button", { name: "Record macro" })).toBeEnabled();

    await act(async () => vi.advanceTimersByTimeAsync(10_000));
    expect(state_calls).toBe(2);
    fireEvent.click(screen.getByRole("button", { name: "Record macro" }));
    await flush();
    expect(screen.getByText("Waiting for Roblox focus")).toBeInTheDocument();

    await act(async () => {

      poll.reject(new Error("older poll failed"));
      await poll.promise.catch(() => undefined);

    });
    expect(screen.queryByText("older poll failed")).toBeNull();
    expect(screen.getByText("Waiting for Roblox focus")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Stop macro" })).toBeEnabled();

  });

  it("refreshes Server player count throughout an app session", async () => {

    vi.useFakeTimers();
    __bridge.mode = "app";
    let calls = 0;

    __bridge.invoke.mockImplementation((command: string) => {

      if (command !== "get_v2_home_state") return Promise.resolve(undefined);
      calls += 1;
      return Promise.resolve(home_state(calls === 1 ? 7 : 8, "misc-session"));

    });
    render_page("universal_server");
    await flush();
    expect(screen.getByText("7 / 20")).toBeInTheDocument();

    await act(async () => vi.advanceTimersByTimeAsync(2_000));
    expect(screen.getByText("8 / 20")).toBeInTheDocument();
    expect(calls).toBe(2);

  });

  it("ignores a deferred Server response after the frontend target generation changes", async () => {

    const first  = deferred<ReturnType<typeof home_state>>();
    const second = deferred<ReturnType<typeof home_state>>();
    let calls    = 0;

    __bridge.invoke.mockImplementation((command: string) => {

      if (command !== "get_v2_home_state") return Promise.resolve(undefined);
      calls += 1;
      return calls === 1 ? first.promise : second.promise;

    });
    const initial = create_store(true, "session-a", 111);
    const view    = render(<__UniversalUtilities page="universal_server" store={initial.store} />);

    await flush();
    const next = create_store(true, "session-b", 222);

    view.rerender(<__UniversalUtilities page="universal_server" store={next.store} />);
    await flush();
    expect(calls).toBe(2);
    await act(async () => {

      second.resolve(home_state(9, "session-b"));
      await second.promise;

    });
    expect(screen.getByText("9 / 20")).toBeInTheDocument();

    await act(async () => {

      first.resolve(home_state(2, "session-a"));
      await first.promise;

    });
    expect(screen.getByText("9 / 20")).toBeInTheDocument();
    expect(screen.queryByText("2 / 20")).toBeNull();

  });

  it.each([
    ["missing", undefined],
    ["null", null],
    ["mismatched", "another-session"]
  ])("rejects a %s Server generation and guards its actions", async (_case, generation) => {

    __bridge.invoke.mockResolvedValue(home_state(7, generation));
    const { container } = render_page("universal_server");
    const page          = container.querySelector<HTMLElement>("[data-misc-page='server']")!;
    const alert         = await within(page).findByRole("alert");

    expect(alert).toHaveTextContent("Server status response did not match the current target generation.");
    expect(within(page).getByRole("button", { name: "Copy Place ID" })).toBeDisabled();
    expect(within(page).queryByText("7 / 20")).toBeNull();

  });

  it("does not publish a stale Server clipboard success", async () => {

    const clipboard  = deferred<void>();
    const write_text = vi.fn(() => clipboard.promise);

    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: write_text } });
    __bridge.invoke.mockResolvedValue(home_state(7, "session-a"));
    const initial = create_store(true, "session-a", 111);
    const view    = render(<__UniversalUtilities page="universal_server" store={initial.store} />);

    await waitFor(() => expect(screen.getByRole("button", { name: "Copy Place ID" })).toBeEnabled());
    fireEvent.click(screen.getByRole("button", { name: "Copy Place ID" }));
    expect(screen.getByRole("button", { name: "Copying Place ID…" })).toBeDisabled();

    const next = create_store(true, "session-b", 222);

    __bridge.invoke.mockResolvedValue(home_state(8, "session-b"));
    view.rerender(<__UniversalUtilities page="universal_server" store={next.store} />);
    await flush();
    await act(async () => {

      clipboard.resolve();
      await clipboard.promise;

    });
    expect(screen.queryByText("Place ID copied")).toBeNull();

  });

});
