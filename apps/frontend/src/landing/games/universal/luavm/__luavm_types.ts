import type { settings_store } from "../../../../lib/settings/__store";

export type luavm_tab    = "capabilities" | "controls" | "editor" | "scripts";
export type luavm_status = "cancelled" | "failed" | "queued" | "running" | "succeeded" | "timed_out";
type output_level        = "error" | "info" | "warning";

export type luavm_output = {
  level: output_level;
  message: string;
  runId: string;
  sequence: number;
  timestampMs: number;
};

export type luavm_run = {
  cancelRequested: boolean;
  error: string | null;
  finishedAtMs: number | null;
  id: string;
  name: string;
  output: luavm_output[];
  outputDropped: number;
  startedAtMs: number | null;
  status: luavm_status;
  submittedAtMs: number;
  targetGeneration: string;
  timeoutMs: number | null;
  unsafeMode: boolean;
  usedMemoryBytes: number | null;
  workspaceDelete: boolean;
  workspaceWrite: boolean;
};

export type luavm_state = {
  activeRunId: string | null;
  activeRunIds: string[];
  queued: number;
  running: number;
  runs: luavm_run[];
  updatedAtMs: number;
};

export type luavm_limits = {
  clipboardBytes: number;
  concurrentRuns: number;
  continuousVmSlices: number;
  defaultRuntimeMs: number | null;
  descendantNodes: number;
  hostCalls: number;
  httpResponseBytes: number;
  maximumRuntimeMs: number;
  memoryBytes: number;
  outputLines: number;
  queuedRuns: number;
  sourceBytes: number;
  workspaceBytes: number;
  workspaceFileBytes: number;
};

export type luavm_capabilities = {
  classes: string[];
  dataTypes: string[];
  engine: string;
  globals: string[];
  libraries: string[];
  limits: luavm_limits;
  mode: string;
  readOnly: boolean;
  safeByDefault: boolean;
  sandboxed: boolean;
  targetBound: boolean;
  unavailable: string[];
  unsafeModeAvailable: boolean;
  workspaceDeleteAvailable: boolean;
  workspaceWriteAvailable: boolean;
};

export type live_script = {
  address: string;
  className: string;
  name: string;
  path: string;
};

export type script_scan = {
  scannedNodes: number;
  scripts: live_script[];
  skippedNodes: number;
  truncated: boolean;
};

export type script_hash = {
  bytecodeBytes: number;
  hash: string;
  script: live_script;
};

export type script_bytecode = script_hash & {
  bytecode: string;
  compressedBytes: number;
  encoding: string;
};

export type script_decompile = script_hash & {
  decompiler: string;
  source: string;
  sourceBytes: number;
};

export type script_inspection = {
  bytecode: script_bytecode | null;
  decompile: script_decompile | null;
  hash: script_hash | null;
};

export type draft = {
  name: string;
  source: string;
  timeout: string;
};

export type props = {
  store?: settings_store | undefined;
  workspace?: boolean;
  on_close?: () => void;
  on_minimize?: () => void;
};
