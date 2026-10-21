import { createRequire } from "node:module";
import { format } from "prettier";
import type * as TypeScript from "../../../apps/frontend/node_modules/typescript/lib/typescript";

// reuse the frontend's locked compiler rather than installing a second parser.
const require_frontend      = createRequire(new URL("../../../apps/frontend/package.json", import.meta.url));
const ts: typeof TypeScript = require_frontend("typescript");
type Node                   = TypeScript.Node;
type File                   = TypeScript.SourceFile;
type Edit                   = { start: number; end: number; text: string };

function parse(source: string, filename: string): File {

  const file        = ts.createSourceFile(
    filename,
    source,
    ts.ScriptTarget.Latest,
    true,
    filename.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS
  );
  const diagnostics = (file as File & { parseDiagnostics: readonly TypeScript.Diagnostic[] }).parseDiagnostics;
  if (diagnostics.length) throw new Error(ts.flattenDiagnosticMessageText(diagnostics[0].messageText, "\n"));
  return file;

}

function edit(source: string, changes: Edit[]): string {

  let output   = source;
  let previous = source.length + 1;
  for (const change of changes.toSorted((a, b) => b.start - a.start)) {
    if (change.start < 0 || change.end > previous) throw new Error("overlapping frontend syntax edits");
    output = output.slice(0, change.start) + change.text + output.slice(change.end);
    previous = change.start;
  }
  return output;

}

function walk(node: Node, visit: (node: Node) => void): void {

  visit(node);
  node.forEachChild((child) => {

    walk(child, visit);

  });

}

function protected_nodes(file: File): Node[] {

  const nodes: Node[] = [];
  function visit(node: Node): void {

    if (
      ts.isJsxExpression(node) &&
      node.expression &&
      ts.isStringLiteral(node.expression) &&
      node.expression.text === " "
    )
      return;
    if (
      ts.isStringLiteral(node) ||
      ts.isNumericLiteral(node) ||
      ts.isNoSubstitutionTemplateLiteral(node) ||
      ts.isTemplateExpression(node) ||
      ts.isRegularExpressionLiteral(node) ||
      (ts.isJsxText(node) && node.text.trim())
    ) {
      nodes.push(node);
      return;
    }
    node.forEachChild(visit);

  }
  visit(file);
  return nodes;

}

function comments(file: File): TypeScript.CommentRange[] {

  const ranges = new Map<number, TypeScript.CommentRange>();
  function visit(node: Node): void {

    for (const range of [
      ...(ts.getLeadingCommentRanges(file.text, node.pos) ?? []),
      ...(ts.getTrailingCommentRanges(file.text, node.end) ?? [])
    ])
      ranges.set(range.pos, range);
    for (const child of node.getChildren(file)) visit(child);

  }
  visit(file);
  return [...ranges.values()].toSorted((a, b) => a.pos - b.pos);

}

function restore(before: File, current: File): string {

  const original  = protected_nodes(before);
  const formatted = protected_nodes(current);
  if (original.length !== formatted.length) throw new Error("baseline changed protected frontend syntax");
  const changes = formatted.map((node, index): Edit => {

    if (node.kind !== original[index].kind) throw new Error("baseline changed a protected frontend syntax kind");
    return { start: node.getStart(current), end: node.end, text: original[index].getText(before) };

  });
  const original_comments  = comments(before);
  const formatted_comments = comments(current);
  if (original_comments.length !== formatted_comments.length) throw new Error("baseline changed frontend comments");
  formatted_comments.forEach((range, index) => {

    if (changes.some((change) => range.pos >= change.start && range.end <= change.end)) return;
    const previous = original_comments[index];
    if (range.kind !== previous.kind) throw new Error("baseline changed a comment kind");
    changes.push({ start: range.pos, end: range.end, text: before.text.slice(previous.pos, previous.end) });

  });
  return edit(current.text, changes);

}

