import { act, render, waitFor } from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import * as completion from "../../../../src/landing/scripting/__completion";
import * as source_stats from "../../../../src/landing/scripting/__source_stats";
import * as source_json from "../../../../src/landing/scripting/__source_json";
import * as draft_store from "../../../../src/landing/games/universal/luavm/__luavm_draft";
import { open_session } from "../../../../src/landing/scripting/__workspace_session";
import { __lua_editor as LuaEditor } from "../../../../src/landing/scripting/__editor";
import { __universal_lua_vm as UniversalLuaVm } from "../../../../src/landing/games/universal/luavm/__luavm";
import { load_draft } from "../../../../src/landing/games/universal/luavm/__luavm_draft";

type position = { lineNumber: number; column: number };
type change_event = {
  changes: Array<{ text: string; rangeOffset?: number; rangeLength?: number }>;
  isFlush?: boolean;
  isEolChange?: boolean;
};
type provider = {
  provideCompletionItems: (
    model: typeof __model,
    position: position,
    context: { triggerKind: number }
  ) => {
    suggestions: Array<{ label: string }>;
  };
};

const __state = {

  source: "",
  caret: 0,
  change: null as ((event: change_event) => void) | null,
  provider: null as provider | null,
  frame_id: 0,
  frames: new Map<number, FrameRequestCallback>()

};
const __model = {

  getValue: () => __state.source,
  getOffsetAt: (position: position) => position.column - 1,
  getPositionAt: (offset: number) => ({ lineNumber: 1, column: offset + 1 }),
  setValue: (value: string) => {

    __state.source = value;

  },
  dispose: vi.fn()

};
const __editor = {

  getValue: () => __state.source,
  getModel: () => __model,
  getPosition: () => ({ lineNumber: 1, column: __state.caret + 1 }),
  setModel: vi.fn(),
  onDidChangeModelContent: (callback: (event: change_event) => void) => {

    __state.change = callback;

  },
  updateOptions: vi.fn(),
  addAction: vi.fn(),
  trigger: vi.fn(),
  dispose: vi.fn()

};
const __provider_dispose = vi.fn();
const __features = [

  "monaco-editor/editor/contrib/suggest/browser/suggestController.js",
  "monaco-editor/features/bracketMatching/register.js",
  "monaco-editor/features/clipboard/register.js",
  "monaco-editor/features/codeEditor/register.js",
  "monaco-editor/features/codicon/register.js",
  "monaco-editor/features/comment/register.js",
  "monaco-editor/features/contextmenu/register.js",
  "monaco-editor/features/cursorUndo/register.js",
  "monaco-editor/features/find/register.js",
  "monaco-editor/features/folding/register.js",
  "monaco-editor/features/indentation/register.js",
  "monaco-editor/features/lineSelection/register.js",
  "monaco-editor/features/linesOperations/register.js",
  "monaco-editor/features/multicursor/register.js",
  "monaco-editor/features/snippet/register.js",
  "monaco-editor/features/tokenization/register.js",
  "monaco-editor/features/wordOperations/register.js",
  "monaco-editor/features/wordPartOperations/register.js",
  "monaco-editor/languages/definitions/lua/register.js"

];

beforeAll(() => {

  for (const path of __features) vi.doMock(path, () => ({}));
  vi.doMock("monaco-editor/editor/editor.worker.js?worker", () => ({ default: class {} }));
  vi.doMock("monaco-editor/editor.js", () => ({
    Uri: { parse: (value: string) => value },
    Range: class {},
    KeyMod: { CtrlCmd: 1 },
    KeyCode: { Enter: 2, KeyS: 4 },
    languages: {
      CompletionTriggerKind: { Invoke: 0 },
      CompletionItemKind: { Keyword: 1, Snippet: 2, Property: 3, Variable: 4, Class: 5, Function: 6 },
      CompletionItemInsertTextRule: { InsertAsSnippet: 1 },
      registerCompletionItemProvider: (_language: string, provider: provider) => {

        __state.provider = provider;
        return { dispose: __provider_dispose };

      }
    },
    editor: {
      ShowLightbulbIconMode: { Off: 0 },
      defineTheme: vi.fn(),
      setTheme: vi.fn(),
      createModel: (value: string) => {

        __state.source = value;
        return __model;

      },
      create: () => __editor
    }
  }));

});

