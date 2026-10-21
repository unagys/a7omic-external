# Code style runner

Implementation is in progress. Rust/frontend engines, golden fixtures and the explicit-owner CLI are available. Editor tasks and a CI workflow use the same runner. The reviewed frontend package passes local typecheck and build; runtime UI validation and remote CI have not run. Do not use this package for a mass formatting pass.

Run the focused engine tests from this directory:

```powershell
bun.cmd install --frozen-lockfile
bun.cmd run test
```

Install the locked frontend dependencies in `apps/frontend` before using the frontend style engine locally; it loads TypeScript from that package.

The Rust engine uses the repository's installed rustfmt and crate-scoped configuration, followed by syntax-gap padding. Nonempty multiline named functions and methods get one blank line inside each brace. Nested blocks with multiple statements are padded; trivial nested blocks, including a single early return, stay compact. Related statements are not separated automatically. Module/import order is retained and child files are not followed. Macro definitions, macro token trees, and literals are restored exactly after the rustfmt baseline. Closure and match arm bodies that rustfmt would structurally rewrite retain their original syntax, including match arm commas. Syntax-shape comparison permits grammar-optional trailing commas in known list owners while rejecting other structural rewrites. Unsupported input is an error, never a successful skipped check.

`line!` and `column!` require owner review because whitespace changes their values. The engine reports them rather than silently formatting them. The CLI resolves explicit Rust 2015/2018/2021/2024 editions from the nearest owning manifest. Inherited workspace editions are reported as unsupported until explicit resolution is implemented.

Semantic category gaps inside multiline Rust arrays and struct literals are retained as one blank line. The runner does not add gaps between every field or item. Literal comments, repeat arrays, macro bodies and token content retain their existing contracts. If rustfmt compacts a grouped pair onto one line, the runner reports an owner-review error instead of deleting the grouping or inventing a new layout. This restriction is checked before any source write. Large grouped literals and their second-pass idempotence have focused fixtures.

The parser and Prettier dependencies are pinned in this package and its lockfile. The Rust parser uses its bundled Windows prebuild. Its blocked postinstall script was not needed for the verified engine tests and was not enabled. The pinned NAPI binding returns JavaScript UTF-16 indices, despite a byte-offset comment in its type declaration; the Unicode regression fixture verifies the actual behavior.

The frontend engine reuses TypeScript 5.9.3 from the frontend's locked installation and pinned Prettier from this package. It restores literals, templates, regular expressions, meaningful JSX text and comments, pads syntax gaps, and aligns adjacent declarations/JSX props. Alignment can extend a long line beyond Prettier's 120-column baseline. TypeScript syntax-shape and normalized emitted-JavaScript comparisons reject type, behavior, evaluation-order or rendered-text changes. Whitespace-only JSX indentation can follow the baseline, but compiler output must remain identical.

From the repository root, use `bun tools/code_style/src/cli.ts --check` or `--write`. With no file arguments the CLI selects the reviewed owners in `owners.json`, including the original Rust and TSX pilots and further desktop owners. Explicit file arguments must stay within first-party source/test roots. Archives, vendor/dependencies, generated/build output, task scratch, symlinks/junctions and non-source extensions are rejected. Check mode writes nothing. Both modes validate the whole selection and two-pass idempotence before any write. This is an owner-scoped check, not a claim that the entire repository is formatted.

The CLI preserves uniform CRLF line endings when checking or writing an owner. Files with mixed line endings normalize to the formatter output and need owner review before writing.

The focused tests cover Rust and TSX golden bytes/idempotence, named functions/methods, compact nested early returns, conditions, match arms, loops, empty functions, closures, unsafe blocks, trait declarations, attached attributes/docs, cfg, raw strings, macro/include paths, source-coordinate rejection, malformed input, tuple meaning, grouped imports/destructuring, JSX text, templates, style objects/arrays, adjacent alignment, side-effect imports and CLI no-write/failure behavior. Tool source and both TSX fixtures pass the dedicated TypeScript project check. The Rust expected fixture also compiles as a standalone metadata-only library.

VS Code exposes `A7OMIC: format current owner` and its check-only task. Language-specific format-on-save is disabled so an independent formatter cannot undo canonical spacing. The workflow in `.github/workflows/a7mc_code_style.yml` runs tests, tool typecheck, fixture compilation and the reviewed-owner check. Local wiring is not proof of a successful remote CI run or of full-repository style coverage.
