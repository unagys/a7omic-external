# Luau Editor Research

## Decision

Use a lazy-loaded, feature-trimmed Monaco Editor as the LuaVM editor surface, then feed it completions and diagnostics from an A7OMIC-owned Luau analysis service. Monaco is the closest verified match to the historical executor editor pattern and supplies the editing behavior that the current textarea has to imitate by hand. The language intelligence must remain a separate A7OMIC concern: changing the widget alone will not make Luau autocomplete accurate.

CodeMirror 6 is the better fallback if measured startup, memory, or package cost makes Monaco unacceptable. It has a cleaner small-bundle story, but A7OMIC would need to assemble more of the IDE behavior and Luau language layer itself.

## Product-specific evidence

### Synapse X: verified historical source

The strongest available product evidence is the public source release for a Synapse X build dated October 21, 2019. Its README describes the release as the complete source for that dated build and explicitly includes the user interfaces. This establishes provenance for that snapshot, not for later Synapse releases: [Acrillis/SynapseX source release](https://github.com/Acrillis/SynapseX#readme).

That source contains a WPF `Monaco` control backed by `CefSharp.Wpf.ChromiumWebBrowser`. It loads `bin/Monaco.html`, exposes editor settings such as auto-indent, folding, font ligatures, minimap, line height, and whitespace rendering, and bridges `AddIntellisense` and `ShowSyntaxError` calls into JavaScript: [Synapse UI WPF `Monaco.cs`](https://github.com/Acrillis/SynapseX/blob/master/Synapse%20UI%20WPF/Controls/Monaco.cs). A second open-source UI in the same release uses the same Monaco/CefSharp pattern: [Synapse Open Source UI `Monaco.cs`](https://github.com/Acrillis/SynapseX/blob/master/Synapse%20Open%20Source%20UI/Monaco.cs).

This is direct evidence that at least one real Synapse X generation used Monaco and added product-owned intelligence on top of it. It is also evidence against treating Monaco itself as the intelligence engine: the product had explicit APIs for inserting IntelliSense records and error markers.

An unofficial preserved changelog records a later transition away from Monaco and then says that both Synapse UIs used Ace. The site itself states that it is not official documentation, so this is useful historical corroboration rather than authoritative product evidence: [unofficial Synapse X changelog](https://synapsexdocs.github.io/changelog/), [site provenance disclaimer](https://synapsexdocs.github.io/). Ace itself supports language modes, snippets, live autocomplete, large documents, multiple cursors, folding, search, and language-client integration: [Ace project README](https://github.com/ajaxorg/ace#readme) and [Ace configuration reference](https://github.com/ajaxorg/ace/wiki/Configuring-Ace).

### KRNL: community signal only

The official KRNL staff organization identifies itself as the official staff team and exposes only two public repositories, FAQ and documentation. Neither repository contains editor source or names an editor component: [KRNL staff organization](https://github.com/Krnl-staff) and [KRNL setup guide](https://github.com/Krnl-staff/FAQ/blob/main/Set%20up%20KRNL.md).

Old community posts refer to a KRNL `monaco` folder or ask for Monaco fixes, which makes Monaco plausible for some historical KRNL builds. These are user reports, not a source distribution or first-party statement, so they cannot verify the implementation: [community `monaco` folder report](https://www.reddit.com/r/ROBLOXExploiting/comments/lh7ips/how_do_i_edit_krnls_background/) and [community KRNL feedback](https://www.reddit.com/r/Krnl/comments/jeyd56/bootstrapper_feedback/).

No trustworthy public evidence found in this research establishes the editor used by every KRNL generation, or by the current products reusing the KRNL name. The same caution applies to executor clones and unofficial downloads.

### What can be generalized

Historically, executor UIs commonly embedded a browser code editor inside a desktop shell. The verified Synapse snapshot used Monaco inside CefSharp. The lower-confidence KRNL reports describe the same pattern. This explains why users associate executor editors with Monaco, but it does not establish a single industry standard and does not show that Monaco generated the product's semantic suggestions.

## Editor comparison

| Option | Editing surface | Luau autocomplete ceiling | Bundle and runtime cost | React/Vite fit | A7OMIC fit |
| --- | --- | --- | --- | --- | --- |
| Monaco Editor | Full VS Code-derived browser editor with models, virtualized rendering, snippets, suggestion UI, markers, folding, search, multi-cursor, commands, and accessibility support | High when connected to an A7OMIC completion provider or language service. Monaco ships Lua tokenization but not A7OMIC runtime types or executor globals | Highest. It uses worker-capable architecture and requires deliberate feature/language imports. Recent ESM entry points allow selected features and languages, but custom trimming still needs care | Direct imperative mount into a React-owned `div`; dispose the editor/model on unmount. Vite should load it as a separate lazy chunk and configure any workers that are actually used | Best match for the requested polished executor feel and fastest route away from hand-built editor behavior |
| CodeMirror 6 | Modular editor state/view with incremental parsing, extensions, completion UI, linting, snippets, search, gutters, and transactions | Equally high with the same semantic provider. The editor core does not create Luau knowledge by itself | Lower and easier to control. Official docs put basic setup plus a language around 135 KB gzip and minimal setup around 75 KB gzip, with tree shaking and dynamic language loading | Direct `EditorView` mount works cleanly in React; no wrapper is required. Its transaction model needs a careful controlled-state bridge | Best if measurements reject Monaco or if a smaller, more A7OMIC-shaped editor is preferred |
| Current textarea plus highlight overlay | Native textarea for input, full `<pre>` overlay for color, custom gutter and popup | Low without replacing most of the custom implementation. Every semantic feature must be built and maintained locally | Smallest initial bundle, but cost grows in application code and full-document React work | Already integrated | Suitable only for a small scratch pad, not the intended workspace editor |

Sources for the comparison:

- Monaco describes itself as the fully featured VS Code editor, documents its browser workers, and notes that VS Code extensions do not automatically run in Monaco: [Monaco README](https://github.com/microsoft/monaco-editor/blob/main/README.md). Its API supports structured completion items with snippets, documentation, commit characters, sorting, and additional edits: [Monaco `CompletionItem`](https://microsoft.github.io/monaco-editor/typedoc/interfaces/editor_editor_api.languages.CompletionItem.html). The current changelog documents supported tree-shakeable editor, feature, and language entry points: [Monaco changelog](https://github.com/microsoft/monaco-editor/blob/main/CHANGELOG.md).
- Monaco's own maintainers describe aggressive custom trimming as possible but difficult. This is why the recommendation requires lazy loading and measurement rather than assuming a small bundle: [Monaco discussion 3943](https://github.com/microsoft/monaco-editor/discussions/3943).
- CodeMirror documents its modular completion sources, automatic activation, snippets, details, and custom application behavior: [CodeMirror completion example](https://codemirror.net/examples/autocompletion/) and [CodeMirror reference](https://codemirror.net/docs/ref/). Its official bundling example gives the 135 KB and 75 KB gzip reference points: [CodeMirror bundling example](https://codemirror.net/examples/bundle/).

## Current A7OMIC editor gaps

The active editor is not a code-editor component. `v2_ui_beta/src/components/__lua_editor.tsx` layers a transparent controlled `<textarea>` over a highlighted `<pre>`, renders a manual gutter, and builds a custom suggestion popup. `v2_ui_beta/src/lib/__lua_completion.ts` supplies the suggestions.

The visible autocomplete weakness comes from concrete limits in those files:

1. **The intelligence is a small static table.** The provider knows a short hard-coded list of globals, objects, members, instance methods, and snippets. It has no full Roblox API model, no type graph, and no documentation/signature metadata.
2. **Member resolution is shallow.** It recognizes only the identifier immediately before `.` or `:`. Service inference only handles the exact form `local name = game:GetService("Service")`. It cannot infer chained expressions, return types, tables, function parameters, unions, aliases, or nested instance types.
3. **Suggestions are prefix-only and capped at eight.** Results use `startsWith`, alphabetical sorting, and `.slice(0, 8)`. There is no fuzzy score, local/context priority, recency, overload/signature ranking, or documentation pane.
4. **The parser is not a parser.** A manual character scan only suppresses completion in strings and comments. Syntax highlighting is one regular expression over the complete document. It cannot provide syntax recovery, scopes, AST context, diagnostics, semantic tokens, rename, hover, signature help, or reliable indentation.
5. **Every edit does full-document work.** Each controlled textarea change stores a whole-source history entry, calls the parent, re-tokenizes the whole source into React spans, and re-renders every line number. There is no viewport virtualization or incremental syntax tree. Large decompiled scripts will amplify this cost.
6. **Popup geometry is approximate.** Positioning measures only the text before the caret on its current line and uses a fixed `26` pixel row height. It does not use a code editor's cursor-coordinate API and can drift with scrolling, font changes, tabs, or wrapped/display geometry.
7. **Core editor behaviors are locally reimplemented.** Undo/redo, indentation, bracket pairs, completion navigation, selections, and scroll synchronization are custom. Search/replace, multiple cursors, folding, bracket matching, diagnostics, hover, signature help, and robust snippet tab stops are absent.

The current `v2_ui_beta/package.json` has no Monaco, CodeMirror, Ace, parser, or language-client dependency. That confirms the limitations are from the local implementation rather than a misconfigured third-party editor.

## Recommended architecture

### Editor surface

Mount Monaco directly inside `__LuaEditor`, with one Monaco model per workspace document URI. Preserve the surrounding A7OMIC tabs, file tree, action bar, output console, and settings. Lazy-import Monaco only when the workspace opens. Import the editor core, Luau/Lua tokenization, and only the features A7OMIC actually exposes. Do not ship TypeScript, JSON, CSS, HTML, or their workers.

The first slice should include:

- viewport-virtualized editing, line numbers, selection, undo/redo, find, bracket matching, folding, and snippet support;
- an A7OMIC theme matching the current editor;
- `Ctrl+Enter` execution and existing file shortcuts;
- one completion provider that consumes a structured A7OMIC result;
- diagnostics through Monaco markers;
- model lifecycle tests across tab switch, close, reopen, and external source replacement.

### Language intelligence

Use the official Luau analysis engine as the semantic base, wrapped by project-owned code and project-owned environment definitions. Luau's public C++ header exposes `Luau::autocomplete(Frontend&, ModuleName, Position, callback)`: [official `Autocomplete.h`](https://github.com/luau-lang/luau/blob/master/Analysis/include/Luau/Autocomplete.h). Luau's own project describes its type inference as powering autocomplete and publishes editor-focused work such as parser recovery, argument names, type fields, and location-aware suggestions: [Luau overview](https://luau.org/) and [August 2021 editor recap](https://luau.org/news/2021-08-31-luau-recap-august-2021/).

The service should own:

- A7OMIC runtime and executor-global declarations;
- Roblox type definitions appropriate to the selected capability boundary;
- one latest-only analysis job per open document, with stale generations discarded;
- completion items, replacement ranges, kinds, snippets, detail, documentation, and sort keys;
- syntax and type diagnostics;
- later hover and signature-help responses.

`luau-lsp` demonstrates the feature ceiling and supports custom definition files, Roblox definitions, autocomplete, diagnostics, hover, signature help, semantic tokens, rename, references, and folding. It is useful as a behavioral reference, but A7OMIC does not need to adopt it as a product dependency if project ownership is preferred: [luau-lsp README](https://github.com/JohnnyMorganz/luau-lsp#readme) and [language-client setup](https://github.com/JohnnyMorganz/luau-lsp/blob/main/editors/README.md).

### Acceptance checks

The replacement should be judged with real script contexts rather than by whether a popup appears:

- `game:GetService("Players")` returns `Players` members after assignment to any local alias;
- chained expressions such as `Players.LocalPlayer.Character:` resolve from their inferred type;
- `.` excludes method-only candidates and `:` ranks methods first;
- locals, function parameters, declared table fields, and project runtime globals appear with correct kinds;
- comments and every Luau string form suppress inappropriate suggestions;
- snippet placeholders advance correctly through every argument;
- diagnostics recover after incomplete syntax while the user is typing;
- a multi-thousand-line decompile remains responsive while typing, scrolling, switching tabs, and opening completion;
- IME, clipboard, undo/redo, selection, and screen scaling work in the production Tauri WebView, not only Vite preview.

## What not to conclude

- Monaco is not the reason historical Synapse suggestions knew executor APIs. Synapse's own bridge added IntelliSense entries.
- Copying a KRNL or Synapse theme, completion list, or source would not produce correct A7OMIC intelligence and would create provenance and maintenance problems.
- A successful Monaco or CodeMirror mount is not completion quality evidence. The semantic test cases above are the relevant proof.