it("reuses exact versioned buffers across controlled sync, suggestion frames and providers", async () => {

  const source                                                                                                    = "-- cached buffer\n".repeat(9_000) + "pr";
  const receipts: Array<{ versioned: boolean; edit_reads: number; model_reads: number; suggestions: string[][] }> = [];
  const model_reads                                                                                               = vi.spyOn(__model, "getValue");
  const edit_reads                                                                                                = vi.spyOn(__editor, "getValue");

  try {
    for (const versioned of [false, true]) {
      let version = 1;
      if (versioned) Reflect.set(__model, "getVersionId", () => version);
      else Reflect.deleteProperty(__model, "getVersionId");
      __state.change = null;
      const changed = vi.fn();
      const edited  = vi.fn();
      const props = {

        document_id: "reads",
        font_size: 16,
        globals: ["print_alias"],
        on_change: changed,
        on_edit: edited

      };
      const view = render(<LuaEditor {...props} value={source} />);
      await waitFor(() => expect(__state.change).not.toBeNull());
      model_reads.mockClear();
      edit_reads.mockClear();
      const suggestions: string[][] = [];
      let next                      = source;

      for (let index = 0; index < 24; index += 1) {
        const before = next;
        next += "i";
        version += 1;
        act(() => {

          __state.source = next;
          __state.caret = next.length;
          const event = { changes: [{ rangeOffset: before.length, rangeLength: 0, text: "i" }] };
          Reflect.set(event, "versionId", version);
          __state.change!(event);

        });
        view.rerender(<LuaEditor {...props} value={next} />);
        frame();
        suggestions.push(
          __state
            .provider!.provideCompletionItems(__model, { lineNumber: 1, column: next.length + 1 }, { triggerKind: 0 })
            .suggestions.map((item) => item.label)
        );
        expect(changed).toHaveBeenLastCalledWith(next);
        expect(edited.mock.calls.at(-1)?.slice(0, 2)).toEqual([before, next]);
      }
      receipts.push({
        versioned,
        edit_reads: edit_reads.mock.calls.length,
        model_reads: model_reads.mock.calls.length,
        suggestions
      });
      expect(edit_reads).toHaveBeenCalledTimes(24);
      expect(model_reads).toHaveBeenCalledTimes(versioned ? 0 : 72);
      view.unmount();
    }
    expect(receipts[1]!.suggestions).toEqual(receipts[0]!.suggestions);
    console.info(
      "editor_buffer_reads_receipt",
      JSON.stringify({
        source_units: source.length,
        edits: 24,
        receipts: receipts.map(({ suggestions, ...receipt }) => receipt),
        suggestions_exact: true,
        evidence:
          "actual React controlled/frame/provider paths with Monaco version mocks;full-source read counts,not native CPU/heap/typing/FPS"
      })
    );
  } finally {
    Reflect.deleteProperty(__model, "getVersionId");
  }

});

it("falls back on unsafe versions and fresh model identities without stale provider text", async () => {

  let version: number | undefined = 1;
  Reflect.set(__model, "getVersionId", () => version);
  const reads    = vi.spyOn(__model, "getValue");
  const complete = vi.spyOn(completion, "get_lua_completions");
  const view     = await mount("local initial = 1");
  const request  = () =>
    __state.provider!.provideCompletionItems(__model, { lineNumber: 1, column: 4 }, { triggerKind: 0 });

  try {
    reads.mockClear();
    request();
    request();
    expect(reads).not.toHaveBeenCalled();
    version = 3;
    __state.source = "local jumped = 2";
    request();
    request();
    expect(reads).toHaveBeenCalledTimes(1);
    expect(complete.mock.calls.at(-1)?.[0]).toBe(__state.source);
    for (const invalid of [undefined, 0, -1, Number.NaN, Number.POSITIVE_INFINITY, Number.MAX_SAFE_INTEGER + 1]) {
      version = invalid;
      reads.mockClear();
      __state.source = "local fallback = 3";
      request();
      __state.source = "local freshest = 4";
      request();
      expect(reads).toHaveBeenCalledTimes(2);
      expect(complete.mock.calls.at(-1)?.[0]).toBe(__state.source);
    }
    version = 1;
    const other  = { ...__model, getVersionId: () => 1, getValue: vi.fn(() => "local other = 5") };
    const active = vi.spyOn(__editor, "getModel").mockReturnValue(other);
    __state.provider!.provideCompletionItems(other, { lineNumber: 1, column: 4 }, { triggerKind: 0 });
    expect(other.getValue).toHaveBeenCalledTimes(1);
    expect(complete.mock.calls.at(-1)?.[0]).toBe("local other = 5");
    active.mockReturnValue(__model);
    reads.mockClear();
    request();
    expect(reads).toHaveBeenCalledTimes(1);
    expect(complete.mock.calls.at(-1)?.[0]).toBe(__state.source);
  } finally {
    view.unmount();
    Reflect.deleteProperty(__model, "getVersionId");
  }

});

