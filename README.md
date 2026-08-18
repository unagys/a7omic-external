# A7omic External

React interface for A7omic External with a Tauri macOS application shell.

## Requirements

- Bun 1.2 or newer
- Rust stable
- Xcode Command Line Tools on macOS

## Run the macOS app

```bash
bun install
bun run app:dev
```

This starts Vite and opens the native Fatomic window through Tauri.

## Web preview

```bash
bun run dev
```

Open [http://localhost:1420](http://localhost:1420) for the browser-only preview.

## Validation

```bash
bun run typecheck
bun run test
bun run build
bun run app:build
```

## Scope

The `src-tauri` directory provides the macOS shell and window configuration. Native runtime commands are supplied separately; the frontend bridge degrades safely when those commands are unavailable.
