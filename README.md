# louver

Typed queries over your own Rust structs: filter, order and page them, in memory or in a database.

> **Status:** early development. Nothing is published, and the crates are being filled: this page says what they are for.

- **One meaning everywhere.** A filter keeps the same rows in memory and in SQL, nulls included.
- **Only what makes sense.** A member has the operators of its type, and a wrong question does not compile.
- **Safe to open to clients.** A request passes limits and a policy before anything runs, and an entity's guard goes with
  every query that reads it.
- **Pages that do not drift.** A page ends in a token that holds a position, not an offset.
- **No driver, no runtime.** `louver-sql` makes text and parameters; a small adapter runs them.
- **Memory of your own.** Filters and requests lie on the heap, or in an allocator that you bring. Where it runs out they
  say so, and nothing ends the process.
- **`no_std`.** With `std`, with `alloc`, or, for the types alone, without a heap.

| Crate | Holds |
|---|---|
| `louver` | filters, orders, pages, policies and guards, and their answers in memory |
| `louver-sql`, `louver-rusqlite` | the same as SQL for SQLite, and the adapter for rusqlite |
| `louver-derive`, `louver-codegen`, `louver-model` | the derives, the items they make, and the rules for names |

louver needs Rust 1.100 or later.

## License

Dual-licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.
