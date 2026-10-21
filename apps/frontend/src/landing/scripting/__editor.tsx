import { useEffect, useRef, useState } from "react";

import { create_lua_context, get_lua_completions, has_lua_trigger } from "./__completion";
import type { source_edit_callback } from "./__source_stats";

type monaco_api    = typeof import("monaco-editor/editor.js");
type monaco_editor = import("monaco-editor").editor.IStandaloneCodeEditor;
type monaco_model  = import("monaco-editor").editor.ITextModel;
type monaco_root   = typeof self & { MonacoEnvironment?: { getWorker: () => Worker } };
type editor_theme  = "dark" | "light";
type model_source  = { model: monaco_model; source: string; version: number | undefined };

type props = {
  aria_label?: string;
  document_id: string;
  font_size: number;
  globals: readonly string[];
  on_change: (value: string) => void;
  on_edit?: source_edit_callback | undefined;
  on_execute?: (() => void) | undefined;
  on_save?: (() => void) | undefined;
  read_only?: boolean;
  retained_ids?: ReadonlySet<string> | undefined;
  value: string;
};

function suggestion_kind(monaco: monaco_api, detail: string) {

  if (detail === "Keyword") return monaco.languages.CompletionItemKind.Keyword;
  if (detail === "Snippet") return monaco.languages.CompletionItemKind.Snippet;
  if (detail === "Property") return monaco.languages.CompletionItemKind.Property;
  if (detail === "Local") return monaco.languages.CompletionItemKind.Variable;
  if (detail === "Class" || detail === "Data type") return monaco.languages.CompletionItemKind.Class;
  if (detail === "Global") return monaco.languages.CompletionItemKind.Variable;
  return monaco.languages.CompletionItemKind.Function;

}

function read_model(model: monaco_model, snapshot: { current: model_source | null }) {

  const version = model.getVersionId?.();
  const cached  = snapshot.current;

  if (Number.isSafeInteger(version) && version! > 0 && cached?.model === model && cached.version === version)
    return cached.source;
  const source = model.getValue();

  snapshot.current = { model, source, version: model.getVersionId?.() === version ? version : undefined };
  return source;

}

async function load_monaco() {

  const { default: EditorWorker } = await import("monaco-editor/editor/editor.worker.js?worker");

  (self as monaco_root).MonacoEnvironment = { getWorker: () => new EditorWorker() };

  const [monaco] = await Promise.all([
    import("monaco-editor/editor.js"),
    import("monaco-editor/editor/contrib/suggest/browser/suggestController.js"),
    import("monaco-editor/features/bracketMatching/register.js"),
    import("monaco-editor/features/clipboard/register.js"),
    import("monaco-editor/features/codeEditor/register.js"),
    import("monaco-editor/features/codicon/register.js"),
    import("monaco-editor/features/comment/register.js"),
    import("monaco-editor/features/contextmenu/register.js"),
    import("monaco-editor/features/cursorUndo/register.js"),
    import("monaco-editor/features/find/register.js"),
    import("monaco-editor/features/folding/register.js"),
    import("monaco-editor/features/indentation/register.js"),
    import("monaco-editor/features/lineSelection/register.js"),
    import("monaco-editor/features/linesOperations/register.js"),
    import("monaco-editor/features/multicursor/register.js"),
    import("monaco-editor/features/snippet/register.js"),
    import("monaco-editor/features/tokenization/register.js"),
    import("monaco-editor/features/wordOperations/register.js"),
    import("monaco-editor/features/wordPartOperations/register.js"),
    import("monaco-editor/languages/definitions/lua/register.js")
  ]);
  monaco.editor.defineTheme("a7omic-luau-dark", {
    base: "vs-dark",
    colors: {
      "editor.background": "#171717",
      "editor.foreground": "#d3d3e0",
      "editor.lineHighlightBackground": "#1b1b1b",
      "editor.selectionBackground": "#2f668a88",
      "editor.inactiveSelectionBackground": "#2f668a55",
      "editorLineNumber.foreground": "#5e606b",
      "editorLineNumber.activeForeground": "#8b8d98",
      "editorSuggestWidget.background": "#111111",
      "editorSuggestWidget.border": "#292929",
      "editorSuggestWidget.foreground": "#b8b8c2",
      "editorSuggestWidget.highlightForeground": "#55cbe0",
      "editorSuggestWidget.selectedBackground": "#242424"
    },
    inherit: true,
    rules: [
      { foreground: "676a85", token: "comment" },
      { foreground: "9278d3", token: "keyword" },
      { foreground: "b4a074", token: "string" },
      { foreground: "b894d2", token: "number" }
    ]
  });
  monaco.editor.defineTheme("a7omic-luau-light", {
    base: "vs",
    colors: {
      "editor.background": "#f7f7f8",
      "editor.foreground": "#242428",
      "editor.inactiveSelectionBackground": "#73a5d755",
      "editor.lineHighlightBackground": "#ededf0",
      "editor.selectionBackground": "#73a5d788",
      "editorLineNumber.activeForeground": "#5d5d66",
      "editorLineNumber.foreground": "#9a9aa2",
      "editorSuggestWidget.background": "#ffffff",
      "editorSuggestWidget.border": "#c9c9ce",
      "editorSuggestWidget.foreground": "#242428",
      "editorSuggestWidget.highlightForeground": "#2563a9",
      "editorSuggestWidget.selectedBackground": "#e9e9eb"
    },
    inherit: true,
    rules: [
      { foreground: "74747d", token: "comment" },
      { foreground: "6c48b5", token: "keyword" },
      { foreground: "85661f", token: "string" },
      { foreground: "8d4ba8", token: "number" }
    ]
  });

  return monaco;

}

