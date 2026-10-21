import type { source_edit, source_edit_info } from "./__source_stats";

type piece                 = { from: number; to: number } | { text: string };
export type source_journal = { format: 2; base_length: number; source_length: number; edits: source_edit[] };

const __piece_limit = 128;
const __edit_limit  = 64;
const __text_limit  = 16 * 1_024;
const __base_limit  = 1_024 * 1_024;

/**begin plain_record */
export function plain_record(value: object, keys: readonly string[]) {

  if (Object.getPrototypeOf(value) !== Object.prototype || "toJSON" in value) return false;
  const own = Object.keys(value);

  return (

    own.length === keys.length &&
    keys.every(
      (key, index) =>
        own[index] === key &&
        Object.getOwnPropertyDescriptor(value, key)?.get === undefined &&
        Object.getOwnPropertyDescriptor(value, key)?.set === undefined
    )

  );

}

function piece_length(item: piece) {

  return "text" in item ? item.text.length : item.to - item.from;

}

function append_piece(target: piece[], item: piece) {

  if (!piece_length(item)) return;
  const last = target.at(-1);

  if (last && "text" in last && "text" in item) target[target.length - 1] = { text: last.text + item.text };
  else if (last && "from" in last && "from" in item && last.to === item.from)
    target[target.length - 1] = { from: last.from, to: item.to };
  else target.push(item);

}

function slice_pieces(items: readonly piece[], from: number, to: number, target: piece[]) {

  let offset = 0;

  for (const item of items) {
    const length = piece_length(item);
    const start  = Math.max(from - offset, 0);
    const end    = Math.min(to - offset, length);

    if (start < end)
      append_piece(
        target,
        "text" in item ? { text: item.text.slice(start, end) } : { from: item.from + start, to: item.from + end }
      );
    offset += length;
    if (offset >= to) break;
  }

}

function ordered_edits(changes: readonly source_edit[], length: number) {

  if (!changes.length || changes.length > __edit_limit) return;
  let inserted = 0;
  let end      = -1;
  const edits  = [...changes].sort((left, right) => left.rangeOffset - right.rangeOffset);

  for (const edit of edits) {
    if (
      !Number.isSafeInteger(edit.rangeOffset) ||
      !Number.isSafeInteger(edit.rangeLength) ||
      edit.rangeOffset < 0 ||
      edit.rangeLength < 0 ||
      edit.rangeOffset <= end ||
      edit.rangeOffset + edit.rangeLength > length ||
      typeof edit.text !== "string"
    )
      return;
    inserted += edit.text.length;
    if (inserted > __text_limit) return;
    // adjacent replacements are valid; duplicate zero-length insertions are ambiguous.
    end = edit.rangeOffset + edit.rangeLength - (edit.rangeLength ? 1 : 0);
  }

  return edits;

}

function encode_edits(items: readonly piece[], length: number) {

  const edits: source_edit[] = [];
  let cursor                 = 0;
  let text                   = "";

  for (const item of items) {
    if ("text" in item) {
      text += item.text;
      continue;
    }
    if (item.from !== cursor || text) edits.push({ rangeOffset: cursor, rangeLength: item.from - cursor, text });
    cursor = item.to;
    text = "";
  }
  if (cursor !== length || text) edits.push({ rangeOffset: cursor, rangeLength: length - cursor, text });

  return edits;

}

/**begin replay_source */
export function replay_source(base: string, value: unknown): string {

  const journal = value as Partial<source_journal> | null;

  if (
    journal?.format !== 2 ||
    journal.base_length !== base.length ||
    base.length > __base_limit ||
    !Number.isSafeInteger(journal.source_length) ||
    journal.source_length! < 0 ||
    journal.source_length! > __base_limit ||
    !Array.isArray(journal.edits) ||
    journal.edits.length > __edit_limit
  )
    throw new Error("invalid source journal");
  const edits = journal.edits.length ? ordered_edits(journal.edits, base.length) : [];

  if (!edits) throw new Error("invalid source edits");
  const parts: string[] = [];
  let cursor            = 0;
  let length            = base.length;

  for (const edit of edits) {
    parts.push(base.slice(cursor, edit.rangeOffset), edit.text);
    cursor = edit.rangeOffset + edit.rangeLength;
    length += edit.text.length - edit.rangeLength;
  }
  if (length !== journal.source_length) throw new Error("invalid source length");
  parts.push(base.slice(cursor));

  return parts.join("");

}

/**begin create_source_journal */
export function create_source_journal(base: string) {

  let current                          = base;
  let pieces: piece[]                  = [{ from: 0, to: base.length }];
  let lineage: source_edit_info | null = null;

  function edit(before: string, source: string, changes: readonly source_edit[], info: source_edit_info) {

    if (
      before !== current ||
      base.length < 8_192 ||
      base.length > __base_limit ||
      source.length > __base_limit ||
      !info.document_id ||
      !info.model_token ||
      typeof info.model_token !== "object" ||
      !Number.isSafeInteger(info.before_version) ||
      !Number.isSafeInteger(info.version) ||
      info.before_version < 1 ||
      info.version !== info.before_version + 1 ||
      (lineage &&
        (info.document_id !== lineage.document_id ||
          info.model_token !== lineage.model_token ||
          info.before_version !== lineage.version))
    )
      return;
    const ordered = ordered_edits(changes, before.length);

    if (!ordered) return;
    let cursor      = 0;
    let next_cursor = 0;
    let inserted    = 0;
    let removed     = 0;

    for (const change of ordered) {
      const unchanged = change.rangeOffset - cursor;

      if (source.slice(next_cursor, next_cursor + unchanged) !== before.slice(cursor, change.rangeOffset)) return;
      next_cursor += unchanged;
      if (source.slice(next_cursor, next_cursor + change.text.length) !== change.text) return;
      next_cursor += change.text.length;
      cursor = change.rangeOffset + change.rangeLength;
      inserted += change.text.length;
      removed += change.rangeLength;
    }
    if (source.length !== before.length + inserted - removed || source.slice(next_cursor) !== before.slice(cursor))
      return;
    let candidate = pieces;

    for (const change of [...ordered].reverse()) {
      const next: piece[] = [];
      const length        = candidate.reduce((total, item) => total + piece_length(item), 0);

      slice_pieces(candidate, 0, change.rangeOffset, next);
      append_piece(next, { text: change.text });
      slice_pieces(candidate, change.rangeOffset + change.rangeLength, length, next);
      if (
        next.length > __piece_limit ||
        next.reduce((total, item) => total + ("text" in item ? item.text.length : 0), 0) > __text_limit
      )
        return;
      candidate = next;
    }
    if (source === base) candidate = [{ from: 0, to: base.length }];
    const edits = encode_edits(candidate, base.length);

    if (edits.length > __edit_limit) return;
    const journal: source_journal = { format: 2, base_length: base.length, source_length: source.length, edits };
    const encoded                 = JSON.stringify(journal);

    if (encoded.length > __text_limit || encoded.length >= source.length / 2) return;

    return {
      journal,
      encoded,
      compact: encoded.length >= 8_192 || candidate.length >= 64,
      accept() {

        current = source;
        pieces = candidate;
        lineage = info;

      }
    };

  }

  return { edit };

}
