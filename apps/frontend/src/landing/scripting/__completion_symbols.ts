function create_symbols(pattern: RegExp, suffix: string, parameters = false) {

  let prefix     = "";
  const retained = new Set<string>();

  function clear() {

    prefix = "";
    retained.clear();

  }

  function* read(source: string) {

    if (!source.startsWith(prefix)) clear();
    const tail = source.slice(prefix.length);
    let end    = tail.lastIndexOf("\n") + 1;

    if (end) {
      // complete a pending header to find the earliest match that can cross this newline
      const probe = tail.slice(0, end) + suffix;
      pattern.lastIndex = 0;
      for (let match = pattern.exec(probe); match; match = pattern.exec(probe)) {
        if (match.index < end && match.index + match[0].length > end) {
          end = match.index;
          break;
        }
      }
    }
    pattern.lastIndex = 0;
    const pending: string[] = [];

    for (const match of tail.matchAll(pattern)) {
      const names = parameters
        ? match[1]!.split(",").map((value) => value.trim().match(/^[A-Za-z_]\w*/)?.[0] ?? "")
        : [match[1]!];

      for (const name of names) {
        if (!name) continue;
        if (match.index + match[0].length <= end) {
          // detach retained identifiers from older source backing strings
          retained.add(name.split("").join(""));
        } else pending.push(name);
      }
    }
    prefix = source.slice(0, prefix.length + end);

    yield* retained;
    yield* pending;

  }

  return { read, clear };

}

/**begin lua symbols */
export function create_lua_symbols() {

  const locals     = create_symbols(/\blocal\s+(?:function\s+)?([A-Za-z_]\w*)/g, "x");
  const parameters = create_symbols(/\bfunction(?:\s+[A-Za-z_]\w*)?\s*\(([^)]*)\)/g, "()", true);

  function clear() {

    locals.clear();
    parameters.clear();

  }

  return { locals: locals.read, parameters: parameters.read, clear };

}
