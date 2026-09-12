import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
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
  limits: {

    clipboardBytes: 65_536,
    concurrentRuns: 4,
    defaultRuntimeMs: null,
    descendantNodes: 4_096,
    hostCalls: 20_000,
    httpResponseBytes: 4_194_304,
    maximumRuntimeMs: 86_400_000,
    memoryBytes: 33_554_432,
    outputLines: 256,
    queuedRuns: 0,
    sourceBytes: 262_144,
    workspaceBytes: 16_777_216,
    workspaceFileBytes: 4_194_304,

  },
  mode: "external_emulation",
  readOnly: false,
  sandboxed: true,
  targetBound: true,
  unavailable: ["exact Terrain Raycast geometry"],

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
    usedMemoryBytes: null,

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
  const snapshot: settings_snapshot = {

    error: null,
    loading: false,
    pending_fields: [],
    revision: 1,
    save_state: "idle",
    state: app,

  };
  const store = {

    flush_slider: vi.fn().mockResolvedValue(undefined),
    get_snapshot: () => snapshot,
    queue_slider: vi.fn(),
    retry: vi.fn().mockResolvedValue(undefined),
    start: vi.fn().mockResolvedValue(undefined),
    stop: vi.fn(),
    subscribe: () => () => undefined,
    update: vi.fn().mockResolvedValue({ error: null, state: app, status: "saved" }),

  } satisfies settings_store;

  return store;

}

describe("Universal LuaVM", () => {

  afterEach(() => {

    cleanup();
    window.localStorage.clear();

  });

  beforeEach(() => {

    __bridge.mode = "native";
    __bridge.invoke.mockReset();
    __events.listeners.clear();
    __bridge.invoke.mockImplementation((command: string) => {

      if (command === "get_external_luavm_capabilities") return Promise.resolve(__capabilities);
      if (command === "get_external_luavm_state") return Promise.resolve(state());
      if (command === "submit_external_luavm_script") return Promise.resolve(run());
      if (command === "cancel_external_luavm_script") return Promise.resolve(run("cancelled"));

      throw new Error(`unexpected command: ${command}`);

    });

  });

  it("submits a persistent target-bound run through the native command shape and streams its output", async () => {

    render(<__UniversalLuaVm store={create_store()} />);

    const run_button = await screen.findByRole("button", { name: "Run" });

    expect(run_button).toBeEnabled();
    fireEvent.click(run_button);

    await waitFor(() => expect(__bridge.invoke).toHaveBeenCalledWith("submit_external_luavm_script", {

      request: {

        name: "main",
        source: expect.stringContaining("identifyexecutor"),
        targetGeneration: "generation-1",
        timeoutMs: null,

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

});
