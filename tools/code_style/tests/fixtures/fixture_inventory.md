# Fixture inventory

The two Rust files in this directory are verbatim target snippets copied from `D:/Downloads/A7OMIC_FULL_CLEANUP_PLAN.md`, sections 1.2 and 1.3. They are target patterns, not a fabricated input/expected pair.

The user's later explicit Rust style clarification expands padding to all nonempty multiline executable blocks, including nested early returns, match blocks/braced arms, loops, closures and unsafe blocks. The authored golden output and engine regressions follow that latest instruction. The verbatim historical target snippets remain unchanged.

The plan does not include a concrete TSX before/after snippet. The authored `shapes.input`/`shapes.expected` fixtures are explicitly regression fixtures, not user-supplied application implementations. Their output was reviewed for the requested spacing, preserved literals and attached comments. Tests compare exact expected bytes and a second pass. Both TSX files pass the dedicated TypeScript fixture check.

## Additional coverage named by section 2.3

- [x] supplied Windows call
- [x] small Rust struct literal
- [x] early returns
- [x] a nonempty method
- [x] empty functions
- [x] nested closures
- [x] `unsafe`
- [x] trait methods
- [x] attributes and doc comments
- [x] `#[cfg]`
- [x] raw strings containing braces
- [x] macros
- [x] multiline JSX
- [x] JSX text nodes
- [x] template strings
- [x] style objects
- [x] adjacent declaration/JSX alignment
- [x] import side effects

Rust/TSX fixture coverage and no-write checks are available. The Rust expected fixture also passed standalone metadata-only compilation. Editor tasks and CI use the canonical runner, but remote CI has not run. Production pilot package/UI validation and full-owner rollout remain separate gates.
