import { expect, test } from "bun:test";
import { readFile } from "node:fs/promises";
import { format_frontend } from "../src/frontend";
import { format_rust } from "../src/rust";

test("Rust golden output and second pass match reviewed bytes", async () => {
  const input = await readFile(new URL("./fixtures/rust/shapes.input.rs", import.meta.url), "utf8");
  const expected = await readFile(new URL("./fixtures/rust/shapes.expected.rs", import.meta.url), "utf8");
  expect(format_rust(input)).toBe(expected);
  expect(format_rust(expected)).toBe(expected);
});

test("TSX golden output and second pass match reviewed bytes", async () => {
  const input = await readFile(new URL("./fixtures/frontend/shapes.input.tsx", import.meta.url), "utf8");
  const expected = await readFile(new URL("./fixtures/frontend/shapes.expected.tsx", import.meta.url), "utf8");
  expect(await format_frontend(input)).toBe(expected);
  expect(await format_frontend(expected)).toBe(expected);
});
