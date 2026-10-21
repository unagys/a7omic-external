export type source_edit = Pick<
  import("monaco-editor").editor.IModelContentChange,
  "rangeOffset" | "rangeLength" | "text"
>;
export type source_stats     = { bytes: number; lines: number };
export type source_edit_info = { document_id: string; model_token: object; before_version: number; version: number };
export type source_edit_callback = (
  before: string,
  source: string,
  changes: readonly source_edit[],
  info?: source_edit_info
) => void;

function measure_source(source: string): source_stats {

  return { bytes: new TextEncoder().encode(source).byteLength, lines: source.split("\n").length };

}

function measure_range(source: string, from: number, to: number): source_stats {

  let bytes = 0;
  let lines = 0;

  for (let index = from; index < to; index += 1) {
    const code = source.charCodeAt(index);

    if (code === 10) lines += 1;
    if (code < 0x80) bytes += 1;
    else if (code < 0x800) bytes += 2;
    else if (code >= 0xd800 && code <= 0xdbff && index + 1 < to) {
      const next = source.charCodeAt(index + 1);

      if (next >= 0xdc00 && next <= 0xdfff) {
        bytes += 4;
        index += 1;
      } else bytes += 3;
    } else bytes += 3;
  }

  return { bytes, lines };

}

function edit_stats(
  before: string,
  source: string,
  stats: source_stats,
  changes: readonly source_edit[]
): source_stats {

  if (before === source) return stats;
  if (!changes.length) return measure_source(source);
  const ordered                                                    = [...changes].sort((first, second) => first.rangeOffset - second.rangeOffset);
  const groups: Array<{ from: number; to: number; delta: number }> = [];
  let end                                                          = 0;
  let delta                                                        = 0;

  for (const change of ordered) {
    const offset = change.rangeOffset;
    const length = change.rangeLength;

    if (
      !Number.isSafeInteger(offset) ||
      !Number.isSafeInteger(length) ||
      offset < end ||
      length < 0 ||
      offset > before.length ||
      length > before.length - offset
    )
      return measure_source(source);
    end = offset + length;
    delta += change.text.length - length;

    // include neighbors because edits can join or split utf-16 surrogate pairs.
    const from  = Math.max(0, offset - 1);
    const to    = Math.min(before.length, end + 1);
    const shift = change.text.length - length;
    const group = groups.at(-1);

    if (group && from <= group.to) {
      group.to = Math.max(group.to, to);
      group.delta += shift;
    } else groups.push({ from, to, delta: shift });
  }

  if (before.length + delta !== source.length) return measure_source(source);
  const affected = groups.reduce((total, group) => total + 2 * (group.to - group.from) + group.delta, 0);

  if (affected >= source.length) return measure_source(source);
  let bytes = stats.bytes;
  let lines = stats.lines;
  let shift = 0;

  for (const group of groups) {
    const previous = measure_range(before, group.from, group.to);
    const current  = measure_range(source, group.from + shift, group.to + shift + group.delta);

    bytes += current.bytes - previous.bytes;
    lines += current.lines - previous.lines;
    shift += group.delta;
  }

  return { bytes, lines };

}

/**begin source stats */
export function create_source_stats() {

  let current: { source: string; stats: source_stats } | null = null;

  function read(source: string): source_stats {

    if (current?.source !== source) current = { source, stats: measure_source(source) };
    return current.stats;

  }

  function edit(before: string, source: string, changes: readonly source_edit[]) {

    const stats =
      current?.source === before ? edit_stats(before, source, current.stats, changes) : measure_source(source);

    current = { source, stats };

  }

  return { read, edit };

}
