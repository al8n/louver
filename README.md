# louver

Backend-agnostic, typed query algebra (`Filter`, `Comparison`, `OrderBy`, `Cursor`) for Rust.

> **Status:** Early architecture and design stage (`0.0.0`).

## Overview

`louver` separates **row filtering, ordering, and keyset pagination** from transport wire formats and storage engines:

- **`no_std`-first core (`alloc` / `std` independent tiers):** composable typed filter primitives, field comparison expressions, multi-key ordering, and opaque keyset cursors — with zero storage-engine dependencies.
- **Dual front end:**
  - Standalone Rust `#[derive(...)]` macros (no schema file required);
  - Schema-first code generation layered on [`smear-codegen`](https://github.com/al8n/smear) alongside [`grost`](https://github.com/al8n/grost) (`Selector` column projection + `Groto`/`Json` codecs).
- **Zero-dependency in-memory evaluation:** evaluate `Filter` predicates and `OrderBy` comparators directly against in-memory Rust slices and iterators.
- **Sans-I/O backend compilers (planned):** compile the exact same typed query AST into dialect-aware SQL (`rusqlite` / `sqlx`), full-text (`tantivy`), vector-store, document-store, or GraphQL input representations.

## License

Dual-licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.
