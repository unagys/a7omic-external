export type lua_suggestion = { label: string; detail: string; insert: string };
export type lua_completion = { from: number; to: number; suggestions: lua_suggestion[] };

const __keywords = ["and", "break", "continue", "do", "else", "elseif", "end", "export", "false", "for", "function", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "type", "until", "while"];
const __globals  = ["assert", "error", "getmetatable", "ipairs", "next", "pairs", "pcall", "print", "rawget", "rawset", "select", "setmetatable", "tonumber", "tostring", "type", "typeof", "unpack", "warn", "xpcall"];
const __objects  = ["game", "Game", "workspace", "Workspace", "task", "math", "string", "table", "Vector2", "Vector3", "CFrame", "Color3", "Ray", "UDim", "UDim2", "RaycastParams", "Drawing", "Enum", "Instance", "UI"];
const __members: Record<string, readonly string[]> = {

  game: ["GetService", "IsLoaded", "GetChildren", "GetDescendants", "FindFirstChild", "GameId", "JobId", "PlaceId"],
  Game: ["GetService", "IsLoaded", "GetChildren", "GetDescendants", "FindFirstChild", "GameId", "JobId", "PlaceId"],
  workspace: ["CurrentCamera", "FindFirstChild", "GetChildren", "GetDescendants", "Raycast"],
  Workspace: ["CurrentCamera", "FindFirstChild", "GetChildren", "GetDescendants", "Raycast"],
  task: ["wait", "spawn", "defer", "delay"],
  math: ["abs", "acos", "asin", "atan", "atan2", "ceil", "clamp", "cos", "deg", "floor", "huge", "log", "max", "min", "noise", "pi", "pow", "rad", "random", "round", "sign", "sin", "sqrt", "tan"],
  string: ["byte", "char", "find", "format", "gmatch", "gsub", "len", "lower", "match", "rep", "reverse", "split", "sub", "upper"],
  table: ["clear", "clone", "concat", "create", "find", "freeze", "insert", "isfrozen", "move", "pack", "remove", "sort", "unpack"],
  Vector2: ["new", "zero", "one"],
  Vector3: ["new", "zero", "one", "xAxis", "yAxis", "zAxis"],
  CFrame: ["new", "Angles", "lookAt"],
  Color3: ["new", "fromRGB", "fromHSV"],
  Drawing: ["new", "clear", "Fonts"],
  Players: ["GetPlayers", "LocalPlayer", "FindFirstChild", "GetChildren"],
  Player: ["Character", "DisplayName", "GetMouse", "Team", "UserId"],
  Model: ["GetBoundingBox", "GetExtentsSize", "PrimaryPart"],
  BasePart: ["AssemblyLinearVelocity", "CanCollide", "CFrame", "Color", "Position", "Size", "Transparency", "Velocity"],
  Camera: ["CFrame", "FieldOfView", "ViewportSize", "lookAt"],
  RunService: ["Heartbeat", "RenderStepped", "Stepped"],
  UserInputService: ["InputBegan", "InputEnded"],
  Signal: ["Connect", "connect"],
  UI: ["AddTab", "GetValue", "RemoveTab", "SetValue"],
  RaycastParams: ["new", "CollisionGroup", "FilterDescendantsInstances", "FilterType", "IgnoreWater", "RespectCanCollide"],

};
const __instance_methods = ["FindFirstChild", "FindFirstChildOfClass", "GetChildren", "GetDescendants", "GetFullName", "GetAttribute", "GetAttributes", "IsA", "WaitForChild"];
const __properties = new Set(["Address", "AssemblyLinearVelocity", "CanCollide", "CFrame", "Character", "ClassName", "Color", "CurrentCamera", "DisplayName", "FieldOfView", "Fonts", "GameId", "Heartbeat", "InputBegan", "InputEnded", "JobId", "LocalPlayer", "Name", "Parent", "PlaceId", "Position", "PrimaryPart", "RenderStepped", "Size", "Stepped", "Team", "Transparency", "UserId", "Velocity", "ViewportSize", "huge", "pi", "zero", "one", "xAxis", "yAxis", "zAxis"]);
const __member_types: Record<string, string> = {

  "BasePart.CFrame": "CFrame",
  "BasePart.Position": "Vector3",
  "BasePart.Size": "Vector3",
  "BasePart.Velocity": "Vector3",
  "Camera.CFrame": "CFrame",
  "Model.PrimaryPart": "BasePart",
  "Player.Character": "Model",
  "Players.LocalPlayer": "Player",
  "Players.PlayerAdded": "Signal",
  "Players.PlayerRemoving": "Signal",
  "RunService.Heartbeat": "Signal",
  "RunService.RenderStepped": "Signal",
  "RunService.Stepped": "Signal",
  "UserInputService.InputBegan": "Signal",
  "UserInputService.InputEnded": "Signal",
  "Workspace.CurrentCamera": "Camera",
  "workspace.CurrentCamera": "Camera",

};
const __snippets: Record<string, string> = {

  GetService: 'GetService("${1:Players}")',
  FindFirstChild: 'FindFirstChild("${1:Name}")',
  FindFirstChildOfClass: 'FindFirstChildOfClass("${1:Part}")',
  WaitForChild: 'WaitForChild("${1:Name}")',
  GetAttribute: 'GetAttribute("${1:Name}")',
  IsA: 'IsA("${1:BasePart}")',
  function: "function ${1:name}()\n    $0\nend",
  for: "for ${1:index}, value in ipairs(items) do\n    $0\nend",
  if: "if ${1:condition} then\n    $0\nend",
  while: "while ${1:condition} do\n    $0\nend",
  local: "local ${1:name} = $0",
  print: "print(${1:value})",
  warn: "warn(${1:message})",

};

