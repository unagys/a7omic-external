import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import rust from "@ast-grep/lang-rust";
import { parse, registerDynamicLanguage, type SgNode } from "@ast-grep/napi";

registerDynamicLanguage({ rust });

type Edit    = { start: number; end: number; text: string };
const config = fileURLToPath(new URL("../../../apps/desktop/rustfmt.toml", import.meta.url));

function edits(source: string, changes: Edit[]): string {

  let output    = source;
  const ordered = changes.toSorted((left, right) => right.start - left.start);
  let previous  = source.length + 1;
  for (const change of ordered) {
    if (change.end > previous) throw new Error("overlapping syntax edits");
    // the pinned napi binding returns utf-16 indices despite its byte-offset type comment.
    output = output.slice(0, change.start) + change.text + output.slice(change.end);
    previous = change.start;
  }
  return output;

}

function protected_nodes(source: string): SgNode[] {

  const root  = parse("rust", source).root();
  const nodes = root.findAll({
    rule: {
      any: [
        { kind: "macro_definition" },
        { kind: "token_tree" },
        { kind: "string_literal" },
        { kind: "raw_string_literal" },
        { kind: "char_literal" }
      ]
    }
  });
  const kinds = new Set(nodes.map((node) => node.id()));
  return nodes.filter((node) => !node.ancestors().some((parent) => kinds.has(parent.id())));

}

function restore_tokens(before: string, formatted: string): string {

  const original = protected_nodes(before);
  const current  = protected_nodes(formatted);
  if (original.length !== current.length) throw new Error("rustfmt changed the protected syntax structure");
  return edits(
    formatted,
    current.map((node, index) => {

      if (node.kind() !== original[index].kind()) throw new Error("rustfmt changed a protected syntax kind");
      const range = node.range();
      return { start: range.start.index, end: range.end.index, text: original[index].text() };

    })
  );

}

function syntax(source: string): string {

  const lists = new Set([
    "field_declaration_list",
    "field_initializer_list",
    "enum_variant_list",
    "parameters",
    "arguments",
    "array_expression",
    "tuple_expression",
    "tuple_type",
    "type_arguments",
    "use_list",
    "struct_pattern",
    "tuple_struct_pattern",
    "slice_pattern",
    "ordered_field_declaration_list"
  ]);
  function shape(node: SgNode): unknown {

    const children = node.children();
    if (
      node.kind() === "expression_statement" &&
      children[0]?.kind() === "return_expression" &&
      children.every((child) => child === children[0] || child.text() === ";")
    )
      return shape(children[0]);
    if (!children.length) return node.text().trim() ? [String(node.kind()), node.text()] : undefined;
    return [
      String(node.kind()),
      children
        .filter((child, index) => {

          // rustfmt may add a grammar-optional trailing comma; retain the owning syntax shape.
          const tuple_pattern =
            node.kind() === "tuple_pattern" &&
            children.filter((item) => !["(", ")", ",", "line_comment", "block_comment"].includes(String(item.kind())))
              .length > 1;
          return !(
            (lists.has(String(node.kind())) || tuple_pattern) &&
            child.text() === "," &&
            index === children.length - 2 &&
            ["}", "]", ")", ">"].includes(children.at(-1)!.text())
          );

        })
        .map(shape)
        .filter((child) => child !== undefined)
    ];

  }
  return JSON.stringify(shape(parse("rust", source).root()));

}

function line_indent(source: string, index: number): string {

  const line = source.slice(source.lastIndexOf("\n", index - 1) + 1, index);
  return /^[ \t]*/u.exec(line)?.[0] ?? "";

}

