import { describe, expect, it } from "vitest";

import {
  apply_lua_completion,
  get_lua_completions,
  has_lua_trigger
} from "../../../../src/landing/scripting/__completion";

describe("Luau completion", () => {

  it("inserts a method snippet and selects its first argument", () => {

    const source     = "local players = game:GetS";
    const completion = get_lua_completions(source, source.length)!;
    const suggestion = completion.suggestions.find((item) => item.label === "GetService")!;
    const edited     = apply_lua_completion(source, completion, suggestion);

    expect(edited.source).toBe('local players = game:GetService("Players")');
    expect(edited.source.slice(edited.start, edited.end)).toBe("Players");

  });

  it("does not suggest code in strings or any supported comment form", () => {

    for (const source of ['print("pri', "-- pri", "--[[pri", "--[=[pri", "local text = [=[pri"]) {
      expect(get_lua_completions(source, source.length, [], true)).toBeNull();
    }
    const source = '--[=[ignored]=]\npri';

    expect(get_lua_completions(source, source.length)?.suggestions.map((item) => item.label)).toContain("print");

  });

  it("uses service aliases and separates properties from method suggestions", () => {

    const source = 'local players = game:GetService("Players")\nplayers:GetP';

    expect(get_lua_completions(source, source.length)?.suggestions.map((item) => item.label)).toEqual(["GetPlayers"]);
    expect(get_lua_completions("workspace:", 10)?.suggestions.map((item) => item.label)).not.toContain("CurrentCamera");
    expect(get_lua_completions("workspace.Cur", 13)?.suggestions.map((item) => item.label)).toEqual(["CurrentCamera"]);

  });

  it("resolves useful members through common service chains", () => {

    const source = 'local players = game:GetService("Players")\nplayers.LocalPlayer.Character:FindF';

    expect(get_lua_completions(source, source.length)?.suggestions.map((item) => item.label)).toContain(
      "FindFirstChild"
    );

  });

  it("keeps a full runtime result set and ranks fuzzy matches", () => {

    const globals = Array.from({ length: 24 }, (_, index) => `runtime_${String(index).padStart(2, "0")}`);
    const runtime = get_lua_completions("runtime_", 8, globals, true)!;
    const fuzzy   = get_lua_completions("gm", 2)!;

    expect(runtime.suggestions.filter((item) => item.label.startsWith("runtime_")).length).toBe(24);
    expect(fuzzy.suggestions[0]?.label).toBe("game");

  });

  it("suggests parameters from the current script", () => {

    const source = "local function track(character, root_part)\n    roo";

    expect(get_lua_completions(source, source.length)?.suggestions[0]).toMatchObject({
      detail: "Local",
      label: "root_part"
    });

  });

  it("preserves suffix text and existing indentation when expanding a snippet", () => {

    const source     = "    fun\nprint(42)";
    const completion = get_lua_completions(source, 7)!;
    const edited     = apply_lua_completion(
      source,
      completion,
      completion.suggestions.find((item) => item.label === "function")!
    );

    expect(edited.source).toBe("    function name()\n        \n    end\nprint(42)");
    expect(edited.source.slice(edited.start, edited.end)).toBe("name");

  });

  it("keeps the same automatic opening decision at every caret and context", () => {

    const alphabet = ["a", "p", "1", "_", ".", ":", " ", "\n"];
    let values     = [""];
    for (let length = 0; length < 3; length += 1) {
      values = [
        ...values,
        ...values.filter((value) => value.length === length).flatMap((value) => alphabet.map((char) => value + char))
      ];
    }
    for (const prefix of ["", "-- ", "print(\"", "game."]) {
      for (const value of [...values, "123pr", "a123pr", "πpr", "character_model"]) {
        const source = prefix + value;
        for (let caret = prefix.length; caret <= source.length; caret += 1) {
          const completion = get_lua_completions(source, caret, ["character_model"]);
          const original   = Boolean(
            completion && (caret - completion.from === 2 || /[.:]$/.test(source.slice(0, caret)))
          );

          expect(has_lua_trigger(source, caret) && Boolean(completion)).toBe(original);
        }
      }
    }

  });

});
