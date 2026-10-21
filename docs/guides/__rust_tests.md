# Rust Test Layout

Rust test bodies live in each owning crate's `tests/` directory.

Integration tests use the crate's public API and live directly under `tests/`.
Private unit tests live under `tests/unit/` and are loaded from their original
module using `#[cfg(test)]` and `#[path]`. They keep their original logical
module names and private access without widening the production API.

Small test-only constructors, fields, and instrumentation remain with their
owning types when separating them would change existing behavior. Test fakes
and assertions belong in the external test files. Fixtures stay with their
test suite.

## Running Tests

Run all unit and integration tests in a package:

```powershell
cargo test --locked --manifest-path apps/desktop/Cargo.toml
```

Run private unit tests only, including those stored under `tests/unit/`:

```powershell
cargo test --locked --manifest-path apps/desktop/Cargo.toml --lib
```

Run an integration target:

```powershell
cargo test --locked --manifest-path apps/desktop/Cargo.toml --test security_contract
cargo test --locked --manifest-path crates/a7mc_client/Cargo.toml --test auth_envelope
cargo test --manifest-path crates/a7omic_luau_decompiler/Cargo.toml --test decompile
```

The same layout applies to `bootstrapper` and `tools/a7mc_pack`. Cargo does not
discover the files inside `tests/unit/` as independent integration targets.
Their source module hooks load them into the existing unit test target.

Keep hardware and live-session tests ignored unless their required controlled
environment is available. Follow `MEMORY_MANAGEMENT.md` before builds or test
compilation.