function rebase_body(
  body: SgNode,
  source: string,
  formatted: string,
  target: SgNode,
  protected_ranges: Array<[number, number]>
): string {

  const original_indent = line_indent(source, body.range().start.index);
  const target_indent   = line_indent(formatted, target.range().start.index);
  if (original_indent.includes("\t") || target_indent.includes("\t")) throw new Error("body indentation uses tabs");

  const shift = target_indent.length - original_indent.length;
  if (!shift) return body.text();

  const value           = body.text();
  const changes: Edit[] = [];
  for (const match of value.matchAll(/\r?\n([ \t]*)(?=\S)/gu)) {
    const start    = match.index + (match[0].startsWith("\r\n") ? 2 : 1);
    const end      = start + match[1].length;
    const absolute = body.range().start.index + start;
    if (protected_ranges.some(([first, last]) => first <= absolute && absolute < last)) continue;
    if (match[1].includes("\t") || match[1].length + shift < 0) throw new Error("body indentation cannot be rebased");
    changes.push({ start, end, text: " ".repeat(match[1].length + shift) });
  }
  return edits(value, changes);

}

function restore_bodies(before: string, formatted: string): string {

  const rule     = { any: [{ kind: "closure_expression" }, { kind: "match_arm" }] };
  const root     = parse("rust", before).root();
  const original = root.findAll({ rule });
  const current  = parse("rust", formatted).root().findAll({ rule });
  if (original.length !== current.length) throw new Error("rustfmt changed closure or match arm structure");
  const protected_ranges: Array<[number, number]> = [
    ...protected_nodes(before),
    ...root.findAll({ rule: { kind: "block_comment" } })
  ].map((node) => [node.range().start.index, node.range().end.index]);
  const changes: Edit[]                           = [];
  for (let index = 0; index < original.length; index++) {
    if (original[index].kind() !== current[index].kind()) throw new Error("rustfmt changed an expression owner");
    const field    = original[index].kind() === "closure_expression" ? "body" : "value";
    const previous = original[index].field(field);
    const next     = current[index].field(field);
    if (!previous || !next) throw new Error("missing expression body");
    // retain braces and statements when rustfmt would rewrite the expression instead of its spacing.
    if (syntax(previous.text()) !== syntax(next.text())) {
      const range = next.range();
      changes.push({
        start: range.start.index,
        end: range.end.index,
        text: rebase_body(previous, before, formatted, next, protected_ranges)
      });
    }
    if (original[index].kind() === "match_arm") {
      const old_comma = original[index].children().find((node) => node.text() === ",");
      const new_comma = current[index].children().find((node) => node.text() === ",");
      if (Boolean(old_comma) !== Boolean(new_comma)) {
        const range = new_comma?.range();
        changes.push({
          start: range?.start.index ?? next.range().end.index,
          end: range?.end.index ?? next.range().end.index,
          text: old_comma ? "," : ""
        });
      }
    }
  }
  // an outer restored body already contains every nested token repair.
  return edits(
    formatted,
    changes.filter(
      (item, index) =>
        !changes.some(
          (parent, other) =>
            index !== other &&
            parent.start <= item.start &&
            item.end <= parent.end &&
            (item.start !== item.end || item.start < parent.end) &&
            (parent.start < item.start || item.end < parent.end)
        )
    )
  );

}

function restore_groups(before: string, formatted: string): string {

  const rule = {

    any: [{ kind: "array_expression" }, { kind: "field_initializer_list" }, { kind: "field_declaration_list" }]

  };
  function lists(source: string): SgNode[] {

    return parse("rust", source)
      .root()
      .findAll({ rule })
      .filter(
        (node) => !node.ancestors().some((parent) => ["macro_definition", "token_tree"].includes(String(parent.kind())))
      );

  }

  function items(node: SgNode): SgNode[] {

    const children = node.children();
    if (children.some((child) => child.text() === ";")) return [];
    return children.filter((child) => !["[", "]", "{", "}", ","].includes(child.text()));

  }
  const original = lists(before);
  const current  = lists(formatted);
  if (original.length !== current.length) throw new Error("rustfmt changed literal owners");
  const changes: Edit[] = [];
  for (let index = 0; index < original.length; index++) {
    const previous = items(original[index]);
    const next     = items(current[index]);
    if (previous.length !== next.length) throw new Error("rustfmt changed literal items");
    for (let item = 1; item < previous.length; item++) {
      const gap = before.slice(previous[item - 1].range().end.index, previous[item].range().start.index);
      if (!/^,?\s*$/u.test(gap) || !/\r?\n[\t ]*\r?\n/u.test(gap)) continue;
      const start    = next[item - 1].range().end.index;
      const end      = next[item].range().start.index;
      const replaced = formatted.slice(start, end);
      if (!/^,?\s*$/u.test(replaced)) throw new Error("literal grouping would change syntax tokens");
      if (!replaced.includes("\n")) {
        throw new Error("grouped Rust literal collapsed by rustfmt; review the owner before formatting");
      }
      const indent = replaced.slice(replaced.lastIndexOf("\n") + 1);
      changes.push({ start, end, text: (replaced.startsWith(",") ? "," : "") + "\n\n" + indent });
    }
  }
  return edits(formatted, changes);

}

