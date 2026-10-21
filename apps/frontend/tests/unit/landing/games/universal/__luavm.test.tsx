import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Profiler } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  __application_defaults,
  type app_state,
  type settings_snapshot,
  type settings_store
} from "../../../../../src/lib/settings/__store";
import { __universal_defaults } from "../../../../../src/lib/__universal";
import { get_hit_regions } from "../../../../../src/lib/__window";
import { __universal_lua_vm as __UniversalLuaVm } from "../../../../../src/landing/games/universal/luavm/__luavm";
import { append_output, merge_run, merge_state } from "../../../../../src/landing/games/universal/luavm/__luavm_state";
import { open_session } from "../../../../../src/landing/scripting/__workspace_session";
import type { luavm_output, luavm_state } from "../../../../../src/landing/games/universal/luavm/__luavm_types";

const __bridge = vi.hoisted(() => ({
  invoke: vi.fn(),
  mode: "native" as "app" | "native" | "template"
}));

const __events = vi.hoisted(() => ({
  listeners: new Map<string, (event: { payload: unknown }) => void>()
}));

vi.mock("../../../../../src/lib/bridge/__bridge", () => ({
  get_runtime_mode: () => __bridge.mode,
  invoke_backend: (...args: unknown[]) => __bridge.invoke(...args)
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, callback: (event: { payload: unknown }) => void) => {

    __events.listeners.set(name, callback);

    return () => __events.listeners.delete(name);

  })
}));

const __capabilities = {

  classes: ["Instance", "Workspace"],
  dataTypes: ["Vector3", "CFrame"],
  engine: "mlua 0.12.1 / Luau",
  globals: ["game", "print", "Drawing.new"],
  libraries: ["bit32", "buffer", "vector", "utf8", "debug"],
  limits: {
    clipboardBytes: 65_536,
    concurrentRuns: 4,
    continuousVmSlices: 128,
    defaultRuntimeMs: null,
    descendantNodes: 4_096,
    hostCalls: 20_000,
    httpResponseBytes: 2_097_152,
    maximumRuntimeMs: 86_400_000,
    memoryBytes: 33_554_432,
    outputLines: 256,
    queuedRuns: 0,
    sourceBytes: 262_144,
    workspaceBytes: 16_777_216,
    workspaceFileBytes: 1_048_576
  },
  mode: "external_emulation",
  readOnly: false,
  safeByDefault: true,
  sandboxed: true,
  targetBound: true,
  unavailable: ["exact Terrain Raycast geometry"],
  unsafeModeAvailable: true,
  workspaceDeleteAvailable: true,
  workspaceWriteAvailable: true

};

function state() {

  return {
    activeRunId: null,
    activeRunIds: [],
    queued: 0,
    running: 0,
    runs: [],
    updatedAtMs: 1
  };

}

function run(status: "cancelled" | "queued" = "queued") {

  return {
    cancelRequested: status === "cancelled",
    error: null,
    finishedAtMs: status === "cancelled" ? 12 : null,
    id: "run-1",
    name: "main",
    output: [],
    outputDropped: 0,
    startedAtMs: null,
    status,
    submittedAtMs: 10,
    targetGeneration: "generation-1",
    timeoutMs: null,
    unsafeMode: false,
    usedMemoryBytes: null,
    workspaceDelete: false,
    workspaceWrite: false
  };

}

function create_store() {

  const app = {

    connection: "attached",
    profile_error: null,
    profile_status: "active",
    selected_game: "universal",
    settings: {
      application: structuredClone(__application_defaults),
      universal: structuredClone(__universal_defaults)
    },
    state_epoch: "luavm-test",
    state_revision: 1,
    target_generation: "generation-1",
    target_pid: 42

  } as app_state;

  let snapshot: settings_snapshot = {
    error: null,
    loading: false,
    pending_fields: [],
    revision: 1,
    save_state: "idle",
    state: app
  };
  const listeners                 = new Set<() => void>();
  const store = {

    flush_slider: vi.fn().mockResolvedValue(undefined),
    get_snapshot: () => snapshot,
    queue_slider: vi.fn(),
    retry: vi.fn().mockResolvedValue(undefined),
    start: vi.fn().mockResolvedValue(undefined),
    stop: vi.fn(),
    subscribe: (listener: () => void) => {

      listeners.add(listener);
      return () => listeners.delete(listener);

    },
    update: vi.fn().mockResolvedValue({ error: null, state: app, status: "saved" })

  } satisfies settings_store;

  return {
    ...store,
    publish: (patch: Partial<app_state>) => {

      snapshot = { ...snapshot, state: { ...snapshot.state!, ...patch } };
      for (const listener of listeners) listener();

    }
  };

}

