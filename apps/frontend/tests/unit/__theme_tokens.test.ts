import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const __styles = readFileSync(resolve(process.cwd(), "src/styles.css"), "utf8");

function theme_block(selector: string) {

  const start = __styles.indexOf(selector);
  const end   = __styles.indexOf("}\n", start);

  return __styles.slice(start, end);

}

describe("V2 theme tokens", () => {

  it("keeps a subtle solid dark hierarchy while light owns translucent dividers", () => {

    const dark  = theme_block("@theme {");
    const light = theme_block('html[data-v2-theme="light"] {');

    expect(dark).toContain("--color-settings-separator: #242424;");
    expect(dark).toContain("--color-settings-border: #2c2c2c;");
    expect(dark).toContain("--color-settings-border-hover: #424242;");
    expect(light).toContain("--color-settings-separator: rgb(23 23 26 / 0.08);");
    expect(light).toContain("--color-settings-border: rgb(23 23 26 / 0.14);");

  });

});