export function pad_rust(source: string): string {

  const root = parse("rust", source).root();
  if (root.find({ rule: { kind: "ERROR" } })) throw new Error("unsupported or invalid Rust syntax");
  const changes: Edit[] = [];
  const functions       = new Set(["function_item", "function_signature_item"]);
  for (const fn of root.findAll({ rule: { any: [{ kind: "function_item" }, { kind: "function_signature_item" }] } })) {
    if (fn.ancestors().some((node) => ["macro_definition", "token_tree"].includes(String(node.kind())))) continue;
    const siblings = fn.parent()?.children() ?? [];
    let index      = siblings.findIndex((node) => node.id() === fn.id()) - 1;
    let attached   = fn.range().start.index;
    while (index >= 0 && ["line_comment", "block_comment", "attribute_item"].includes(String(siblings[index].kind()))) {
      attached = siblings[index].range().start.index;
      index--;
    }
    if (index >= 0 && functions.has(String(siblings[index].kind()))) {
      const start = siblings[index].range().end.index;
      const gap   = source.slice(start, attached);
      if (/^\s*$/u.test(gap))
        changes.push({ start, end: attached, text: "\n\n" + gap.slice(gap.lastIndexOf("\n") + 1) });
    }
  }
  for (const body of root.findAll({ rule: { any: [{ kind: "block" }, { kind: "match_block" }] } })) {
    if (
      !body.text().includes("\n") ||
      body.ancestors().some((node) => ["macro_definition", "token_tree"].includes(String(node.kind())))
    )
      continue;
    const children = body.children();
    if (children.length <= 2) continue;
    const content        = children
      .slice(1, -1)
      .filter((node) => !["line_comment", "block_comment"].includes(String(node.kind())));
    const named_function = ["function_item", "function_signature_item"].includes(String(body.parent()?.kind()));
    if (!named_function && content.length <= 1) continue;
    const open  = children[0].range();
    const first = children[1].range();
    const last  = children.at(-2)!.range();
    const close = children.at(-1)!.range();
    if (children[0].text() !== "{" || children.at(-1)!.text() !== "}") throw new Error("invalid block body");
    for (const [start, end] of [
      [open.end.index, first.start.index],
      [last.end.index, close.start.index]
    ]) {
      const gap = source.slice(start, end);
      if (!/^\s*$/u.test(gap)) throw new Error("block padding would change a syntax token");
      const indent = gap.slice(gap.lastIndexOf("\n") + 1);
      changes.push({ start, end, text: "\n\n" + indent });
    }
  }
  return edits(source, changes);

}

function normalize_raw_identifier_parse(source: string): { input: string; marker?: string; count: number } {

  const errors = parse("rust", source)
    .root()
    .findAll({ rule: { kind: "ERROR" } });
  if (!errors.length) return { input: source, count: 0 };
  if (errors.some((node) => !/^&?raw,?$/u.test(node.text()))) throw new Error("unsupported or invalid Rust syntax");
  const marker = ["rwx", "qzx", "qzy"].find((value) => !source.includes(value));
  if (!marker) throw new Error("no safe parser marker for raw identifier");
  const input = edits(
    source,
    errors.map((node) => ({
      start: node.range().start.index,
      end: node.range().end.index,
      text: node.text().replace("raw", marker)
    }))
  );
  if (
    parse("rust", input)
      .root()
      .find({ rule: { kind: "ERROR" } })
  ) {
    throw new Error("unsupported or invalid Rust syntax");
  }
  return { input, marker, count: errors.length };

}

