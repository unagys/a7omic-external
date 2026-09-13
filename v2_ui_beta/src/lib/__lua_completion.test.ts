import { describe, expect, it } from "vitest";

import { apply_lua_completion, get_lua_completions } from "./__lua_completion";

describe("Luau completion", () => {

  it("inserts a method snippet and selects its first argument", () => {

    const source = "local players = game:GetS";
    const completion = get_lua_completions(source, source.length)!;
    const suggestion = completion.suggestions.find((item) => item.label === "GetService")!;
    const edited = apply_lua_completion(source, completion, suggestion);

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

  it("preserves suffix text and existing indentation when expanding a snippet", () => {

    const source = "    fun\nprint(42)";
    const completion = get_lua_completions(source, 7)!;
    const edited = apply_lua_completion(source, completion, completion.suggestions.find((item) => item.label === "function")!);

    expect(edited.source).toBe("    function name()\n        \n    end\nprint(42)");
    expect(edited.source.slice(edited.start, edited.end)).toBe("name");

  });

});
