# wgpu 25.0.2 backport

This directory contains the published wgpu 25.0.2 crate, with its original MIT and
Apache-2.0 licenses. The application and egui-wgpu use this copy through the
`[patch.crates-io]` entry in `apps/desktop/Cargo.toml`.

Source: https://static.crates.io/crates/wgpu/wgpu-25.0.2.crate

SHA-256: `ec8fb398f119472be4d80bc3647339f56eb63b2a331f6a3d16e25d8144197dd9`

## Render bundle lifetime

Backported upstream commit
[`711721b04c4978b86cb8287850d7ecc9dc31481d`](https://github.com/gfx-rs/wgpu/commit/711721b04c4978b86cb8287850d7ecc9dc31481d),
"[wgpu] Properly drop CoreRenderBundles (#8661)".

The native backend previously retained every finished render bundle in the global
resource hub after the public handle was dropped. Rebuilding world depth bundles
therefore retained obsolete GPU geometry indefinitely. The patch stores the
context in `CoreRenderBundle` and releases its hub entry in `Drop`.

No other upstream source changes are included. Remove this patch when upgrading
the graphics stack to a version that includes the upstream fix. The application
regression `replaced_render_bundles_release_gpu_resources` checks production
renderer replacement and teardown against the resource hub.