function padding(source: string, file: File): string {

  const changes          = new Map<string, Edit>();
  const protected_ranges = protected_nodes(file);
  function pad(node: Node, open: TypeScript.SyntaxKind, close: TypeScript.SyntaxKind): void {

    const children = node.getChildren(file);
    const first    = children.find((child) => child.kind === open);
    const last     = children.findLast((child) => child.kind === close);
    if (!first || !last || !source.slice(first.end, last.getStart(file)).includes("\n")) return;
    const inner = source.slice(first.end, last.getStart(file));
    if (!inner.trim()) return;
    const left  = inner.match(/^\s*/u)![0];
    const right = inner.match(/\s*$/u)![0];
    for (const [start, end, gap] of [
      [first.end, first.end + left.length, left],
      [last.getStart(file) - right.length, last.getStart(file), right]
    ] as const) {
      const indent = gap.slice(gap.lastIndexOf("\n") + 1);
      changes.set(`${start}:${end}`, { start, end, text: "\n\n" + indent });
    }

  }
  walk(file, (node) => {

    if (protected_ranges.some((range) => node.pos >= range.pos && node.end <= range.end)) return;
    if (
      ts.isBlock(node) &&
      (ts.isFunctionDeclaration(node.parent) ||
        ts.isFunctionExpression(node.parent) ||
        ts.isArrowFunction(node.parent) ||
        ts.isMethodDeclaration(node.parent) ||
        ts.isConstructorDeclaration(node.parent) ||
        ts.isGetAccessorDeclaration(node.parent) ||
        ts.isSetAccessorDeclaration(node.parent))
    )
      pad(node, ts.SyntaxKind.OpenBraceToken, ts.SyntaxKind.CloseBraceToken);
    if (ts.isParenthesizedExpression(node) && ts.isReturnStatement(node.parent)) {
      pad(node, ts.SyntaxKind.OpenParenToken, ts.SyntaxKind.CloseParenToken);
    }
    if (ts.isObjectLiteralExpression(node) || ts.isArrayLiteralExpression(node)) {
      let parent: Node = node.parent;
      while (ts.isAsExpression(parent) || ts.isSatisfiesExpression(parent) || ts.isParenthesizedExpression(parent))
        parent = parent.parent;
      if (
        ts.isVariableDeclaration(parent) &&
        ts.isVariableDeclarationList(parent.parent) &&
        parent.parent.flags & ts.NodeFlags.Const
      ) {
        pad(
          node,
          ts.isObjectLiteralExpression(node) ? ts.SyntaxKind.OpenBraceToken : ts.SyntaxKind.OpenBracketToken,
          ts.isObjectLiteralExpression(node) ? ts.SyntaxKind.CloseBraceToken : ts.SyntaxKind.CloseBracketToken
        );
      }
    }
    if (ts.isSourceFile(node) || ts.isBlock(node)) {
      const statements = node.statements;
      for (let index = 1; index < statements.length; index++) {
        const previous = statements[index - 1];
        const current  = statements[index];
        if (!ts.isFunctionDeclaration(previous) || !ts.isFunctionDeclaration(current)) continue;
        const attached = ts.getLeadingCommentRanges(source, current.pos)?.[0]?.pos ?? current.getStart(file);
        const gap      = source.slice(previous.end, attached);
        if (/^\s*$/u.test(gap))
          changes.set(`${previous.end}:${attached}`, {
            start: previous.end,
            end: attached,
            text: "\n\n" + gap.slice(gap.lastIndexOf("\n") + 1)
          });
      }
    }

  });
  return edit(source, [...changes.values()]);

}

