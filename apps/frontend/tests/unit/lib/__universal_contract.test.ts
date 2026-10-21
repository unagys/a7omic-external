import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

import { __universal_defaults, type universal_combat_v2_settings } from "../../../src/lib/__universal";

describe("Universal Combat V2 contract", () => {

  it("matches the Rust serialization fixture exactly", () => {

    const __fixture = JSON.parse(
      readFileSync(resolve(process.cwd(), "../../contracts/universal_combat_v2.json"), "utf8")
    ) as universal_combat_v2_settings;

    expect(__universal_defaults.combat_v2).toEqual(__fixture);

  });

});