function code_context(source: string) {

  let quote: string | null = null;
  let comment             = false;
  let long_end: string | null = null;

  for (let index = 0; index < source.length; index += 1) {

    const char = source[index];

    if (long_end) {

      if (source.startsWith(long_end, index)) { index += long_end.length - 1; long_end = null; }
      continue;

    }
    if (comment) { if (char === "\n") comment = false; continue; }
    if (quote) {

      if (char === "\\") index += 1;
      else if (char === quote) quote = null;
      continue;

    }
    if (char === '"' || char === "'") { quote = char; continue; }
    const long = char === "[" || char === "-" ? source.slice(index).match(/^(?:--)?\[(=*)\[/) : null;

    if (long) { long_end = `]${long[1]}]`; index += long[0].length - 1; continue; }
    if (source.startsWith("--", index)) { comment = true; index += 1; }

  }

  return !quote && !comment && !long_end;

}

function match_score(label: string, word: string) {

  if (!word) return 0;
  const candidate = label.toLocaleLowerCase();
  const query     = word.toLocaleLowerCase();

  if (candidate.startsWith(query)) return candidate.length - query.length;
  let cursor = -1;
  let gaps   = 0;

  for (const char of query) {

    const next = candidate.indexOf(char, cursor + 1);

    if (next < 0) return Number.POSITIVE_INFINITY;
    gaps += next - cursor - 1;
    cursor = next;

  }

  return 100 + gaps + candidate.length - query.length;

}

function owner_type(source: string, expression: string) {

  const parts = expression.split(".");
  const root  = parts.shift()!;
  const service = source.match(new RegExp(`\\blocal\\s+${root}\\s*=\\s*(?:game|Game):GetService\\(\\s*["']([A-Za-z_]\\w*)["']\\s*\\)`))?.[1];
  let current = service ?? ({ game: "game", Game: "Game", workspace: "workspace", Workspace: "Workspace" } as Record<string, string>)[root] ?? root;

  for (const part of parts) current = __member_types[`${current}.${part}`] ?? part;

  return current;

}

/**BEGIN lua completions */
export function get_lua_completions(source: string, caret: number, globals: readonly string[] = [], forced = false): lua_completion | null {

  const before = source.slice(0, caret);

  if (!code_context(before)) return null;
  const word   = before.match(/[A-Za-z_]\w*$/)?.[0] ?? "";
  const owner  = before.slice(0, caret - word.length).match(/([A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*)([.:])$/);
  const labels = new Map<string, lua_suggestion>();

  if (!forced && !owner && word.length < 2) return null;

  function add(label: string, detail: string, callable = false) {

    if (!/^[A-Za-z_]\w*$/.test(label)) return;
    labels.set(label, { label, detail, insert: detail === "Local" || detail === "In this script" ? label : __snippets[label] ?? (callable ? `${label}($0)` : label) });

  }

  if (owner) {

    const object = owner[1]!;
    const type   = owner_type(before, object);
    const members = [...(__members[type] ?? []), ...(owner[2] === ":" ? __instance_methods : [])];

    for (const member of members) {

      if (owner[2] !== ":" || !__properties.has(member)) add(member, __properties.has(member) ? "Property" : type, !__properties.has(member));

    }
    for (const global of globals) {

      if (global.startsWith(`${object}.`) || global.startsWith(`${object}:`)) add(global.slice(object.length + 1), "Runtime API", true);

    }
    for (const match of source.matchAll(new RegExp(`\\b${object.replaceAll(".", "\\.")}[.:]([A-Za-z_]\\w*)`, "g"))) {

      if (match.index + match[0].length === caret) continue;
      if (!labels.has(match[1]!)) add(match[1]!, "In this script");

    }

  } else {

    for (const keyword of __keywords) add(keyword, __snippets[keyword] ? "Snippet" : "Keyword");
    for (const global of __globals) add(global, "Luau", true);
    for (const object of __objects) add(object, "Global");
    for (const global of globals) add(global.split(/[.:]/)[0]!, "Runtime API", !global.includes(".") && !__objects.includes(global));
    for (const match of source.matchAll(/\blocal\s+(?:function\s+)?([A-Za-z_]\w*)/g)) add(match[1]!, "Local");
    for (const match of before.matchAll(/\bfunction(?:\s+[A-Za-z_]\w*)?\s*\(([^)]*)\)/g)) {

      for (const parameter of match[1]!.split(",")) add(parameter.trim().match(/^[A-Za-z_]\w*/)?.[0] ?? "", "Local");

    }

  }
  const suggestions = [...labels.values()]
    .map((item) => ({ item, score: match_score(item.label, word) }))
    .filter(({ item, score }) => Number.isFinite(score) && (forced || item.label !== word || Boolean(owner)))
    .sort((first, second) => first.score - second.score || first.item.label.localeCompare(second.item.label))
    .slice(0, 80)
    .map(({ item }) => item);

  return suggestions.length ? { from: caret - word.length, to: caret, suggestions } : null;

}

/**BEGIN completion edit */
export function apply_lua_completion(source: string, completion: lua_completion, suggestion: lua_suggestion) {

  let start: number | null = null;
  let end: number | null   = null;
  let inserted            = "";
  let previous            = 0;
  const indent            = source.slice(0, completion.from).split("\n").at(-1)?.match(/^\s*/)?.[0] ?? "";
  const template          = suggestion.insert.replace(/\n/g, `\n${indent}`);

  for (const match of template.matchAll(/\$\{\d+:([^}]*)\}|\$0/g)) {

    inserted += template.slice(previous, match.index);
    if (start === null) { start = inserted.length; end = start + (match[1]?.length ?? 0); }
    inserted += match[1] ?? "";
    previous = match.index + match[0].length;

  }
  inserted += template.slice(previous);

  return {

    source: source.slice(0, completion.from) + inserted + source.slice(completion.to),
    start: completion.from + (start ?? inserted.length),
    end: completion.from + (end ?? inserted.length),

  };

}
