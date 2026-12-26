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
- A limit is said before the memory for what it forbids: for a page that is too long, the last node of a filter, each part of a key or a range, and a stretch that is a step too deep. Such a stretch no longer panics.
- A group counts the filters that it is given, and ends with the first `None` of an iterator.
- A scale is a `u16` everywhere, as in the bytes of a decimal: `Number::over`, `Holds::decimal`, and what they give back. `NumberBuf::parse` says `BadNumber::Digits` for more digits after the point.
- An enum whose catch-all holds a number is read in any ASCII case, like one without a catch-all.
- A comparison of numbers takes at most 32 KiB of the stack, and the size of a number of any count of limbs does not overflow.
- A name that a catch-all holds is a name, whatever it is: `"\0"` is refused no more where it stands in a row.