it("skips unused JSON edit work only after trusted draft durability succeeds", async () => {

  const source                                    = "-- durable buffer\n".repeat(6_000);
  const create                                    = source_json.create_source_json;
  const open                                      = draft_store.open_draft;
  const encoders: Array<ReturnType<typeof vi.fn>> = [];
  vi.spyOn(source_json, "create_source_json").mockImplementation(() => {

    const encoder = create();
    const edit    = vi.fn(encoder.edit);
    encoders.push(edit);
    return { ...encoder, edit };

  });
  const factory                                                  = vi.spyOn(draft_store, "open_draft");
  const receipts: Array<{ mode: string; encoded_edits: number }> = [];

  try {
    for (const mode of ["trusted", "legacy", "rejected", "failed"]) {
      let version = 1;
      if (mode === "legacy") Reflect.deleteProperty(__model, "getVersionId");
      else Reflect.set(__model, "getVersionId", () => version);
      factory.mockImplementation((...args) => {

        const store = open(...args);
        return {
          ...store,
          edit: (...edit_args) => {

            if (mode === "rejected") return false;
            if (mode === "failed") throw new Error("draft write failed");
            return store.edit(...edit_args);

          }
        };

      });
      window.localStorage.clear();
      window.localStorage.setItem(
        "a7omic.external_luavm.draft.v1",
        JSON.stringify({ name: "reads", source, timeout: "15 seconds" })
      );
      __state.change = null;
      const view = render(<UniversalLuaVm workspace />);
      await waitFor(() => expect(__state.change).not.toBeNull());
      await waitFor(() => expect(__state.source).toBe(source));
      const encoder = encoders.at(-1)!;
      encoder.mockClear();
      let next = source;

      for (let index = 0; index < 6; index += 1) {
        const before = next;
        next += "x";
        version += 1;
        act(() => {

          __state.source = next;
          __state.caret = next.length;
          const event = { changes: [{ rangeOffset: before.length, rangeLength: 0, text: "x" }] };
          Reflect.set(event, "versionId", version);
          __state.change!(event);
          if (mode === "trusted") expect(load_draft().source).toBe(next);

        });
        expect(load_draft().source).toBe(next);
        expect(open_session({ id: "fallback", name: "fallback.lua", source: "" }).session.tabs[0]!.source).toBe(next);
      }
      expect(encoder).toHaveBeenCalledTimes(mode === "trusted" ? 0 : 6);
      receipts.push({ mode, encoded_edits: encoder.mock.calls.length });
      view.unmount();
    }
    console.info(
      "editor_unused_encoder_receipt",
      JSON.stringify({
        edits_each: 6,
        receipts,
        immediate_trusted_reload: true,
        all_fallbacks_lossless: true,
        evidence: "actual LuaVM draft/workspace branches;not native timing"
      })
    );
  } finally {
    Reflect.deleteProperty(__model, "getVersionId");
    window.localStorage.clear();
  }

});

beforeEach(() => {

  vi.clearAllMocks();
  __state.source = "";
  __state.caret = 0;
  __state.change = null;
  __state.provider = null;
  __state.frame_id = 0;
  __state.frames.clear();
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    }
  );
  vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {

    const id = ++__state.frame_id;
    __state.frames.set(id, callback);
    return id;

  });
  vi.stubGlobal("cancelAnimationFrame", (id: number) => __state.frames.delete(id));

});

afterEach(() => {

  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  Reflect.deleteProperty(self, "MonacoEnvironment");

});

async function mount(source = "") {

  const changed = vi.fn();
  const view    = render(
    <LuaEditor
      document_id = "test"
      font_size   = {16}
      globals     = {["character_model", "print_alias"]}
      on_change   = {changed}
      value       = {source}
    />
  );
  await waitFor(() => expect(__state.change).not.toBeNull());
  return { ...view, changed };

}

function edit(source: string, text: string, caret = source.length) {

  act(() => {

    __state.source = source;
    __state.caret = caret;
    __state.change!({ changes: [{ text }] });

  });

}

function frame() {

  act(() => {

    const callbacks = [...__state.frames.values()];
    __state.frames.clear();
    for (const callback of callbacks) callback(0);

  });

}

