import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Profiler } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __application_defaults, type app_state, type settings_snapshot, type settings_store } from "../lib/__settings_state";
import { __universal_defaults } from "../lib/__universal";
import { __UniversalLuaVm } from "./__universal_luavm";

const __bridge = vi.hoisted(() => ({

  invoke: vi.fn(),
  mode: "native" as "app" | "native" | "template",

}));

const __events = vi.hoisted(() => ({

  listeners: new Map<string, (event: { payload: unknown }) => void>(),

}));

vi.mock("../lib/__bridge", () => ({

  get_runtime_mode: () => __bridge.mode,
  invoke_backend: (...args: unknown[]) => __bridge.invoke(...args),

}));

vi.mock("@tauri-apps/api/event", () => ({

  listen: vi.fn(async (name: string, callback: (event: { payload: unknown }) => void) => {

    __events.listeners.set(name, callback);

    return () => __events.listeners.delete(name);

  }),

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
    workspaceFileBytes: 1_048_576,

  },
  mode: "external_emulation",
  readOnly: false,
  safeByDefault: true,
  sandboxed: true,
  targetBound: true,
  unavailable: ["exact Terrain Raycast geometry"],
  unsafeModeAvailable: true,
  workspaceDeleteAvailable: true,
  workspaceWriteAvailable: true,

};

function state() {

  return {

    activeRunId: null,
    activeRunIds: [],
    queued: 0,
    running: 0,
    runs: [],
    updatedAtMs: 1,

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
    workspaceWrite: false,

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
      universal: structuredClone(__universal_defaults),

    },
    state_epoch: "luavm-test",
    state_revision: 1,
    target_generation: "generation-1",
    target_pid: 42,

  } as app_state;
  let snapshot: settings_snapshot = {

    error: null,
    loading: false,
    pending_fields: [],
    revision: 1,
    save_state: "idle",
    state: app,

  };
  const listeners = new Set<() => void>();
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
    update: vi.fn().mockResolvedValue({ error: null, state: app, status: "saved" }),

  } satisfies settings_store;

  return {

    ...store,
    publish: (patch: Partial<app_state>) => {

      snapshot = { ...snapshot, state: { ...snapshot.state!, ...patch } };
      for (const listener of listeners) listener();

    },

  };

}

