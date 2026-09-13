import { motion } from "motion/react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";

import { apply_lua_completion, get_lua_completions, type lua_completion } from "../lib/__lua_completion";
import { get_icon } from "../lib/__icon_services";
import { __Icon } from "./__icon";

type props = {

  document_id: string;
  font_size: number;
  globals: readonly string[];
  on_change: (value: string) => void;
  on_execute?: (() => void) | undefined;
  value: string;

};
type edit = { source: string; start: number; end: number };
type history = { edits: edit[]; index: number };

const __keywords = new Set(["and", "break", "continue", "do", "else", "elseif", "end", "export", "false", "for", "function", "if", "in", "local", "nil", "not", "or", "repeat", "return", "self", "then", "true", "type", "until", "while"]);
const __tokens   = /(--\[(=*)\[[\s\S]*?\]\2\]|--[^\n]*|\[(=*)\[[\s\S]*?\]\3\]|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\b\d+(?:\.\d+)?\b|\b[A-Za-z_]\w*\b|[^\w\s]|\s+)/g;
const __font_sizes: Record<number, string> = { 14: "text-[14px]", 16: "text-[16px]", 18: "text-[18px]" };
const __pairs: Record<string, string> = { "(": ")", "[": "]", "{": "}", '"': '"', "'": "'" };
const __layer = "absolute inset-0 m-0 size-full overflow-auto border-0 pt-0 pr-4 pb-[110px] pl-0 [font:inherit] tracking-normal whitespace-pre [tab-size:4] @max-[760px]/workspace:pb-[90px]";