describe("editor autocomplete trigger work", () => {

  it("issues a new model token when the same document is remounted in StrictMode", async () => {

    let version = 1;
    Reflect.set(__model, "getVersionId", () => version);
    const edited           = vi.fn();
    const tokens: object[] = [];

    try {
      for (let lifetime = 0; lifetime < 2; lifetime += 1) {
        version = 1;
        __state.change = null;
        const view = render(
          <StrictMode>
            <LuaEditor
              document_id = "same"
              font_size   = {16}
              globals     = {[]}
              on_change   = {() => undefined}
              on_edit     = {edited}
              value       = "abc"
            />
          </StrictMode>
        );

        await waitFor(() => expect(__state.change).not.toBeNull());
        __state.source = "abcx";
        version = 2;
        act(() =>
          __state.change!({ changes: [{ rangeOffset: 3, rangeLength: 0, text: "x" }], versionId: 2 } as change_event)
        );
        tokens.push(edited.mock.calls.at(-1)![3].model_token);
        view.unmount();
      }
      expect(tokens[0]).not.toBe(tokens[1]);
    } finally {
      Reflect.deleteProperty(__model, "getVersionId");
    }

  });

  it("fences trusted versions, keeps legacy gap callbacks and rejects callbacks after disposal", async () => {

    let version = 1;
    Reflect.set(__model, "getVersionId", () => version);
    const edited  = vi.fn();
    const changed = vi.fn();
    const view    = render(
      <LuaEditor document_id="test" font_size={16} globals={[]} on_change={changed} on_edit={edited} value="abc" />
    );

    try {
      await waitFor(() => expect(__state.change).not.toBeNull());
      const callback = __state.change!;
      __state.source = "abcx";
      version = 2;
      act(() => callback({ changes: [{ rangeOffset: 3, rangeLength: 0, text: "x" }], versionId: 2 } as change_event));
      expect(edited.mock.calls[0]).toHaveLength(4);
      expect(edited.mock.calls[0]![3]).toMatchObject({ document_id: "test", before_version: 1, version: 2 });
      const token = edited.mock.calls[0]![3].model_token;
      __state.source += "y";
      version = 4;
      act(() => callback({ changes: [{ rangeOffset: 4, rangeLength: 0, text: "y" }], versionId: 4 } as change_event));
      expect(edited.mock.calls[1]).toHaveLength(3);
      __state.source += "z";
      version = 5;
      act(() => callback({ changes: [{ rangeOffset: 5, rangeLength: 0, text: "z" }], versionId: 5 } as change_event));
      expect(edited.mock.calls[2]![3].model_token).toBe(token);
      view.unmount();
      const calls = edited.mock.calls.length;
      act(() => callback({ changes: [{ text: "late" }] }));
      expect(edited).toHaveBeenCalledTimes(calls);
      expect(changed).toHaveBeenCalledTimes(3);
    } finally {
      view.unmount();
      Reflect.deleteProperty(__model, "getVersionId");
    }

  });

  it("durably writes bounded ranges through actual versioned workspace callbacks before effects", async () => {

    const source      = '-- "é😀\\\n'.repeat(16_000);
    const draft_key   = "a7omic.external_luavm.draft.v1";
    const session_key = "a7omic.luavm.workspace.session.v1";
    let version       = 1;
    Reflect.set(__model, "getVersionId", () => version);
    vi.stubGlobal(
      "Worker",
      class {
        postMessage() {}
        terminate() {}
      }
    );
    localStorage.clear();
    localStorage.setItem(draft_key, JSON.stringify({ name: "large", source, timeout: "15 seconds" }));
    const view = render(<UniversalLuaVm workspace />);

    try {
      await waitFor(() => expect(__state.change).not.toBeNull());
      await waitFor(() => expect(JSON.parse(localStorage.getItem(draft_key)!).name).toBe("large.lua"));
      const writes = vi.spyOn(Storage.prototype, "setItem");
      let next     = source;

      for (let index = 0; index < 24; index += 1) {
        const before = next;

        next += "x";
        version += 1;
        act(() => {

          __state.source = next;
          __state.change!({
            changes: [{ rangeOffset: before.length, rangeLength: 0, text: "x" }],
            versionId: version
          } as change_event);
          // these reloads run inside the callback batch, before React updates tabs or runs effects.
          expect(load_draft(true).source).toBe(next);
          expect(open_session({ id: "fallback", name: "fallback", source: "" }).session.tabs[0]!.source).toBe(next);

        });
      }
      const saved = writes.mock.calls.filter(([key]) => key.startsWith(draft_key) || key.startsWith(session_key));
      const units = saved.reduce((total, [, value]) => total + value.length, 0);
      expect(saved).toHaveLength(48);
      expect(units).toBeLessThan(9220968 / 20);
      console.info(
        "source_journal_workspace_receipt",
        JSON.stringify({
          source_units: source.length,
          edits: 24,
          storage_writes: saved.length,
          storage_units: units,
          legacy_storage_units: 9220968,
          latest_reload_before_effects: true,
          evidence:
            "React/jsdom with versioned Monaco event mocks; actual storage units, not native CPU/heap/latency/FPS"
        })
      );
    } finally {
      view.unmount();
      Reflect.deleteProperty(__model, "getVersionId");
    }

  });

  it("builds completions only at the opening prefix while typing a longer identifier", async () => {

    const prefix = Array.from({ length: 2_048 }, (_, index) => `local variable_${index} = ${index}\n`).join("");
    const view   = await mount(prefix);
    const calls  = vi.spyOn(completion, "get_lua_completions");
    const word   = "character";
    for (let index = 1; index <= word.length; index += 1) {
      edit(prefix + word.slice(0, index), word[index - 1]!);
      expect(view.changed).toHaveBeenLastCalledWith(prefix + word.slice(0, index));
      frame();
    }
    console.info(
      "editor_trigger_receipt",
      JSON.stringify({
        source_units: prefix.length + word.length,
        edits: word.length,
        immediate_changes: view.changed.mock.calls.length,
        trigger_completion_calls: calls.mock.calls.length,
        opened_suggestions: __editor.trigger.mock.calls.length
      })
    );
    expect(calls).toHaveBeenCalledTimes(1);
    expect(__editor.trigger).toHaveBeenCalledTimes(1);

  });

  it("keeps dot and colon triggers and actual completion filtering", async () => {

    await mount();
    const calls = vi.spyOn(completion, "get_lua_completions");
    for (const source of ["workspace.", "game:"]) {
      edit(source, source.at(-1)!);
      frame();
    }
    expect(calls).toHaveBeenCalledTimes(2);
    expect(__editor.trigger).toHaveBeenCalledTimes(2);

  });

  it("does not open suggestions inside strings or supported comments", async () => {

    await mount();
    const calls = vi.spyOn(completion, "get_lua_completions");
    for (const source of ['print("pr', "-- pr", "--[[pr", "--[=[pr", "local text = [=[pr"]) {
      edit(source, "r");
      frame();
    }
    expect(calls).toHaveBeenCalledTimes(5);
    expect(__editor.trigger).not.toHaveBeenCalled();

  });

  it("uses the actual caret prefix while preserving numeric prefix behavior", async () => {

    await mount();
    edit("prsuffix", "r", 2);
    frame();
    edit("123pr", "r");
    frame();
    expect(__editor.trigger).toHaveBeenCalledTimes(2);

  });

  it("still serves ordinary Monaco provider requests for longer identifiers", async () => {

    await mount("character_m");
    __state.caret = __state.source.length;
    const result = __state.provider!.provideCompletionItems(__model, __editor.getPosition(), { triggerKind: 1 });
    expect(result.suggestions.map((item) => item.label)).toContain("character_model");

  });

  it("still serves manually invoked suggestions at short prefixes", async () => {

    await mount("p");
    __state.caret = 1;
    const result = __state.provider!.provideCompletionItems(__model, __editor.getPosition(), { triggerKind: 0 });
    expect(result.suggestions.map((item) => item.label)).toContain("print");

  });

  it("cancels superseded frame work while delivering every edit immediately", async () => {

    const view  = await mount();
    const calls = vi.spyOn(completion, "get_lua_completions");
    edit("pr", "r");
    edit("print", "int");
    expect(view.changed.mock.calls).toEqual([["pr"], ["print"]]);
    expect(__state.frames.size).toBe(1);
    frame();
    console.info(
      "editor_latest_trigger_receipt",
      JSON.stringify({ trigger_completion_calls: calls.mock.calls.length })
    );
    expect(calls).not.toHaveBeenCalled();
    expect(__editor.trigger).not.toHaveBeenCalled();

  });

  it("cancels pending trigger work and releases models on unmount", async () => {

    const view  = await mount();
    const calls = vi.spyOn(completion, "get_lua_completions");
    edit("pr", "r");
    view.unmount();
    expect(__state.frames.size).toBe(0);
    frame();
    expect(calls).not.toHaveBeenCalled();
    expect(__editor.dispose).toHaveBeenCalledOnce();
    expect(__provider_dispose).toHaveBeenCalledOnce();
    expect(__model.dispose).toHaveBeenCalledOnce();

  });

  it("publishes exact prior text and edits before the immediate source callback", async () => {

    const changed  = vi.fn();
    const measured = vi.fn();
    const view     = render(
      <LuaEditor
        document_id = "metrics"
        font_size   = {16}
        globals     = {[]}
        on_change   = {changed}
        on_edit     = {measured}
        value       = {"😀\n"}
      />
    );
    await waitFor(() => expect(__state.change).not.toBeNull());
    const changes = [{ rangeOffset: 1, rangeLength: 1, text: "é" }];

    act(() => {

      __state.source = "\uD83Dé\n";
      __state.change!({ changes });

    });
    expect(measured).toHaveBeenCalledWith("😀\n", "\uD83Dé\n", changes);
    expect(changed).toHaveBeenCalledWith("\uD83Dé\n");
    expect(measured.mock.invocationCallOrder[0]).toBeLessThan(changed.mock.invocationCallOrder[0]!);
    view.unmount();

  });

  it("skips incremental hints on model flush and eol changes but tracks the new baseline", async () => {

    const measured = vi.fn();
    const changed  = vi.fn();
    const view     = render(
      <LuaEditor document_id="reset" font_size={16} globals={[]} on_change={changed} on_edit={measured} value="old" />
    );
    await waitFor(() => expect(__state.change).not.toBeNull());
    for (const flag of ["isFlush", "isEolChange"] as const) {
      act(() => {

        __state.source = "new\r\n";
        __state.change!({ changes: [], [flag]: true });

      });
      expect(measured).not.toHaveBeenCalled();
      act(() => {

        __state.source = "new\r\nx";
        __state.change!({ changes: [{ rangeOffset: 5, rangeLength: 0, text: "x" }] });

      });
      expect(measured.mock.calls[0]?.slice(0, 2)).toEqual(["new\r\n", "new\r\nx"]);
      measured.mockClear();
    }
    expect(changed).toHaveBeenCalledTimes(4);
    view.unmount();

  });

  it("does not reuse a prior model's edit baseline after a document change", async () => {

    const measured = vi.fn();
    const view     = render(
      <LuaEditor
        document_id = "original"
        font_size   = {16}
        globals     = {[]}
        on_change   = {() => undefined}
        on_edit     = {measured}
        value       = "old"
      />
    );
    await waitFor(() => expect(__state.change).not.toBeNull());
    const model = vi.spyOn(__editor, "getModel").mockReturnValue({ ...__model });

    act(() => {

      __state.source = "differentx";
      __state.change!({ changes: [{ rangeOffset: 9, rangeLength: 0, text: "x" }] });

    });
    expect(measured).not.toHaveBeenCalled();
    act(() => {

      __state.source = "differentxy";
      __state.change!({ changes: [{ rangeOffset: 10, rangeLength: 0, text: "y" }] });

    });
    expect(measured.mock.calls[0]?.slice(0, 2)).toEqual(["differentx", "differentxy"]);
    model.mockRestore();
    view.unmount();

  });

  it("avoids whole-source encoding through the real LuaVM workspace typing path", async () => {

    const source                                                                                                 = "-- é😀\n".repeat(20_000);
    const create                                                                                                 = source_stats.create_source_stats;
    const factory                                                                                                = vi.spyOn(source_stats, "create_source_stats");
    const encode                                                                                                 = vi.spyOn(TextEncoder.prototype, "encode");
    const split                                                                                                  = vi.spyOn(String.prototype, "split");
    const receipts: Array<{ incremental: boolean; utf8_calls: number; utf8_bytes: number; line_arrays: number }> = [];

    for (const incremental of [false, true]) {
      // the control uses the unchanged full-document fallback and ignores edit hints.
      factory.mockImplementation(() => {

        const counter = create();
        return incremental ? counter : { read: counter.read, edit: () => undefined };

      });
      window.localStorage.clear();
      window.localStorage.setItem(
        "a7omic.external_luavm.draft.v1",
        JSON.stringify({ name: "large", source, timeout: "15 seconds" })
      );
      __state.change = null;
      const view = render(<UniversalLuaVm workspace />);
      await waitFor(() => expect(__state.change).not.toBeNull());
      await waitFor(() => expect(__state.source).toBe(source));
      encode.mockClear();
      split.mockClear();
      let next = source;

      for (let index = 0; index < 24; index += 1) {
        const before = next;
        next += "x";
        act(() => {

          __state.source = next;
          __state.change!({ changes: [{ rangeOffset: before.length, rangeLength: 0, text: "x" }] });

        });
      }
      const stored = JSON.parse(window.localStorage.getItem("a7omic.external_luavm.draft.v1")!);
      const full   = encode.mock.calls.flatMap(([input], index) =>
        input && input.length >= source.length ? [index] : []
      );
      const bytes  = full.reduce((total, index) => total + encode.mock.results[index]!.value.byteLength, 0);
      const arrays = split.mock.calls.filter((call, index) => {

        const separator: unknown = call[0];
        return separator === "\n" && String(split.mock.contexts[index]).length >= source.length;

      }).length;

      receipts.push({ incremental, utf8_calls: full.length, utf8_bytes: bytes, line_arrays: arrays });
      expect(stored.source).toBe(next);
      expect(full).toHaveLength(incremental ? 0 : 24);
      expect(arrays).toBe(incremental ? 0 : 24);
      view.unmount();
    }
    console.info(
      "luavm_incremental_stats_receipt",
      JSON.stringify({
        initial_utf16_units: source.length,
        edits: 24,
        receipts,
        immediate_source_and_draft_preserved: true,
        evidence: "React/jsdom with Monaco event mocks; not native timing"
      })
    );
    window.localStorage.clear();

  });

  it("shares changed-range JSON through actual draft and workspace saves", async () => {

    const source      = '-- "é😀\\\n'.repeat(16_000);
    const create      = source_json.create_source_json;
    const factory     = vi.spyOn(source_json, "create_source_json");
    const original    = JSON.stringify;
    const stringify   = vi.spyOn(JSON, "stringify");
    const writes      = vi.spyOn(Storage.prototype, "setItem");
    const draft_key   = "a7omic.external_luavm.draft.v1";
    const session_key = "a7omic.luavm.workspace.session.v1";
    const receipts: Array<{
      incremental: boolean;
      source_units_encoded: number;
      storage_writes: number;
      storage_units: number;
    }> = [];

    for (const incremental of [false, true]) {
      // the control uses the unchanged whole-object draft and file serializers.
      factory.mockImplementation(() => (incremental ? create() : { read: () => undefined, edit: () => undefined }));
      window.localStorage.clear();
      window.localStorage.setItem(draft_key, original({ name: "large", source, timeout: "15 seconds" }));
      __state.change = null;
      const view = render(<UniversalLuaVm workspace />);

      await waitFor(() => expect(__state.change).not.toBeNull());
      await waitFor(() => expect(JSON.parse(window.localStorage.getItem(draft_key)!).name).toBe("large.lua"));
      stringify.mockClear();
      writes.mockClear();
      let next = source;

      for (let index = 0; index < 24; index += 1) {
        const before = next;

        next += "x";
        act(() => {

          __state.source = next;
          __state.change!({ changes: [{ rangeOffset: before.length, rangeLength: 0, text: "x" }] });

        });
        expect(window.localStorage.getItem(draft_key)).toBe(
          original({ name: "large.lua", source: next, timeout: "15 seconds" })
        );
        const restored = open_session({ id: "fallback", name: "fallback.lua", source: "" });

        expect(restored.error).toBe(false);
        expect(restored.session.tabs[0]!.source).toBe(next);
      }
      const units = stringify.mock.calls.reduce((total, [value]) => {

        if (typeof value === "string" && (value.includes("é") || /^x{1,24}$/.test(value))) return total + value.length;
        if (value && typeof value === "object" && "source" in value && typeof value.source === "string")
          return total + value.source.length;
        return total;

      }, 0);
      const saved = writes.mock.calls.filter(([key]) => key === draft_key || key.startsWith(session_key));

      receipts.push({
        incremental,
        source_units_encoded: units,
        storage_writes: saved.length,
        storage_units: saved.reduce((total, [, value]) => total + value.length, 0)
      });
      expect(saved).toHaveLength(48);
      if (!incremental) expect(units).toBe(2 * (24 * source.length + (24 * 25) / 2));
      if (incremental) expect(units).toBeLessThan(source.length * 3);
      view.unmount();
    }
    expect(receipts[1]!.storage_units).toBe(receipts[0]!.storage_units);
    console.info(
      "source_json_workspace_receipt",
      original({
        source_units: source.length,
        edits: 24,
        receipts,
        draft_and_session_exact_after_every_edit: true,
        evidence:
          "React/jsdom with Monaco event mocks; source JSON encoding units, not native CPU/heap/timing or fewer storage bytes"
      })
    );
    window.localStorage.clear();

  });

  it("reuses lexical line context across actual typing and provider requests", async () => {

    const prefix                                                                                                     = Array.from({ length: 2_048 }, (_, index) => `local variable_${index} = ${index}\n`).join("");
    const create                                                                                                     = completion.create_lua_context;
    const factory                                                                                                    = vi.spyOn(completion, "create_lua_context");
    const results: Array<{ incremental: boolean; lexical_probes: number; changes: number; suggestions: string[][] }> =
      [];
    const starts                                                                                                     = String.prototype.startsWith;
    let probes                                                                                                       = 0;

    String.prototype.startsWith = function (search, position) {

      if (search === "--" && typeof position === "number") probes += 1;
      return starts.call(this, search, position);

    };
    try {
      for (const incremental of [false, true]) {
        factory.mockImplementation(() => {

          const context = create();
          return incremental
            ? context
            : {
                ...context,
                read: (source, before) => {

                  context.clear();
                  return context.read(source, before);

                }
              };

        });
        __state.change = null;
        const view = await mount(prefix + "pr");
        __state.caret = __state.source.length;
        __state.provider!.provideCompletionItems(__model, __editor.getPosition(), { triggerKind: 0 });
        probes = 0;
        const suggestions: string[][] = [];

        for (let index = 0; index < 24; index += 1) {
          const before = __state.source;
          const append = index % 2 === 0;
          act(() => {

            __state.source = append ? before + "i" : before.slice(0, -1);
            __state.caret = __state.source.length;
            __state.change!({
              changes: [
                {
                  rangeOffset: append ? before.length : before.length - 1,
                  rangeLength: append ? 0 : 1,
                  text: append ? "i" : ""
                }
              ]
            });

          });
          const answer = __state.provider!.provideCompletionItems(__model, __editor.getPosition(), { triggerKind: 0 });
          suggestions.push(answer.suggestions.map((item) => item.label));
        }
        expect(view.changed).toHaveBeenCalledTimes(24);
        results.push({ incremental, lexical_probes: probes, changes: view.changed.mock.calls.length, suggestions });
        view.unmount();
      }
    } finally {
      String.prototype.startsWith = starts;
    }
    expect(results[1]!.suggestions).toEqual(results[0]!.suggestions);
    expect(results[1]!.lexical_probes).toBeLessThan(results[0]!.lexical_probes / 100);
    console.info(
      "editor_context_receipt",
      JSON.stringify({
        prefix_units: prefix.length,
        edits: 24,
        provider_requests: 24,
        results: results.map(({ incremental, lexical_probes, changes }) => ({ incremental, lexical_probes, changes })),
        suggestions_exact: true,
        evidence: "React editor/Monaco event mocks; lexical probes, not native CPU or timing"
      })
    );

  });

  it("shares candidate discovery across actual trigger and provider requests", async () => {

    const prefix  = Array.from({ length: 2_048 }, (_, index) => `local variable_${index} = ${index}\n`).join("");
    const create  = completion.create_lua_context;
    const factory = vi.spyOn(completion, "create_lua_context");
    const matches = String.prototype.matchAll;
    const lower   = String.prototype.toLocaleLowerCase;
    const results: Array<{
      cached: boolean;
      local_scans: number;
      source_scan_units: number;
      local_scores: number;
      changes: number;
      opened: number;
      suggestions: string[][];
    }>                    = [];
    let local_scans       = 0;
    let source_scan_units = 0;
    let local_scores      = 0;

    String.prototype.matchAll = function (expression) {

      if (expression instanceof RegExp && expression.source === "\\blocal\\s+(?:function\\s+)?([A-Za-z_]\\w*)") {
        local_scans += 1;
        source_scan_units += String(this).length;
      }
      return matches.call(this, expression);

    };
    String.prototype.toLocaleLowerCase = function (locales) {

      if (String(this).startsWith("variable_")) local_scores += 1;
      return lower.call(this, locales);

    };
    try {
      for (const cached of [false, true]) {
        factory.mockImplementation(() => {

          const context = create();
          return cached ? context : { ...context };

        });
        __state.change = null;
        const view = await mount(prefix + "pr");
        __state.caret = __state.source.length;
        __state.provider!.provideCompletionItems(__model, __editor.getPosition(), { triggerKind: 0 });
        local_scans = 0;
        source_scan_units = 0;
        local_scores = 0;
        const opened_before           = __editor.trigger.mock.calls.length;
        const suggestions: string[][] = [];
        for (let index = 0; index < 24; index++) {
          const before = __state.source;
          const append = index % 2 === 0;
          act(() => {

            __state.source = append ? before + "i" : before.slice(0, -1);
            __state.caret = __state.source.length;
            __state.change!({
              changes: [
                {
                  rangeOffset: append ? before.length : prefix.length,
                  rangeLength: append ? 0 : 3,
                  text: append ? "i" : "pr"
                }
              ]
            });

          });
          frame();
          for (const triggerKind of [0, 1]) {
            const answer = __state.provider!.provideCompletionItems(__model, __editor.getPosition(), { triggerKind });
            suggestions.push(answer.suggestions.map((item) => item.label));
          }
        }
        results.push({
          cached,
          local_scans,
          source_scan_units,
          local_scores,
          changes: view.changed.mock.calls.length,
          opened: __editor.trigger.mock.calls.length - opened_before,
          suggestions
        });
        view.unmount();
      }
    } finally {
      String.prototype.matchAll = matches;
      String.prototype.toLocaleLowerCase = lower;
    }
    expect(results[1]!.suggestions).toEqual(results[0]!.suggestions);
    expect(results.map(({ changes, opened }) => ({ changes, opened }))).toEqual([
      { changes: 24, opened: 12 },
      { changes: 24, opened: 12 }
    ]);
    expect(results.map(({ local_scans }) => local_scans)).toEqual([60, 24]);
    expect(results.map(({ local_scores }) => local_scores)).toEqual([122_880, 49_152]);
    console.info(
      "editor_candidates_receipt",
      JSON.stringify({
        prefix_units: prefix.length,
        edits: 24,
        provider_requests: 48,
        results: results.map(({ cached, local_scans, source_scan_units, local_scores, changes, opened }) => ({
          cached,
          local_scans,
          source_scan_units,
          local_scores,
          changes,
          opened
        })),
        suggestions_exact: true,
        evidence:
          "actual React editor with Monaco event mocks; matched registered versus structural context; discovery/scoring counts, not native CPU/heap/typing/FPS"
      })
    );

  });

});