describe("Universal LuaVM", () => {

  afterEach(() => {

    cleanup();
    vi.unstubAllGlobals();
    window.localStorage.clear();

  });

  beforeEach(() => {

    vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });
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

  it("submits the active workspace buffer through the target-bound runtime", async () => {

    render(<__UniversalLuaVm store={create_store()} workspace />);
    fireEvent.change(screen.getByLabelText("LuaVM source"), { target: { value: 'print("workspace run")' } });
    const execute = screen.getByRole("button", { name: "Execute" });

    await waitFor(() => expect(execute).toBeEnabled());
    fireEvent.click(execute);
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("submit_external_luavm_script", {

      request: {

        name: "tab1.lua",
        source: 'print("workspace run")',
        targetGeneration: "generation-1",
        timeoutMs: 15_000,
        workspaceWrite: false,
        workspaceDelete: false,
        unsafeMode: false,

      },

    }));
    expect(await screen.findByRole("button", { name: "Stop" })).toBeEnabled();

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
    const actions = within(detached).getByLabelText("Console actions");
    const attach = within(detached).getByRole("button", { name: "Attach console" });
    const resize = within(detached).getByRole("button", { name: "Resize console window" });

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
    expect(terminal.querySelector('[style*="central-icons-fill/console.svg"]')?.parentElement).toHaveClass("size-[18px]");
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
    expect(actions).toHaveClass("grid", "h-12", "grid-cols-4", "gap-1", "p-1.5", "[&_button]:h-9", "[&_button]:min-w-[64px]", "[&_button]:justify-center", "[&_button]:gap-1.5", "[&_button]:px-1.5", "[&_button]:text-[13px]");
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

    expect(sidebar_handle).toHaveClass("opacity-0", "group-hover:opacity-100", "group-focus-visible:opacity-100", "group-active:opacity-100");
    expect(console_handle).toHaveClass("opacity-0", "group-hover:opacity-100", "group-focus-visible:opacity-100", "group-active:opacity-100");

  });

  it("separates workspace minimize from close", () => {

    __bridge.mode = "template";
    const on_close = vi.fn();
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

    render(<Profiler id="luavm" onRender={() => { commits += 1; }}><__UniversalLuaVm store={store} /></Profiler>);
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

    const source = "local value = 1\n".repeat(6_000);
    const draft_key = "a7omic.external_luavm.draft.v1";

    window.localStorage.setItem(draft_key, JSON.stringify({ name: "large", source, timeout: "Persistent" }));
    const reads = vi.spyOn(Storage.prototype, "getItem");
    const encodes = vi.spyOn(TextEncoder.prototype, "encode");

    try {

      render(<__UniversalLuaVm store={create_store()} />);
      await screen.findByText(__capabilities.engine);
      await waitFor(() => expect(__events.listeners.has("app://external-luavm-output")).toBe(true));
      act(() => __events.listeners.get("app://external-luavm-state")?.({ payload: {

        ...state(),
        activeRunId: "run-1",
        activeRunIds: ["run-1"],
        running: 1,
        runs: [{ ...run(), status: "running" }],
        updatedAtMs: 2,

      } }));
      const before_reads = reads.mock.calls.filter(([key]) => key === draft_key).length;
      const before_encodes = encodes.mock.calls.filter(([value]) => value === source).length;

      for (let index = 1; index <= 100; index += 1) {

        act(() => __events.listeners.get("app://external-luavm-output")?.({ payload: {

          level: "info",
          message: `stream-${index}`,
          runId: "run-1",
          sequence: index,
          timestampMs: index + 2,

        } }));

      }
      const draft_reads = reads.mock.calls.filter(([key]) => key === draft_key).length - before_reads;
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
    window.localStorage.setItem("a7omic.external_luavm.draft.v1", JSON.stringify({ name: "saved", source, timeout: "5 seconds" }));
    render(<__UniversalLuaVm store={create_store()} />);
    fireEvent.click(await screen.findByRole("button", { name: "Open keystrokes + CPS" }));
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("submit_external_luavm_script", {

      request: {

        name: "Keystrokes + CPS",
        source: expect.stringContaining('UI.AddTab("Input monitor"'),
        targetGeneration: "generation-1",
        timeoutMs: null,
        workspaceWrite: false,
        workspaceDelete: false,
        unsafeMode: false,

      },

    }));
    await waitFor(() => expect(screen.getByRole("tab", { name: "Controls" })).toHaveAttribute("aria-selected", "true"));
    expect(JSON.parse(window.localStorage.getItem("a7omic.external_luavm.draft.v1") ?? "{}")).toEqual({ name: "saved", source, timeout: "5 seconds" });

  });

  it("submits a bounded safe target run through the native command shape and streams its output", async () => {

    render(<__UniversalLuaVm store={create_store()} />);

    const run_button = await screen.findByRole("button", { name: "Run" });

    expect(run_button).toBeEnabled();
    fireEvent.click(run_button);

    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("submit_external_luavm_script", {

      request: {

        name: "main",
        source: expect.stringContaining("identifyexecutor"),
        targetGeneration: "generation-1",
        timeoutMs: 15_000,
        workspaceWrite: false,
        workspaceDelete: false,
        unsafeMode: false,

      },

    }));
    await screen.findByText("Queued");
    await waitFor(() => expect(__events.listeners.has("app://external-luavm-output")).toBe(true));

    act(() => __events.listeners.get("app://external-luavm-output")?.({ payload: {

      level: "info",
      message: "hello from Luau",
      runId: "run-1",
      sequence: 1,
      timestampMs: 11,

    } }));

    expect(screen.getByText("hello from Luau")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Stop" }));
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("cancel_external_luavm_script", { runId: "run-1" }));
    await screen.findByText("Cancelled");

  });

  it("uses the flat local bridge shape for scanning and opens a decompile in the editor", async () => {

    __bridge.mode = "app";
    __bridge.invoke.mockImplementation((command: string, args: Record<string, unknown>) => {

      if (command === "get_external_luavm_capabilities") return Promise.resolve(__capabilities);
      if (command === "get_external_luavm_state") return Promise.resolve(state());
      if (command === "list_external_luavm_scripts") return Promise.resolve({

        scannedNodes: 18,
        scripts: [{ address: "0x1234", className: "ModuleScript", name: "LiveModule", path: "game.ReplicatedStorage.LiveModule" }],
        skippedNodes: 0,
        truncated: false,

      });
      if (command === "decompile_external_luavm_script") return Promise.resolve({

        bytecodeBytes: 48,
        decompiler: "luau-dec",
        hash: "abc123",
        script: { address: "0x1234", className: "ModuleScript", name: "LiveModule", path: "game.ReplicatedStorage.LiveModule" },
        source: "return function()\n    return 42\nend",
        sourceBytes: 38,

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
      targetGeneration: "generation-1",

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
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("submit_external_luavm_script", {

      request: {

        name: "main",
        source: expect.stringContaining("identifyexecutor"),
        targetGeneration: "generation-1",
        timeoutMs: 15_000,
        workspaceWrite: true,
        workspaceDelete: false,
        unsafeMode: false,

      },

    }));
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
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("submit_external_luavm_script", {

      request: {

        name: "main",
        source: expect.stringContaining("identifyexecutor"),
        targetGeneration: "generation-1",
        timeoutMs: 15_000,
        workspaceWrite: true,
        workspaceDelete: true,
        unsafeMode: false,

      },

    }));
    await waitFor(() => expect(workspace_delete).toHaveAttribute("aria-checked", "false"));
    expect(screen.queryByText("Workspace delete armed")).toBeNull();

  });

  it("clears every one-run permission when the attached target changes", async () => {

    const store = create_store();

    render(<__UniversalLuaVm store={store} />);
    const workspace_write  = await screen.findByRole("switch", { name: "Workspace write" });
    const workspace_delete = screen.getByRole("switch", { name: "Workspace delete" });
    const unsafe            = screen.getByRole("switch", { name: "Unsafe host access" });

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
    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("submit_external_luavm_script", {

      request: {

        name: "main",
        source: expect.stringContaining("identifyexecutor"),
        targetGeneration: "generation-1",
        timeoutMs: 15_000,
        workspaceWrite: false,
        workspaceDelete: false,
        unsafeMode: true,

      },

    }));
    await waitFor(() => expect(unsafe).toHaveAttribute("aria-checked", "false"));
    expect(screen.queryByText("Unsafe host access armed")).toBeNull();

  });

  it("keeps a 20000-script scan bounded while preserving scroll, focus, search, and selection", async () => {

    __bridge.mode = "app";
    const scripts = Array.from({ length: 20_000 }, (_, index) => ({

      address: `0x${(index + 1).toString(16)}`,
      className: "ModuleScript",
      name: `Script ${index}`,
      path: `game/ReplicatedStorage/Script ${index}`,

    }));
    const original = __bridge.invoke.getMockImplementation()!;
    __bridge.invoke.mockImplementation((command: string, args: unknown) => {

      if (command === "list_external_luavm_scripts") return Promise.resolve({ scannedNodes: 72_101, scripts, skippedNodes: 0, truncated: true });
      if (command === "decompile_external_luavm_script") return Promise.resolve({

        bytecodeBytes: 8,
        decompiler: "fixture",
        hash: "fixture-hash",
        script: scripts.at(-1),
        source: "return 19999",
        sourceBytes: 12,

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
    expect(__bridge.invoke).toHaveBeenCalledWith("decompile_external_luavm_script", { scriptAddress: "0x4e20", targetGeneration: "generation-1" });
    fireEvent.click(screen.getByRole("button", { name: "Open in editor" }));
    expect(await screen.findByLabelText("LuaVM source")).toHaveValue("return 19999");

  });

});