function alignment(source: string, file: File): string {

  const changes: Edit[] = [];
  function align(nodes: readonly Node[]): void {

    let group: { start: number; end: number; column: number; end_line: number; after?: Edit }[] = [];
    function flush(): void {

      const column = Math.max(...group.map((item) => item.column));
      if (group.length > 1) {
        for (const item of group) {
          changes.push({ start: item.start, end: item.end, text: " ".repeat(column - item.column + 1) });
          if (item.after) changes.push(item.after);
        }
      }
      group = [];

    }
    for (const node of nodes) {
      let declaration: Node = node;
      if (ts.isVariableStatement(node) && node.declarationList.declarations.length === 1)
        declaration = node.declarationList.declarations[0];
      const equals = declaration.getChildren(file).find((child) => child.kind === ts.SyntaxKind.EqualsToken);
      const body   = node.getText(file);
      if (!equals || (body.includes("\n") && (!ts.isVariableStatement(node) || body.includes("\n\n")))) {
        flush();
        continue;
      }
      const position   = equals.getStart(file);
      const line       = file.getLineAndCharacterOfPosition(position).line;
      const line_start = file.getLineStarts()[line];
      const before     = source.slice(line_start, position);
      const gap        = before.match(/[ \t]*$/u)![0];
      const column     = before.length - gap.length + 1;
      if (group.length && line !== group.at(-1)!.end_line + 1) flush();
      const after =
        ts.isJsxAttribute(declaration) && declaration.initializer
          ? { start: equals.end, end: declaration.initializer.getStart(file), text: " " }
          : undefined;
      group.push({
        start: position - gap.length,
        end: position,
        column,
        end_line: file.getLineAndCharacterOfPosition(node.end).line,
        after
      });
    }
    flush();

  }
  walk(file, (node) => {

    if (ts.isSourceFile(node) || ts.isBlock(node)) align(node.statements);
    if (ts.isJsxAttributes(node)) align(node.properties);

  });
  return edit(source, changes);

}

function shape(file: File): string {

  function value(node: Node): unknown {

    if (ts.isParenthesizedExpression(node)) return value(node.expression);
    if (ts.isParenthesizedTypeNode(node)) return value(node.type);
    if (
      ts.isJsxExpression(node) &&
      node.expression &&
      ts.isStringLiteral(node.expression) &&
      node.expression.text === " "
    )
      return undefined;
    if (ts.isJsxText(node)) return undefined; // compiler output below checks rendered text.
    if (ts.isBlock(node) && !node.statements.length) return [node.kind, "{}"];
    if (ts.isArrayLiteralExpression(node) && !node.elements.length) return [node.kind, "[]"];
    if (ts.isObjectLiteralExpression(node) && !node.properties.length) return [node.kind, "{}"];
    const children: unknown[] = [];
    node.forEachChild((child) => {

      const item = value(child);
      if (item !== undefined) children.push(item);

    });
    return [node.kind, children.length ? children : node.getText(file)];

  }
  return JSON.stringify(value(file));

}

async function javascript(source: string, filename: string): Promise<string> {

  if (filename.endsWith(".d.ts")) return "";
  const result = ts.transpileModule(source, {
    fileName: filename,
    compilerOptions: {
      target: ts.ScriptTarget.ES2022,
      module: ts.ModuleKind.ESNext,
      jsx: ts.JsxEmit.ReactJSX,
      removeComments: true,
      useDefineForClassFields: true
    }
  });
  // collapse object layout so equal emit does not depend on source line breaks.
  return format(result.outputText, { parser: "babel", printWidth: 120, objectWrap: "collapse" });

}

export async function format_frontend(source: string, filename = "owner.tsx"): Promise<string> {

  const original = parse(source, filename);
  const emitted  = await javascript(source, filename);
  let current    = source;
  for (let pass = 0; pass < 3; pass++) {
    const before   = parse(current, filename);
    const baseline = await format(current, {
      parser: "typescript",
      filepath: filename,
      printWidth: 120,
      tabWidth: 2,
      endOfLine: "lf",
      trailingComma: "none",
      quoteProps: "preserve",
      embeddedLanguageFormatting: "off"
    });
    const restored = restore(before, parse(baseline, filename));
    const padded   = padding(restored, parse(restored, filename));
    const output   = alignment(padded, parse(padded, filename));
    if (shape(original) !== shape(parse(output, filename)))
      throw new Error("formatting would change frontend syntax structure");
    if (emitted !== (await javascript(output, filename))) {
      throw new Error("formatting would change emitted frontend behavior or JSX text");
    }
    if (output === current) return output;
    current = output;
  }
  throw new Error("frontend formatter did not converge after three passes");

}
