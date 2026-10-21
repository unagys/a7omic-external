import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { __lua_editor as LuaEditor } from "../../../../src/landing/scripting/__editor";
import { __lua_workspace as LuaWorkspace } from "../../../../src/landing/scripting/__lua_workspace";

type model = {
  id: string;
  source: string;
  disposed: boolean;
  getValue: () => string;
  getOffsetAt: (position: { column: number }) => number;
  getPositionAt: (offset: number) => { lineNumber: number; column: number };
  setValue: ReturnType<typeof vi.fn>;
  dispose: ReturnType<typeof vi.fn>;
};

const __state = {

  active: null as model | null,
  models: [] as model[],
  change: null as (() => void) | null,
  provider: null as { provideCompletionItems: (model: model, position: unknown, context: unknown) => unknown } | null

};
const __editor = {

  getValue: () => __state.active?.source,
  getModel: () => __state.active,
  getPosition: () => ({ lineNumber: 1, column: 1 }),
  setModel: (model: model) => {

    expect(model.disposed).toBe(false);
    __state.active = model;

  },
  onDidChangeModelContent: (callback: () => void) => {

    __state.change = callback;

  },
  updateOptions: vi.fn(),
  addAction: vi.fn(),
  trigger: vi.fn(),
  dispose: () => {

    __state.active = null;

  }

};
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
      registerCompletionItemProvider: (_language: string, provider: typeof __state.provider) => {

        __state.provider = provider;
        return { dispose: vi.fn() };

      }
    },
    editor: {
      ShowLightbulbIconMode: { Off: 0 },
      defineTheme: vi.fn(),
      setTheme: vi.fn(),
      createModel: (source: string, _language: string, id: string) => {

        const model: model = {

          id,
          source,
          disposed: false,
          getValue: () => model.source,
          getOffsetAt: (position) => position.column - 1,
          getPositionAt: (offset) => ({ lineNumber: 1, column: offset + 1 }),
          setValue: vi.fn((value: string) => {

            model.source = value;
            if (model === __state.active) __state.change?.();

          }),
          dispose: vi.fn(() => {

            expect(__state.active).not.toBe(model);
            model.disposed = true;

          })

        };
        __state.models.push(model);
        return model;

      },
      create: (_host: HTMLElement, options: { model: model }) => {

        __state.active = options.model;
        return __editor;

      }
    }
  }));

});

beforeEach(() => {

  vi.clearAllMocks();
  __state.active = null;
  __state.models = [];
  __state.change = null;
  __state.provider = null;
  window.localStorage.clear();
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    }
  );

});

afterEach(() => {

  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  Reflect.deleteProperty(self, "MonacoEnvironment");

});

function editor(id: string, retained_ids?: ReadonlySet<string>, value = id, changed = vi.fn()) {

  return (

    <LuaEditor
      document_id  = {id}
      font_size    = {16}
      globals      = {[]}
      on_change    = {changed}
      retained_ids = {retained_ids}
      value        = {value}
    />

  );

}

async function ready() {

  await waitFor(() => expect(__state.change).not.toBeNull());
  await waitFor(() => expect(screen.queryByRole("textbox", { name: "LuaVM source" })).toBeNull());

}

function __workspace() {

  const [file, set_file] = useState({ name: "untitled.lua", source: "" });
  return (

    <LuaWorkspace
      can_execute = {false}
      error       = {null}
      globals     = {[]}
      name        = {file.name}
      on_change   = {(name, source) => set_file({ name, source })}
      on_close    = {() => undefined}
      on_minimize = {() => undefined}
      on_execute  = {() => undefined}
      on_timeout  = {() => undefined}
      output      = {[]}
      pending     = {false}
      preview
      run_error  = {null}
      run_status = {null}
      source     = {file.source}
      status     = "Preview"
      timeout    = ""
    />

  );

}

