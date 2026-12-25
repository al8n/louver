# Changelog

## Unreleased

- Values: kinds and their operators, numbers of any width, what a type holds, scalars, enums, and the bytes of stored numbers.
- Paths, relations and metadata, checked when they are compiled; filters over members, composites, collections and relations; limits.
- Requests, and what a service brings for them: a policy, what its backend answers, a seal for its page tokens.
- Values in the memory of a caller's allocator: `LiftIn` makes them there, and `OutOfMemory` says that no room was left.
- Filters and requests ask before they grow: one that found no room says `OutOfMemory`, and is never a shorter one.
- Filters in the memory of a caller's allocator: `within` on a path or a relation names it, and `copy_in` takes a filter into another.
- Requests in the memory of a caller's allocator: `list_in`, `by_id_in`, `by_ids_in` and `targets_in` begin them there. A guard by `GuardIn` asks nothing of the heap.
- Operands that are only borrowed: `borrowed` on a path takes a `&str` where a text is asked for, by `Borrows`. `by_rows` asks for rows by the keys of others.
- The keys of a request are held to a limit of their own, `Limit::KeyBytes`, and each part of one to that of an operand.