function highlight(source: string) {

  return Array.from(source.matchAll(__tokens), (match) => {

    const token = match[0];
    const tone  = token.startsWith("--") ? "text-[#676a85]"
      : /^(?:["']|\[=*\[)/.test(token) ? "text-[#b4a074]"
        : __keywords.has(token) ? "text-[#9278d3]"
          : /^\d/.test(token) ? "text-[#b894d2]"
            : /^[A-Z]/.test(token) ? "text-[#b779bd]"
              : /^[^\w\s]/.test(token) ? "text-[#6596a7]" : "text-[#d3d3e0]";

    return <span className={tone} key={match.index}>{token}</span>;

  });

}

/**BEGIN lua editor */
export function __LuaEditor({ document_id, font_size, globals, on_change, on_execute, value }: props) {

  const __editor                 = useRef<HTMLTextAreaElement>(null);
  const __highlight              = useRef<HTMLPreElement>(null);
  const __gutter                 = useRef<HTMLDivElement>(null);
  const __histories              = useRef(new Map<string, history>());
  const __selection              = useRef<{ start: number; end: number } | null>(null);
  const [completion, set_completion] = useState<lua_completion | null>(null);
  const [selected, set_selected] = useState(0);
  const [position, set_position] = useState({ x: 0, y: 0 });
  const __highlighted             = useMemo(() => highlight(value), [value]);

  useEffect(() => {

    set_completion(null);
    if (__editor.current) { __editor.current.scrollTop = 0; __editor.current.scrollLeft = 0; }
    if (__highlight.current) { __highlight.current.scrollTop = 0; __highlight.current.scrollLeft = 0; }
    if (__gutter.current) __gutter.current.scrollTop = 0;

  }, [document_id]);

  useLayoutEffect(() => {

    const history = __histories.current.get(document_id);

    if (!history) __histories.current.set(document_id, { edits: [{ source: value, start: 0, end: 0 }], index: 0 });
    else if (history.edits[history.index]?.source !== value) {

      history.edits = [...history.edits.slice(0, history.index + 1), { source: value, start: 0, end: 0 }].slice(-100);
      history.index = history.edits.length - 1;

    }
    if (__selection.current && __editor.current) {

      __editor.current.focus();
      __editor.current.setSelectionRange(__selection.current.start, __selection.current.end);
      __selection.current = null;

    }

  }, [document_id, value]);

  function show_completions(source: string, caret: number, forced = false) {

    const next = get_lua_completions(source, caret, globals, forced);
    const editor = __editor.current;

    set_completion(next);
    set_selected(0);
    if (!next || !editor) return;
    const before  = source.slice(0, caret).split("\n");
    const canvas  = document.createElement("canvas");
    const context = canvas.getContext("2d");

    if (context) context.font = getComputedStyle(editor).font;
    const width = context?.measureText(before.at(-1)?.replace(/\t/g, "    ") ?? "").width ?? 0;
    const row   = before.length * 26 - editor.scrollTop;

    set_position({ x: Math.max(0, Math.min(width - editor.scrollLeft, editor.clientWidth - 284)), y: Math.max(0, Math.min(row, editor.clientHeight - 286)) });

  }

  function commit(next: edit, complete = false) {

    const editor = __editor.current;
    const history = __histories.current.get(document_id) ?? { edits: [{ source: value, start: editor?.selectionStart ?? 0, end: editor?.selectionEnd ?? 0 }], index: 0 };

    history.edits = [...history.edits.slice(0, history.index + 1), next].slice(-100);
    history.index = history.edits.length - 1;
    __histories.current.set(document_id, history);
    __selection.current = { start: next.start, end: next.end };
    on_change(next.source);
    if (complete) show_completions(next.source, next.start);
    else set_completion(null);

  }

  function accept(index = selected) {

    if (!completion?.suggestions[index]) return;
    commit(apply_lua_completion(value, completion, completion.suggestions[index]!));

  }

  function key_down(event: KeyboardEvent<HTMLTextAreaElement>) {

    if (event.nativeEvent.isComposing) return;
    const editor = event.currentTarget;
    const start  = editor.selectionStart;
    const end    = editor.selectionEnd;
    const before = value.slice(0, start);
    const after  = value.slice(end);
    const modifier = event.ctrlKey || event.metaKey;

    if (modifier && event.key === " ") { event.preventDefault(); show_completions(value, start, true); return; }
    if (modifier && event.key === "Enter") { event.preventDefault(); on_execute?.(); return; }
    if (modifier && ["z", "y"].includes(event.key.toLowerCase())) {

      const history = __histories.current.get(document_id);

      if (!history) return;
      event.preventDefault();
      const next_index = history.index + (event.key.toLowerCase() === "y" || event.shiftKey ? 1 : -1);
      const next = history.edits[next_index];

      if (!next) return;
      history.index = next_index;
      __selection.current = { start: next.start, end: next.end };
      on_change(next.source);
      set_completion(null);
      return;

    }
    if (completion) {

      if (event.key === "ArrowDown" || event.key === "ArrowUp") {

        event.preventDefault();
        set_selected((current) => (current + (event.key === "ArrowDown" ? 1 : -1) + completion.suggestions.length) % completion.suggestions.length);
        return;

      }
      if (event.key === "Enter" || (event.key === "Tab" && !event.shiftKey)) { event.preventDefault(); accept(); return; }
      if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); set_completion(null); return; }
      if (["ArrowLeft", "ArrowRight", "Home", "End", "PageUp", "PageDown"].includes(event.key)) set_completion(null);

    }
    if (modifier || event.altKey) return;
    if (event.key === "Tab") {

      event.preventDefault();
      const line_start = before.lastIndexOf("\n") + 1;

      if (event.shiftKey || start !== end) {

        const selected_text = value.slice(line_start, end);
        const lines = selected_text.split("\n");
        const updated = lines.map((line) => event.shiftKey ? line.replace(/^( {1,4}|\t)/, "") : `    ${line}`);
        const insert = updated.join("\n");

        commit({ source: value.slice(0, line_start) + insert + after, start: Math.max(line_start, start + updated[0]!.length - lines[0]!.length), end: end + insert.length - selected_text.length });

      } else commit({ source: before + "    " + after, start: start + 4, end: start + 4 });
      return;

    }
    if (event.key === "Enter") {

      event.preventDefault();
      const line   = before.split("\n").at(-1) ?? "";
      const indent = line.match(/^\s*/)?.[0] ?? "";
      const extra  = /(?:\bthen|\bdo|\bfunction.*\)|[({])\s*$/.test(line) ? "    " : "";
      const insert = `\n${indent}${extra}`;

      commit({ source: before + insert + after, start: start + insert.length, end: start + insert.length });
      return;

    }
    if (start === end && [")", "]", "}", '"', "'"].includes(event.key) && after.startsWith(event.key)) {

      event.preventDefault();
      editor.setSelectionRange(start + 1, start + 1);
      set_completion(null);
      return;

    }
    if (__pairs[event.key]) {

      event.preventDefault();
      const text = value.slice(start, end);

      commit({ source: before + event.key + text + __pairs[event.key] + after, start: start + 1, end: end + 1 });
      return;

    }
    if (event.key === "Backspace" && start === end && __pairs[value[start - 1] ?? ""] === value[start]) {

      event.preventDefault();
      commit({ source: value.slice(0, start - 1) + value.slice(start + 1), start: start - 1, end: start - 1 });

    }

  }

  return (

    <div className={`flex size-full min-h-0 font-['Cascadia_Code',Consolas,monospace] leading-[26px] ${__font_sizes[font_size] ?? __font_sizes[16]}`}>
      <div aria-hidden="true" className="w-[46px] shrink-0 overflow-hidden pr-4 pb-[110px] text-right text-settings-text-tertiary select-none" ref={__gutter}>{value.split("\n").map((_, index) => <div key={index}>{index + 1}</div>)}</div>
      <div className="relative min-w-0 flex-1">
        <pre aria-hidden="true" className={`${__layer} pointer-events-none [scrollbar-width:none]`} ref={__highlight}>{__highlighted}{"\n"}</pre>
        <textarea
          aria-autocomplete = "list"
          aria-controls     = {completion ? "lua-completions" : undefined}
          aria-activedescendant = {completion ? `lua-completion-${selected}` : undefined}
          aria-label        = "LuaVM source"
          autoCapitalize    = "off"
          autoComplete      = "off"
          autoCorrect       = "off"
          className         = {`${__layer} resize-none bg-transparent text-transparent caret-settings-text-primary outline-none [-webkit-text-fill-color:transparent] [scrollbar-color:#404040_transparent] [scrollbar-width:thin] selection:bg-settings-accent-500/35`}
          onBlur            = {() => set_completion(null)}
          onChange          = {(event) => commit({ source: event.target.value, start: event.target.selectionStart, end: event.target.selectionEnd }, !(event.nativeEvent as InputEvent).isComposing)}
          onClick           = {() => set_completion(null)}
          onKeyDown         = {key_down}
          onScroll          = {(event) => {

            if (__highlight.current) { __highlight.current.scrollTop = event.currentTarget.scrollTop; __highlight.current.scrollLeft = event.currentTarget.scrollLeft; }
            if (__gutter.current) __gutter.current.scrollTop = event.currentTarget.scrollTop;
            set_completion(null);

          }}
          ref               = {__editor}
          spellCheck        = {false}
          value             = {value}
          wrap              = "off"
        />
        {completion && <motion.div animate={position} className="absolute top-0 left-0 z-30 w-[280px] max-w-full overflow-hidden rounded-xl border border-settings-border bg-settings-full p-1.5 text-[12px] leading-5 shadow-[0_16px_36px_#0008]" initial={false} transition={{ duration: 0 }}>
          <div aria-label="Luau suggestions" id="lua-completions" role="listbox">
            {completion.suggestions.map((item, index) => <button aria-selected={index === selected} className={`flex w-full items-center gap-2 rounded-md px-2 py-1 text-left ${index === selected ? "bg-settings-primary text-settings-text-primary" : "text-settings-text-secondary"}`} id={`lua-completion-${index}`} key={item.label} onMouseDown={(event) => event.preventDefault()} onClick={() => accept(index)} role="option" type="button">
              <__Icon class_name="size-3.5 text-settings-accent-500" src={get_icon("code")} />
              <span className="flex-1 truncate">{item.label}</span><span className="text-[10px] text-settings-text-secondary">{item.detail}</span>
            </button>)}
          </div>
          <div className="mt-1 flex items-center justify-between border-t border-white/5 px-2 pt-1 text-[10px] text-settings-text-secondary"><span>Tab to insert</span><span>Esc to close</span></div>
        </motion.div>}
      </div>
    </div>

  );

}