/**begin lua editor */
export function __lua_editor({
  aria_label = "LuaVM source",
  document_id,
  font_size,
  globals,
  on_change,
  on_edit,
  on_execute,
  on_save,
  read_only = false,
  retained_ids,
  value
}: props) {

  const __host             = useRef<HTMLDivElement>(null);
  const __monaco           = useRef<monaco_api | null>(null);
  const __editor           = useRef<monaco_editor | null>(null);
  const __models           = useRef(new Map<string, monaco_model>());
  const __model_source     = useRef<model_source | null>(null);
  const __changing         = useRef(false);
  const __document_id      = useRef(document_id);
  const __value            = useRef(value);
  const __globals          = useRef(globals);
  const __on_change        = useRef(on_change);
  const __on_edit          = useRef(on_edit);
  const __on_execute       = useRef(on_execute);
  const __on_save          = useRef(on_save);
  const [theme, set_theme] = useState<editor_theme>(() =>
    document.documentElement.dataset.v2Theme === "light" ? "light" : "dark"
  );
  const __theme            = useRef(theme);
  const [ready, set_ready] = useState(false);

  __document_id.current = document_id;
  __value.current = value;
  __globals.current = globals;
  __on_change.current = on_change;
  __on_edit.current = on_edit;
  __on_execute.current = on_execute;
  __on_save.current = on_save;
  __theme.current = theme;

  useEffect(() => {

    const root     = document.documentElement;
    const sync     = () => set_theme(root.dataset.v2Theme === "light" ? "light" : "dark");
    const observer = new MutationObserver(sync);

    observer.observe(root, { attributeFilter: ["data-v2-theme"], attributes: true });
    sync();

    return () => observer.disconnect();

  }, []);

  useEffect(() => {

    const host = __host.current;

    if (!host || typeof ResizeObserver === "undefined") return;
    const lua_context                                        = create_lua_context();
    let disposed                                             = false;
    let editor: monaco_editor | null                         = null;
    let provider: import("monaco-editor").IDisposable | null = null;
    let suggestion_frame                                     = 0;
    let measured_model: monaco_model | null                  = null;
    let measured_source: string | undefined                  = undefined;
    let measured_version: number | undefined                 = undefined;
    const tokens                                             = new WeakMap<monaco_model, object>();

    void load_monaco()
      .then((monaco) => {

        if (disposed) return;
        __monaco.current = monaco;
        provider = monaco.languages.registerCompletionItemProvider("lua", {
          provideCompletionItems(model, position, context) {

            if (model !== editor?.getModel()) return { suggestions: [] };
            const source = read_model(model, __model_source);
            const caret  = model.getOffsetAt(position);
            measured_model = model;
            measured_source = source;
            measured_version = model.getVersionId?.();
            const completion = get_lua_completions(
              source,
              caret,
              __globals.current,
              context.triggerKind === monaco.languages.CompletionTriggerKind.Invoke,
              lua_context
            );

            if (!completion) return { suggestions: [] };
            const start = model.getPositionAt(completion.from);
            const end   = model.getPositionAt(completion.to);
            const range = new monaco.Range(start.lineNumber, start.column, end.lineNumber, end.column);

            return {
              suggestions: completion.suggestions.map((item, index) => ({
                ...(item.detail === "Luau" ? {} : { detail: item.detail }),
                filterText: item.label,
                insertText: item.insert,
                insertTextRules: monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet,
                kind: suggestion_kind(monaco, item.detail),
                label: item.label,
                range,
                sortText: `${String(index).padStart(3, "0")}:${item.label}`
              }))
            };

          },
          triggerCharacters: [".", ":"]
        });
        const id    = __document_id.current;
        const model = monaco.editor.createModel(
          __value.current,
          "lua",
          monaco.Uri.parse(`inmemory://a7omic/${id}.luau`)
        );

        __models.current.set(id, model);
        if (__on_edit.current) {
          measured_model = model;
          measured_source = model.getValue();
          measured_version = model.getVersionId?.();
          __model_source.current = { model, source: measured_source, version: measured_version };
        }
        editor = monaco.editor.create(host, {
          ariaLabel: aria_label,
          automaticLayout: true,
          bracketPairColorization: { enabled: true },
          cursorBlinking: "solid",
          detectIndentation: false,
          fixedOverflowWidgets: false,
          folding: true,
          fontFamily: "'Cascadia Code', Consolas, monospace",
          fontLigatures: false,
          fontSize: font_size,
          glyphMargin: false,
          language: "lua",
          lightbulb: { enabled: monaco.editor.ShowLightbulbIconMode.Off },
          lineDecorationsWidth: 8,
          lineHeight: 26,
          lineNumbersMinChars: 2,
          minimap: { enabled: false },
          model,
          overviewRulerBorder: false,
          overviewRulerLanes: 0,
          padding: { bottom: 100, top: 0 },
          quickSuggestions: { comments: "off", other: "on", strings: "off" },
          renderLineHighlight: "line",
          readOnly: read_only,
          roundedSelection: true,
          scrollBeyondLastLine: false,
          scrollbar: { horizontalScrollbarSize: 6, verticalScrollbarSize: 6 },
          snippetSuggestions: "top",
          suggest: { localityBonus: true, matchOnWordStartOnly: false, preview: true, showStatusBar: true },
          suggestOnTriggerCharacters: true,
          tabCompletion: "on",
          tabSize: 4,
          theme: `a7omic-luau-${__theme.current}`,
          wordBasedSuggestions: "currentDocument",
          wordWrap: "off"
        });
        __editor.current = editor;
        editor.onDidChangeModelContent((event) => {

          if (disposed) return;
          const next = editor?.getValue();

          if (next === undefined) return;
          const model          = editor?.getModel();
          const before         = measured_model === model ? measured_source : undefined;
          const before_version = measured_model === model ? measured_version : undefined;
          const version        = model?.getVersionId?.();

          measured_model = model ?? null;
          measured_source = next;
          measured_version = version;
          __model_source.current = model ? { model, source: next, version } : null;
          const reset = __changing.current || event.isFlush || event.isEolChange;
          lua_context.edit(reset ? undefined : before, next, reset ? [] : event.changes);
          if (__on_edit.current) {
            if (!__changing.current && before !== undefined && !event.isFlush && !event.isEolChange) {
              if (
                model &&
                __models.current.get(__document_id.current) === model &&
                Number.isSafeInteger(before_version) &&
                before_version! > 0 &&
                Number.isSafeInteger(version) &&
                version === before_version! + 1 &&
                event.versionId === version
              ) {
                const token = tokens.get(model) ?? {};

                tokens.set(model, token);
                __on_edit.current(before, next, event.changes, {
                  document_id: __document_id.current,
                  model_token: token,
                  before_version: before_version!,
                  version
                });
              } else __on_edit.current(before, next, event.changes);
            }
          }
          if (__changing.current) return;
          __on_change.current(next);
          if (!event.changes.some((change) => /[A-Za-z0-9_:.]$/.test(change.text))) return;
          cancelAnimationFrame(suggestion_frame);
          suggestion_frame = requestAnimationFrame(() => {

            const active_editor = __editor.current;
            const active_model  = active_editor?.getModel();
            const position      = active_editor?.getPosition();

            if (!active_editor || !active_model || !position) return;
            const source = read_model(active_model, __model_source);
            const caret  = active_model.getOffsetAt(position);

            if (!has_lua_trigger(source, caret)) return;
            const completion = get_lua_completions(source, caret, __globals.current, false, lua_context);
            const prefix     = completion ? caret - completion.from : 0;

            if (completion && (prefix === 2 || /[.:]$/.test(source.slice(0, caret)))) {
              active_editor.trigger("a7omic.autocomplete", "editor.action.triggerSuggest", {});
            }

          });

        });
        editor.addAction({
          id: "a7omic.execute",
          keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyCode.Enter],
          label: "Execute script",
          run: () => {

            __on_execute.current?.();

          }
        });
        editor.addAction({
          id: "a7omic.save",
          keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS],
          label: "Save script",
          run: () => {

            __on_save.current?.();

          }
        });
        set_ready(true);

      })
      .catch(() => {

        // keep the plain editor available if Monaco cannot initialize

      });

    return () => {

      disposed = true;
      lua_context.clear();
      cancelAnimationFrame(suggestion_frame);
      provider?.dispose();
      editor?.dispose();
      for (const model of __models.current.values()) model.dispose();
      __models.current.clear();
      __model_source.current = null;
      __editor.current = null;
      __monaco.current = null;

    };

  }, []);

  useEffect(() => {

    __editor.current?.updateOptions({ fontSize: font_size });

  }, [font_size]);

  useEffect(() => {

    if (!__monaco.current) return;
    __monaco.current.editor.setTheme(`a7omic-luau-${theme}`);

  }, [ready, theme]);

  useEffect(() => {

    const monaco = __monaco.current;
    const editor = __editor.current;

    if (!monaco || !editor) return;
    let model = __models.current.get(document_id);

    if (!model) {
      model = monaco.editor.createModel(value, "lua", monaco.Uri.parse(`inmemory://a7omic/${document_id}.luau`));
      __models.current.set(document_id, model);
    } else if (read_model(model, __model_source) !== value) {
      __changing.current = true;
      model.setValue(value);
      __changing.current = false;
    }
    if (editor.getModel() !== model) editor.setModel(model);

  }, [document_id, ready]);

  useEffect(() => {

    if (!ready) return;
    for (const [id, model] of __models.current) {
      if (id === document_id || retained_ids?.has(id)) continue;
      model.dispose();
      __models.current.delete(id);
      if (__model_source.current?.model === model) __model_source.current = null;
    }

  }, [document_id, ready, retained_ids]);

  useEffect(() => {

    const model = __models.current.get(document_id);

    if (!model || read_model(model, __model_source) === value) return;
    __changing.current = true;
    model.setValue(value);
    __changing.current = false;

  }, [document_id, value]);

  return (

    <div className="a7omic-lua-editor relative size-full min-h-0 overflow-hidden font-['Cascadia_Code',Consolas,monospace]">
      <div className="absolute inset-0" ref={__host} />
      {!ready && (
        <textarea
          aria-label     = {aria_label}
          autoCapitalize = "off"
          autoComplete   = "off"
          autoCorrect    = "off"
          className      = "absolute inset-0 size-full resize-none border-0 bg-transparent pr-4 pb-[110px] pl-[46px] leading-[26px] text-settings-text-primary caret-settings-text-primary outline-none [tab-size:4] [scrollbar-color:#404040_transparent] [scrollbar-width:thin] selection:bg-settings-accent-500/35"
          onChange       = {(event) => on_change(event.target.value)}
          readOnly       = {read_only}
          spellCheck     = {false}
          style          = {{ fontSize: `${font_size}px` }}
          value          = {value}
          wrap           = "off"
        />
      )}
    </div>

  );

}