describe("editor document lifetime", () => {

  it("bounds models across actual workspace open/close cycles and retains reopenable documents", async () => {

    const Workspace = __workspace;
    render(<Workspace />);
    await ready();
    for (let index = 0; index < 80; index += 1) {
      fireEvent.click(screen.getByRole("button", { name: "New script" }));
      fireEvent.click(screen.getByRole("button", { name: "Close untitled-2.lua" }));
    }
    const live = __state.models.filter((model) => !model.disposed);
    console.info(
      "editor_model_receipt",
      JSON.stringify({
        created: __state.models.length,
        live: live.length,
        disposed: __state.models.filter((model) => model.disposed).length,
        workspace_closed: 10,
        workspace_open: 1
      })
    );
    expect(__state.models).toHaveLength(81);
    expect(live).toHaveLength(11);
    const previous = __state.models.at(-1)!;
    fireEvent.keyDown(screen.getByLabelText("LuaVM workspace"), { ctrlKey: true, shiftKey: true, key: "t" });
    expect(__state.active).toBe(previous);
    expect(__state.models).toHaveLength(81);
    expect(__state.active?.source).toBe(previous.source);

  });

  it("reuses retained open and closed models without resetting their source history", async () => {

    const ids  = new Set(["one", "two", "closed"]);
    const view = render(editor("one", ids));
    await ready();
    const first = __state.active!;
    view.rerender(editor("closed", ids));
    const closed = __state.active!;
    view.rerender(editor("two", ids));
    view.rerender(editor("one", ids));
    expect(__state.active).toBe(first);
    view.rerender(editor("closed", ids));
    expect(__state.active).toBe(closed);
    expect(__state.models).toHaveLength(3);
    for (const model of __state.models) {
      expect(model.disposed).toBe(false);
      expect(model.setValue).not.toHaveBeenCalled();
    }

  });

  it("releases forgotten models even when the active document does not change", async () => {

    const view = render(editor("one", new Set(["one", "two"])));
    await ready();
    const forgotten = __state.active!;
    view.rerender(editor("two", new Set(["one", "two"])));
    const active = __state.active!;
    view.rerender(editor("two", new Set(["two"])));
    expect(forgotten.dispose).toHaveBeenCalledOnce();
    expect(__state.active).toBe(active);
    expect(active.dispose).not.toHaveBeenCalled();
    expect(__state.provider!.provideCompletionItems(forgotten, { lineNumber: 1, column: 1 }, {})).toEqual({
      suggestions: []
    });
    view.unmount();
    expect(forgotten.dispose).toHaveBeenCalledOnce();
    expect(active.dispose).toHaveBeenCalledOnce();

  });

  it("keeps the active model when a retained identity set omits it", async () => {

    const view = render(editor("one", new Set()));
    await ready();
    const first = __state.active!;
    view.rerender(editor("one", new Set()));
    expect(first.dispose).not.toHaveBeenCalled();
    view.rerender(editor("two", new Set()));
    expect(first.dispose).toHaveBeenCalledOnce();
    expect(__state.active?.id).toBe("inmemory://a7omic/two.luau");

  });

  it("retains only the active model for single-document consumers", async () => {

    const view = render(editor("one"));
    await ready();
    for (let index = 0; index < 30; index += 1) view.rerender(editor(`explorer-${index}`));
    expect(__state.models).toHaveLength(31);
    expect(__state.models.filter((model) => !model.disposed)).toHaveLength(1);
    expect(__state.active?.id).toBe("inmemory://a7omic/explorer-29.luau");

  });

  it("recreates a forgotten document from current source and suppresses programmatic changes", async () => {

    const changed = vi.fn();
    const view    = render(editor("one", new Set(["one"]), "old", changed));
    await ready();
    const old = __state.active!;
    view.rerender(editor("two", new Set(["two"]), "two", changed));
    expect(old.dispose).toHaveBeenCalledOnce();
    view.rerender(editor("one", new Set(["one"]), "fresh", changed));
    expect(__state.active).not.toBe(old);
    expect(__state.active?.source).toBe("fresh");
    view.rerender(editor("one", new Set(["one"]), "updated", changed));
    expect(__state.active?.source).toBe("updated");
    expect(changed).not.toHaveBeenCalled();

  });

  it("uses the latest document if props switch before Monaco initialization completes", async () => {

    const view = render(editor("old", new Set(["old"])));
    view.rerender(editor("latest", new Set(["latest"])));
    await ready();
    expect(__state.models).toHaveLength(1);
    expect(__state.active?.id).toBe("inmemory://a7omic/latest.luau");
    expect(__state.active?.source).toBe("latest");

  });

});