describe("Universal LuaVM", () => {

  afterEach(() => {

    cleanup();
    vi.unstubAllGlobals();
    window.localStorage.clear();

  });

  beforeEach(() => {

    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        unobserve() {}
        disconnect() {}
      }
    );
    __bridge.mode = "native";
    __bridge.invoke.mockReset();
    __events.listeners.clear();
    __bridge.invoke.mockImplementation((command: string) => {

      if (command === "get_external_luavm_capabilities") return Promise.resolve(__capabilities);
      if (command === "get_external_luavm_state") return Promise.resolve(state());
      if (command === "get_external_luavm_ui") return new Promise(() => {});
      if (command === "submit_external_luavm_script") return Promise.resolve(run());
      if (command === "cancel_external_luavm_script") return Promise.resolve(run("cancelled"));

      throw new Error(`unexpected command: ${command}`);

    });

  });

  it("registers the workspace and detached console as native input frames", async () => {

    render(<__UniversalLuaVm store={create_store()} workspace />);
    const workspace      = screen.getByLabelText("LuaVM workspace");
    const workspace_rect = { x: 100, y: 80, width: 871, height: 614 };

    vi.spyOn(workspace, "getBoundingClientRect").mockReturnValue({
      ...workspace_rect,
      bottom: 694,
      left: 100,
      right: 971,
      top: 80,
      toJSON: () => ({})
    });
    await waitFor(() => expect(get_hit_regions()).toContainEqual(workspace_rect));
    fireEvent.click(screen.getByRole("button", { name: "Open console window" }));
    const console_window = await screen.findByRole("dialog", { name: "LuaVM console window" });
    const console_rect   = { x: 980, y: 500, width: 520, height: 240 };

    vi.spyOn(console_window, "getBoundingClientRect").mockReturnValue({
      ...console_rect,
      bottom: 740,
      left: 980,
      right: 1500,
      top: 500,
      toJSON: () => ({})
    });
    await waitFor(() => expect(get_hit_regions()).toEqual([workspace_rect, console_rect]));
    workspace.parentElement!.setAttribute("aria-hidden", "true");
    expect(get_hit_regions()).toEqual([]);

  });

  it("submits the active workspace buffer through the target-bound runtime", async () => {

    render(<__UniversalLuaVm store={create_store()} workspace />);
    fireEvent.change(screen.getByLabelText("LuaVM source"), { target: { value: 'print("workspace run")' } });
    const execute = screen.getByRole("button", { name: "Execute" });

    await waitFor(() => expect(execute).toBeEnabled());
    fireEvent.click(execute);
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("submit_external_luavm_script", {
        request: {
          name: "tab1.lua",
          source: 'print("workspace run")',
          targetGeneration: "generation-1",
          timeoutMs: 15_000,
          workspaceWrite: false,
          workspaceDelete: false,
          unsafeMode: false
        }
      })
    );
    await waitFor(() => expect(screen.getByRole("button", { name: "Execute" })).toBeEnabled());
    expect(screen.queryByRole("button", { name: "Stop" })).toBeNull();

  });

  it("keeps a completed workspace run when the queued submit response arrives last", async () => {

    let resolve_submit!: (value: ReturnType<typeof run>) => void;
    const original = __bridge.invoke.getMockImplementation()!;
    __bridge.invoke.mockImplementation((command: string, args: unknown) => {

      if (command === "submit_external_luavm_script")
        return new Promise<ReturnType<typeof run>>((resolve) => {

          resolve_submit = resolve;

        });
      return original(command, args);

    });
    render(<__UniversalLuaVm store={create_store()} workspace />);
    await waitFor(() => expect(__events.listeners.has("app://external-luavm-output")).toBe(true));
    fireEvent.change(screen.getByLabelText("LuaVM source"), { target: { value: 'print("fast run")' } });
    fireEvent.click(screen.getByRole("button", { name: "Execute" }));
    await waitFor(() => expect(resolve_submit).toBeTypeOf("function"));
    const output: luavm_output = {

      level: "info",
      message: "fast run",
      runId: "run-1",
      sequence: 1,
      timestampMs: 11

    };
    act(() =>
      __events.listeners.get("app://external-luavm-state")?.({
        payload: {
          ...state(),
          runs: [{ ...run(), status: "succeeded", startedAtMs: 10, finishedAtMs: 11, output: [output] }],
          updatedAtMs: 11
        }
      })
    );
    await act(async () => resolve_submit(run()));

    expect(screen.getByText("main: Succeeded")).toBeInTheDocument();
    expect(screen.getByText("fast run")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Execute" })).toBeEnabled();
    expect(screen.queryByRole("button", { name: "Stop" })).toBeNull();

  });

  it("ignores an older lifecycle snapshot from the same millisecond", async () => {

    render(<__UniversalLuaVm store={create_store()} workspace />);
    await waitFor(() => expect(__events.listeners.has("app://external-luavm-output")).toBe(true));
    act(() => {

      const receive = __events.listeners.get("app://external-luavm-state")!;
      receive({
        payload: {
          ...state(),
          runs: [{ ...run(), status: "succeeded", startedAtMs: 10, finishedAtMs: 10 }],
          updatedAtMs: 10
        }
      });
      receive({ payload: { ...state(), queued: 1, runs: [run()], updatedAtMs: 10 } });

    });

    expect(screen.getByText("main: Succeeded")).toBeInTheDocument();

  });

  it("keeps Execute available for another script while the previous one is running", async () => {

    render(<__UniversalLuaVm store={create_store()} workspace />);
    await waitFor(() => expect(__events.listeners.has("app://external-luavm-output")).toBe(true));
    act(() =>
      __events.listeners.get("app://external-luavm-state")?.({
        payload: { ...state(), running: 1, runs: [{ ...run(), status: "running", startedAtMs: 10 }], updatedAtMs: 10 }
      })
    );
    fireEvent.change(screen.getByLabelText("LuaVM source"), { target: { value: 'print("second run")' } });
    const execute = screen.getByRole("button", { name: "Execute" });

    expect(execute).toBeEnabled();
    expect(screen.queryByRole("button", { name: "Stop" })).toBeNull();
    fireEvent.click(execute);
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith(
        "submit_external_luavm_script",
        expect.objectContaining({
          request: expect.objectContaining({ source: 'print("second run")', targetGeneration: "generation-1" })
        })
      )
    );

  });

  it("merges delayed responses without losing streamed output or cancellation", () => {

    const output = (sequence: number): luavm_output => ({
      level: "info",
      message: `line ${sequence}`,
      runId: "run-1",
      sequence,
      timestampMs: sequence + 10
    });
    const initial: luavm_state = {

      ...state(),
      runs: [
        {
          ...run(),
          status: "running",
          startedAtMs: 10,
          cancelRequested: true,
          output: [output(1), output(2), output(3)],
          outputDropped: 0
        }
      ],
      updatedAtMs: 13

    };
    const delayed = merge_run(initial, run(), 3);

    expect(delayed.runs[0]).toMatchObject({ status: "running", cancelRequested: true, startedAtMs: 10 });
    expect(delayed.runs[0]?.output.map((line) => line.sequence)).toEqual([1, 2, 3]);
    expect(delayed).toMatchObject({ queued: 0, running: 1, activeRunId: "run-1", activeRunIds: ["run-1"] });
    const completed = merge_state(
      delayed,
      {
        ...state(),
        runs: [{ ...run(), status: "succeeded", finishedAtMs: 14, output: [output(4)], outputDropped: 1 }],
        updatedAtMs: 14
      },
      3
    );

    expect(completed.runs[0]?.output.map((line) => line.sequence)).toEqual([2, 3, 4]);
    expect(completed).toMatchObject({ queued: 0, running: 0, activeRunId: null, activeRunIds: [] });
    expect(merge_state(completed, { ...state(), updatedAtMs: 15 }).runs).toEqual([]);
    expect(initial.runs[0]?.output).toHaveLength(3);

  });

  it.each(["blade_ball", "violence_district"] as const)(
    "submits the global workspace with an active %s profile",
    async (profile) => {

      const store = create_store();

      store.publish({ selected_game: profile });
      render(<__UniversalLuaVm store={store} workspace />);
      fireEvent.change(screen.getByLabelText("LuaVM source"), { target: { value: 'print("profile run")' } });
      const execute = screen.getByRole("button", { name: "Execute" });

      await waitFor(() => expect(execute).toBeEnabled());
      fireEvent.click(execute);
      await waitFor(() =>
        expect(__bridge.invoke).toHaveBeenCalledWith("submit_external_luavm_script", {
          request: {
            name: "tab1.lua",
            source: 'print("profile run")',
            targetGeneration: "generation-1",
            timeoutMs: 15_000,
            workspaceWrite: false,
            workspaceDelete: false,
            unsafeMode: false
          }
        })
      );

    }
  );

  it("keeps workspace execution gated by the current attached active profile", async () => {

    const store = create_store();

    store.publish({ profile_status: "idle", selected_game: null });
    render(<__UniversalLuaVm store={store} workspace />);
    fireEvent.change(screen.getByLabelText("LuaVM source"), { target: { value: 'print("profile guard")' } });
    const execute = screen.getByRole("button", { name: "Execute" });

    expect(execute).toBeDisabled();
    expect(execute).toHaveAttribute("title", "Run a game profile in Features");
    act(() => store.publish({ selected_game: "blade_ball" }));
    expect(execute).toBeDisabled();
    expect(execute).toHaveAttribute("title", "Run the current profile");
    act(() => store.publish({ profile_status: "active", selected_game: null }));
    expect(execute).toBeDisabled();
    act(() => store.publish({ selected_game: "blade_ball", target_generation: null }));
    expect(execute).toBeDisabled();
    act(() => store.publish({ target_generation: "generation-1", connection: "searching" }));
    expect(execute).toBeDisabled();
    fireEvent.click(execute);
    expect(__bridge.invoke.mock.calls.some(([command]) => command === "submit_external_luavm_script")).toBe(false);
    act(() => store.publish({ connection: "attached" }));
    await waitFor(() => expect(execute).toBeEnabled());

  });

  it("retains the dedicated Universal page profile restriction", async () => {

    const store = create_store();

    store.publish({ selected_game: "blade_ball" });
    render(<__UniversalLuaVm store={store} />);
    const execute = screen.getByRole("button", { name: "Run" });

    expect(execute).toBeDisabled();
    expect(screen.getAllByText("Select Universal or Hypershot")[0]).toBeInTheDocument();
    act(() => store.publish({ selected_game: "universal" }));
    await waitFor(() => expect(execute).toBeEnabled());

  });

  it("keeps preview workspace scripts local and editable", async () => {

    __bridge.mode = "template";
    vi.stubGlobal("crypto", { getRandomValues: crypto.getRandomValues.bind(crypto) });
    render(<__UniversalLuaVm workspace />);
    fireEvent.click(screen.getByRole("button", { name: "New script" }));
    fireEvent.change(screen.getByLabelText("LuaVM source"), { target: { value: 'print("draft")' } });
    const tab = screen.getByRole("tab", { name: /^untitled-2\.lua$/ });

    expect(screen.getByRole("button", { name: "Execute" })).toBeDisabled();
    expect(tab).toHaveTextContent("untitled-2.lua");
    expect(tab).not.toHaveTextContent("*");
    fireEvent.doubleClick(tab);
    const rename = screen.getByRole("textbox", { name: "Rename untitled-2.lua" });

    fireEvent.change(rename, { target: { value: "my_script.lua" } });
    fireEvent.keyDown(rename, { key: "Enter" });
    expect(await screen.findByRole("tab", { name: /^my_script\.lua$/ })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /^Save$/ }));
    expect(screen.queryByRole("dialog", { name: "Save script" })).not.toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "Open my_script.lua" })).toBeInTheDocument();
    expect(__bridge.invoke).not.toHaveBeenCalled();

  });

  it("clears and detaches the workspace console without touching runtime history", async () => {

    __bridge.mode = "template";
    vi.stubGlobal("crypto", { getRandomValues: crypto.getRandomValues.bind(crypto) });
    render(<__UniversalLuaVm workspace />);
    const output = screen.getByRole("log", { name: "LuaVM output" });

    expect(output).toHaveTextContent("Preview mode");
    const clear = screen.getByRole("button", { name: "Clear console" });

    expect(clear.querySelector('[style*="central-icons-fill/trash-can.svg"]')).not.toBeNull();
    fireEvent.click(clear);
    expect(output).not.toHaveTextContent("Preview mode");
    const open = screen.getByRole("button", { name: "Open console window" });

    expect(open.querySelector('[style*="central-icons-fill/full-screen.svg"]')).not.toBeNull();
    fireEvent.click(open);
    const detached = screen.getByRole("dialog", { name: "LuaVM console window" });
    const actions  = within(detached).getByLabelText("Console actions");
    const attach   = within(detached).getByRole("button", { name: "Attach console" });
    const resize   = within(detached).getByRole("button", { name: "Resize console window" });

    expect(actions.parentElement?.tagName).toBe("HEADER");
    expect(within(detached).getByText("Console")).toHaveClass("font-normal");
    expect(attach.querySelector('[style*="central-icons-fill/layout-window.svg"]')).not.toBeNull();
    const width = detached.style.width;

    fireEvent.keyDown(resize, { key: "ArrowRight", shiftKey: true });
    await waitFor(() => expect(detached.style.width).not.toBe(width));
    fireEvent.click(attach);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "LuaVM console window" })).not.toBeInTheDocument());
    expect(__bridge.invoke).not.toHaveBeenCalledWith("clear_external_luavm_history");

  });

  it("toggles the terminal beside the sidebar control while workspace navigation stays archived", async () => {

    __bridge.mode = "template";
    vi.stubGlobal("crypto", { getRandomValues: crypto.getRandomValues.bind(crypto) });
    render(<__UniversalLuaVm workspace />);
    const terminal = screen.getByRole("button", { name: "Toggle workspace terminal" });
    const sidebar  = screen.getByRole("button", { name: "Toggle workspace sidebar" });

    expect(screen.queryByRole("navigation", { name: "Workspace navigation" })).not.toBeInTheDocument();
    expect(terminal.nextElementSibling).toBe(sidebar);
    expect(terminal).toHaveAttribute("aria-pressed", "true");
    expect(terminal).toHaveClass("size-7", "place-items-center");
    expect(sidebar).toHaveClass("size-7", "place-items-center");
    expect(terminal.parentElement).toHaveClass("grid", "h-7", "grid-cols-2", "items-center");
    expect(terminal).not.toHaveClass("text-settings-text-primary");
    expect(terminal.querySelector('[style*="central-icons-fill/console.svg"]')?.parentElement).toHaveClass(
      "size-[18px]"
    );
    expect(sidebar.querySelector('[style*="sidebar-simple-left-wide.svg"]')?.parentElement).toHaveClass("size-[19px]");
    expect(sidebar).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("region", { name: "LuaVM console" })).toBeInTheDocument();
    fireEvent.click(terminal);
    await waitFor(() => expect(screen.queryByRole("region", { name: "LuaVM console" })).not.toBeInTheDocument());
    expect(terminal).toHaveAttribute("aria-pressed", "false");
    expect(terminal.querySelector('[style*="central-icons-reversed/console.svg"]')).not.toBeNull();
    expect(sidebar).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(terminal);
    expect(await screen.findByRole("region", { name: "LuaVM console" })).toBeInTheDocument();

  });

  it("keeps the workspace action bar compact and permanently safe", () => {

    __bridge.mode = "template";
    vi.stubGlobal("crypto", { getRandomValues: crypto.getRandomValues.bind(crypto) });
    render(<__UniversalLuaVm workspace />);
    const actions = screen.getByLabelText("Script actions");

    expect(screen.getByText("A7OMIC")).toHaveClass("text-[18px]", "leading-6", "font-medium");
    expect(screen.queryByText("A7OMIC | LuaVM")).toBeNull();
    expect(actions).toHaveClass(
      "grid",
      "h-12",
      "grid-cols-4",
      "gap-1",
      "p-1.5",
      "[&_button]:h-9",
      "[&_button]:min-w-[64px]",
      "[&_button]:justify-center",
      "[&_button]:gap-1.5",
      "[&_button]:px-1.5",
      "[&_button]:text-[13px]"
    );
    expect(within(actions).getAllByRole("button")).toHaveLength(4);
    expect(within(actions).queryByRole("button", { name: "Workspace write for next run" })).toBeNull();
    expect(within(actions).queryByRole("button", { name: "Workspace delete for next run" })).toBeNull();
    expect(within(actions).queryByRole("button", { name: "Unsafe host access for next run" })).toBeNull();

  });

  it("reveals resize handles only during interaction", () => {

    __bridge.mode = "template";
    vi.stubGlobal("crypto", { getRandomValues: crypto.getRandomValues.bind(crypto) });
    render(<__UniversalLuaVm workspace />);
    const sidebar_splitter = screen.getByRole("separator", { name: "Resize workspace sidebar" });
    const console_splitter = screen.getByRole("separator", { name: "Resize LuaVM console" });
    const sidebar_handle   = sidebar_splitter.querySelector("span");
    const console_handle   = console_splitter.querySelector("span");

    expect(sidebar_handle).toHaveClass(
      "opacity-0",
      "group-hover:opacity-100",
      "group-focus-visible:opacity-100",
      "group-active:opacity-100"
    );
    expect(console_handle).toHaveClass(
      "opacity-0",
      "group-hover:opacity-100",
      "group-focus-visible:opacity-100",
      "group-active:opacity-100"
    );

  });

  it("separates workspace minimize from close", () => {

    __bridge.mode = "template";
    const on_close    = vi.fn();
    const on_minimize = vi.fn();

    render(<__UniversalLuaVm on_close={on_close} on_minimize={on_minimize} workspace />);
    fireEvent.click(screen.getByRole("button", { name: "Minimize LuaVM" }));
    expect(on_minimize).toHaveBeenCalledTimes(1);
    expect(on_close).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Close LuaVM" }));
    expect(on_close).toHaveBeenCalledTimes(1);

  });

  it("ignores unrelated LuaVM settings receipts while updating the target immediately", async () => {

    const store = create_store();
    let commits = 0;

    render(
      <Profiler
        id="luavm"
        onRender={() => {

          commits += 1;

        }}
      >
        <__UniversalLuaVm store={store} />
      </Profiler>
    );
    await screen.findByText(__capabilities.engine);
    await waitFor(() => expect(__events.listeners.has("app://external-luavm-output")).toBe(true));
    commits = 0;
    for (let index = 0; index < 100; index += 1) {
      act(() => store.publish({ state_revision: index + 2, error: `unrelated-${index}` }));
    }
    console.info("settings runtime commits", { component: "luavm", commits });
    expect(commits).toBe(0);
    act(() => store.publish({ target_generation: "generation-2", target_pid: 84 }));
    expect(screen.getAllByText("Attached · PID 84")[0]).toBeInTheDocument();
    act(() => store.publish({ connection: "searching" }));
    expect(screen.getAllByText("Attach Roblox to begin")[0]).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Run" })).toBeDisabled();

  });

  it("reuses the saved draft and source metrics while streaming fresh output", async () => {

    const source    = "local value = 1\n".repeat(6_000);
    const draft_key = "a7omic.external_luavm.draft.v1";

    window.localStorage.setItem(draft_key, JSON.stringify({ name: "large", source, timeout: "Persistent" }));
    const reads   = vi.spyOn(Storage.prototype, "getItem");
    const encodes = vi.spyOn(TextEncoder.prototype, "encode");

    try {
      render(<__UniversalLuaVm store={create_store()} />);
      await screen.findByText(__capabilities.engine);
      await waitFor(() => expect(__events.listeners.has("app://external-luavm-output")).toBe(true));
      act(() =>
        __events.listeners.get("app://external-luavm-state")?.({
          payload: {
            ...state(),
            activeRunId: "run-1",
            activeRunIds: ["run-1"],
            running: 1,
            runs: [{ ...run(), status: "running" }],
            updatedAtMs: 2
          }
        })
      );
      const before_reads   = reads.mock.calls.filter(([key]) => key === draft_key).length;
      const before_encodes = encodes.mock.calls.filter(([value]) => value === source).length;

      for (let index = 1; index <= 100; index += 1) {
        act(() =>
          __events.listeners.get("app://external-luavm-output")?.({
            payload: {
              level: "info",
              message: `stream-${index}`,
              runId: "run-1",
              sequence: index,
              timestampMs: index + 2
            }
          })
        );
      }
      const draft_reads    = reads.mock.calls.filter(([key]) => key === draft_key).length - before_reads;
      const source_encodes = encodes.mock.calls.filter(([value]) => value === source).length - before_encodes;

      console.info("luavm unchanged source work", { draft_reads, source_encodes });
      expect(screen.getByText("stream-100")).toBeInTheDocument();
      expect(draft_reads).toBe(0);
      expect(source_encodes).toBe(0);
      fireEvent.change(screen.getByLabelText("LuaVM source"), { target: { value: "é\n😀" } });
      expect(screen.getByText("7 / 262,144 bytes · 2 lines")).toBeInTheDocument();
      fireEvent.change(screen.getByLabelText("LuaVM source"), { target: { value: "😀".repeat(65_537) } });
      expect(screen.getByText("Too large")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Run" })).toBeDisabled();
    } finally {
      reads.mockRestore();
      encodes.mockRestore();
    }

  });

  it("starts the built-in input monitor without replacing the saved draft", async () => {

    const source = "print('saved draft')";
    window.localStorage.setItem(
      "a7omic.external_luavm.draft.v1",
      JSON.stringify({ name: "saved", source, timeout: "5 seconds" })
    );
    render(<__UniversalLuaVm store={create_store()} />);
    fireEvent.click(await screen.findByRole("button", { name: "Open keystrokes + CPS" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("submit_external_luavm_script", {
        request: {
          name: "Keystrokes + CPS",
          source: expect.stringContaining('UI.AddTab("Input monitor"'),
          targetGeneration: "generation-1",
          timeoutMs: null,
          workspaceWrite: false,
          workspaceDelete: false,
          unsafeMode: false
        }
      })
    );
    await waitFor(() => expect(screen.getByRole("tab", { name: "Controls" })).toHaveAttribute("aria-selected", "true"));
    expect(JSON.parse(window.localStorage.getItem("a7omic.external_luavm.draft.v1") ?? "{}")).toEqual({
      name: "saved",
      source,
      timeout: "5 seconds"
    });

  });

  it("submits a bounded safe target run through the native command shape and streams its output", async () => {

    render(<__UniversalLuaVm store={create_store()} />);

    const run_button = await screen.findByRole("button", { name: "Run" });

    expect(run_button).toBeEnabled();
    fireEvent.click(run_button);

    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("submit_external_luavm_script", {
        request: {
          name: "main",
          source: expect.stringContaining("identifyexecutor"),
          targetGeneration: "generation-1",
          timeoutMs: 15_000,
          workspaceWrite: false,
          workspaceDelete: false,
          unsafeMode: false
        }
      })
    );
    await screen.findByText("Queued");
    await waitFor(() => expect(__events.listeners.has("app://external-luavm-output")).toBe(true));

    act(() =>
      __events.listeners.get("app://external-luavm-output")?.({
        payload: {
          level: "info",
          message: "hello from Luau",
          runId: "run-1",
          sequence: 1,
          timestampMs: 11
        }
      })
    );

    expect(screen.getByText("hello from Luau")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Stop" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("cancel_external_luavm_script", { runId: "run-1" })
    );
    await screen.findByText("Cancelled");

  });

  it("uses the flat local bridge shape for scanning and opens a decompile in the editor", async () => {

    __bridge.mode = "app";
    __bridge.invoke.mockImplementation((command: string, args: Record<string, unknown>) => {

      if (command === "get_external_luavm_capabilities") return Promise.resolve(__capabilities);
      if (command === "get_external_luavm_state") return Promise.resolve(state());
      if (command === "list_external_luavm_scripts")
        return Promise.resolve({
          scannedNodes: 18,
          scripts: [
            {
              address: "0x1234",
              className: "ModuleScript",
              name: "LiveModule",
              path: "game.ReplicatedStorage.LiveModule"
            }
          ],
          skippedNodes: 0,
          truncated: false
        });
      if (command === "decompile_external_luavm_script")
        return Promise.resolve({
          bytecodeBytes: 48,
          decompiler: "luau-dec",
          hash: "abc123",
          script: {
            address: "0x1234",
            className: "ModuleScript",
            name: "LiveModule",
            path: "game.ReplicatedStorage.LiveModule"
          },
          source: "return function()\n    return 42\nend",
          sourceBytes: 38
        });

      throw new Error(`unexpected command: ${command} ${JSON.stringify(args)}`);

    });

    render(<__UniversalLuaVm store={create_store()} />);
    fireEvent.click(screen.getByRole("tab", { name: "Live scripts" }));
    fireEvent.click(await screen.findByRole("button", { name: "Scan" }));

    await waitFor(() => expect(screen.getAllByText("LiveModule")).toHaveLength(2));
    expect(__bridge.invoke).toHaveBeenCalledWith("list_external_luavm_scripts", { targetGeneration: "generation-1" });
    fireEvent.click(screen.getByRole("button", { name: "Decompile" }));

    await screen.findByLabelText("Decompiled Luau source");
    expect(__bridge.invoke).toHaveBeenCalledWith("decompile_external_luavm_script", {
      scriptAddress: "0x1234",
      targetGeneration: "generation-1"
    });
    fireEvent.click(screen.getByRole("button", { name: "Open in editor" }));

    expect(screen.getByRole("tab", { name: "Editor" })).toHaveAttribute("aria-selected", "true");
    expect(await screen.findByLabelText("LuaVM source")).toHaveValue("return function()\n    return 42\nend");
    expect(screen.getByLabelText("LuaVM script name")).toHaveValue("LiveModule");

  });

  it("arms scoped workspace writes for one run and resets them after submission", async () => {

    render(<__UniversalLuaVm store={create_store()} />);
    const workspace_write = await screen.findByRole("switch", { name: "Workspace write" });

    await waitFor(() => expect(workspace_write).toBeEnabled());
    fireEvent.click(workspace_write);
    expect(screen.getByText("Workspace write armed")).toBeInTheDocument();
    expect(screen.getAllByText(/Documents\/A7OMIC\/workspace/)).toHaveLength(2);
    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("submit_external_luavm_script", {
        request: {
          name: "main",
          source: expect.stringContaining("identifyexecutor"),
          targetGeneration: "generation-1",
          timeoutMs: 15_000,
          workspaceWrite: true,
          workspaceDelete: false,
          unsafeMode: false
        }
      })
    );
    await waitFor(() => expect(workspace_write).toHaveAttribute("aria-checked", "false"));
    expect(screen.queryByText("Workspace write armed")).toBeNull();

  });

  it("requires a separate one-run permission for workspace deletion", async () => {

    render(<__UniversalLuaVm store={create_store()} />);
    const workspace_write  = await screen.findByRole("switch", { name: "Workspace write" });
    const workspace_delete = screen.getByRole("switch", { name: "Workspace delete" });

    expect(workspace_delete).toBeDisabled();
    fireEvent.click(workspace_write);
    await waitFor(() => expect(workspace_delete).toBeEnabled());
    fireEvent.click(workspace_delete);
    expect(screen.getByText("Workspace delete armed")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("submit_external_luavm_script", {
        request: {
          name: "main",
          source: expect.stringContaining("identifyexecutor"),
          targetGeneration: "generation-1",
          timeoutMs: 15_000,
          workspaceWrite: true,
          workspaceDelete: true,
          unsafeMode: false
        }
      })
    );
    await waitFor(() => expect(workspace_delete).toHaveAttribute("aria-checked", "false"));
    expect(screen.queryByText("Workspace delete armed")).toBeNull();

  });

  it("clears every one-run permission when the attached target changes", async () => {

    const store = create_store();

    render(<__UniversalLuaVm store={store} />);
    const workspace_write  = await screen.findByRole("switch", { name: "Workspace write" });
    const workspace_delete = screen.getByRole("switch", { name: "Workspace delete" });
    const unsafe           = screen.getByRole("switch", { name: "Unsafe host access" });

    await waitFor(() => expect(workspace_write).toBeEnabled());
    fireEvent.click(workspace_write);
    fireEvent.click(workspace_delete);
    fireEvent.click(unsafe);
    expect(workspace_write).toHaveAttribute("aria-checked", "true");
    expect(workspace_delete).toHaveAttribute("aria-checked", "true");
    expect(unsafe).toHaveAttribute("aria-checked", "true");

    act(() => store.publish({ target_generation: "generation-2", target_pid: 84 }));

    await waitFor(() => {

      expect(workspace_write).toHaveAttribute("aria-checked", "false");
      expect(workspace_delete).toHaveAttribute("aria-checked", "false");
      expect(unsafe).toHaveAttribute("aria-checked", "false");

    });
    expect(screen.queryByText("Workspace write armed")).toBeNull();
    expect(screen.queryByText("Workspace delete armed")).toBeNull();
    expect(screen.queryByText("Unsafe host access armed")).toBeNull();

  });

  it("arms unsafe host access for one run and resets it after submission", async () => {

    render(<__UniversalLuaVm store={create_store()} />);
    const unsafe = await screen.findByRole("switch", { name: "Unsafe host access" });

    await waitFor(() => expect(unsafe).toBeEnabled());
    fireEvent.click(unsafe);
    expect(screen.getByText("Unsafe host access armed")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    await waitFor(() =>
      expect(__bridge.invoke).toHaveBeenCalledWith("submit_external_luavm_script", {
        request: {
          name: "main",
          source: expect.stringContaining("identifyexecutor"),
          targetGeneration: "generation-1",
          timeoutMs: 15_000,
          workspaceWrite: false,
          workspaceDelete: false,
          unsafeMode: true
        }
      })
    );
    await waitFor(() => expect(unsafe).toHaveAttribute("aria-checked", "false"));
    expect(screen.queryByText("Unsafe host access armed")).toBeNull();

  });

  it("persists large workspace edits without reserializing unchanged open and closed buffers", async () => {

    const session_key = "a7omic.luavm.workspace.session.v1";
    const large       = "x".repeat(65_536);
    const tabs        = Array.from({ length: 24 }, (_, index) => ({
      id: `file-${index}`,
      name: `buffer-${index}.lua`,
      source: large
    }));
    const closed      = Array.from({ length: 10 }, (_, index) => ({
      id: `closed-${index}`,
      name: `closed-${index}.lua`,
      source: large.slice(0, 32_768)
    }));
    window.localStorage.setItem(session_key, JSON.stringify({ tabs, active: "file-0", closed }));
    const serialized = vi.spyOn(JSON, "stringify");
    const writes     = vi.spyOn(Storage.prototype, "setItem");

    function serialized_source_chars() {

      return serialized.mock.calls.reduce((count, [value]) => {

        if (!value || typeof value !== "object") return count;
        const item = value as { id?: string; source?: string; tabs?: typeof tabs; closed?: typeof closed };
        if (Array.isArray(item.tabs) && Array.isArray(item.closed))
          return count + [...item.tabs, ...item.closed].reduce((total, file) => total + file.source.length, 0);
        return count + (typeof item.id === "string" && typeof item.source === "string" ? item.source.length : 0);

      }, 0);

    }

    try {
      await act(async () => {

        render(<__UniversalLuaVm store={create_store()} workspace />);

      });
      await waitFor(() => expect(screen.getByLabelText("LuaVM source")).toHaveValue(large));
      const initial_chars  = serialized_source_chars();
      const initial_writes = writes.mock.calls.length;
      let edited_chars     = 0;
      let latest           = large;

      for (let index = 0; index < 5; index += 1) {
        latest = `${large}\n-- edit ${index}: \\"é`;
        edited_chars += latest.length;
        fireEvent.change(screen.getByLabelText("LuaVM source"), { target: { value: latest } });
        await waitFor(() => {

          const saved = open_session({ id: "fallback", name: "fallback.lua", source: "" }).session;
          expect(saved.tabs[0]!.source).toBe(latest);
          expect(saved.active).toBe("file-0");
          expect(saved.tabs.slice(1)).toEqual(tabs.slice(1));
          expect(saved.closed).toEqual(closed);

        });
      }
      const source_chars   = serialized_source_chars() - initial_chars;
      const session_writes = writes.mock.calls.slice(initial_writes).filter(([key]) => key.startsWith(session_key));
      const written_chars  = session_writes.reduce((total, [, value]) => total + value.length, 0);
      console.info("workspace edit writes", { calls: session_writes.length, written_chars });
      expect(session_writes).toHaveLength(5);
      expect(session_writes.every(([key]) => key.startsWith(`${session_key}.edit.`))).toBe(true);
      expect(written_chars).toBeLessThan(edited_chars + 1_500);
      console.info("workspace edit serialization", { edits: 5, source_chars, edited_chars });
      expect(source_chars).toBe(edited_chars);
      cleanup();
      await act(async () => {

        render(<__UniversalLuaVm store={create_store()} workspace />);

      });
      await waitFor(() => expect(screen.getByLabelText("LuaVM source")).toHaveValue(latest));
      expect(screen.getAllByRole("tab")).toHaveLength(24);
    } finally {
      serialized.mockRestore();
      writes.mockRestore();
    }

  });

  it("keeps cached workspace JSON fresh across rename, close, reopen and storage failure", async () => {

    const session_key = "a7omic.luavm.workspace.session.v1";
    const first       = { id: "first", name: "first.lua", source: "print('first')", extra: { label: "kept" } };
    const second      = { id: "second", name: "second.lua", source: "print('second')" };
    window.localStorage.setItem(session_key, JSON.stringify({ tabs: [first, second], active: first.id, closed: [] }));

    await act(async () => {

      render(<__UniversalLuaVm store={create_store()} workspace />);

    });
    fireEvent.click(screen.getByRole("tab", { name: "second.lua" }));
    fireEvent.change(screen.getByLabelText("LuaVM source"), { target: { value: "print('changed')" } });
    fireEvent.doubleClick(screen.getByRole("tab", { name: "second.lua" }));
    const rename = screen.getByRole("textbox", { name: "Rename second.lua" });

    fireEvent.change(rename, { target: { value: "renamed.lua" } });
    fireEvent.blur(rename);
    const renamed = { ...second, name: "renamed.lua", source: "print('changed')" };

    await waitFor(() =>
      expect(open_session(first).session).toEqual({ tabs: [first, renamed], active: second.id, closed: [] })
    );
    fireEvent.click(screen.getByRole("button", { name: "Close renamed.lua" }));
    await waitFor(() =>
      expect(open_session(first).session).toEqual({ tabs: [first], active: first.id, closed: [renamed] })
    );
    fireEvent.keyDown(screen.getByLabelText("LuaVM workspace"), { ctrlKey: true, shiftKey: true, key: "t" });
    await waitFor(() => {

      expect(screen.getByLabelText("LuaVM source")).toHaveValue(renamed.source);
      expect(open_session(first).session).toEqual({ tabs: [first, renamed], active: second.id, closed: [] });

    });
    const write = Storage.prototype.setItem;
    const failed = vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (this: Storage, key, value) {

      if (key.startsWith(session_key)) throw new DOMException("storage full", "QuotaExceededError");
      write.call(this, key, value);

    });

    try {
      fireEvent.change(screen.getByLabelText("LuaVM source"), { target: { value: "print('not lost')" } });
      expect(screen.getByLabelText("LuaVM source")).toHaveValue("print('not lost')");
      expect(
        await screen.findByText("Could not preserve your open tabs. Copy your scripts before closing this app.")
      ).toBeInTheDocument();
    } finally {
      failed.mockRestore();
    }
    fireEvent.change(screen.getByLabelText("LuaVM source"), { target: { value: "print('recovered')" } });
    await waitFor(() => {

      const saved = open_session(first).session;
      expect(saved.tabs).toEqual([first, { ...renamed, source: "print('recovered')" }]);

    });

  });

  it("bounds sustained streamed output to the backend window without mutating earlier snapshots", () => {

    const initial: luavm_state = { ...state(), runs: [run(), { ...run(), id: "other-run" }] };
    let current                = initial;
    let retained               = 0;

    for (let sequence = 1; sequence <= 5_000; sequence += 1) {
      const output: luavm_output = {

        level: "info",
        message: `line ${sequence}`,
        runId: "run-1",
        sequence,
        timestampMs: sequence

      };
      current = append_output(current, output) ?? current;
      retained = Math.max(retained, current.runs[0]?.output.length ?? 0);
    }

    console.info("streamed output retention", { received: 5_000, retained });
    expect(retained).toBe(__capabilities.limits.outputLines);
    expect(current.runs[0]?.output).toHaveLength(256);
    expect(current.runs[0]?.output[0]?.sequence).toBe(4_745);
    expect(current.runs[0]?.output.at(-1)?.sequence).toBe(5_000);
    expect(current.runs[0]?.outputDropped).toBe(4_744);
    expect(current.runs[1]).toBe(initial.runs[1]);
    expect(initial.runs[0]?.output).toEqual([]);
    expect(initial.runs[0]?.outputDropped).toBe(0);

  });

  it("ignores evicted and duplicate output while keeping delayed retained lines in sequence order", () => {

    const output = (sequence: number): luavm_output => ({
      level: "info",
      message: `line ${sequence}`,
      runId: "run-1",
      sequence,
      timestampMs: sequence
    });
    const initial: luavm_state = {

      ...state(),
      runs: [{ ...run(), output: [output(8), output(10)], outputDropped: 7 }]

    };
    expect(append_output(null, output(9), 3)).toBeNull();
    expect(append_output(initial, { ...output(11), runId: "unknown" }, 3)).toBe(initial);
    expect(append_output(initial, output(7), 3)).toBe(initial);
    expect(append_output(initial, output(10), 3)).toBe(initial);
    const filled = append_output(initial, output(9), 3);
    expect(filled?.runs[0]?.output.map((line) => line.sequence)).toEqual([8, 9, 10]);
    expect(filled?.runs[0]?.outputDropped).toBe(7);
    const advanced = append_output(filled, output(14), 3);
    expect(advanced?.runs[0]?.output.map((line) => line.sequence)).toEqual([14]);
    expect(advanced?.runs[0]?.outputDropped).toBe(11);
    expect(append_output(advanced, output(10), 3)).toBe(advanced);
    expect(append_output(advanced, output(14), 3)).toBe(advanced);
    expect(initial.runs[0]?.output.map((line) => line.sequence)).toEqual([8, 10]);

  });

  it("uses the advertised output window for streaming and full-state reconciliation", async () => {

    const advertised = { ...__capabilities, limits: { ...__capabilities.limits, outputLines: 3 } };
    __bridge.invoke.mockImplementation((command: string) => {

      if (command === "get_external_luavm_capabilities") return Promise.resolve(advertised);
      if (command === "get_external_luavm_state") return Promise.resolve(state());
      if (command === "get_external_luavm_ui") return new Promise(() => {});
      throw new Error(`unexpected command: ${command}`);

    });
    await act(async () => {

      render(<__UniversalLuaVm store={create_store()} workspace />);

    });
    await waitFor(() => expect(__events.listeners.has("app://external-luavm-output")).toBe(true));
    const output = (sequence: number): luavm_output => ({
      level: "info",
      message: `line ${sequence}`,
      runId: "run-1",
      sequence,
      timestampMs: sequence + 10
    });
    act(() => {

      __events.listeners.get("app://external-luavm-state")?.({
        payload: { ...state(), runs: [run()], updatedAtMs: 2 }
      });
      for (let sequence = 1; sequence <= 8; sequence += 1) {
        __events.listeners.get("app://external-luavm-output")?.({ payload: output(sequence) });
      }

    });
    const console = screen.getByRole("log", { name: "LuaVM output" });
    expect(within(console).queryByText("line 5")).toBeNull();
    for (const sequence of [6, 7, 8]) expect(within(console).getByText(`line ${sequence}`)).toBeInTheDocument();
    expect(within(console).getAllByText(/^line \d+$/)).toHaveLength(3);
    act(() => {

      __events.listeners.get("app://external-luavm-state")?.({
        payload: {
          ...state(),
          runs: [{ ...run(), output: [output(9), output(10), output(11)], outputDropped: 8 }],
          updatedAtMs: 21
        }
      });
      __events.listeners.get("app://external-luavm-output")?.({ payload: output(6) });
      __events.listeners.get("app://external-luavm-output")?.({ payload: output(11) });

    });
    expect(within(console).getAllByText(/^line \d+$/)).toHaveLength(3);
    for (const sequence of [9, 10, 11]) expect(within(console).getByText(`line ${sequence}`)).toBeInTheDocument();
    expect(within(console).queryByText("line 6")).toBeNull();

  });

  it("keeps a 20000-script scan bounded while preserving scroll, focus, search, and selection", async () => {

    __bridge.mode = "app";
    const scripts  = Array.from({ length: 20_000 }, (_, index) => ({
      address: `0x${(index + 1).toString(16)}`,
      className: "ModuleScript",
      name: `Script ${index}`,
      path: `game/ReplicatedStorage/Script ${index}`
    }));
    const original = __bridge.invoke.getMockImplementation()!;
    __bridge.invoke.mockImplementation((command: string, args: unknown) => {

      if (command === "list_external_luavm_scripts")
        return Promise.resolve({ scannedNodes: 72_101, scripts, skippedNodes: 0, truncated: true });
      if (command === "decompile_external_luavm_script")
        return Promise.resolve({
          bytecodeBytes: 8,
          decompiler: "fixture",
          hash: "fixture-hash",
          script: scripts.at(-1),
          source: "return 19999",
          sourceBytes: 12
        });
      return original(command, args);

    });
    render(<__UniversalLuaVm store={create_store()} />);
    fireEvent.click(screen.getByRole("tab", { name: "Live scripts" }));
    fireEvent.click(await screen.findByRole("button", { name: "Scan" }));
    await screen.findByText("20000 found");
    const list = screen.getByRole("region", { name: "Live script results" });
    expect(within(list).getAllByRole("button").length).toBeLessThan(40);
    const first = within(list).getByRole("button", { name: /^Script 0 / });
    act(() => first.focus());
    fireEvent.scroll(list, { target: { scrollTop: 19_990 * 54 } });
    expect(first).toHaveFocus();
    expect(first).toBeInTheDocument();
    expect(within(list).getAllByRole("button").length).toBeLessThan(40);
    fireEvent.click(within(list).getByRole("button", { name: /^Script 19999 / }));
    fireEvent.change(screen.getByLabelText("Filter live scripts"), { target: { value: "script 19999" } });
    const filtered = screen.getByRole("region", { name: "Live script results" });
    expect(within(filtered).getAllByRole("button")).toHaveLength(1);
    expect(within(filtered).getByRole("button")).toHaveAttribute("aria-pressed", "true");
    expect(filtered.scrollTop).toBe(0);
    fireEvent.click(screen.getByRole("button", { name: "Decompile" }));
    await screen.findByLabelText("Decompiled Luau source");
    expect(__bridge.invoke).toHaveBeenCalledWith("decompile_external_luavm_script", {
      scriptAddress: "0x4e20",
      targetGeneration: "generation-1"
    });
    fireEvent.click(screen.getByRole("button", { name: "Open in editor" }));
    expect(await screen.findByLabelText("LuaVM source")).toHaveValue("return 19999");

  });

});
