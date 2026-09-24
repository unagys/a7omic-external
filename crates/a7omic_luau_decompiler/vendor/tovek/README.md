# Vendored Tovek compatibility patch

This directory contains the `ast` and `cfg` crates from Tovek commit
`d31366187777b49430fd1164e00e7aece3df6beb`.

The vendored `ast`, `cfg`, `restructure`, and `luau-lifter` crates come from
<https://github.com/Kiet1308/Tovek>.

The local copies replace nightly-only syntax with equivalent stable Rust and
disable command-line-only dependencies that are not part of the embedded
library. Decompiler behavior is otherwise kept upstream. The original MIT
license is included in `LICENSE.txt`.
