# A7omic External Frontend

Frontend-only React interface for A7omic External.

## Requirements

- Bun 1.2 or newer
- macOS, Windows, or Linux

## Development on macOS

```bash
brew install oven-sh/bun/bun
bun install
bun run dev
```

Open [http://localhost:1420](http://localhost:1420).

## Validation

```bash
bun run typecheck
bun run test
bun run build
```

## Scope

This repository contains frontend code only. Native runtime code, process logic, Rust, C++, offsets, binaries, and Tauri backend sources are intentionally excluded.

The UI can run directly in a browser for design work on macOS. Tauri bridge calls degrade safely when the native runtime is unavailable.

