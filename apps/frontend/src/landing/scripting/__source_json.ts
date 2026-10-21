import type { source_edit } from "./__source_stats";

export type source_json = { source: string; encoded: string };
type source_part        = { from: number; to: number; encoded: string };

const __part_size = 4_096;

function encode_parts(source: string, from = 0, to = source.length): source_part[] {

  const parts: source_part[] = [];

  while (from < to) {
    let end = Math.min(to, from + __part_size);

    // json escapes lone surrogates, so a valid pair must stay in one part.
    if (end < to) {
      const left  = source.charCodeAt(end - 1);
      const right = source.charCodeAt(end);

      if (left >= 0xd800 && left <= 0xdbff && right >= 0xdc00 && right <= 0xdfff) end -= 1;
    }
    parts.push({ from, to: end, encoded: JSON.stringify(source.slice(from, end)).slice(1, -1) });
    from = end;
  }

  return parts;

}

/**begin source json */
export function create_source_json() {

  let current: { source: string; parts: source_part[] | null; value: source_json | null } | null = null;

  function read(source: string): source_json | undefined {

    if (current?.source !== source) current = { source, parts: null, value: null };
    if (!current.parts) return;
    current.value ??= { source, encoded: `"${current.parts.map((part) => part.encoded).join("")}"` };
    return current.value;

  }

  function edit(before: string, source: string, changes: readonly source_edit[]) {

    if (before === source && current?.source === before) return;
    const previous = current?.source === before ? current : null;

    current = { source, parts: null, value: null };
    if (!previous || !changes.length || before.length <= __part_size || source.length <= __part_size) return;
    const ordered = [...changes].sort((first, second) => first.rangeOffset - second.rangeOffset);
    let end       = 0;
    let delta     = 0;
    let work      = 0;

    for (const change of ordered) {
      const offset = change.rangeOffset;
      const length = change.rangeLength;

      if (
        !Number.isSafeInteger(offset) ||
        !Number.isSafeInteger(length) ||
        offset < end ||
        length < 0 ||
        offset > before.length ||
        length > before.length - offset ||
        source.slice(offset + delta, offset + delta + change.text.length) !== change.text
      )
        return;
      end = offset + length;
      delta += change.text.length - length;
      work += length + change.text.length;
    }

    if (before.length + delta !== source.length || work >= source.length) return;
    const parts                                                         = previous.parts ?? encode_parts(before);
    const groups: Array<{ first: number; last: number; delta: number }> = [];

    for (const change of ordered) {
      let first = parts.findIndex((part) => part.to >= change.rangeOffset);
      let last  = first;

      while (last + 1 < parts.length && parts[last]!.to < change.rangeOffset + change.rangeLength) last += 1;
      first = Math.max(0, first - 1);
      last = Math.min(parts.length - 1, last + 1);
      const group = groups.at(-1);
      const shift = change.text.length - change.rangeLength;

      if (group && first <= group.last + 1) {
        group.last = Math.max(group.last, last);
        group.delta += shift;
      } else groups.push({ first, last, delta: shift });
    }
    const affected = groups.reduce(
      (total, group) => total + parts[group.last]!.to - parts[group.first]!.from + Math.max(0, group.delta),
      0
    );

    if (affected >= source.length) return;
    const next: source_part[] = [];
    let index                 = 0;
    let shift                 = 0;

    for (const group of groups) {
      while (index < group.first) {
        const part = parts[index++]!;

        next.push(shift ? { ...part, from: part.from + shift, to: part.to + shift } : part);
      }
      const from = parts[group.first]!.from + shift;
      const to   = parts[group.last]!.to + shift + group.delta;

      next.push(...encode_parts(source, from, to));
      index = group.last + 1;
      shift += group.delta;
    }
    while (index < parts.length) {
      const part = parts[index++]!;

      next.push(shift ? { ...part, from: part.from + shift, to: part.to + shift } : part);
    }
    current.parts = next.length > Math.ceil(source.length / __part_size) * 3 + 2 ? encode_parts(source) : next;

  }

  return { read, edit };

}
