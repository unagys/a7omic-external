# Local patches

Base: crates.io `wgpu-core` 25.0.2, preserving its MIT/Apache-2.0 licenses.

Backported upstream commit [c13fc3d14187bc07dc17d5b9c7f7bc8bb6daf007](https://github.com/gfx-rs/wgpu/commit/c13fc3d14187bc07dc17d5b9c7f7bc8bb6daf007): device loss no longer eagerly releases GPU resources while queue submission may hold the snatch read lock. Cleanup remains in `Device::maintain` after its guards are released. See upstream issue [7254](https://github.com/gfx-rs/wgpu/issues/7254).

The A7OMIC presentation thread encountered this lock recursion on 2026-09-07. This patch addresses the recursive destruction path; it does not establish the cause of the original GPU device loss or prove device recovery.