function normalize_unsafe_extern_parse(source: string): { input: string; marker?: string; count: number } {

  if (
    !parse("rust", source)
      .root()
      .find({ rule: { kind: "ERROR" } })
  )
    return { input: source, count: 0 };
  const blocked = [
    ...protected_nodes(source),
    ...parse("rust", source)
      .root()
      .findAll({ rule: { kind: "block_comment" } })
  ].map((node) => [node.range().start.index, node.range().end.index]);
  const matches = [...source.matchAll(/^[ \t]*unsafe[ \t]+extern[ \t]+"([^"\r\n]+)"/gmu)].filter(
    (match) => !blocked.some(([start, end]) => start <= match.index && match.index < end)
  );
  if (!matches.length) return { input: source, count: 0 };
  const marker = ["__a7omic_unsafe_extern_a", "__a7omic_unsafe_extern_b"].find((value) => !source.includes(value));
  if (!marker) throw new Error("no safe parser marker for unsafe extern");
  const input = edits(
    source,
    matches.map((match) => ({
      start: match.index + match[0].indexOf("unsafe"),
      end: match.index + match[0].length,
      text: `extern "${match[1]}${marker}"`
    }))
  );
  return { input, marker, count: matches.length };

}

export function format_rust(source: string, edition: "2015" | "2018" | "2021" | "2024" = "2024"): string {

  const extern                   = normalize_unsafe_extern_parse(source);
  const { input, marker, count } = normalize_raw_identifier_parse(extern.input);
  const coordinates              = parse("rust", input)
    .root()
    .findAll({ rule: { kind: "macro_invocation" } })
    .filter((node) => ["line", "column"].includes(node.field("macro")?.text().split("::").at(-1) ?? ""));
  if (coordinates.length)
    throw new Error("source-coordinate macros require an explicit owner review before formatting");
  const baseline = spawnSync(
    "rustfmt",
    [
      "--emit",
      "stdout",
      "--config-path",
      config,
      "--edition",
      edition,
      "--config",
      "skip_children=true,newline_style=Unix,reorder_imports=false,reorder_modules=false,format_macro_bodies=false,format_macro_matchers=false"
    ],
    { input, encoding: "utf8", maxBuffer: 16 * 1024 * 1024 }
  );
  if (baseline.error) throw baseline.error;
  if (baseline.status !== 0 || baseline.stderr.trim()) throw new Error(baseline.stderr || "rustfmt failed");
  const bodies = restore_bodies(input, restore_tokens(input, baseline.stdout));
  const output = pad_rust(restore_groups(input, bodies));
  const before = syntax(input);
  const after  = syntax(output);
  if (before !== after) {
    let index = 0;
    while (index < Math.min(before.length, after.length) && before[index] === after[index]) index++;
    throw new Error(
      `formatting would change Rust syntax tokens at ${index}: ${before.slice(Math.max(0, index - 80), index + 150)} -> ${after.slice(Math.max(0, index - 80), index + 150)}`
    );
  }
  if (marker && output.split(marker).length - 1 !== count) throw new Error("raw identifier count changed");
  let restored = marker ? output.replaceAll(marker, "raw") : output;
  if (extern.marker) {
    const pattern = new RegExp(`\\bextern\\s+"([^"]+)${extern.marker}"`, "gu");
    const matches = [...restored.matchAll(pattern)];
    if (matches.length !== extern.count) throw new Error("unsafe extern count changed");
    restored = restored.replace(pattern, 'unsafe extern "$1"');
  }
  return restored;

}
